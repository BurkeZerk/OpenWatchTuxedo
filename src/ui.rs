use crate::{
    art,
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
    picker: Option<Picker>,
    shot: Option<PathBuf>,
    frame: usize,
    image: TextureHandle,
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
    pub fn new(ctx: &Context, shot: Option<PathBuf>) -> Self {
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
        Self {
            opts: Setup::load(),
            picker: None,
            shot,
            frame: 0,
            image: art::horizon(ctx),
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
        let w = ui.max_rect().width().min(1080.);
        let h = ui.max_rect().height().min(780.);
        let origin = ui.max_rect().center() - vec2(w, h) / 2.;
        let at = |x, y| origin + vec2(x, y);
        let rect = |x, y, a, b| Rect::from_min_size(at(x, y), vec2(a, b));
        let margin = if w > 750. { 32. } else { 22. };
        let p = ui.painter().clone();
        for dy in [0., 10.] {
            let points = [
                (0., 0.),
                (13., -8.),
                (26., 0.),
                (26., 7.),
                (13., -1.),
                (0., 7.),
            ];
            for range in [[0, 1, 4, 5], [1, 2, 3, 4]] {
                p.add(Shape::convex_polygon(
                    range
                        .iter()
                        .map(|&i| at(margin + points[i].0, 33. + dy + points[i].1))
                        .collect(),
                    if dy == 0. {
                        GOLD
                    } else {
                        Color32::from_rgb(240, 115, 31)
                    },
                    Stroke::NONE,
                ));
            }
        }
        label(&p, at(margin + 40., 37.), "Launchpad", 21., WHITE, true);
        let busy = self.rx.is_some();
        if control(
            ui,
            rect(w - margin - 121., 19., 121., 37.),
            "options",
            "Settings",
            "settings",
            false,
            !busy,
        ) {
            self.settings = Some(self.opts.clone());
            self.message.clear();
        }
        let issue = self.opts.check().err();
        let needs_runtime = self.opts.needs_runtime();
        let error = if let Status::Error(s) = &self.status {
            Some(s.clone())
        } else {
            issue.clone()
        };
        let tall = (h - 396.).clamp(205., 260.);
        let hero = rect(margin, 76., w - 2. * margin, tall);
        p.rect_filled(hero, 15, CARD);
        let iw = (tall * 2.4).min(hero.width() * 0.78);
        let ir = Rect::from_min_size(hero.right_top() - vec2(iw, 0.), vec2(iw, tall));
        let ip = p.with_clip_rect(hero);
        Image::new((self.image.id(), ir.size()))
            .corner_radius(15)
            .paint_at(ui, ir);
        for (x, y, s) in [
            (0.425, 0.24, 4.),
            (0.84, 0.19, 3.),
            (0.915, 0.396, 4.5),
            (0.56, 0.13, 1.9),
        ] {
            let o = ir.min + vec2(iw * x, tall * y);
            for a in [vec2(0., s), vec2(s * 0.7, 0.)] {
                ip.line_segment(
                    [o - a, o + a],
                    Stroke::new(1.0_f32, Color32::from_rgb(255, 215, 156)),
                );
            }
        }
        p.rect_stroke(
            hero,
            15,
            Stroke::new(1.0_f32, Color32::from_white_alpha(22)),
            StrokeKind::Inside,
        );
        let x = margin + if w > 750. { 32. } else { 22. };
        let y = hero.center().y;
        let (state, dot, btn) = match self.status {
            Status::Preparing => ("PREPARING PROTON", GOLD, "Preparing…"),
            Status::Downloading(_) => ("DOWNLOADING GE-PROTON", GOLD, "Downloading…"),
            Status::Verifying => ("VERIFYING DOWNLOAD", GOLD, "Verifying…"),
            Status::Extracting => ("INSTALLING GE-PROTON", GOLD, "Installing…"),
            Status::InitializingUmu => ("PREPARING UMU", GOLD, "Preparing…"),
            Status::Opening => ("STARTING", GOLD, "Opening…"),
            Status::Running => ("SESSION ACTIVE", GOOD, "Running"),
            _ if needs_runtime => ("INSTALLATION REQUIRED", GOLD, "Install & launch"),
            _ if error.is_some() => ("CHECK SETUP", GOLD, "Launch with Proton"),
            _ => (
                "READY TO LAUNCH",
                GOOD,
                if self.opts.backend == Backend::Umu {
                    "Launch with UMU"
                } else {
                    "Launch with Proton"
                },
            ),
        };
        p.circle_filled(at(x + 5., y - 74.), 8., dot.gamma_multiply(0.12));
        p.circle_filled(at(x + 5., y - 74.), 4., dot);
        label(&p, at(x + 19., y - 74.), state, 12., dot, true);
        label(
            &p,
            at(x - 2., y - 33.),
            "Windows launcher",
            if w < 760. { 29. } else { 35. },
            WHITE,
            true,
        );
        let description = match self.status {
            Status::Downloading(bytes) => format!(
                "Downloading Proton: {:.0} / {:.0} MB",
                bytes as f64 / 1_000_000.,
                crate::provision::ARCHIVE_BYTES as f64 / 1_000_000.
            ),
            Status::Verifying => "Checking the official release checksum.".into(),
            Status::Extracting => "Installing Proton in your private data folder.".into(),
            Status::InitializingUmu => {
                "Preparing Steam Linux Runtime (first start may download).".into()
            }
            _ if needs_runtime && !busy => "Install GE-Proton once (599 MB download).".into(),
            _ if busy => "Keep the Windows launcher open while you play.".into(),
            _ if self.opts.backend == Backend::Umu => {
                "Run the launcher and game in one UMU session.".into()
            }
            _ => "Direct Proton compatibility fallback.".into(),
        };
        label(
            &p,
            at(x, y + 4.),
            &description,
            if w < 760. { 14. } else { 16. },
            Color32::from_gray(202),
            false,
        );
        if control(
            ui,
            rect(x, y + 36., 222., 49.),
            "start",
            if issue.is_some() {
                "Review settings"
            } else {
                btn
            },
            "play",
            true,
            !busy,
        ) {
            if issue.is_some() {
                self.settings = Some(self.opts.clone())
            } else {
                self.start(ui.ctx(), needs_runtime)
            }
        }
        let top = hero.bottom() - origin.y + 26.;
        label(&p, at(margin, top + 9.), "Session setup", 18., WHITE, true);
        let row = ((h - top - 96.) / 3.).clamp(57., 85.);
        let card = rect(margin, top + 34., w - 2. * margin, row * 3.);
        p.rect(
            card,
            12,
            CARD,
            Stroke::new(1.0_f32, EDGE),
            StrokeKind::Inside,
        );
        let launcher = self
            .opts
            .launcher
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        for (i, (glyph, title, detail)) in [
            (
                "file",
                "Launcher",
                if launcher.is_empty() {
                    "Choose in Settings"
                } else {
                    launcher.as_ref()
                },
            ),
            (
                "game",
                "Game",
                if self.opts.game.is_file() {
                    "Overwatch.exe"
                } else {
                    "Optional"
                },
            ),
            ("mouse", "Mouse compatibility", "Launcher only"),
        ]
        .iter()
        .enumerate()
        {
            let cy = top + 34. + (i as f32 + 0.5) * row;
            if i > 0 {
                p.line_segment(
                    [
                        at(margin + 18., cy - row / 2.),
                        at(w - margin - 18., cy - row / 2.),
                    ],
                    Stroke::new(1.0_f32, EDGE),
                );
            }
            let o = at(margin + 36., cy);
            p.rect_filled(
                Rect::from_center_size(o, vec2(36., 36.)),
                8,
                Color32::from_rgb(37, 39, 47),
            );
            icon(&p, o, glyph, Color32::from_gray(214));
            label(&p, at(margin + 69., cy), title, 14.5, WHITE, true);
            let offset = if w > 760. { 292. } else { 225. };
            label(&p, at(margin + offset, cy), detail, 14., DIM, false);
            if i == 1 {
                let copied = self.copied.is_some_and(|t| t.elapsed().as_secs_f32() < 2.);
                if control(
                    ui,
                    rect(w - margin - 158., cy - 17., 138., 34.),
                    "copy",
                    if copied { "Copied" } else { "Copy path" },
                    if copied { "check" } else { "copy" },
                    false,
                    self.opts.game.is_file(),
                ) {
                    ui.ctx().copy_text(self.opts.game_path());
                    self.copied = Some(Instant::now());
                    ui.ctx().request_repaint_after(Duration::from_secs(2));
                }
            } else if i == 2 {
                if issue.is_none() && !needs_runtime {
                    icon(&p, at(w - margin - 98., cy), "check", GOOD);
                    label(&p, at(w - margin - 82., cy), "Enabled", 14., GOOD, true);
                } else {
                    label(
                        &p,
                        at(w - margin - 93., cy),
                        "Setup needed",
                        12.,
                        GOLD,
                        false,
                    );
                }
            } else {
                p.text(
                    at(w - margin - 22., cy),
                    Align2::RIGHT_CENTER,
                    if needs_runtime {
                        "Proton missing"
                    } else {
                        "GE-Proton 11-19"
                    },
                    FontId::proportional(14.),
                    DIM,
                );
            }
        }
        let tip=error.as_deref().unwrap_or(if self.opts.game.is_file(){"If the launcher asks for the game, copy its path here and paste it into the file picker."}else{"Choose your game in the Windows launcher after you sign in."});
        let area = rect(margin + 1., top + 43. + row * 3., w - 2. * margin - 2., 49.);
        ui.put(
            area,
            Label::new(RichText::new(tip).size(14.).color(if error.is_some() {
                GOLD
            } else {
                DIM
            }))
            .wrap(),
        );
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
        let modal=Modal::new(Id::new("settings")).show(ctx,|ui|{
            ui.set_width(514.);
            ui.spacing_mut().item_spacing.y=9.;
            ui.heading("Session settings");
            ui.label("Choose the original launcher. Proton can be installed automatically.");
            for field in [Field::Launcher,Field::Proton,Field::Game]{
                ui.add_space(2.);
                let title=if field==Field::Game{"Overwatch.exe  (optional, for Copy path)"}else{field.name()};
                ui.label(RichText::new(title).color(WHITE).strong());
                ui.horizontal(|ui|{
                    let path=field.path(draft);
                    let mut s=path.to_string_lossy().to_string();
                    if ui.add_sized([404.,35.],TextEdit::singleline(&mut s).hint_text("Browse or paste the full location")).changed(){
                        *path=s.into();
                        self.message.clear();
                    }
                    if ui.button("Browse…").clicked(){
                        self.picker=Some(Picker::new(field,draft));
                        self.message.clear();
                    }
                });
            }
            ui.separator();
            ui.label(RichText::new("Execution backend").color(WHITE).strong());
            ui.horizontal(|ui| {
                let umu_changed = ui.radio_value(&mut draft.backend, Backend::Umu, "UMU (recommended)").changed();
                let direct_changed = ui.radio_value(&mut draft.backend, Backend::Direct, "Direct Proton (fallback)").changed();
                if umu_changed || direct_changed {
                    self.message.clear();
                }
            });
            if draft.backend == Backend::Umu && !crate::runtime::umu_available() {
                ui.colored_label(GOLD, "umu-run is missing. Install umu-launcher for your distribution.");
            } else if draft.backend == Backend::Direct {
                ui.label("Direct Proton is unsupported upstream. This fallback uses your previous prefix.");
            } else {
                ui.label("UMU manages the Steam Linux Runtime and has its own private prefix.");
            }
            ui.add_space(4.);
            if self.message.is_empty(){
                ui.label("The Steam/Proton field is optional. Launchpad can download the verified x86_64 GE-Proton 11-19 release (599 MB). Steam's files are left unchanged.");
            }else{ui.colored_label(GOLD,&self.message);}
            ui.separator();
            ui.horizontal(|ui|{
                if ui.button("Detect again").clicked(){*draft=Setup::default();self.message.clear()}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.add(Button::new(RichText::new("Save settings").color(BG).strong()).fill(GOLD)).clicked(){
                        let mut error=draft.check().err();
                        if !draft.game.as_os_str().is_empty() && (!draft.game.is_file()||!draft.game.is_absolute()||draft.game.file_name()!=Some("Overwatch.exe".as_ref())) {error=Some("Choose Overwatch.exe or clear the optional game field.".into())}
                        if let Some(msg)=error{self.message=msg}
                        else if let Err(e)=draft.save(){self.message=e.to_string()}
                        else{self.opts=draft.clone();self.status=Status::Done;close=true}
                    }
                    if ui.button("Cancel").clicked(){close=true}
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
