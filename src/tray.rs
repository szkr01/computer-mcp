use std::{ptr::null_mut, sync::mpsc::Receiver, time::Duration};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
const TRAY_MSG: u32 = WM_APP + 1;
const TRAY_ICON_PNG: &[u8] = include_bytes!("../assets/tray-icon.png");
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn load_tray_icon() -> (HICON, bool) {
    unsafe {
        let icon = CreateIconFromResourceEx(
            TRAY_ICON_PNG.as_ptr(),
            TRAY_ICON_PNG.len() as u32,
            1,
            0x0003_0000,
            0,
            0,
            LR_DEFAULTCOLOR,
        );
        if !icon.is_null() {
            (icon, true)
        } else {
            (LoadIconW(null_mut(), IDI_APPLICATION), false)
        }
    }
}
pub fn error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide("Computer MCP").as_ptr(),
            MB_ICONERROR,
        );
    }
}
fn open() {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(super::ADMIN_URL).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == TRAY_MSG {
            match l as u32 {
                WM_LBUTTONUP => open(),
                WM_RBUTTONUP => {
                    let menu = CreatePopupMenu();
                    AppendMenuW(menu, MF_STRING, 1, wide("Open dashboard").as_ptr());
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    AppendMenuW(menu, MF_STRING, 2, wide("Exit Computer MCP").as_ptr());
                    let mut p = std::mem::zeroed();
                    GetCursorPos(&mut p);
                    SetForegroundWindow(hwnd);
                    let selected = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        p.x,
                        p.y,
                        0,
                        hwnd,
                        std::ptr::null(),
                    );
                    DestroyMenu(menu);
                    match selected {
                        1 => open(),
                        2 => PostQuitMessage(0),
                        _ => {}
                    }
                }
                _ => {}
            }
            return 0;
        }
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}
pub fn run(errors: Receiver<String>) {
    unsafe {
        let h = GetModuleHandleW(std::ptr::null());
        let class = wide("ComputerMCPTrayWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: h,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            error("Cannot register task tray window.");
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Computer MCP").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            h,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            error("Cannot create task tray window.");
            return;
        }
        let (tray_icon, owned_icon) = load_tray_icon();
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY_MSG;
        data.hIcon = tray_icon;
        let tip = wide("Computer MCP - Open dashboard");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
            error("Cannot create task tray icon.");
            if owned_icon {
                DestroyIcon(tray_icon);
            }
            DestroyWindow(hwnd);
            return;
        }
        let mut m: MSG = std::mem::zeroed();
        'main: loop {
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if m.message == WM_QUIT {
                    break 'main;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if let Ok(e) = errors.try_recv() {
                error(&e);
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        Shell_NotifyIconW(NIM_DELETE, &data);
        if owned_icon {
            DestroyIcon(tray_icon);
        }
        DestroyWindow(hwnd);
    }
}
