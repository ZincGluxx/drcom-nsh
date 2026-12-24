//! Single-instance guard and external quit event for `drcom-nsh`.
//!
//! On Windows this uses a named Mutex + activation Event
//! (`Local\DrComNsh-SingleInstance[-isolated]`) and a per-process quit Event
//! (`Local\DrComNsh-Quit-<pid>`) so installers and benchmark scripts can stop
//! the host cleanly. Launching a second instance signals the primary host to
//! open/focus the UI and returns [`Launch::Duplicate`].
//!
//! On Unix this uses a lifetime `flock` + per-user Unix domain socket for
//! activation and a lock-free `SIGTERM`/`SIGINT`/`SIGHUP` flag for clean quit.

use std::sync::Mutex;

#[cfg(windows)]
use std::ptr;
#[cfg(windows)]
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[cfg(windows)]
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SetLastError,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForSingleObject,
};

#[cfg(not(windows))]
use std::{
    io::{Read, Write},
    os::unix::{
        fs::MetadataExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub const APP_NAME_BASE: &str = r"Local\DrComNsh-SingleInstance";
pub const QUIT_EVENT_PREFIX: &str = r"Local\DrComNsh-Quit-";

/// Builds the single-instance mutex/event name for the host.
pub fn instance_name(isolated: bool) -> String {
    let mut name = APP_NAME_BASE.to_string();
    if isolated {
        name.push_str("-isolated");
    }
    if let Ok(suffix) = std::env::var("DRCOM_NSH_INSTANCE_SUFFIX")
        && !suffix.is_empty()
    {
        name.push('-');
        name.push_str(&suffix);
    }
    name
}

/// Builds the per-process quit event name used on Windows.
pub fn quit_event_name(pid: u32) -> String {
    format!("{QUIT_EVENT_PREFIX}{pid}")
}

/// Outcome of [`claim`].
pub enum Launch {
    Primary(PrimaryInstance),
    Duplicate,
    Failed(std::io::Error),
}

#[cfg(windows)]
pub fn claim(name: &str) -> Launch {
    let event_name = wide(&format!("{name}-Activate"));
    let event = unsafe { CreateEventW(ptr::null(), 0, 0, event_name.as_ptr()) };
    if event.is_null() {
        return Launch::Failed(std::io::Error::last_os_error());
    }

    let mutex_name = wide(name);
    unsafe { SetLastError(0) };
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, mutex_name.as_ptr()) };
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;

    if already_running {
        if !mutex.is_null() {
            unsafe { CloseHandle(mutex) };
        }
        unsafe {
            SetEvent(event);
            CloseHandle(event);
        }
        return Launch::Duplicate;
    }

    if mutex.is_null() {
        let error = std::io::Error::last_os_error();
        unsafe { CloseHandle(event) };
        return Launch::Failed(error);
    }

    Launch::Primary(PrimaryInstance {
        mutex,
        event: EventWaiter::new(event),
        quit: Mutex::new(None),
    })
}

#[cfg(windows)]
struct EventWaiter {
    handle: HANDLE,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
}

#[cfg(windows)]
// SAFETY: Win32 event HANDLE is safe to move across threads and signaled only via Win32 APIs.
unsafe impl Send for EventWaiter {}

#[cfg(windows)]
impl EventWaiter {
    fn new(handle: HANDLE) -> Self {
        Self {
            handle,
            stop: Arc::default(),
            worker: Mutex::default(),
        }
    }

    fn listen(&self, on_signal: impl Fn() + Send + 'static) {
        let Ok(mut slot) = self.worker.lock() else {
            return;
        };
        if slot.is_some() {
            return;
        }
        let handle = self.handle as usize;
        let stop = Arc::clone(&self.stop);
        let worker = std::thread::Builder::new()
            .name("drcom-nsh-event".into())
            .spawn(move || {
                while unsafe { WaitForSingleObject(handle as HANDLE, INFINITE) } == 0 {
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    on_signal();
                }
            });
        if let Ok(worker) = worker {
            *slot = Some(worker);
        }
    }
}

#[cfg(windows)]
impl Drop for EventWaiter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        unsafe {
            SetEvent(self.handle);
        }
        if let Ok(mut slot) = self.worker.lock()
            && let Some(worker) = slot.take()
        {
            let _ = worker.join();
        }
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

#[cfg(windows)]
pub struct PrimaryInstance {
    mutex: HANDLE,
    event: EventWaiter,
    quit: Mutex<Option<EventWaiter>>,
}

#[cfg(windows)]
// SAFETY: Win32 mutex/event handles owned exclusively by PrimaryInstance.
unsafe impl Send for PrimaryInstance {}

#[cfg(windows)]
impl PrimaryInstance {
    pub fn listen_activate(&self, on_activate: impl Fn() + Send + 'static) {
        self.event.listen(on_activate);
    }

    pub fn listen_quit(&self, on_quit: impl Fn() + Send + 'static) -> std::io::Result<()> {
        let name = wide(&quit_event_name(std::process::id()));
        let handle = unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let waiter = EventWaiter::new(handle);
        waiter.listen(on_quit);
        if let Ok(mut slot) = self.quit.lock() {
            *slot = Some(waiter);
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for PrimaryInstance {
    fn drop(&mut self) {
        // Drop quit waiter before mutex so external quit callbacks finish first.
        if let Ok(mut slot) = self.quit.lock() {
            slot.take();
        }
        if !self.mutex.is_null() {
            unsafe {
                CloseHandle(self.mutex);
            }
        }
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------------------------------------------------------------------------
// Unix implementation (flock + per-user domain socket + POSIX signal flag)
// ---------------------------------------------------------------------------

#[cfg(not(windows))]
static SIGNAL_QUIT: AtomicBool = AtomicBool::new(false);

#[cfg(not(windows))]
extern "C" fn handle_signal(_: libc::c_int) {
    SIGNAL_QUIT.store(true, Ordering::Release);
}

#[cfg(not(windows))]
pub fn take_signal_quit() -> bool {
    SIGNAL_QUIT.swap(false, Ordering::AcqRel)
}

#[cfg(not(windows))]
pub fn claim(name: &str) -> Launch {
    let socket = match socket_path(name) {
        Ok(path) => path,
        Err(error) => return Launch::Failed(error),
    };
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let lock = match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(socket.with_extension("lock"))
    {
        Ok(lock) => lock,
        Err(error) => return Launch::Failed(error),
    };
    let status = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if status != 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::WouldBlock {
            return Launch::Failed(error);
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(mut stream) = UnixStream::connect(&socket) {
                let _ = stream.set_write_timeout(Some(Duration::from_millis(100)));
                if stream.write_all(&[1]).is_ok() {
                    return Launch::Duplicate;
                }
            }
            if std::time::Instant::now() >= deadline {
                return Launch::Failed(std::io::Error::other(
                    "已有实例占用锁，但无法唤醒；请确认它已退出后重试",
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    if socket.exists() {
        if !is_our_socket(&socket) {
            return Launch::Failed(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "单实例路径不是当前用户的 socket",
            ));
        }
        if let Err(error) = std::fs::remove_file(&socket) {
            return Launch::Failed(error);
        }
    }
    match UnixListener::bind(&socket) {
        Ok(listener) => Launch::Primary(PrimaryInstance {
            _lock: lock,
            listener: Mutex::new(Some(listener)),
            socket: Some(socket),
            stop: Mutex::new(None),
            worker: Mutex::new(None),
        }),
        Err(error) => Launch::Failed(error),
    }
}

#[cfg(not(windows))]
fn runtime_directory() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|directory| directory.is_dir())
}

#[cfg(not(windows))]
fn sanitized(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(not(windows))]
fn effective_uid() -> u32 {
    unsafe { libc::geteuid() }
}

#[cfg(not(windows))]
fn socket_path(name: &str) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let base = runtime_directory().unwrap_or_else(|| PathBuf::from("/tmp"));
    let directory = base.join(format!("drcom-nsh-{}", effective_uid()));
    match std::fs::DirBuilder::new().mode(0o700).create(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let metadata = std::fs::symlink_metadata(&directory)?;
    if !metadata.file_type().is_dir()
        || metadata.uid() != effective_uid()
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "单实例目录必须由当前用户独占（0700）",
        ));
    }
    let hash = sanitized(name)
        .bytes()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    let path = directory.join(format!("{hash:016x}.sock"));
    if path.as_os_str().as_encoded_bytes().len() >= 104 {
        return Err(std::io::Error::other("单实例 socket 路径过长"));
    }
    Ok(path)
}

#[cfg(not(windows))]
fn is_our_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_socket() && m.uid() == effective_uid())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub struct PrimaryInstance {
    _lock: std::fs::File,
    listener: Mutex<Option<UnixListener>>,
    socket: Option<PathBuf>,
    stop: Mutex<Option<UnixStream>>,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
}

#[cfg(not(windows))]
impl PrimaryInstance {
    pub fn listen_activate(&self, on_activate: impl Fn() + Send + 'static) {
        let Ok(mut slot) = self.listener.lock() else {
            return;
        };
        let Some(listener) = slot.take() else {
            return;
        };
        use std::os::fd::AsRawFd;
        let Ok((stop, wake)) = UnixStream::pair() else {
            return;
        };
        if listener.set_nonblocking(true).is_err() {
            return;
        }
        if let Ok(mut stop_slot) = self.stop.lock() {
            *stop_slot = Some(stop);
        }
        let worker = std::thread::Builder::new()
            .name("drcom-nsh-single-instance".into())
            .spawn(move || {
                let fd = |fd| libc::pollfd {
                    fd,
                    events: libc::POLLIN,
                    revents: 0,
                };
                let mut events = [fd(listener.as_raw_fd()), fd(wake.as_raw_fd())];
                loop {
                    let rc = unsafe { libc::poll(events.as_mut_ptr(), 2, -1) };
                    if rc < 0 {
                        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
                        {
                            continue;
                        }
                        return;
                    }
                    if events[1].revents != 0 || events[0].revents & libc::POLLIN == 0 {
                        return;
                    }
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
                            let mut byte = [0u8; 1];
                            if stream.read_exact(&mut byte).is_ok() && byte == [1] {
                                on_activate();
                            }
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                            ) => {}
                        Err(_) => break,
                    }
                }
            });
        if let Ok(worker) = worker
            && let Ok(mut slot) = self.worker.lock()
        {
            *slot = Some(worker);
        }
    }

    pub fn listen_quit(&self, _on_quit: impl Fn() + Send + 'static) -> std::io::Result<()> {
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            unsafe {
                libc::signal(sig, handle_signal as *const () as libc::sighandler_t);
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
impl Drop for PrimaryInstance {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.stop.lock() {
            slot.take();
        }
        if let Ok(mut worker) = self.worker.lock()
            && let Some(worker) = worker.take()
        {
            let _ = worker.join();
        }
        if let Some(socket) = &self.socket {
            let _ = std::fs::remove_file(socket);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn test_name(label: &str) -> String {
        format!("Local\\DrComNsh-Test-{label}-{}", std::process::id())
    }

    #[test]
    fn duplicate_signals_primary_and_releases_on_drop() {
        let name = test_name("dup");
        let Launch::Primary(primary) = claim(&name) else {
            panic!("first claim must win");
        };
        let (tx, rx) = mpsc::channel();
        primary.listen_activate(move || {
            let _ = tx.send(());
        });
        assert!(matches!(claim(&name), Launch::Duplicate));
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(primary);
        let Launch::Primary(again) = claim(&name) else {
            panic!("claim after drop must succeed");
        };
        drop(again);
    }

    #[cfg(windows)]
    #[test]
    fn quit_event_fires_and_stops_on_drop() {
        let Launch::Primary(primary) = claim(&test_name("quit")) else {
            panic!("first claim must win");
        };
        let (tx, rx) = mpsc::channel();
        primary
            .listen_quit(move || {
                let _ = tx.send(());
            })
            .unwrap();
        let name = wide(&quit_event_name(std::process::id()));
        unsafe {
            let ev = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
            assert!(!ev.is_null());
            assert_eq!(GetLastError(), ERROR_ALREADY_EXISTS);
            assert_ne!(SetEvent(ev), 0);
            CloseHandle(ev);
        }
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        drop(primary);
        assert!(rx.recv_timeout(Duration::from_millis(80)).is_err());
    }
}
