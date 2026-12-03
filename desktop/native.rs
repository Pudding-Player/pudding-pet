use crate::{config::Result, UserEvent};
use std::{
    cell::RefCell,
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Duration,
};
use tao::event_loop::EventLoopProxy;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub const TRAY: u32 = WM_APP + 1;
pub const VERIFY: u32 = WM_APP + 2;
pub fn double_click_delay() -> Duration {
    Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }))
}
struct Hooks {
    proxy: EventLoopProxy<UserEvent>,
    alpha: Vec<u8>,
    width: i32,
    height: i32,
    click_through: bool,
    show: u32,
    taskbar: u32,
}
thread_local! {static HOOKS:RefCell<Option<Hooks>>=const{RefCell::new(None)};}
fn emit(event: UserEvent) {
    HOOKS.with(|h| {
        if let Some(h) = h.borrow().as_ref() {
            let _ = h.proxy.send_event(event);
        }
    });
}
pub fn hitmap(pixels: &[u8], width: i32, height: i32, click_through: bool) {
    HOOKS.with(|h| {
        if let Some(h) = h.borrow_mut().as_mut() {
            h.alpha.clear();
            h.alpha.extend(pixels.chunks_exact(4).map(|p| p[3]));
            h.width = width;
            h.height = height;
            h.click_through = click_through;
        }
    });
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCHITTEST {
        let mut p = POINT {
            x: lp as i16 as i32,
            y: (lp >> 16) as i16 as i32,
        };
        ScreenToClient(hwnd, &mut p);
        return HOOKS.with(|h| {
            h.borrow().as_ref().map_or(HTTRANSPARENT as isize, |h| {
                if !h.click_through
                    && p.x >= 0
                    && p.y >= 0
                    && p.x < h.width
                    && p.y < h.height
                    && h.alpha
                        .get((p.y * h.width + p.x) as usize)
                        .is_some_and(|a| *a > 64)
                {
                    HTCLIENT as isize
                } else {
                    HTTRANSPARENT as isize
                }
            })
        });
    }
    let point = || (lp as i16 as i32, (lp >> 16) as i16 as i32);
    match message {
        WM_TIMER => {
            emit(UserEvent::Frame);
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(hwnd);
            let (x, y) = point();
            emit(UserEvent::Press(x, y, message == WM_LBUTTONDBLCLK));
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = point();
            emit(UserEvent::Move(x, y));
            0
        }
        WM_LBUTTONUP => {
            emit(UserEvent::Release { cancelled: false });
            ReleaseCapture();
            0
        }
        WM_CAPTURECHANGED => {
            emit(UserEvent::Release { cancelled: true });
            0
        }
        WM_RBUTTONUP => {
            emit(UserEvent::Menu);
            0
        }
        WM_HOTKEY => {
            emit(UserEvent::Recover);
            0
        }
        TRAY => {
            match lp as u32 {
                WM_LBUTTONDBLCLK => emit(UserEvent::Recover),
                WM_RBUTTONUP => emit(UserEvent::Menu),
                _ => (),
            }
            0
        }
        VERIFY => {
            emit(UserEvent::Diagnostic(wp as u32));
            0
        }
        WM_CLOSE => {
            emit(UserEvent::Quit);
            0
        }
        _ => {
            let (show, taskbar) =
                HOOKS.with(|h| h.borrow().as_ref().map_or((0, 0), |h| (h.show, h.taskbar)));
            if message == show {
                emit(UserEvent::Recover);
                0
            } else if message == taskbar {
                emit(UserEvent::RestoreTray);
                0
            } else {
                DefWindowProcW(hwnd, message, wp, lp)
            }
        }
    }
}
pub struct PetWindow {
    pub hwnd: HWND,
    tray: NOTIFYICONDATAW,
    mutex: HANDLE,
}
impl PetWindow {
    pub fn new(proxy: EventLoopProxy<UserEvent>, data: &std::path::Path) -> Result<Option<Self>> {
        unsafe {
            let hash = data
                .to_string_lossy()
                .bytes()
                .fold(14695981039346656037u64, |h, b| {
                    (h ^ b as u64).wrapping_mul(1099511628211)
                });
            let mutex = CreateMutexW(
                null(),
                0,
                wide(&format!("Local\\PuddingPet-{hash:x}")).as_ptr(),
            );
            if mutex.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let show = RegisterWindowMessageW(wide("PuddingPet.Show").as_ptr());
            if exists {
                PostMessageW(HWND_BROADCAST, show, 0, 0);
                CloseHandle(mutex);
                return Ok(None);
            }
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(null());
            let icon = LoadImageW(
                instance,
                1 as *const u16,
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            ) as HICON;
            let name = wide("PuddingPet.Native");
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hIcon: icon,
                hIconSm: icon,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: name.as_ptr(),
                ..zeroed()
            };
            RegisterClassExW(&class);
            HOOKS.with(|h| {
                *h.borrow_mut() = Some(Hooks {
                    proxy,
                    alpha: Vec::new(),
                    width: 0,
                    height: 0,
                    click_through: false,
                    show,
                    taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
                })
            });
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                name.as_ptr(),
                wide("Pudding Pet").as_ptr(),
                WS_POPUP,
                0,
                0,
                360,
                540,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                CloseHandle(mutex);
                return Err(std::io::Error::last_os_error().into());
            }
            RegisterHotKey(hwnd, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x50);
            let mut tray: NOTIFYICONDATAW = zeroed();
            tray.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            tray.hWnd = hwnd;
            tray.uID = 1;
            tray.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            tray.uCallbackMessage = TRAY;
            tray.hIcon = icon;
            let tip = wide("Pudding Pet");
            tray.szTip[..tip.len()].copy_from_slice(&tip);
            let window = Self { hwnd, tray, mutex };
            window.restore_tray();
            SetTimer(hwnd, 1, 16, None);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(Some(window))
        }
    }
    pub fn restore_tray(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.tray);
        }
    }
    pub fn rect(&self) -> RECT {
        unsafe {
            let mut r = zeroed();
            GetWindowRect(self.hwnd, &mut r);
            r
        }
    }
    pub fn area(&self) -> RECT {
        unsafe {
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(monitor, &mut info);
            info.rcWork
        }
    }
    pub fn dpi(&self) -> f64 {
        unsafe { GetDpiForWindow(self.hwnd).max(96) as f64 / 96. }
    }
    pub fn place(&self, x: i32, y: i32, w: i32, h: i32, topmost: bool, click_through: bool) {
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                self.hwnd,
                GWL_EXSTYLE,
                if click_through {
                    style | WS_EX_TRANSPARENT as isize
                } else {
                    style & !(WS_EX_TRANSPARENT as isize)
                },
            );
            SetWindowPos(
                self.hwnd,
                if topmost {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                },
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE,
            );
        }
    }
    pub fn cursor(&self) -> POINT {
        unsafe {
            let mut p = zeroed();
            GetCursorPos(&mut p);
            p
        }
    }
}
impl Drop for PetWindow {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.hwnd, 1);
            UnregisterHotKey(self.hwnd, 1);
            Shell_NotifyIconW(NIM_DELETE, &self.tray);
            DestroyWindow(self.hwnd);
            CloseHandle(self.mutex);
        }
    }
}

pub struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
impl Surface {
    pub fn new(w: usize, h: usize) -> Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dc.is_null() || bitmap.is_null() || bits.is_null() {
                if !dc.is_null() {
                    DeleteDC(dc);
                }
                return Err(std::io::Error::last_os_error().into());
            }
            let old = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                width: w,
                height: h,
                pixels: vec![0; w * h * 4],
            })
        }
    }
    pub fn present(&self, hwnd: HWND, alpha: u8) -> Result<()> {
        unsafe {
            let out = std::slice::from_raw_parts_mut(self.bits, self.pixels.len());
            for (p, s) in out.chunks_exact_mut(4).zip(self.pixels.chunks_exact(4)) {
                p.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
            }
            let mut r = zeroed();
            GetWindowRect(hwnd, &mut r);
            let point = POINT {
                x: r.left,
                y: r.top,
            };
            let size = SIZE {
                cx: self.width as i32,
                cy: self.height as i32,
            };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &point,
                &size,
                self.dc,
                &source,
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(())
        }
    }
    pub fn save(&self, path: &std::path::Path) -> Result<()> {
        let mut data = self.pixels.clone();
        for p in data.chunks_exact_mut(4) {
            if p[3] > 0 {
                for c in 0..3 {
                    p[c] = ((p[c] as u32 * 255 + p[3] as u32 / 2) / p[3] as u32).min(255) as u8;
                }
            }
        }
        image::save_buffer(
            path,
            &data,
            self.width as u32,
            self.height as u32,
            image::ColorType::Rgba8,
        )?;
        Ok(())
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub fn error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide("Pudding Pet").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn area_at(x: i32, y: i32) -> RECT {
    unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(m, &mut info);
        info.rcWork
    }
}
pub fn round_window(hwnd: HWND, w: i32, h: i32, r: i32) {
    unsafe {
        let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, r * 2, r * 2);
        if SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
    }
}

pub fn has_focus(hwnd: HWND) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        foreground == hwnd || IsChild(hwnd, foreground) != 0
    }
}

pub fn popup_window(hwnd: HWND, width: i32, height: i32) {
    unsafe {
        SetWindowSubclass(hwnd, Some(popup_proc), 1, 0);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            (style & !(WS_OVERLAPPEDWINDOW as isize)) | WS_POPUP as isize,
        );
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            ex & !((WS_EX_CLIENTEDGE | WS_EX_WINDOWEDGE | WS_EX_DLGMODALFRAME | WS_EX_STATICEDGE)
                as isize),
        );
        let disabled = DWMNCRP_DISABLED;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY as u32,
            (&disabled as *const DWMNCRENDERINGPOLICY).cast(),
            size_of::<DWMNCRENDERINGPOLICY>() as u32,
        );
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            width,
            height,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

unsafe extern "system" fn popup_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        // Tao retains an invisible frame for undecorated windows; a menu owns its entire rectangle.
        WM_NCCALCSIZE | WM_NCPAINT => 0,
        WM_NCHITTEST => HTCLIENT as isize,
        WM_NCACTIVATE => 1,
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(popup_proc), id);
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        _ => DefSubclassProc(hwnd, msg, wp, lp),
    }
}
