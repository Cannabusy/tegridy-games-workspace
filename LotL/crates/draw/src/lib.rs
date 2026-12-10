//! Drawing, shared by the game client and the editor.
//!
//! - `gfx`       a canvas of pixels: fills, shapes, text, sprites, and the ground under a camera
//! - `png`       reading and writing PNG files
//! - `platform`  the window and its input (Win32), and the headless window tests run in
//! - `atlas`     skins from the content pack, as sprites ready to draw
//! - `paint`     pictures made by code: shots
//!
//! Nothing here knows about the game's rules or the network. It is on the standard library
//! alone; a GPU or egui front end would replace this crate, not what is built on it.

pub mod atlas;
pub mod gfx;
pub mod ground;
pub mod paint;
pub mod platform;
pub mod png;

/// The sizes of text, baked from the fonts in `assets/`.
pub struct Fonts {
    pub small: gfx::Font,
    pub body: gfx::Font,
    pub title: gfx::Font,
    /// Small hard-pixel text for names over the world, drawn outlined.
    pub tag: gfx::Font,
}

impl Fonts {
    pub fn load() -> Fonts {
        Fonts {
            small: gfx::Font::new(include_bytes!("../../../assets/font-small.bin")),
            body: gfx::Font::new(include_bytes!("../../../assets/font-body.bin")),
            title: gfx::Font::new(include_bytes!("../../../assets/font-title.bin")),
            tag: gfx::Font::new(include_bytes!("../../../assets/font-tag.bin")),
        }
    }
}
