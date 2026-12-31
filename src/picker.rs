// A small built-in picker keeps the portable release independent of KDE/GTK.
use crate::runtime::Setup;
use eframe::egui::*;
use std::{env, fs, path::PathBuf};

#[derive(Copy, Clone, Eq, PartialEq)]
pub enum Field {
    Launcher,
    Game,
    Proton,
}
impl Field {
    pub fn path(self, setup: &mut Setup) -> &mut PathBuf {
        match self {
            Self::Launcher => &mut setup.launcher,
            Self::Game => &mut setup.game,
            Self::Proton => &mut setup.steam,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Launcher => "OpenWatchLauncher.exe",
            Self::Game => "Overwatch.exe",
            Self::Proton => "Steam or GE-Proton 11-19 folder (optional)",
        }
    }
}
pub struct Picker {
    pub field: Field,
    folder: PathBuf,
    home: PathBuf,
    entries: Vec<(String, bool)>,
    error: Option<String>,
    hidden: bool,
}
impl Picker {
    pub fn new(field: Field, draft: &mut Setup) -> Self {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/".into());
        let path = field.path(draft).clone();
        let start = path
            .ancestors()
            .find(|p| p.is_absolute() && p.is_dir())
            .unwrap_or(&home)
            .to_path_buf();
        let mut picker = Self {
            field,
            folder: start,
            home,
            entries: vec![],
            error: None,
            hidden: false,
        };
        picker.reload();
        picker
    }
    fn reload(&mut self) {
        self.entries.clear();
        self.error = None;
        match fs::read_dir(&self.folder) {
            Ok(items) => {
                for item in items.flatten() {
                    let Ok(name) = item.file_name().into_string() else {
                        continue;
                    };
                    if !self.hidden && name.starts_with('.') {
                        continue;
                    }
                    let dir = item.path().is_dir();
                    if dir || (self.field != Field::Proton && name == self.field.name()) {
                        self.entries.push((name, dir));
                    }
                }
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.entries
            .sort_by_key(|(name, dir)| (*dir, name.to_lowercase()));
    }
    pub fn show(&mut self, ctx: &Context, draft: &mut Setup) -> bool {
        let mut visit = None;
        let mut close = false;
        let dialog = Modal::new(Id::new("file-picker")).show(ctx, |ui| {
            ui.set_width(510.);
            ui.heading(format!("Choose {}", self.field.name()));
            ui.add_space(8.);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.folder.parent().is_some(), Button::new("Up"))
                    .clicked()
                {
                    visit = self.folder.parent().map(|p| p.to_owned());
                }
                for (name, path) in [
                    ("Home", self.home.clone()),
                    ("Games", self.home.join("Games")),
                    ("Downloads", self.home.join("Downloads")),
                    ("Drives", "/".into()),
                ] {
                    if path.is_dir() && ui.button(name).clicked() {
                        visit = Some(path);
                    }
                }
            });
            ui.add_space(6.);
            ui.add(Label::new(RichText::new(self.folder.to_string_lossy()).monospace()).truncate())
                .on_hover_text(self.folder.to_string_lossy());
            ui.separator();
            ScrollArea::vertical()
                .id_salt(&self.folder)
                .max_height((ctx.screen_rect().height() - 220.).min(245.))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(e) = &self.error {
                        ui.label(e);
                    } else if self.entries.is_empty() {
                        ui.label("No matching items in this folder.");
                    }
                    for (name, dir) in &self.entries {
                        let text = if *dir {
                            format!("{name}/")
                        } else {
                            name.clone()
                        };
                        if ui
                            .add_sized([480., 28.], Button::new(text).frame(false).truncate())
                            .clicked()
                        {
                            let path = self.folder.join(name);
                            if *dir {
                                visit = Some(path)
                            } else {
                                *self.field.path(draft) = path;
                                close = true;
                            }
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .checkbox(&mut self.hidden, "Show hidden folders")
                    .changed()
                {
                    self.reload();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.field == Field::Proton && ui.button("Use this folder").clicked() {
                        *self.field.path(draft) = self.folder.clone();
                        close = true;
                    }
                    if ui.button("Back").clicked() {
                        close = true;
                    }
                });
            });
        });
        if let Some(folder) = visit {
            self.folder = folder;
            self.reload();
        }
        close || dialog.should_close()
    }
}
