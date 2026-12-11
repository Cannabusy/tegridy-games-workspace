//! LotL Launcher: shows the splash, brings the game up to date from the update server, then
//! starts LotL.exe and closes.
//!
//!   lotl-launcher                 the normal start (testers run this)
//!   lotl-launcher --steam         no updates (Steam updates the game itself), just start it
//!   lotl-launcher --check         no window: update, print what happened, don't start the game
//!   --dir DIR                     game folder (default %LOCALAPPDATA%\LotL\game)
//!   --url URL                     update server (default built in from LOTL_UPDATES)
//!
//! Built with LOTL_UPDATES (the update URL) and LOTL_UPDATE_PUBKEY (the release signing key's
//! public half, from `lotl-release pubkey`) set; the release workflow sets both.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod update;

use dank_ui::{body_font, display_font, paint_rotated_image, DankUi, Strain};
use egui::{Color32, Pos2, Rect};
use egui::Vec2;
use std::path::PathBuf;
use std::time::Instant;
use update::{Phase, Shared};

const DEFAULT_URL: &str = match option_env!("LOTL_UPDATES") {
    Some(u) => u,
    None => "https://updates.tegridy.games/test",
};
const PUBLIC_KEY: &str = match option_env!("LOTL_UPDATE_PUBKEY") {
    Some(k) => k,
    None => "",
};
const EMBLEM: &[u8] = include_bytes!("../../../assets/icon/lotl.png");
/// Austin's portal, spun on the splash.
const PORTAL: &[u8] = include_bytes!("../../../assets/launcher/splash.png");

struct Args {
    steam: bool,
    check: bool,
    dir: PathBuf,
    url: String,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned();
    Args {
        steam: a.iter().any(|x| x == "--steam"),
        check: a.iter().any(|x| x == "--check"),
        dir: value("--dir").map(PathBuf::from).unwrap_or_else(default_dir),
        url: value("--url").unwrap_or_else(|| DEFAULT_URL.to_string()).trim_end_matches('/').to_string(),
    }
}

fn default_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("LotL").join("game")
}

fn start_worker(a: &Args) -> Shared {
    let p = update::shared();
    let cfg = update::Config { url: a.url.clone(), public_key: PUBLIC_KEY.to_string(), dir: a.dir.clone(), no_updates: a.steam };
    let p2 = p.clone();
    std::thread::spawn(move || update::run(cfg, p2));
    p
}

fn launch(exe: &PathBuf) -> Result<(), String> {
    let mut cmd = std::process::Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("Can't start {}: {e}", exe.display()))
}

fn restart(me: &PathBuf) -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::Command::new(me).args(args).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn main() {
    // A launcher that just replaced itself leaves the old copy behind for us to remove.
    // It is still running for a moment while it fades out (Windows won't delete a running exe),
    // so keep trying for a few seconds.
    if let Ok(me) = std::env::current_exe() {
        let old = me.with_extension("old");
        if old.exists() {
            std::thread::spawn(move || {
                for _ in 0..40 {
                    if std::fs::remove_file(&old).is_ok() || !old.exists() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            });
        }
    }
    let a = args();
    if a.check {
        let p = start_worker(&a);
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let g = p.lock().unwrap().clone();
            match g.phase {
                Phase::Working => continue,
                Phase::Play(exe) => println!("up to date: version {} at {}", g.version, exe.display()),
                Phase::Restart(me) => println!("launcher updated to version {}: {}", g.version, me.display()),
                Phase::Failed { msg, offline } => {
                    println!("failed: {msg} (installed game: {:?})", offline);
                    std::process::exit(1);
                }
            }
            return;
        }
    }

    let icon = decode_png(EMBLEM).map(|(w, h, rgba)| std::sync::Arc::new(egui::IconData { rgba, width: w, height: h }));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LotL Launcher")
        .with_inner_size(Vec2::new(520.0, 520.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let progress = start_worker(&a);
    let _ = eframe::run_native("LotL Launcher", options, Box::new(move |cc| Ok(Box::new(Launcher::new(cc, progress, a)))));
}

fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

struct Launcher {
    dank: DankUi,
    emblem: Option<egui::TextureHandle>,
    progress: Shared,
    args: Args,
    started: Instant,
    /// When the game was started (or the launcher restarted): the splash fades out from here.
    leaving: Option<Instant>,
    error: Option<String>,
}

impl Launcher {
    fn new(cc: &eframe::CreationContext<'_>, progress: Shared, args: Args) -> Self {
        let mut dank = DankUi::new(Strain::SourDiesel);
        dank.init(&cc.egui_ctx);
        let emblem = decode_png(PORTAL).map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx.load_texture("lotl-portal", img, egui::TextureOptions::LINEAR)
        });
        Launcher { dank, emblem, progress, args, started: Instant::now(), leaving: None, error: None }
    }

    /// The portal spinning, the title, the step and the progress bar, on a see-through window.
    fn splash(&mut self, ctx: &egui::Context, label: &str, progress: f32, fade_in: f32, fade_out: f32) {
        let ease = 1.0 - (1.0 - fade_in).powi(3);
        let alpha = (ease * (1.0 - fade_out)).clamp(0.0, 1.0);
        let pal = self.dank.palette();
        let t = ctx.input(|i| i.time) as f32;
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let screen = ui.max_rect();
            let painter = ui.painter();
            let size = 300.0 * (0.9 + 0.1 * ease) * (1.0 + 0.05 * fade_out);
            let center = Pos2::new(screen.center().x, screen.top() + 40.0 + 150.0);
            if let Some(tex) = &self.emblem {
                // The portal turns slowly, the way it swirls.
                paint_rotated_image(painter, tex.id(), center, Vec2::splat(size), -t * 0.9, Color32::WHITE.gamma_multiply(alpha));
            }
            let shadow = Color32::from_black_alpha((200.0 * alpha) as u8);
            let title_y = screen.top() + 360.0;
            let f = display_font(26.0);
            let g1 = painter.layout_no_wrap("LAND OF THE ".into(), f.clone(), Color32::PLACEHOLDER);
            let g2 = painter.layout_no_wrap("LOST".into(), f, Color32::PLACEHOLDER);
            let x = screen.center().x - (g1.size().x + g2.size().x) / 2.0;
            let w1 = g1.size().x;
            painter.galley(Pos2::new(x + 2.0, title_y + 2.0), g1.clone(), shadow);
            painter.galley(Pos2::new(x + w1 + 2.0, title_y + 2.0), g2.clone(), shadow);
            painter.galley(Pos2::new(x, title_y), g1, Color32::WHITE.gamma_multiply(alpha));
            painter.galley(Pos2::new(x + w1, title_y), g2, Color32::from_rgb(0x9d, 0xff, 0x3a).gamma_multiply(alpha));
            let step = painter.layout_no_wrap(label.to_string(), body_font(13.0), Color32::PLACEHOLDER);
            let sx = screen.center().x - step.size().x / 2.0;
            painter.galley(Pos2::new(sx + 1.0, title_y + 41.0), step.clone(), shadow);
            painter.galley(Pos2::new(sx, title_y + 40.0), step, pal.frost.gamma_multiply(alpha));
            // A thin bar: track, then the filled part in the portal's green.
            let bar = Rect::from_center_size(Pos2::new(screen.center().x, title_y + 74.0), Vec2::new(300.0, 8.0));
            painter.rect_filled(bar, 4.0, Color32::from_black_alpha((170.0 * alpha) as u8));
            painter.rect_stroke(bar, 4.0, egui::Stroke::new(1.0_f32, Color32::from_white_alpha((60.0 * alpha) as u8)), egui::StrokeKind::Outside);
            let fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress.clamp(0.02, 1.0), bar.height()));
            painter.rect_filled(fill, 4.0, Color32::from_rgb(0x7d, 0xf0, 0x2a).gamma_multiply(alpha));
            let pct = painter.layout_no_wrap(format!("{}%", (progress * 100.0).round() as i32), body_font(12.0), Color32::PLACEHOLDER);
            painter.galley(Pos2::new(screen.center().x - pct.size().x / 2.0, title_y + 86.0), pct, Color32::from_rgb(0xc8, 0xff, 0x8a).gamma_multiply(alpha));
        });
    }

    fn retry(&mut self) {
        self.error = None;
        self.progress = start_worker(&self.args);
    }

    fn error_card(&mut self, ctx: &egui::Context, msg: &str, offline: Option<PathBuf>) {
        let pal = self.dank.palette();
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let rect = ui.max_rect().shrink2(Vec2::new(40.0, 150.0));
            ui.painter().rect_filled(rect, 14.0, pal.panel);
            ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0_f32, pal.line), egui::StrokeKind::Inside);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink(20.0)), |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("Couldn't update Land of the Lost").size(18.0).color(pal.frost));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(msg).color(pal.soft));
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if self.dank.primary_button(ui, "Try again").clicked() {
                            self.retry();
                        }
                        if let Some(exe) = &offline {
                            if self.dank.ghost_button(ui, "Play anyway").clicked() {
                                match launch(exe) {
                                    Ok(()) => self.leaving = Some(Instant::now()),
                                    Err(e) => self.error = Some(e),
                                }
                            }
                        }
                        if self.dank.ghost_button(ui, "Quit").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            });
        });
    }
}

impl eframe::App for Launcher {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.dank.sync_style(ctx);
        ctx.request_repaint();
        // Drag the window from anywhere.
        if ctx.input(|i| i.pointer.primary_pressed()) && !ctx.is_pointer_over_area() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let g = self.progress.lock().unwrap().clone();
        let fade_in = (self.started.elapsed().as_secs_f32() / 0.35).min(1.0);

        if let Some(msg) = self.error.clone() {
            self.error_card(ctx, &msg, None);
            return;
        }
        if self.leaving.is_none() {
            match &g.phase {
                Phase::Play(exe) if self.started.elapsed().as_secs_f32() > 0.9 => match launch(exe) {
                    Ok(()) => self.leaving = Some(Instant::now()),
                    Err(e) => self.error = Some(e),
                },
                Phase::Restart(me) => match restart(me) {
                    Ok(()) => self.leaving = Some(Instant::now()),
                    Err(e) => self.error = Some(format!("The launcher updated, but couldn't restart: {e}")),
                },
                Phase::Failed { msg, offline } => {
                    let (msg, offline) = (msg.clone(), offline.clone());
                    self.error_card(ctx, &msg, offline);
                    return;
                }
                _ => {}
            }
        }
        let fade_out = self.leaving.map_or(0.0, |t| (t.elapsed().as_secs_f32() / 0.45).min(1.0));
        if fade_out >= 1.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let label = if g.version.is_empty() { g.label.clone() } else { format!("{}  ·  build {}", g.label, g.version) };
        self.splash(ctx, &label, g.fraction, fade_in, fade_out);
    }
}
