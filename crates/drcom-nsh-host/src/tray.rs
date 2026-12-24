//! Native Windows system tray icon implemented purely with `windows-sys`.
//!
//! Uses a hidden top-level window (required to receive the `TaskbarCreated`
//! broadcast after an Explorer restart), zero GPU/UI framework dependencies,
//! and removes the tray icon cleanly in [`Drop`]. On non-Windows platforms this
//! degrades to a no-op stub with the same API.

/// Maximum UTF-16 code units stored in `NOTIFYICONDATAW::szTip` excluding NUL.
pub const MAX_TIP_UNITS: usize = 127;

/// Formats the tray tooltip (`DrCom NSH — <status>`) bounded to Win32 limits.
pub fn format_tooltip(status: &str) -> String {
    let trimmed = status.trim();
    let status = if trimmed.is_empty() {
        "未连接"
    } else {
        trimmed
    };
    let full = format!("DrCom NSH — {status}");
    if full.encode_utf16().count() <= MAX_TIP_UNITS {
        return full;
    }
    let mut out = String::new();
    let mut units = 0usize;
    for ch in full.chars() {
        let next = ch.len_utf16();
        if units + next > MAX_TIP_UNITS {
            break;
        }
        out.push(ch);
        units += next;
    }
    out
}

/// Snapshot of tray-visible state pushed from the host controller.
#[derive(Debug, Clone)]
pub struct TrayState {
    pub status_text: String,
    pub session_active: bool,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            status_text: "未连接".into(),
            session_active: false,
        }
    }
}

/// Actions dispatched by user interaction with the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenUi,
    Disconnect,
    Quit,
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::HBRUSH;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_SELECT,
        NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON, IDI_APPLICATION,
        LoadIconW, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage,
        RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
        TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
        WNDCLASSW, WS_POPUP,
    };

    use super::{TrayAction, TrayState, format_tooltip};

    const TRAY_UID: u32 = 1;
    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    const WM_TRAY_UPDATE: u32 = WM_APP + 2;
    const WM_TRAY_CLOSE: u32 = WM_APP + 3;

    const MENU_OPEN: usize = 1001;
    const MENU_DISCONNECT: usize = 1002;
    const MENU_QUIT: usize = 1003;

    struct TrayContext {
        state: Arc<Mutex<TrayState>>,
        on_action: Arc<dyn Fn(TrayAction) + Send + Sync>,
        icon: HICON,
        taskbar_created_msg: u32,
        hwnd: HWND,
    }

    // Stored once for the single hidden tray window per host process.
    static TRAY_CTX: AtomicUsize = AtomicUsize::new(0);

    pub struct TrayHandle {
        hwnd: AtomicUsize,
        state: Arc<Mutex<TrayState>>,
        worker: Mutex<Option<thread::JoinHandle<()>>>,
    }

    impl TrayHandle {
        pub fn spawn(
            initial: TrayState,
            on_action: impl Fn(TrayAction) + Send + Sync + 'static,
        ) -> Self {
            let state = Arc::new(Mutex::new(initial));
            let state_thread = Arc::clone(&state);
            let on_action: Arc<dyn Fn(TrayAction) + Send + Sync> = Arc::new(on_action);
            let (ready_tx, ready_rx) = std::sync::mpsc::channel::<usize>();

            let worker = thread::Builder::new()
                .name("drcom-nsh-tray".into())
                .spawn(move || {
                    run_tray_thread(state_thread, on_action, ready_tx);
                })
                .ok();
            let hwnd = ready_rx.recv().unwrap_or(0);
            Self {
                hwnd: AtomicUsize::new(hwnd),
                state,
                worker: Mutex::new(worker),
            }
        }

        pub fn update_state(&self, next: TrayState) {
            if let Ok(mut guard) = self.state.lock() {
                *guard = next;
            }
            let hwnd = self.hwnd.load(Ordering::Acquire);
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd as HWND, WM_TRAY_UPDATE, 0, 0);
                }
            }
        }

        pub fn close(&self) {
            let hwnd = self.hwnd.swap(0, Ordering::AcqRel);
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd as HWND, WM_TRAY_CLOSE, 0, 0);
                }
            }
            if let Ok(mut slot) = self.worker.lock()
                && let Some(handle) = slot.take()
            {
                let _ = handle.join();
            }
        }
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            self.close();
        }
    }

    fn run_tray_thread(
        state: Arc<Mutex<TrayState>>,
        on_action: Arc<dyn Fn(TrayAction) + Send + Sync>,
        ready_tx: std::sync::mpsc::Sender<usize>,
    ) {
        let class_name = wide("DrComNshTrayWindowClass");
        let title = wide("DrCom NSH Host");
        let taskbar_msg_name = wide("TaskbarCreated");

        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            // MAKEINTRESOURCEW(1): Win32 integer resource ID 1 (do NOT use
            // `ptr::dangling::<u16>()`, whose address is align_of::<u16>() == 2).
            let mut icon = LoadIconW(hinstance, ptr::without_provenance::<u16>(1));
            if icon.is_null() {
                icon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
            }
            let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());

            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: icon,
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut() as HBRUSH,
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let ctx = Box::new(TrayContext {
                state,
                on_action,
                icon,
                taskbar_created_msg,
                hwnd: ptr::null_mut(),
            });
            let ctx_ptr = Box::into_raw(ctx);
            TRAY_CTX.store(ctx_ptr as usize, Ordering::Release);

            // Hidden WS_POPUP (never shown) receives both tray callbacks and
            // Explorer's broadcast TaskbarCreated message (unlike HWND_MESSAGE).
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );
            if hwnd.is_null() {
                let _ = ready_tx.send(0);
                let old = TRAY_CTX.swap(0, Ordering::AcqRel);
                if old != 0 {
                    let ctx = Box::from_raw(old as *mut TrayContext);
                    if !ctx.icon.is_null() {
                        DestroyIcon(ctx.icon);
                    }
                }
                return;
            }
            (*ctx_ptr).hwnd = hwnd;
            add_or_modify_icon(&*ctx_ptr, true);
            let _ = ready_tx.send(hwnd as usize);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            delete_icon(hwnd);
            let old = TRAY_CTX.swap(0, Ordering::AcqRel);
            if old != 0 {
                let ctx = Box::from_raw(old as *mut TrayContext);
                if !ctx.icon.is_null() {
                    DestroyIcon(ctx.icon);
                }
            }
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ctx_ptr = TRAY_CTX.load(Ordering::Acquire) as *const TrayContext;
        if !ctx_ptr.is_null() {
            let ctx = unsafe { &*ctx_ptr };
            if msg == ctx.taskbar_created_msg && ctx.taskbar_created_msg != 0 {
                unsafe { add_or_modify_icon(ctx, true) };
                return 0;
            }
            match msg {
                WM_TRAY_CALLBACK => {
                    let event = (lparam as usize & 0xFFFF) as u32;
                    match event {
                        WM_LBUTTONUP | NIN_SELECT => (ctx.on_action)(TrayAction::OpenUi),
                        WM_RBUTTONUP | WM_CONTEXTMENU => unsafe { show_context_menu(hwnd, ctx) },
                        _ => {}
                    }
                    return 0;
                }
                WM_TRAY_UPDATE => {
                    unsafe { add_or_modify_icon(ctx, false) };
                    return 0;
                }
                WM_TRAY_CLOSE => {
                    unsafe {
                        delete_icon(hwnd);
                        DestroyWindow(hwnd);
                    }
                    return 0;
                }
                WM_DESTROY => {
                    unsafe {
                        delete_icon(hwnd);
                        PostQuitMessage(0);
                    }
                    return 0;
                }
                _ => {}
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    unsafe fn add_or_modify_icon(ctx: &TrayContext, add: bool) {
        let status = ctx
            .state
            .lock()
            .map(|s| s.status_text.clone())
            .unwrap_or_else(|_| "未连接".into());
        let tip = format_tooltip(&status);
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = ctx.hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = ctx.icon;
        write_wide_buf(&mut nid.szTip, &tip);
        let op = if add { NIM_ADD } else { NIM_MODIFY };
        let ok = unsafe { Shell_NotifyIconW(op, &nid) };
        if !add && ok == 0 {
            // Re-register if shell dropped the icon silently.
            unsafe {
                Shell_NotifyIconW(NIM_ADD, &nid);
            }
        }
    }

    unsafe fn delete_icon(hwnd: HWND) {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    unsafe fn show_context_menu(hwnd: HWND, ctx: &TrayContext) {
        let snapshot = ctx.state.lock().map(|s| s.clone()).unwrap_or_default();
        let hmenu = unsafe { CreatePopupMenu() };
        if hmenu.is_null() {
            return;
        }
        let status_label = wide(&format!("状态: {}", snapshot.status_text));
        let open_label = wide("打开主窗口");
        let disconnect_label = wide("断开连接");
        let quit_label = wide("退出程序");

        unsafe {
            AppendMenuW(hmenu, MF_STRING | MF_GRAYED, 0, status_label.as_ptr());
            AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuW(hmenu, MF_STRING, MENU_OPEN, open_label.as_ptr());
            if snapshot.session_active {
                AppendMenuW(hmenu, MF_STRING, MENU_DISCONNECT, disconnect_label.as_ptr());
            }
            AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuW(hmenu, MF_STRING, MENU_QUIT, quit_label.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let flags =
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RETURNCMD | TPM_NONOTIFY;
            let cmd = TrackPopupMenu(hmenu, flags, pt.x, pt.y, 0, hwnd, ptr::null()) as usize;
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(hmenu);

            match cmd {
                MENU_OPEN => (ctx.on_action)(TrayAction::OpenUi),
                MENU_DISCONNECT => (ctx.on_action)(TrayAction::Disconnect),
                MENU_QUIT => (ctx.on_action)(TrayAction::Quit),
                _ => {}
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn write_wide_buf(buf: &mut [u16], text: &str) {
        buf.fill(0);
        let limit = buf.len().saturating_sub(1);
        for (dst, unit) in buf.iter_mut().take(limit).zip(text.encode_utf16()) {
            *dst = unit;
        }
    }

    // Keep unused import warning silent if c_void isn't referenced directly.
    #[allow(dead_code)]
    type _UnusedPtr = *mut c_void;
}

#[cfg(not(windows))]
mod imp {
    use super::{TrayAction, TrayState};

    pub struct TrayHandle;

    impl TrayHandle {
        pub fn spawn(
            _initial: TrayState,
            _on_action: impl Fn(TrayAction) + Send + Sync + 'static,
        ) -> Self {
            Self
        }

        pub fn update_state(&self, _next: TrayState) {}

        pub fn close(&self) {}
    }
}

pub use imp::TrayHandle;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_respects_win32_length_limit() {
        assert_eq!(format_tooltip("已连接"), "DrCom NSH — 已连接");
        assert_eq!(format_tooltip("   "), "DrCom NSH — 未连接");
        let long = "长".repeat(200);
        let tip = format_tooltip(&long);
        assert!(tip.starts_with("DrCom NSH — "));
        assert!(tip.encode_utf16().count() <= MAX_TIP_UNITS);
    }
}
