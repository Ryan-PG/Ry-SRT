use std::path::Path;

pub const MEDIA_EXTS: &[&str] = &[
    ".mp4", ".mkv", ".mov", ".avi", ".webm", ".m4v", ".mp3", ".wav", ".m4a", ".ogg", ".flac",
    ".aac",
];

#[derive(Debug, Clone)]
pub struct ShellStatus {
    pub classic_installed: bool,
    pub exe_path: Option<String>,
}

pub fn platform_name() -> &'static str {
    std::env::consts::OS
}

#[cfg(windows)]
pub fn attach_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
pub fn attach_parent_console() {}

#[cfg(windows)]
pub fn get_work_area() -> (i32, i32, i32, i32) {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    unsafe extern "system" {
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut Rect,
            f_win_ini: u32,
        ) -> i32;
    }
    const SPI_GETWORKAREA: u32 = 0x0030;
    let mut r = Rect {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 800,
    };
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r, 0);
    }
    (r.left, r.top, r.right, r.bottom)
}

#[cfg(not(windows))]
pub fn get_work_area() -> (i32, i32, i32, i32) {
    (0, 0, 1280, 800)
}

#[cfg(windows)]
pub fn get_cursor_pos() -> (i32, i32) {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    unsafe extern "system" {
        fn GetCursorPos(lp_point: *mut Point) -> i32;
    }
    let mut pt = Point { x: 200, y: 200 };
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

#[cfg(not(windows))]
pub fn get_cursor_pos() -> (i32, i32) {
    (200, 200)
}

#[cfg(windows)]
pub fn active_window_handle() -> isize {
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
    }
    unsafe { GetForegroundWindow() }
}

#[cfg(not(windows))]
pub fn active_window_handle() -> isize {
    0
}

#[cfg(windows)]
pub fn restore_window_focus(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(h_wnd: isize, lpdw_process_id: *mut u32) -> u32;
        fn GetCurrentThreadId() -> u32;
        fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: i32) -> i32;
        fn SetForegroundWindow(h_wnd: isize) -> i32;
        fn BringWindowToTop(h_wnd: isize) -> i32;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg == hwnd {
            return;
        }
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if fg != 0 {
            GetWindowThreadProcessId(fg, std::ptr::null_mut())
        } else {
            0
        };
        let target_tid = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, 1);
        }
        if target_tid != 0 && target_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, target_tid, 1);
        }
        let _ = SetForegroundWindow(hwnd);
        let _ = BringWindowToTop(hwnd);
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, 0);
        }
        if target_tid != 0 && target_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, target_tid, 0);
        }
    }
}

#[cfg(not(windows))]
pub fn restore_window_focus(_hwnd: isize) {}

#[cfg(windows)]
pub fn type_unicode_text(text: &str) {
    if text.is_empty() {
        return;
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    union InputUnion {
        ki: KeybdInput,
        _pad: [u8; 32],
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct Input {
        r#type: u32,
        u: InputUnion,
    }
    unsafe extern "system" {
        fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    }
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;

    let mut inputs: Vec<Input> = Vec::new();
    for code in text.encode_utf16() {
        inputs.push(Input {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: 0,
                    w_scan: code,
                    dw_flags: KEYEVENTF_UNICODE,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        });
        inputs.push(Input {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: 0,
                    w_scan: code,
                    dw_flags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        });
    }
    if !inputs.is_empty() {
        unsafe {
            let _ = SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<Input>() as i32,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn type_unicode_text(_text: &str) {}

#[cfg(windows)]
pub fn set_clipboard_text(text: &str) -> bool {
    unsafe extern "system" {
        fn OpenClipboard(h_wnd_new_owner: isize) -> i32;
        fn EmptyClipboard() -> i32;
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> isize;
        fn GlobalLock(h_mem: isize) -> *mut u16;
        fn GlobalUnlock(h_mem: isize) -> i32;
        fn SetClipboardData(u_format: u32, h_mem: isize) -> isize;
        fn CloseClipboard() -> i32;
        fn GlobalFree(h_mem: isize) -> isize;
    }
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = utf16.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(0) == 0 {
            return false;
        }
        EmptyClipboard();
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if h_mem == 0 {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(h_mem);
        if ptr.is_null() {
            GlobalFree(h_mem);
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
        GlobalUnlock(h_mem);
        if SetClipboardData(CF_UNICODETEXT, h_mem) == 0 {
            GlobalFree(h_mem);
            CloseClipboard();
            return false;
        }
        CloseClipboard();
        true
    }
}

#[cfg(not(windows))]
pub fn set_clipboard_text(_text: &str) -> bool {
    false
}

#[cfg(windows)]
pub fn send_paste_hotkey() {
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    union InputUnion {
        ki: KeybdInput,
        _pad: [u8; 32],
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct Input {
        r#type: u32,
        u: InputUnion,
    }
    unsafe extern "system" {
        fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    }
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const VK_CONTROL: u16 = 0x11;
    const VK_V: u16 = 0x56;

    let key = |vk: u16, flags: u32| Input {
        r#type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: vk,
                w_scan: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    };
    let inputs = [
        key(VK_CONTROL, 0),
        key(VK_V, 0),
        key(VK_V, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<Input>() as i32,
        );
    }
}

#[cfg(not(windows))]
pub fn send_paste_hotkey() {}

#[cfg(windows)]
pub fn apply_window_glass(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const std::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
    }
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Acrylic glass

    unsafe {
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            4,
        );
        let backdrop = DWMSBT_TRANSIENTWINDOW;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const u32).cast(),
            4,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_window_glass(_hwnd: isize) {}

#[cfg(windows)]
pub fn spawn_global_hotkey_listener<FStart, FStop>(
    hotkey: &str,
    mode: &str,
    on_start: FStart,
    on_stop: FStop,
) -> std::sync::Arc<std::sync::atomic::AtomicBool>
where
    FStart: Fn() + Send + 'static,
    FStop: Fn() + Send + 'static,
{
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = Arc::new(AtomicBool::new(false));
    let stop_c = stop.clone();
    let (mods, vk) = parse_hotkey_win(hotkey);
    let is_hold = mode.eq_ignore_ascii_case("hold");

    std::thread::spawn(move || {
        #[repr(C)]
        struct Msg {
            hwnd: isize,
            message: u32,
            w_param: usize,
            l_param: isize,
            time: u32,
            pt_x: i32,
            pt_y: i32,
        }
        unsafe extern "system" {
            fn RegisterHotKey(h_wnd: isize, id: i32, fs_modifiers: u32, vk: u32) -> i32;
            fn UnregisterHotKey(h_wnd: isize, id: i32) -> i32;
            fn PeekMessageW(lp_msg: *mut Msg, h_wnd: isize, min: u32, max: u32, remove: u32)
            -> i32;
            fn GetAsyncKeyState(v_key: i32) -> i16;
        }
        const WM_HOTKEY: u32 = 0x0312;
        const PM_REMOVE: u32 = 0x0001;
        const HOTKEY_ID: i32 = 0x5259; // "RY"

        unsafe {
            if RegisterHotKey(0, HOTKEY_ID, mods, vk) == 0 {
                return;
            }
        }
        let mut msg = Msg {
            hwnd: 0,
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        };
        let mut sticky_active = false;
        while !stop_c.load(Ordering::Relaxed) {
            let has = unsafe { PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) };
            if has != 0 {
                if msg.message == WM_HOTKEY && msg.w_param == HOTKEY_ID as usize {
                    if is_hold {
                        on_start();
                        while !stop_c.load(Ordering::Relaxed) {
                            let down = unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
                            if !down {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(25));
                        }
                        on_stop();
                    } else {
                        sticky_active = !sticky_active;
                        if sticky_active {
                            on_start();
                        } else {
                            on_stop();
                        }
                    }
                }
            } else {
                std::thread::sleep(std::time::Duration::from_millis(35));
            }
        }
        unsafe {
            let _ = UnregisterHotKey(0, HOTKEY_ID);
        }
    });

    stop
}

#[cfg(windows)]
pub fn parse_hotkey_win(spec: &str) -> (u32, u32) {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let mut mods = MOD_NOREPEAT;
    let mut vk: u32 = 0x20; // Space fallback
    for part in spec.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "shift" => mods |= MOD_SHIFT,
            "alt" => mods |= MOD_ALT,
            "win" | "meta" | "super" => mods |= MOD_WIN,
            "space" => vk = 0x20,
            "enter" | "return" => vk = 0x0D,
            "tab" => vk = 0x09,
            "backspace" => vk = 0x08,
            "insert" => vk = 0x2D,
            "delete" => vk = 0x2E,
            "f1" => vk = 0x70,
            "f2" => vk = 0x71,
            "f3" => vk = 0x72,
            "f4" => vk = 0x73,
            "f5" => vk = 0x74,
            "f6" => vk = 0x75,
            "f7" => vk = 0x76,
            "f8" => vk = 0x77,
            "f9" => vk = 0x78,
            "f10" => vk = 0x79,
            "f11" => vk = 0x7A,
            "f12" => vk = 0x7B,
            other if other.len() == 1 => {
                let b = other.as_bytes()[0].to_ascii_uppercase();
                if b.is_ascii_alphanumeric() {
                    vk = b as u32;
                }
            }
            _ => {}
        }
    }
    (mods, vk)
}

#[cfg(not(windows))]
pub fn spawn_global_hotkey_listener<FStart, FStop>(
    _hotkey: &str,
    _mode: &str,
    _on_start: FStart,
    _on_stop: FStop,
) -> std::sync::Arc<std::sync::atomic::AtomicBool>
where
    FStart: Fn() + Send + 'static,
    FStop: Fn() + Send + 'static,
{
    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
}

#[cfg(windows)]
pub fn spawn_tray_icon<FOpen, FQuit>(
    on_open: FOpen,
    on_quit: FQuit,
) -> std::sync::Arc<std::sync::atomic::AtomicBool>
where
    FOpen: Fn() + Send + Sync + 'static,
    FQuit: Fn() + Send + Sync + 'static,
{
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let stop = Arc::new(AtomicBool::new(false));
    let stop_c = stop.clone();

    std::thread::spawn(move || {
        use std::ffi::c_void;
        use std::ptr::null_mut;

        const WM_APP: u32 = 0x8000;
        const WM_TRAY: u32 = WM_APP + 1;
        const WM_COMMAND: u32 = 0x0111;
        const WM_DESTROY: u32 = 0x0002;
        const WM_LBUTTONUP: u32 = 0x0202;
        const WM_RBUTTONUP: u32 = 0x0205;
        const NIM_ADD: u32 = 0x00000000;
        const NIM_DELETE: u32 = 0x00000002;
        const NIF_MESSAGE: u32 = 0x00000001;
        const NIF_ICON: u32 = 0x00000002;
        const NIF_TIP: u32 = 0x00000004;
        const MF_STRING: u32 = 0x00000000;
        const TPM_RIGHTALIGN: u32 = 0x0008;
        const TPM_BOTTOMALIGN: u32 = 0x0020;
        const ID_OPEN: usize = 1001;
        const ID_QUIT: usize = 1002;

        #[repr(C)]
        struct WndClassW {
            style: u32,
            lpfn_wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
            cb_cls_extra: i32,
            cb_wnd_extra: i32,
            h_instance: isize,
            h_icon: isize,
            h_cursor: isize,
            hbr_background: isize,
            lpsz_menu_name: *const u16,
            lpsz_class_name: *const u16,
        }

        #[repr(C)]
        struct NotifyIconDataW {
            cb_size: u32,
            h_wnd: isize,
            u_id: u32,
            u_flags: u32,
            u_callback_message: u32,
            h_icon: isize,
            sz_tip: [u16; 128],
            dw_state: u32,
            dw_state_mask: u32,
            sz_info: [u16; 256],
            u_timeout_or_version: u32,
            sz_info_title: [u16; 64],
            dw_info_flags: u32,
            guid_item: [u8; 16],
            h_balloon_icon: isize,
        }

        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }

        #[repr(C)]
        struct Msg {
            hwnd: isize,
            message: u32,
            w_param: usize,
            l_param: isize,
            time: u32,
            pt_x: i32,
            pt_y: i32,
        }

        struct TrayCallbacks {
            open: Box<dyn Fn() + Send + Sync>,
            quit: Box<dyn Fn() + Send + Sync>,
        }

        unsafe extern "system" {
            fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
            fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
            fn CreateWindowExW(
                ex_style: u32,
                class_name: *const u16,
                window_name: *const u16,
                style: u32,
                x: i32,
                y: i32,
                w: i32,
                h: i32,
                parent: isize,
                menu: isize,
                instance: isize,
                param: *const c_void,
            ) -> isize;
            fn DefWindowProcW(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
            fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
            fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
            fn LoadIconW(instance: isize, icon_name: *const u16) -> isize;
            fn ExtractIconW(instance: isize, exe_file_name: *const u16, icon_index: u32) -> isize;
            fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
            fn CreatePopupMenu() -> isize;
            fn AppendMenuW(
                h_menu: isize,
                flags: u32,
                id_new_item: usize,
                lp_new_item: *const u16,
            ) -> i32;
            fn TrackPopupMenu(
                h_menu: isize,
                flags: u32,
                x: i32,
                y: i32,
                reserved: i32,
                hwnd: isize,
                rect: *const c_void,
            ) -> i32;
            fn DestroyMenu(h_menu: isize) -> i32;
            fn GetCursorPos(lp_point: *mut Point) -> i32;
            fn SetForegroundWindow(h_wnd: isize) -> i32;
            fn PeekMessageW(lp_msg: *mut Msg, h_wnd: isize, min: u32, max: u32, remove: u32)
            -> i32;
            fn TranslateMessage(lp_msg: *const Msg) -> i32;
            fn DispatchMessageW(lp_msg: *const Msg) -> isize;
            fn DestroyWindow(hwnd: isize) -> i32;
            fn PostQuitMessage(exit_code: i32);
        }

        unsafe extern "system" fn wnd_proc(hwnd: isize, msg: u32, w: usize, l: isize) -> isize {
            const GWLP_USERDATA: i32 = -21;
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const TrayCallbacks;
            if msg == WM_TRAY && !ptr.is_null() {
                let ev = (l as u32) & 0xFFFF;
                if ev == WM_LBUTTONUP {
                    unsafe { ((*ptr).open)() };
                    return 0;
                } else if ev == WM_RBUTTONUP {
                    let mut pt = Point { x: 0, y: 0 };
                    unsafe {
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(hwnd);
                        let menu = CreatePopupMenu();
                        let open_lbl: Vec<u16> = "Open RySRT\0".encode_utf16().collect();
                        let quit_lbl: Vec<u16> = "Quit\0".encode_utf16().collect();
                        AppendMenuW(menu, MF_STRING, ID_OPEN, open_lbl.as_ptr());
                        AppendMenuW(menu, MF_STRING, ID_QUIT, quit_lbl.as_ptr());
                        TrackPopupMenu(
                            menu,
                            TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
                            pt.x,
                            pt.y,
                            0,
                            hwnd,
                            null_mut(),
                        );
                        DestroyMenu(menu);
                    }
                    return 0;
                }
            } else if msg == WM_COMMAND && !ptr.is_null() {
                let id = w & 0xFFFF;
                if id == ID_OPEN {
                    unsafe { ((*ptr).open)() };
                    return 0;
                } else if id == ID_QUIT {
                    unsafe {
                        ((*ptr).quit)();
                        PostQuitMessage(0);
                    }
                    return 0;
                }
            } else if msg == WM_DESTROY {
                unsafe { PostQuitMessage(0) };
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, w, l) }
        }

        let class_name: Vec<u16> = "RySRTTrayWindow\0".encode_utf16().collect();
        let h_inst = unsafe { GetModuleHandleW(null_mut()) };
        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: null_mut(),
            lpsz_class_name: class_name.as_ptr(),
        };
        unsafe { RegisterClassW(&wc) };

        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                h_inst,
                null_mut(),
            )
        };
        if hwnd == 0 {
            return;
        }

        let cbs = Box::new(TrayCallbacks {
            open: Box::new(on_open),
            quit: Box::new(on_quit),
        });
        let cbs_ptr = Box::into_raw(cbs);
        unsafe { SetWindowLongPtrW(hwnd, -21, cbs_ptr as isize) };

        let exe_u16: Vec<u16> = std::env::current_exe()
            .map(|p| {
                p.to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect()
            })
            .unwrap_or_default();
        let mut h_icon = if !exe_u16.is_empty() {
            unsafe { ExtractIconW(h_inst, exe_u16.as_ptr(), 0) }
        } else {
            0
        };
        if h_icon == 0 || h_icon == 1 {
            h_icon = unsafe { LoadIconW(0, 32512 as *const u16) };
        }

        let mut nid = NotifyIconDataW {
            cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
            h_wnd: hwnd,
            u_id: 1,
            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            u_callback_message: WM_TRAY,
            h_icon,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_timeout_or_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: [0; 16],
            h_balloon_icon: 0,
        };
        for (i, u) in "RySRT".encode_utf16().enumerate() {
            if i < 127 {
                nid.sz_tip[i] = u;
            }
        }
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };

        let mut msg = Msg {
            hwnd: 0,
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        };
        while !stop_c.load(Ordering::Relaxed) {
            let has = unsafe { PeekMessageW(&mut msg, 0, 0, 0, 1) };
            if has != 0 {
                if msg.message == 0x0012 {
                    break;
                }
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            } else {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }

        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
            DestroyWindow(hwnd);
            drop(Box::from_raw(cbs_ptr));
        }
    });

    stop
}

#[cfg(not(windows))]
pub fn spawn_tray_icon<FOpen, FQuit>(
    _on_open: FOpen,
    _on_quit: FQuit,
) -> std::sync::Arc<std::sync::atomic::AtomicBool>
where
    FOpen: Fn() + Send + Sync + 'static,
    FQuit: Fn() + Send + Sync + 'static,
{
    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
}

#[cfg(windows)]
pub fn install_classic_shell(exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let exe_str = exe.to_string_lossy();
    let reg = |args: &[&str]| -> Result<(), String> {
        let out = Command::new("reg")
            .args(args)
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
        Ok(())
    };

    for ext in MEDIA_EXTS {
        let base = format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\RySRT");
        reg(&["add", &base, "/v", "MUIVerb", "/d", "RySRT", "/f"])?;
        reg(&["add", &base, "/v", "SubCommands", "/d", "", "/f"])?;
        reg(&[
            "add",
            &base,
            "/v",
            "Icon",
            "/d",
            &format!("\"{exe_str}\",0"),
            "/f",
        ])?;

        let gen_key = format!(r"{base}\shell\01_generate");
        reg(&["add", &gen_key, "/ve", "/d", "Generate subtitles", "/f"])?;
        reg(&[
            "add",
            &format!(r"{gen_key}\command"),
            "/ve",
            "/d",
            &format!("\"{exe_str}\" generate \"%1\" --compact"),
            "/f",
        ])?;

        // Clean up legacy 3rd menu item if present from older versions
        let legacy_fa = format!(r"{base}\shell\02_generate_fa");
        let _ = Command::new("reg")
            .args(["delete", &legacy_fa, "/f"])
            .creation_flags(0x08000000)
            .output();

        let open = format!(r"{base}\shell\03_open");
        reg(&["add", &open, "/ve", "/d", "Open in RySRT", "/f"])?;
        reg(&[
            "add",
            &format!(r"{open}\command"),
            "/ve",
            "/d",
            &format!("\"{exe_str}\" \"%1\""),
            "/f",
        ])?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn remove_classic_shell() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    for ext in MEDIA_EXTS {
        let base = format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\RySRT");
        let _ = Command::new("reg")
            .args(["delete", &base, "/f"])
            .creation_flags(0x08000000)
            .output();
    }
    Ok(())
}

#[cfg(windows)]
pub fn detect_classic_shell() -> ShellStatus {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let key =
        r"HKCU\Software\Classes\SystemFileAssociations\.mp4\shell\RySRT\shell\01_generate\command";
    let out = Command::new("reg")
        .args(["query", key, "/ve"])
        .creation_flags(0x08000000)
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let txt = String::from_utf8_lossy(&o.stdout).to_string();
            ShellStatus {
                classic_installed: true,
                exe_path: Some(txt.trim().to_string()),
            }
        }
        _ => ShellStatus {
            classic_installed: false,
            exe_path: None,
        },
    }
}

/// Ensures the classic Explorer right-click menu points to `exe`,
/// skipping registry writes if it is already registered for the same path.
pub fn ensure_classic_shell(exe: &Path) -> Result<(), String> {
    let status = detect_classic_shell();
    if status.classic_installed {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let has_legacy = std::process::Command::new("reg")
                .args([
                    "query",
                    r"HKCU\Software\Classes\SystemFileAssociations\.mp4\shell\RySRT\shell\02_generate_fa",
                ])
                .creation_flags(0x08000000)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if has_legacy {
                return install_classic_shell(exe);
            }
        }
        let target = exe.to_string_lossy();
        if let Some(cmd) = status.exe_path {
            if cmd.contains(target.as_ref()) {
                return Ok(());
            }
        }
    }
    install_classic_shell(exe)
}

#[cfg(not(windows))]
pub fn install_classic_shell(_exe: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn remove_classic_shell() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn detect_classic_shell() -> ShellStatus {
    ShellStatus {
        classic_installed: false,
        exe_path: None,
    }
}
