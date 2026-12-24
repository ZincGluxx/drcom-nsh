use std::io::Cursor;

use drcom_nsh_proto::{
    AdapterChoice, BootstrapData, ClientFrame, ENV_IPC_ADDR, ENV_IPC_TOKEN, ENV_ISOLATED,
    ENV_THEME, HostEvent, MAX_LINE_BYTES, PROTOCOL_NAME, PROTOCOL_VERSION, ProtoError, ServerFrame,
    TOKEN_HEX_LEN, generate_session_token, read_frame, verify_token, write_frame,
};
use drcom_service::{API_VERSION, Command, Notification, Service, ServiceOptions};

fn sample_snapshot() -> drcom_service::Snapshot {
    Service::new(ServiceOptions::for_test()).snapshot()
}

#[test]
fn env_constants_match_contract() {
    assert_eq!(ENV_IPC_ADDR, "DRCOM_NSH_IPC_ADDR");
    assert_eq!(ENV_IPC_TOKEN, "DRCOM_NSH_IPC_TOKEN");
    assert_eq!(ENV_ISOLATED, "DRCOM_NSH_ISOLATED");
    assert_eq!(ENV_THEME, "DRCOM_THEME");
    assert_eq!(PROTOCOL_NAME, "drcom-nsh-ipc");
    assert_eq!(PROTOCOL_VERSION, 1);
}

#[test]
fn session_token_auth_accept_and_reject() {
    let token_a = generate_session_token().expect("OS CSPRNG should succeed");
    let token_b = generate_session_token().expect("OS CSPRNG should succeed");

    assert_eq!(token_a.len(), TOKEN_HEX_LEN);
    assert!(
        token_a
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    assert_ne!(token_a, token_b);

    assert!(verify_token(&token_a, &token_a));
    assert!(!verify_token(&token_a, &token_b));
    assert!(!verify_token(&token_a, &token_a[..TOKEN_HEX_LEN - 1]));
    assert!(!verify_token(&token_a, &format!("{token_a}0")));
    assert!(!verify_token("", ""));
    assert!(!verify_token("", &token_a));
    assert!(!verify_token(&token_a, ""));
}

#[test]
fn debug_redacts_secrets_and_passwords() {
    let secret_pw = "SuperSecret!123";
    let secret_tok = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef";

    let bootstrap = BootstrapData {
        snapshot: sample_snapshot(),
        saved_username: "20260001".to_owned(),
        saved_password: Some(secret_pw.to_owned()),
        active_username: Some("20260001".to_owned()),
        adapter_choices: vec![AdapterChoice {
            id: "eth0".to_owned(),
            label: "Ethernet".to_owned(),
        }],
        host_pid: 4242,
        isolated: true,
    };
    let dbg = format!("{bootstrap:?}");
    assert!(
        !dbg.contains(secret_pw),
        "bootstrap Debug leaked password: {dbg}"
    );
    assert!(dbg.contains("[REDACTED]"));

    let bootstrap_none = BootstrapData {
        saved_password: None,
        ..bootstrap
    };
    let dbg_none = format!("{bootstrap_none:?}");
    assert!(dbg_none.contains("saved_password: None"));

    let auth = ClientFrame::Auth {
        token: secret_tok.to_owned(),
    };
    let auth_dbg = format!("{auth:?}");
    assert!(
        !auth_dbg.contains(secret_tok),
        "Auth Debug leaked token: {auth_dbg}"
    );
    assert!(auth_dbg.contains("[REDACTED]"));

    let login = ClientFrame::Execute {
        id: 7,
        command: Command::Login {
            username: "20260001".to_owned(),
            password: secret_pw.to_owned(),
            auto_reconnect: true,
        },
    };
    let login_dbg = format!("{login:?}");
    assert!(
        !login_dbg.contains(secret_pw),
        "Login Debug leaked password: {login_dbg}"
    );
    assert!(login_dbg.contains("[REDACTED]"));
}

#[test]
fn framing_roundtrip_all_client_and_server_frames() {
    let snapshot = sample_snapshot();

    let client_frames = vec![
        ClientFrame::Auth {
            token: "abc123".to_owned(),
        },
        ClientFrame::GetBootstrap,
        ClientFrame::Execute {
            id: 1,
            command: Command::RefreshAdapter,
        },
        ClientFrame::DiagnosticsText { id: 2, full: true },
        ClientFrame::AdapterChoices { id: 3 },
        ClientFrame::ActiveUsername { id: 4 },
        ClientFrame::UiClosing,
        ClientFrame::QuitHost,
        ClientFrame::Ping { id: 5 },
    ];

    let mut wire = Vec::new();
    for frame in &client_frames {
        write_frame(&mut wire, frame).expect("write client frame");
    }
    let mut reader = Cursor::new(wire);
    for expected in &client_frames {
        let actual: Option<ClientFrame> = read_frame(&mut reader).expect("read client frame");
        assert_eq!(actual.as_ref(), Some(expected));
    }
    assert_eq!(read_frame::<_, ClientFrame>(&mut reader).unwrap(), None);

    let server_frames = vec![
        ServerFrame::AuthOk {
            protocol_version: PROTOCOL_VERSION,
            api_version: API_VERSION,
            app_version: "0.1.0".to_owned(),
        },
        ServerFrame::AuthError {
            message: "invalid token".to_owned(),
        },
        ServerFrame::Bootstrap(BootstrapData {
            snapshot: snapshot.clone(),
            saved_username: "user1".to_owned(),
            saved_password: Some("pw1".to_owned()),
            active_username: None,
            adapter_choices: vec![AdapterChoice {
                id: "en0".to_owned(),
                label: "Wi-Fi".to_owned(),
            }],
            host_pid: 1001,
            isolated: true,
        }),
        ServerFrame::Response {
            id: 10,
            ok: true,
            snapshot: Some(snapshot.clone()),
            text: None,
            feedback: Some("ok".to_owned()),
            adapters: Some(vec![AdapterChoice {
                id: "en0".to_owned(),
                label: "Wi-Fi".to_owned(),
            }]),
            active_username: Some(None),
            error: None,
        },
        ServerFrame::Response {
            id: 11,
            ok: true,
            snapshot: None,
            text: None,
            feedback: None,
            adapters: None,
            active_username: Some(Some("user2".to_owned())),
            error: None,
        },
        ServerFrame::Response {
            id: 12,
            ok: false,
            snapshot: None,
            text: None,
            feedback: None,
            adapters: None,
            active_username: None,
            error: Some("failed".to_owned()),
        },
        ServerFrame::Notification(Notification::State {
            snapshot: snapshot.clone(),
        }),
        ServerFrame::Notification(Notification::HideToTray {
            note: "online".to_owned(),
        }),
        ServerFrame::Notification(Notification::ExitReady),
        ServerFrame::HostEvent(HostEvent::FocusWindow),
        ServerFrame::HostEvent(HostEvent::CloseWindow),
    ];

    let mut wire = Vec::new();
    for frame in &server_frames {
        write_frame(&mut wire, frame).expect("write server frame");
    }
    let mut reader = Cursor::new(wire);
    for expected in &server_frames {
        let actual: Option<ServerFrame> = read_frame(&mut reader).expect("read server frame");
        assert_eq!(actual.as_ref(), Some(expected));
    }
    assert_eq!(read_frame::<_, ServerFrame>(&mut reader).unwrap(), None);
}

#[test]
fn rejects_oversized_line_and_recovers() {
    let mut input = vec![b'a'; MAX_LINE_BYTES + 16];
    input.push(b'\n');
    let mut valid = Vec::new();
    write_frame(&mut valid, &ClientFrame::Ping { id: 99 }).unwrap();
    input.extend_from_slice(&valid);

    let mut reader = Cursor::new(input);
    let err = read_frame::<_, ClientFrame>(&mut reader).unwrap_err();
    assert!(matches!(err, ProtoError::LineTooLarge { recovered: true }));

    let recovered: Option<ClientFrame> = read_frame(&mut reader).unwrap();
    assert_eq!(recovered, Some(ClientFrame::Ping { id: 99 }));
}

#[test]
fn rejects_oversized_outgoing_frame() {
    let huge = ClientFrame::Auth {
        token: "x".repeat(MAX_LINE_BYTES + 1),
    };
    let mut out = Vec::new();
    let err = write_frame(&mut out, &huge).unwrap_err();
    assert!(matches!(err, ProtoError::FrameTooLarge { .. }));
    assert!(out.is_empty());
}

#[test]
fn rejects_invalid_utf8_line() {
    let mut reader = Cursor::new(vec![0xff, 0xfe, b'\n']);
    let err = read_frame::<_, ClientFrame>(&mut reader).unwrap_err();
    assert!(matches!(err, ProtoError::InvalidUtf8));
}

#[test]
fn accepts_crlf_and_eof_without_newline() {
    let mut line = serde_json::to_vec(&ClientFrame::UiClosing).unwrap();
    line.extend_from_slice(b"\r\n");
    line.extend_from_slice(&serde_json::to_vec(&ClientFrame::QuitHost).unwrap());

    let mut reader = Cursor::new(line);
    assert_eq!(
        read_frame::<_, ClientFrame>(&mut reader).unwrap(),
        Some(ClientFrame::UiClosing)
    );
    assert_eq!(
        read_frame::<_, ClientFrame>(&mut reader).unwrap(),
        Some(ClientFrame::QuitHost)
    );
    assert_eq!(read_frame::<_, ClientFrame>(&mut reader).unwrap(), None);
}
