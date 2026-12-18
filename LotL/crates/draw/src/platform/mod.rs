//! The window and its input. Everything above this module is the same on every system.
//!
//! Windows has a real window (`win32.rs`: plain Win32 and GDI through `extern` declarations,
//! no crates). Every system has the headless window, which runs the whole client with no
//! screen: that is how the client is tested, with frames written out as PNG files.

#[cfg(any(windows, lw_wincheck))]
mod win32;

use crate::gfx::Canvas;

pub const KEY_BACK: u8 = 0x08;
pub const KEY_TAB: u8 = 0x09;
pub const KEY_ENTER: u8 = 0x0D;
pub const KEY_ESC: u8 = 0x1B;
pub const KEY_SPACE: u8 = 0x20;
pub const KEY_F3: u8 = 0x72;

/// What the player is doing with the keyboard and mouse. Keys are indexed by Windows virtual
/// key code, which for letters and digits is their ASCII capital.
pub struct Events {
    pub mouse: (i32, i32),
    pub lmb: bool,
    pub rmb: bool,
    pub keys: [bool; 256],
    /// Keys that went down since the last poll.
    pub pressed: Vec<u8>,
    /// Characters typed since the last poll.
    pub text: Vec<char>,
    /// The left button went down since the last poll.
    pub click: bool,
    /// Wheel notches since the last poll, positive away from the player.
    pub wheel: i32,
    pub size: (usize, usize),
    pub quit: bool,
}

impl Events {
    pub fn new(w: usize, h: usize) -> Events {
        Events { mouse: (0, 0), lmb: false, rmb: false, keys: [false; 256], pressed: Vec::new(), text: Vec::new(), click: false, wheel: 0, size: (w, h), quit: false }
    }

    pub fn down(&self, key: u8) -> bool {
        self.keys[key as usize]
    }

    pub fn hit(&self, key: u8) -> bool {
        self.pressed.contains(&key)
    }

    fn begin(&mut self) {
        self.pressed.clear();
        self.text.clear();
        self.click = false;
        self.wheel = 0;
    }
}

pub enum Window {
    #[cfg(any(windows, lw_wincheck))]
    Native(win32::Win),
    Headless,
}

impl Window {
    /// Open the system's window, or the headless one where there is none.
    pub fn open(title: &str, w: usize, h: usize, headless: bool) -> Result<Window, String> {
        #[cfg(any(windows, lw_wincheck))]
        if !headless {
            return win32::Win::open(title, w, h).map(Window::Native);
        }
        let _ = (title, w, h);
        if headless {
            Ok(Window::Headless)
        } else {
            Err("This build has a window on Windows only. Run with --headless to test without one.".into())
        }
    }

    /// Collect input since the last call.
    pub fn poll(&mut self, ev: &mut Events) {
        ev.begin();
        match self {
            #[cfg(any(windows, lw_wincheck))]
            Window::Native(w) => w.poll(ev),
            Window::Headless => {}
        }
    }

    /// Show the system's mouse cursor over the window, or hide it (the game draws its own).
    pub fn system_cursor(&mut self, show: bool) {
        match self {
            #[cfg(any(windows, lw_wincheck))]
            Window::Native(_) => win32::show_system_cursor(show),
            Window::Headless => {
                let _ = show;
            }
        }
    }

    /// Maximise the window (the game client starts this way; UX-127). Headless: nothing.
    pub fn maximize(&mut self) {
        match self {
            #[cfg(any(windows, lw_wincheck))]
            Window::Native(w) => w.maximize(),
            Window::Headless => {}
        }
    }

    /// Show a finished frame.
    pub fn present(&mut self, canvas: &Canvas) {
        match self {
            #[cfg(any(windows, lw_wincheck))]
            Window::Native(w) => w.present(canvas),
            Window::Headless => {
                let _ = canvas;
            }
        }
    }
}
