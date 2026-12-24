use std::io::BufReader;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use drcom_nsh_host::ipc_server::IpcServer;
use drcom_nsh_host::ui_manager::{OpenOutcome, UiManager};
use drcom_nsh_proto::{
    ClientFrame, ENV_IPC_ADDR, ENV_IPC_TOKEN, HostEvent, ServerFrame, read_frame, write_frame,
};
use drcom_service::{API_VERSION, Command, Notification, Service, ServiceOptions};

fn connect_client(addr: &str) -> (TcpStream, BufReader<TcpStream>) {
    let stream = TcpStream::connect(addr).expect("connect to loopback ipc");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .expect("set read timeout");
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .expect("set write timeout");
    let reader = BufReader::new(stream.try_clone().expect("clone stream"));
    (stream, reader)
}

fn auth_client(addr: &str, token: &str) -> (TcpStream, BufReader<TcpStream>) {
    let (mut writer, mut reader) = connect_client(addr);
    write_frame(
        &mut writer,
        &ClientFrame::Auth {
            token: token.to_string(),
        },
    )
    .expect("send auth");
    match read_frame::<_, ServerFrame>(&mut reader).expect("read auth reply") {
        Some(ServerFrame::AuthOk { api_version, .. }) => {
            assert_eq!(api_version, API_VERSION);
        }
        other => panic!("expected AuthOk, got {other:?}"),
    }
    (writer, reader)
}

#[test]
fn rejects_wrong_token_and_unauthenticated_commands() {
    let service = Service::new(ServiceOptions::for_test());
    let server = IpcServer::start(service, Arc::new(|| {}), None).expect("start server");

    // Wrong token is rejected immediately.
    let (mut writer, mut reader) = connect_client(server.addr());
    write_frame(
        &mut writer,
        &ClientFrame::Auth {
            token: "0".repeat(64),
        },
    )
    .unwrap();
    let reply = read_frame::<_, ServerFrame>(&mut reader).unwrap();
    assert!(matches!(reply, Some(ServerFrame::AuthError { .. })));

    // Sending GetBootstrap without Auth is also rejected.
    let (mut writer, mut reader) = connect_client(server.addr());
    write_frame(&mut writer, &ClientFrame::GetBootstrap).unwrap();
    let reply = read_frame::<_, ServerFrame>(&mut reader).unwrap();
    assert!(matches!(reply, Some(ServerFrame::AuthError { .. })));

    server.stop();
}

#[test]
fn bootstrap_execute_and_notification_stream() {
    let service = Service::new(ServiceOptions::for_test());
    let server = IpcServer::start(service.clone(), Arc::new(|| {}), None).expect("start server");
    let ipc_for_sink = server.clone();
    service.subscribe(Arc::new(move |notification| {
        ipc_for_sink.broadcast_notification(&notification);
    }));

    let (mut writer, mut reader) = auth_client(server.addr(), server.token());

    // GetBootstrap
    write_frame(&mut writer, &ClientFrame::GetBootstrap).unwrap();
    match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
        Some(ServerFrame::Bootstrap(data)) => {
            assert!(data.isolated);
            assert_eq!(data.host_pid, std::process::id());
        }
        other => panic!("expected Bootstrap, got {other:?}"),
    }

    // Ping
    write_frame(&mut writer, &ClientFrame::Ping { id: 7 }).unwrap();
    match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
        Some(ServerFrame::Response { id, ok, text, .. }) => {
            assert_eq!(id, 7);
            assert!(ok);
            assert_eq!(text.as_deref(), Some("pong"));
        }
        other => panic!("expected pong Response, got {other:?}"),
    }

    // Execute(RefreshAdapter) triggers both Response AND Notification::State push.
    write_frame(
        &mut writer,
        &ClientFrame::Execute {
            id: 42,
            command: Command::RefreshAdapter,
        },
    )
    .unwrap();

    let mut saw_response = false;
    let mut saw_state_notification = false;
    let deadline = Instant::now() + Duration::from_secs(3);
    while !(saw_response && saw_state_notification) && Instant::now() < deadline {
        match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
            Some(ServerFrame::Response {
                id: 42,
                ok: true,
                snapshot: Some(_),
                ..
            }) => saw_response = true,
            Some(ServerFrame::Notification(Notification::State { .. })) => {
                saw_state_notification = true;
            }
            Some(_) => {}
            None => break,
        }
    }
    assert!(saw_response, "did not receive Execute response");
    assert!(
        saw_state_notification,
        "did not receive Notification::State broadcast"
    );

    // DiagnosticsText, AdapterChoices, ActiveUsername
    write_frame(
        &mut writer,
        &ClientFrame::DiagnosticsText {
            id: 99,
            full: false,
        },
    )
    .unwrap();
    match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
        Some(ServerFrame::Response {
            id: 99, ok, text, ..
        }) => {
            assert!(ok);
            assert!(text.unwrap_or_default().contains("DrCom"));
        }
        other => panic!("expected diagnostics text, got {other:?}"),
    }

    write_frame(&mut writer, &ClientFrame::AdapterChoices { id: 100 }).unwrap();
    match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
        Some(ServerFrame::Response {
            id: 100,
            ok,
            adapters: Some(list),
            ..
        }) => {
            assert!(ok);
            assert!(list.is_empty(), "isolated service exposes no real adapters");
        }
        other => panic!("expected adapter choices, got {other:?}"),
    }

    write_frame(&mut writer, &ClientFrame::ActiveUsername { id: 101 }).unwrap();
    match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
        Some(ServerFrame::Response {
            id: 101,
            ok,
            active_username: Some(user),
            ..
        }) => {
            assert!(ok);
            assert_eq!(user, None);
        }
        other => panic!("expected active username Some(None), got {other:?}"),
    }

    // UiClosing disconnects cleanly without triggering quit.
    write_frame(&mut writer, &ClientFrame::UiClosing).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while server.has_connected_clients() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(!server.has_connected_clients());
    server.stop();
}

#[test]
fn graceful_quit_host_emits_exit_ready() {
    let service = Service::new(ServiceOptions::for_test());
    let (quit_tx, quit_rx) = mpsc::channel();
    let server = IpcServer::start(
        service.clone(),
        Arc::new(move || {
            let _ = quit_tx.send(());
        }),
        None,
    )
    .expect("start server");

    let ipc_for_sink = server.clone();
    let exit_ready = Arc::new(AtomicBool::new(false));
    let exit_flag = Arc::clone(&exit_ready);
    service.subscribe(Arc::new(move |notification| {
        if matches!(notification, Notification::ExitReady) {
            exit_flag.store(true, Ordering::Release);
        }
        ipc_for_sink.broadcast_notification(&notification);
    }));

    let (mut writer, mut reader) = auth_client(server.addr(), server.token());
    write_frame(&mut writer, &ClientFrame::QuitHost).unwrap();
    quit_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("host quit callback fired");

    // Simulate host shutdown sequence.
    let _ = service.execute(Command::Shutdown);
    server.broadcast_host_event(HostEvent::CloseWindow);

    let mut saw_exit_ready = false;
    let mut saw_close_window = false;
    let deadline = Instant::now() + Duration::from_secs(3);
    while !(saw_exit_ready && saw_close_window) && Instant::now() < deadline {
        match read_frame::<_, ServerFrame>(&mut reader).unwrap() {
            Some(ServerFrame::Notification(Notification::ExitReady)) => saw_exit_ready = true,
            Some(ServerFrame::HostEvent(HostEvent::CloseWindow)) => saw_close_window = true,
            Some(_) => {}
            None => break,
        }
    }
    assert!(exit_ready.load(Ordering::Acquire));
    assert!(saw_exit_ready, "client did not receive ExitReady");
    assert!(saw_close_window, "client did not receive CloseWindow");
    server.stop();
}

#[test]
fn rebuild_on_open_spawns_fresh_ui_child_after_close() {
    // Check if we are running as the stub child process.
    if std::env::var("DRCOM_NSH_STUB_CHILD").as_deref() == Ok("1") {
        let addr = std::env::var(ENV_IPC_ADDR).expect("ipc addr env");
        let token = std::env::var(ENV_IPC_TOKEN).expect("ipc token env");
        let (mut writer, mut reader) = auth_client(&addr, &token);
        // Wait for FocusWindow, then exit cleanly via UiClosing.
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(ServerFrame::HostEvent(HostEvent::FocusWindow))) =
                read_frame::<_, ServerFrame>(&mut reader)
            {
                let _ = write_frame(&mut writer, &ClientFrame::UiClosing);
                return;
            }
        }
        panic!("stub child never received FocusWindow");
    }

    let service = Service::new(ServiceOptions::for_test());
    let server = IpcServer::start(service, Arc::new(|| {}), None).expect("start server");

    // Reuse our own test binary as the stub child via env override.
    // To avoid running other tests inside the child, we point to a tiny wrapper
    // only on Windows/Unix OR pass DRCOM_NSH_STUB_CHILD via a wrapper? Better:
    // invoke `current_exe` ONLY when tested directly — here we can run a quick
    // OS command OR create a tiny batch/sh script in temp_dir that invokes
    // `current_exe --exact rebuild_on_open_spawns_fresh_ui_child_after_close`.
    let temp = std::env::temp_dir().join(format!("drcom-nsh-stub-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp);
    let self_exe = std::env::current_exe().unwrap();

    #[cfg(windows)]
    let stub_path = {
        let p = temp.join("stub-ui.cmd");
        std::fs::write(
            &p,
            format!(
                "@echo off\r\nset DRCOM_NSH_STUB_CHILD=1\r\n\"{}\" --exact rebuild_on_open_spawns_fresh_ui_child_after_close --nocapture\r\n",
                self_exe.display()
            ),
        )
        .unwrap();
        p
    };
    #[cfg(not(windows))]
    let stub_path = {
        use std::os::unix::fs::PermissionsExt;
        let p = temp.join("stub-ui.sh");
        std::fs::write(
            &p,
            format!(
                "#!/bin/sh\nDRCOM_NSH_STUB_CHILD=1 exec \"{}\" --exact rebuild_on_open_spawns_fresh_ui_child_after_close --nocapture\n",
                self_exe.display()
            ),
        )
        .unwrap();
        let mut perms = std::fs::metadata(&p).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&p, perms).unwrap();
        p
    };

    let ui = UiManager::new(
        server.addr().to_string(),
        server.token().to_string(),
        true,
        false,
        Some(stub_path),
    );

    // Cycle 1: spawn -> wait for IPC auth -> FocusWindow -> exits cleanly -> reap.
    let pid1 = match ui.open_or_focus(
        || server.has_connected_clients(),
        || server.broadcast_host_event(HostEvent::FocusWindow),
    ) {
        OpenOutcome::Spawned(pid) => pid,
        other => panic!("expected Spawned, got {other:?}"),
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while !server.has_connected_clients() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(server.has_connected_clients(), "stub child 1 did not auth");
    assert_eq!(
        ui.open_or_focus(
            || server.has_connected_clients(),
            || server.broadcast_host_event(HostEvent::FocusWindow),
        ),
        OpenOutcome::Focused
    );
    assert!(
        ui.wait_for_exit(Duration::from_secs(3)),
        "stub child 1 did not exit after FocusWindow"
    );

    // Cycle 2: opening again must spawn a brand-new child PID.
    let pid2 = match ui.open_or_focus(
        || server.has_connected_clients(),
        || server.broadcast_host_event(HostEvent::FocusWindow),
    ) {
        OpenOutcome::Spawned(pid) => pid,
        other => panic!("expected second Spawned, got {other:?}"),
    };
    assert_ne!(pid1, pid2, "rebuild-on-open must spawn a new UI PID");
    let deadline = Instant::now() + Duration::from_secs(3);
    while !server.has_connected_clients() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(server.has_connected_clients(), "stub child 2 did not auth");
    assert_eq!(
        ui.open_or_focus(
            || server.has_connected_clients(),
            || server.broadcast_host_event(HostEvent::FocusWindow),
        ),
        OpenOutcome::Focused
    );
    assert!(
        ui.wait_for_exit(Duration::from_secs(3)),
        "stub child 2 did not exit after FocusWindow"
    );

    server.stop();
    let _ = std::fs::remove_dir_all(&temp);
}
