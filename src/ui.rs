use crate::{
    picker::{Field, Picker},
    runtime::{Backend, Setup, Status},
};
use eframe::egui::*;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
const BG: Color32 = Color32::from_rgb(16, 17, 22);
const CARD: Color32 = Color32::from_rgb(24, 26, 33);
const EDGE: Color32 = Color32::from_rgb(49, 52, 62);
const WHITE: Color32 = Color32::from_rgb(245, 245, 248);
const DIM: Color32 = Color32::from_rgb(170, 174, 187);
const GOLD: Color32 = Color32::from_rgb(255, 177, 57);
const GOOD: Color32 = Color32::from_rgb(104, 217, 164);
pub struct App {
    opts: Setup,
    support: Option<Result<crate::pe::Support, String>>,
    picker: Option<Picker>,
    shot: Option<PathBuf>,
    frame: usize,
    penguin: TextureHandle,
    rx: Option<Receiver<Status>>,
    status: Status,
    settings: Option<Setup>,
    copied: Option<Instant>,
    message: String,
}
fn label(p: &Painter, at: Pos2, s: &str, size: f32, color: Color32, strong: bool) {
    let family = if strong {
        FontFamily::Name("Bold".into())
    } else {
        FontFamily::Proportional
    };
    p.text(at, Align2::LEFT_CENTER, s, FontId::new(size, family), color);
}
fn icon(p: &Painter, o: Pos2, kind: &str, color: Color32) {
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| o + vec2(x, y)).collect(),
            Stroke::new(1.650_f32, color),
        ));
    };
    let boxy = |x, y, w, h, r| {
        p.rect_stroke(
            Rect::from_min_size(o + vec2(x, y), vec2(w, h)),
            r,
            Stroke::new(1.60_f32, color),
            StrokeKind::Middle,
        );
    };
    match kind {
        "play" => {
            p.add(Shape::convex_polygon(
                vec![o + vec2(-5., -8.), o + vec2(8., 0.), o + vec2(-5., 8.)],
                color,
                Stroke::NONE,
            ));
        }
        "settings" => {
            for (y, x) in [(-5., 4.), (5., -4.)] {
                line(&[(-9., y), (9., y)]);
                p.circle(o + vec2(x, y), 2.8, CARD, Stroke::new(1.60_f32, color));
            }
        }
        "file" => {
            boxy(-10., -8., 20., 16., 3);
            line(&[(-10., -3.), (10., -3.)]);
            p.circle_filled(o + vec2(-6., -5.5), 0.9, color);
        }
        "game" => {
            line(&[
                (-4., -6.),
                (-8., -6.),
                (-10., -3.),
                (-12., 5.),
                (-11., 7.),
                (-8., 7.),
                (-4., 3.),
                (4., 3.),
                (8., 7.),
                (11., 7.),
                (12., 5.),
                (10., -3.),
                (8., -6.),
                (-4., -6.),
            ]);
            line(&[(-8., -1.), (-3., -1.)]);
            line(&[(-5.5, -3.5), (-5.5, 1.5)]);
            for (x, y) in [(4., 0.), (7., -2.)] {
                p.circle_filled(o + vec2(x, y), 1.2, color);
            }
        }
        "mouse" => {
            boxy(-7.5, -11., 15., 22., 7);
            line(&[(0., -7.), (0., -2.)]);
        }
        "copy" => {
            boxy(-4., -4., 11., 12., 2);
            line(&[(-7., 4.), (-9., 4.), (-9., -8.), (2., -8.), (2., -7.)]);
        }
        "check" => line(&[(-6., 0.), (-2., 4.), (6., -5.)]),
        _ => {}
    }
}
fn control(
    ui: &mut Ui,
    r: Rect,
    id: &str,
    name: &str,
    glyph: &str,
    primary: bool,
    enabled: bool,
) -> bool {
    let resp = ui.interact(
        r,
        Id::new(id),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let on = enabled && (resp.hovered() || resp.has_focus());
    let fill = if primary {
        if !enabled {
            EDGE
        } else if on {
            Color32::from_rgb(255, 196, 89)
        } else {
            GOLD
        }
    } else if on {
        EDGE
    } else {
        CARD
    };
    let ink = if !enabled {
        DIM
    } else if primary {
        BG
    } else {
        WHITE
    };
    let p = ui.painter();
    p.rect(
        r,
        8,
        fill,
        Stroke::new(
            1_f32,
            if resp.has_focus() {
                WHITE
            } else if primary {
                fill
            } else {
                EDGE
            },
        ),
        StrokeKind::Inside,
    );
    let font = FontId::new(
        if primary { 16. } else { 14. },
        FontFamily::Name("Bold".into()),
    );
    let galley = p.layout_no_wrap(name.to_owned(), font, ink);
    let x = r.center().x - (galley.size().x + 27.) / 2.;
    icon(p, pos2(x + 9., r.center().y), glyph, ink);
    p.galley(
        pos2(x + 27., r.center().y - galley.size().y / 2.),
        galley,
        ink,
    );
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}
impl App {
    pub fn new(ctx: &Context, shot: Option<PathBuf>, icon: IconData) -> Self {
        let mut fonts = FontDefinitions::default();
        let bold = FontFamily::Name("Bold".into());
        let mut family = fonts.families[&FontFamily::Proportional].clone();
        if let Some(data) = [
            "/usr/share/fonts/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        {
            fonts
                .font_data
                .insert("Noto".into(), FontData::from_owned(data).into());
            family.insert(0, "Noto".into());
        }
        fonts.families.insert(bold, family);
        ctx.set_fonts(fonts);
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.window_fill = CARD;
        style.visuals.selection.bg_fill = Color32::from_rgb(137, 86, 25);
        style.spacing.button_padding = vec2(14., 9.);
        ctx.set_style(style);
        let opts = Setup::load();
        Self {
            support: (!opts.needs_runtime()).then(|| opts.support()),
            opts,
            picker: None,
            shot,
            frame: 0,
            penguin: ctx.load_texture(
                "penguin",
                ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                TextureOptions::LINEAR,
            ),
            rx: None,
            status: Status::Done,
            settings: None,
            copied: None,
            message: String::new(),
        }
    }
    fn start(&mut self, ctx: &Context, permit_download: bool) {
        if self.rx.is_some() || self.shot.is_some() {
            return;
        }
        let opts = self.opts.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.status = Status::Preparing;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = opts.launch(&tx, permit_download);
            let _ = tx.send(match result {
                Ok(()) => Status::Done,
                Err(msg) => Status::Error(msg),
            });
            ctx.request_repaint();
        });
    }
    fn home(&mut self, ui: &mut Ui) {
        let w = ui.max_rect().width().min(760.);
        let h = ui.max_rect().height().min(490.);
        let origin = ui.max_rect().center() - vec2(w, h) / 2.;
        let at = |x, y| origin + vec2(x, y);
        let rect = |x, y, a, b| Rect::from_min_size(at(x, y), vec2(a, b));
        let p = ui.painter().clone();
        let busy = self.rx.is_some();
        let issue = self
            .opts
            .check()
            .err()
            .or_else(|| self.support.as_ref()?.as_ref().err().cloned());
        let needs_runtime = self.opts.needs_runtime();
        Image::new((self.penguin.id(), vec2(44., 44.))).paint_at(ui, rect(18., 16., 44., 44.));
        label(&p, at(74., 27.), "OpenWatch Tuxedo", 19., WHITE, true);
        label(&p, at(74., 50.), env!("CARGO_PKG_VERSION"), 13., DIM, false);
        if control(
            ui,
            rect(w - 138., 19., 118., 38.),
            "options",
            "Settings",
            "settings",
            false,
            !busy,
        ) {
            self.settings = Some(self.opts.clone());
            self.message.clear();
        }

        let row = 50. + (h - 388.).max(0.) / 6.;
        p.rect(
            rect(20., 76., w - 40., 3. * row),
            10,
            CARD,
            Stroke::new(1_f32, EDGE),
            StrokeKind::Inside,
        );
        let has_game = self.opts.game.is_file();
        let tool = self.opts.proton();
        let name = tool.file_name().unwrap_or_default().to_string_lossy();
        let label_text = if name.chars().count() > 24 {
            format!("{}…", name.chars().take(23).collect::<String>())
        } else {
            name.to_string()
        };
        let managed = tool == crate::provision::managed(&crate::runtime::state());
        let mouse = match &self.support {
            Some(Ok(crate::pe::Support::MouseShim)) => "Launcher shim",
            Some(Ok(crate::pe::Support::Native)) => "Native pointer support",
            Some(Err(_)) => "Unsupported",
            None => "Pending installation",
        };
        let has_launcher = self.opts.launcher.is_file();
        for (i, (glyph, title, detail)) in [
            (
                "file",
                "Launcher",
                if has_launcher {
                    "OpenWatchLauncher.exe"
                } else {
                    "Choose in Settings"
                },
            ),
            (
                "game",
                "Game",
                if has_game {
                    "Overwatch.exe"
                } else {
                    "Optional"
                },
            ),
            (
                "mouse",
                "Proton",
                if needs_runtime && managed {
                    "Managed GE-Proton"
                } else {
                    &label_text
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let cy = 76. + (i as f32 + 0.5) * row;
            if i > 0 {
                p.line_segment(
                    [at(36., cy - row / 2.), at(w - 36., cy - row / 2.)],
                    Stroke::new(1_f32, EDGE),
                );
            }
            icon(&p, at(48., cy), glyph, DIM);
            label(&p, at(74., cy), title, 14., WHITE, true);
            label(&p, at(183., cy), detail, 14., DIM, false);
            if i == 1 {
                let copied = self.copied.is_some_and(|t| t.elapsed().as_secs_f32() < 2.);
                if control(
                    ui,
                    rect(w - 162., cy - 16., 126., 32.),
                    "copy",
                    if copied { "Copied" } else { "Copy path" },
                    if copied { "check" } else { "copy" },
                    false,
                    has_game,
                ) {
                    ui.ctx().copy_text(self.opts.game_path());
                    self.copied = Some(Instant::now());
                    ui.ctx().request_repaint_after(Duration::from_secs(2));
                }
            } else if i == 2 {
                let (text, color) = if needs_runtime && !managed {
                    ("Missing", GOLD)
                } else if needs_runtime {
                    ("599 MB", GOLD)
                } else if matches!(self.support, Some(Err(_))) {
                    (mouse, GOLD)
                } else {
                    (mouse, GOOD)
                };
                p.text(
                    at(w - 38., cy),
                    Align2::RIGHT_CENTER,
                    text,
                    FontId::proportional(14.),
                    color,
                );
            }
        }
        let (state, color, action) = match self.status {
            Status::Preparing => ("Preparing Proton", GOLD, "Preparing…"),
            Status::Downloading(_) => ("Downloading GE-Proton", GOLD, "Downloading…"),
            Status::Verifying => ("Verifying download", GOLD, "Verifying…"),
            Status::Extracting => ("Installing GE-Proton", GOLD, "Installing…"),
            Status::InitializingUmu => ("Preparing UMU", GOLD, "Preparing…"),
            Status::Opening => ("Starting OpenWatch", GOLD, "Opening…"),
            Status::Running => ("Session active", GOOD, "Running"),
            _ if issue.is_some() => ("Check setup", GOLD, "Review settings"),
            Status::Error(_) => (
                "Launch failed",
                GOLD,
                if needs_runtime {
                    "Install & launch"
                } else {
                    "Try again"
                },
            ),
            _ if needs_runtime => ("Install fallback", GOLD, "Install & launch"),
            _ => (
                "Ready to launch",
                GOOD,
                if self.opts.backend == Backend::Umu {
                    "Launch with UMU"
                } else {
                    "Launch with Proton"
                },
            ),
        };
        let y = 76. + row * 3. + 41.;
        p.circle_filled(at(29., y - 10.), 4., color);
        label(&p, at(43., y - 10.), state, 16., color, true);
        label(
            &p,
            at(43., y + 13.),
            self.opts.backend.name(),
            14.,
            DIM,
            false,
        );
        if control(
            ui,
            rect(w - 244., y - 23., 224., 46.),
            "start",
            action,
            if issue.is_some() { "settings" } else { "play" },
            true,
            !busy,
        ) {
            if issue.is_some() {
                self.settings = Some(self.opts.clone());
            } else {
                self.start(ui.ctx(), needs_runtime);
            }
        }
        let error = match &self.status {
            Status::Error(s) => Some(s.as_str()),
            _ => issue.as_deref(),
        };

        let message = match self.status {
            Status::Downloading(bytes) => format!(
                "{:.0} / {:.0} MB",
                bytes as f64 / 1_000_000.,
                crate::provision::ARCHIVE_BYTES as f64 / 1_000_000.
            ),
            Status::Verifying => "Checking the official release checksum.".into(),
            Status::Extracting => "Installing Proton in your private data folder.".into(),
            Status::InitializingUmu => {
                "UMU may download the Steam Linux Runtime on first use.".into()
            }
            _ if busy => "Keep the Windows launcher open while you play.".into(),
            _ if needs_runtime => {
                "Install & launch downloads and verifies GE-Proton (599 MB).".into()
            }
            _ if has_game => {
                "If prompted, use Copy path and paste it into the Windows file picker.".into()
            }
            _ => "Choose your game in the Windows launcher after signing in.".into(),
        };
        let area = rect(22., y + 39., w - 44., h - y - 51.);
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                if let Status::Downloading(bytes) = self.status {
                    ui.add(
                        ProgressBar::new(bytes as f32 / crate::provision::ARCHIVE_BYTES as f32)
                            .fill(GOLD)
                            .desired_height(6.),
                    );
                }
                ui.add(
                    Label::new(
                        RichText::new(error.unwrap_or(&message))
                            .size(14.)
                            .color(if error.is_some() { GOLD } else { DIM }),
                    )
                    .wrap(),
                );
            });
        });
    }
    fn settings(&mut self, ctx: &Context) {
        let Some(draft) = self.settings.as_mut() else {
            return;
        };
        if let Some(picker) = &mut self.picker {
            if picker.show(ctx, draft) {
                self.picker = None;
            }
            return;
        }
        let mut close = false;
        let modal = Modal::new(Id::new("settings")).show(ctx, |ui| {
            ui.set_width(514.);
            ui.spacing_mut().item_spacing.y = 5.;
            ui.spacing_mut().button_padding = vec2(12., 6.);
            let reserve = if self.message.is_empty() { 70. } else { 110. };
            ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() - reserve)
                .show(ui, |ui| {
                    ui.heading("Session settings");
                    for field in [Field::Launcher, Field::Proton, Field::Game] {
                        let title = if field == Field::Game {
                            "Overwatch.exe  (optional, for Copy path)"
                        } else {
                            field.name()
                        };
                        if field == Field::Proton {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(title).color(WHITE).strong());
                                ui.menu_button("Select runtime", |ui| {
                                    for path in crate::runtime::runtimes() {
                                        let name =
                                            path.file_name().unwrap_or_default().to_string_lossy();
                                        if ui
                                            .button(name.as_ref())
                                            .on_hover_text(path.display().to_string())
                                            .clicked()
                                        {
                                            draft.steam = path;
                                            self.message.clear();
                                            ui.close_menu();
                                        }
                                    }
                                    if ui.button("Managed GE-Proton 11-19").clicked() {
                                        draft.steam.clear();
                                        self.message.clear();
                                        ui.close_menu();
                                    }
                                });
                            });
                        } else {
                            ui.label(RichText::new(title).color(WHITE).strong());
                        }
                        ui.horizontal(|ui| {
                            let path = field.path(draft);
                            let mut s = path.to_string_lossy().to_string();
                            let input =
                                TextEdit::singleline(&mut s).hint_text(if field == Field::Proton {
                                    "Managed GE-Proton 11-19"
                                } else {
                                    "Browse or paste the full location"
                                });
                            if ui.add_sized([400., 29.], input).changed() {
                                *path = s.into();
                                self.message.clear();
                            }
                            if ui.button("Browse…").clicked() {
                                self.picker = Some(Picker::new(field, draft));
                                self.message.clear();
                            }
                        });
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Backend").color(WHITE).strong());
                        let umu =
                            ui.radio_value(&mut draft.backend, Backend::Umu, "UMU (recommended)");
                        let direct = ui.radio_value(
                            &mut draft.backend,
                            Backend::Direct,
                            "Direct Proton (fallback)",
                        );
                        if umu.changed() || direct.changed() {
                            self.message.clear();
                        }
                    });
                    if draft.backend == Backend::Umu && !crate::runtime::umu_available() {
                        ui.colored_label(
                            GOLD,
                            "umu-run is missing. Install umu-launcher for your distribution.",
                        );
                    } else if draft.backend == Backend::Direct {
                        ui.label(
                            "Direct Proton uses a separate prefix and is unsupported upstream.",
                        );
                    } else {
                        ui.label(
                            "UMU manages the Steam Linux Runtime and has its own private prefix.",
                        );
                    }
                    ui.label("Switching Proton builds may require signing in again.");
                });
            if !self.message.is_empty() {
                ui.colored_label(GOLD, &self.message);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Detect again").clicked() {
                    *draft = Setup::default();
                    self.message.clear();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let save =
                        Button::new(RichText::new("Save settings").color(BG).strong()).fill(GOLD);
                    if ui.add(save).clicked() {
                        if !draft.game.as_os_str().is_empty()
                            && (!draft.game.is_file()
                                || !draft.game.is_absolute()
                                || draft.game.file_name() != Some("Overwatch.exe".as_ref()))
                        {
                            self.message =
                                "Choose Overwatch.exe or clear the optional game field.".into();
                        } else if let Err(msg) = draft.check() {
                            self.message = msg;
                        } else if let Err(e) = draft.save() {
                            self.message = e.to_string();
                        } else {
                            self.opts = draft.clone();
                            self.support = (!draft.needs_runtime()).then(|| draft.support());
                            self.status = Status::Done;
                            close = true;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        });
        if close || modal.should_close() {
            self.settings = None;
            self.message.clear();
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            while let Ok(status) = rx.try_recv() {
                if let Status::Runtime(_, patched) = status {
                    self.support = Some(Ok(if patched {
                        crate::pe::Support::MouseShim
                    } else {
                        crate::pe::Support::Native
                    }));
                }
                self.status = status
            }
            if matches!(self.status, Status::Done | Status::Error(_)) {
                self.rx = None;
            }
            ctx.request_repaint_after(Duration::from_millis(170));
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| self.home(ui));
        self.settings(ctx);
        if let Some(path) = &self.shot {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame == 120 || self.frame % 180 == 0 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let pic = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(pic) = pic {
                let bytes: Vec<_> = pic.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                image::save_buffer_with_format(
                    path,
                    &bytes,
                    pic.width() as u32,
                    pic.height() as u32,
                    image::ColorType::Rgba8,
                    image::ImageFormat::Png,
                )
                .expect("Cannot save screenshot");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
