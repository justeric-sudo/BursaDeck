use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
thread_local! {
    static TRACKER: std::cell::RefCell<crate::restore::Tracker> = Default::default();
}
fn minimized(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) == 0 || IsIconic(h) != 0 }
}
pub fn confirm_restore() {
    let h = WINDOW.load(SeqCst);
    if h != 0 && !minimized(h) {
        TRACKER.with_borrow_mut(|t| t.visible());
    }
}
pub fn registered() -> bool {
    WINDOW.load(SeqCst) != 0
}
pub fn summary() -> String {
    TRACKER.with_borrow(|t| t.summary())
}
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static RESTART: AtomicU32 = AtomicU32::new(0);
pub static HIDE: AtomicBool = AtomicBool::new(true);
const KEY_SELECT: u32 = NIN_SELECT | 1;
const MSG: u32 = WM_APP + 404;
fn copy(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    for (d, c) in dst.iter_mut().take(n).zip(s.encode_utf16()) {
        *d = c
    }
}
fn data(h: HWND) -> NOTIFYICONDATAW {
    unsafe {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 22,
            ..std::mem::zeroed()
        }
    }
}
unsafe fn add(h: HWND) -> bool {
    let mut d = data(h);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = MSG;
    d.hIcon = SendMessageW(h, WM_GETICON, ICON_SMALL as usize, 0);
    if d.hIcon == 0 {
        d.hIcon = LoadIconW(
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
            101usize as *const u16,
        );
        if d.hIcon == 0 {
            d.hIcon = LoadIconW(0, IDI_APPLICATION)
        }
    }
    copy(&mut d.szTip, "BursaDeck • Click to restore");
    Shell_NotifyIconW(NIM_ADD, &d) != 0
}
unsafe extern "system" fn callback(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if m == MSG {
        let event = l as u32 & 0xffff;
        let away = minimized(h);
        if matches!(event, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
            TRACKER.with_borrow_mut(|t| t.press(away));
        }
        if matches!(
            event,
            WM_LBUTTONUP | WM_RBUTTONUP | NIN_SELECT | KEY_SELECT | NIN_BALLOONUSERCLICK
        ) {
            if event == NIN_BALLOONUSERCLICK {
                TRACKER.with_borrow_mut(|t| t.notification(away));
            } else {
                TRACKER.with_borrow_mut(|t| t.activate(away));
            }
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
            PostMessageW(h, MSG + 2, 0, 0);
        }
        return 0;
    }
    if m == MSG + 2 {
        confirm_restore();
        return 0;
    }
    if m == WM_SIZE && w == SIZE_MINIMIZED as usize && HIDE.load(SeqCst) && WINDOW.load(SeqCst) != 0
    {
        PostMessageW(h, MSG + 1, 0, 0);
    }
    if m == MSG + 1 {
        if registered() && HIDE.load(SeqCst) && IsIconic(h) != 0 {
            ShowWindow(h, SW_HIDE);
            if IsWindowVisible(h) == 0 {
                TRACKER.with_borrow_mut(|t| t.hide());
            }
        }
        return 0;
    }
    if m == RESTART.load(SeqCst) && m != 0 && !add(h) {
        WINDOW.store(0, SeqCst);
        ShowWindow(h, SW_RESTORE);
    }
    if m == WM_NCDESTROY {
        WINDOW.store(0, SeqCst);
        Shell_NotifyIconW(NIM_DELETE, &data(h));
        RemoveWindowSubclass(h, Some(callback), 22);
    }
    DefSubclassProc(h, m, w, l)
}
pub fn install(cc: &eframe::CreationContext) -> bool {
    unsafe {
        let Ok(handle) = cc.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return false;
        };
        let h = win.hwnd.get();
        RESTART.store(
            RegisterWindowMessageW(
                "TaskbarCreated\0"
                    .encode_utf16()
                    .collect::<Vec<_>>()
                    .as_ptr(),
            ),
            SeqCst,
        );
        if SetWindowSubclass(h, Some(callback), 22, 0) != 0 && add(h) {
            WINDOW.store(h, SeqCst);
            return true;
        }
        false
    }
}
pub fn notify(msg: &str) {
    send("BursaDeck price alert", msg);
}
pub fn test() -> bool {
    send(
        "BursaDeck developer test",
        "Test notification only. No price alert was triggered.",
    )
}
fn send(title: &str, msg: &str) -> bool {
    unsafe {
        let mut d = data(WINDOW.load(SeqCst));
        if d.hWnd == 0 {
            return false;
        }
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_INFO;
        copy(&mut d.szInfoTitle, title);
        copy(&mut d.szInfo, msg);
        Shell_NotifyIconW(NIM_MODIFY, &d) != 0
    }
}
