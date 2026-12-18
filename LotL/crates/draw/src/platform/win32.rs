//! The Windows window: Win32 for the window and input, GDI to put the frame on screen.
//! Declared by hand so the client needs no crates at all.

use super::Events;
use crate::gfx::Canvas;
use std::cell::RefCell;
use std::ffi::c_void;

type Handle = isize;
type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: Option<WndProc>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 3],
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(ex_style: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, instance: Handle, param: *mut c_void) -> Handle;
    fn DefWindowProcW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
    fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
    fn GetDC(hwnd: Handle) -> Handle;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn SetCursor(cursor: Handle) -> Handle;
    fn ValidateRect(hwnd: Handle, rect: *const Rect) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn LoadImageW(instance: Handle, name: *const u16, kind: u32, cx: i32, cy: i32, flags: u32) -> Handle;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SendMessageW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(hdc: Handle, xd: i32, yd: i32, wd: i32, hd: i32, xs: i32, ys: i32, ws: i32, hs: i32, bits: *const c_void, info: *const BitmapInfo, usage: u32, rop: u32) -> i32;
    fn SetStretchBltMode(hdc: Handle, mode: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

const IMAGE_ICON: u32 = 1;
const SM_CXICON: i32 = 11;
const SM_CYICON: i32 = 12;
const SM_CXSMICON: i32 = 49;
const SM_CYSMICON: i32 = 50;
const WM_SETICON: u32 = 0x0080;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_SETCURSOR: u32 = 0x0020;
const HTCLIENT: isize = 1;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const CW_USEDEFAULT: i32 = i32::MIN;
const CS_OWNDC: u32 = 0x0020;
const SW_SHOW: i32 = 5;
const SW_MAXIMIZE: i32 = 3;
const PM_REMOVE: u32 = 1;
const IDC_CROSS: usize = 32515;
const COLORONCOLOR: i32 = 3;
const SRCCOPY: u32 = 0x00CC_0020;

/// What the window procedure has seen since the last poll. The procedure is called by
/// Windows on this same thread, from inside `DispatchMessageW`, so a thread-local is enough.
#[derive(Default)]
struct Seen {
    mouse: Option<(i32, i32)>,
    buttons: Vec<(bool, bool)>,
    keys: Vec<(u8, bool)>,
    text: Vec<char>,
    wheel: i32,
    size: Option<(usize, usize)>,
    lost_focus: bool,
    quit: bool,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::new(Seen::default());
}

/// False while the game draws its own cursor: then the window shows no system cursor.
static SYSTEM_CURSOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn show_system_cursor(show: bool) {
    SYSTEM_CURSOR.store(show, std::sync::atomic::Ordering::Relaxed);
}

unsafe extern "system" fn wnd_proc(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
    // Over the inside of the window, hide the system cursor when the game draws its own. On
    // the borders and title bar Windows shows its usual arrows.
    if msg == WM_SETCURSOR && (lparam & 0xFFFF) == HTCLIENT && !SYSTEM_CURSOR.load(std::sync::atomic::Ordering::Relaxed) {
        unsafe { SetCursor(0) };
        return 1;
    }
    let xy = ((lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32);
    let handled = SEEN.with(|seen| {
        let Ok(mut s) = seen.try_borrow_mut() else { return false };
        match msg {
            WM_CLOSE | WM_DESTROY => s.quit = true,
            WM_SIZE => s.size = Some(((lparam & 0xFFFF) as usize, ((lparam >> 16) & 0xFFFF) as usize)),
            WM_KILLFOCUS => s.lost_focus = true,
            WM_KEYDOWN => s.keys.push((wparam as u8, true)),
            WM_KEYUP => s.keys.push((wparam as u8, false)),
            WM_CHAR => {
                if let Some(c) = char::from_u32(wparam as u32) {
                    s.text.push(c);
                }
            }
            WM_MOUSEMOVE => s.mouse = Some(xy),
            WM_LBUTTONDOWN | WM_LBUTTONUP => {
                s.mouse = Some(xy);
                s.buttons.push((true, msg == WM_LBUTTONDOWN));
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP => {
                s.mouse = Some(xy);
                s.buttons.push((false, msg == WM_RBUTTONDOWN));
            }
            WM_MOUSEWHEEL => s.wheel += ((wparam >> 16) & 0xFFFF) as i16 as i32,
            WM_ERASEBKGND => {}
            WM_PAINT => {
                // Every frame is drawn by the game loop; just tell Windows the window is clean.
                unsafe { ValidateRect(hwnd, std::ptr::null()) };
            }
            _ => return false,
        }
        true
    });
    if handled && msg != WM_SIZE && msg != WM_KILLFOCUS {
        return if msg == WM_ERASEBKGND { 1 } else { 0 };
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Win {
    hwnd: Handle,
    hdc: Handle,
    size: (usize, usize),
}

impl Win {
    pub fn open(title: &str, w: usize, h: usize) -> Result<Win, String> {
        unsafe {
            SetProcessDPIAware();
            let instance = GetModuleHandleW(std::ptr::null());
            let class_name = wide("LotLWindow");
            // The icon linked into the .exe as resource 1 (crates/winres.rs); none in a build without it.
            let icon = |w: i32, h: i32| LoadImageW(instance, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), 0);
            let class = WndClassW {
                style: CS_OWNDC,
                wnd_proc: Some(wnd_proc),
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: icon(SM_CXICON, SM_CYICON),
                cursor: LoadCursorW(0, IDC_CROSS as *const u16),
                background: 0,
                menu_name: std::ptr::null(),
                class_name: class_name.as_ptr(),
            };
            if RegisterClassW(&class) == 0 {
                return Err("Windows would not register the window class".into());
            }
            // Ask for a window whose inside, not outside, is w x h.
            let mut rect = Rect { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, 0);
            let title = wide(title);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                0,
                0,
                instance,
                std::ptr::null_mut(),
            );
            if hwnd == 0 {
                return Err("Windows would not create the window".into());
            }
            let (big, small) = (icon(SM_CXICON, SM_CYICON), icon(SM_CXSMICON, SM_CYSMICON));
            if big != 0 {
                SendMessageW(hwnd, WM_SETICON, 1, big as isize);
            }
            if small != 0 {
                SendMessageW(hwnd, WM_SETICON, 0, small as isize);
            }
            let hdc = GetDC(hwnd);
            SetStretchBltMode(hdc, COLORONCOLOR);
            ShowWindow(hwnd, SW_SHOW);
            let mut client = Rect::default();
            GetClientRect(hwnd, &mut client);
            Ok(Win { hwnd, hdc, size: ((client.right.max(1)) as usize, (client.bottom.max(1)) as usize) })
        }
    }

    pub fn poll(&mut self, ev: &mut Events) {
        unsafe {
            let mut msg: Msg = std::mem::zeroed();
            while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let seen = SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()));
        if let Some(m) = seen.mouse {
            ev.mouse = m;
        }
        for (left, down) in seen.buttons {
            if left {
                ev.click |= down;
                ev.lmb = down;
            } else {
                ev.rmb = down;
            }
        }
        for (key, down) in seen.keys {
            if down && !ev.keys[key as usize] {
                ev.pressed.push(key);
            }
            ev.keys[key as usize] = down;
        }
        ev.text.extend(seen.text);
        ev.wheel += seen.wheel / 120;
        if let Some((w, h)) = seen.size {
            if w > 0 && h > 0 {
                self.size = (w, h);
            }
        }
        if seen.lost_focus {
            // Keys released while another window has focus are never reported: let go of all.
            ev.keys = [false; 256];
            (ev.lmb, ev.rmb) = (false, false);
        }
        ev.size = self.size;
        ev.quit |= seen.quit;
        let _ = self.hwnd;
    }

    /// Fill the screen as a normal maximised window (title bar and taskbar kept).
    pub fn maximize(&mut self) {
        unsafe {
            ShowWindow(self.hwnd, SW_MAXIMIZE);
        }
    }

    pub fn present(&mut self, canvas: &Canvas) {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                width: canvas.w as i32,
                // Negative height: the first row of pixels is the top of the picture.
                height: -(canvas.h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_ppm: 0,
                y_ppm: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0; 3],
        };
        unsafe {
            StretchDIBits(
                self.hdc,
                0,
                0,
                self.size.0 as i32,
                self.size.1 as i32,
                0,
                0,
                canvas.w as i32,
                canvas.h as i32,
                canvas.px.as_ptr() as *const c_void,
                &info,
                0,
                SRCCOPY,
            );
        }
    }
}
