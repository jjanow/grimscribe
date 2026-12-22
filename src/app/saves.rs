//! The list of saves on the left, folders, and the window with backups.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self, Align, Align2, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2,
};

use super::style::{accent, age, bad, note, section, warning};
use super::{App, Pending};
use crate::backup::Backup;
use crate::paths::{self, GameFolder, SavePlace, SaveSlot};
use crate::record::Record;
use crate::rules::GameData;
use crate::save::{PARTY_SIZE, Save};
use crate::session;

/// One row of the list.
pub enum Slot {
    File {
        file: SaveSlot,
        /// What the save says about itself, or why it can't be opened.
        about: Result<About, String>,
    },
    /// The file is gone, but there are backups of it.
    Lost { number: u8, backups: usize },
}

pub struct About {
    comment: String,
    party: String,
    date: String,
    members: String,
    damaged: bool,
}

pub struct BackupRow {
    backup: Backup,
    about: Result<About, String>,
}

pub fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Where `folder` is in the list, added to it if it is new.
pub fn place_of(folders: &mut Vec<GameFolder>, folder: GameFolder) -> usize {
    match folders.iter().position(|f| f.dir == folder.dir) {
        Some(at) => at,
        None => {
            folders.push(folder);
            folders.len() - 1
        }
    }
}

fn read(path: &Path, names: &GameData) -> Result<About, String> {
    let bytes = crate::backup::open(path).map_err(|e| e.message)?.bytes;
    let save = Save::open(bytes).map_err(|e| e.to_string())?;
    let member = |r: Record<'_>| {
        let class = names.class_label(r.class().into());
        let npc = if r.is_recruited() { ", NPC" } else { "" };
        format!("{} ({class} {}{npc})", r.name(), r.level())
    };
    let members: Vec<String> = (0..PARTY_SIZE)
        .filter_map(|n| save.character(n))
        .filter(|r| !r.is_empty())
        .map(member)
        .collect();
    Ok(About {
        comment: save.comment(),
        party: save.party_name(),
        date: save.date(),
        members: members.join(", "),
        damaged: save.is_read_only(),
    })
}

impl About {
    fn show(&self, ui: &mut Ui) {
        if self.damaged {
            ui.label(RichText::new("Damaged, read only").small().color(bad(ui)));
        }
        let title = [self.comment.as_str(), self.party.as_str()];
        let title: Vec<&str> = title.into_iter().filter(|t| !t.is_empty()).collect();
        ui.label(RichText::new(title.join(" · ")).small());
        note(ui, &self.date);
        note(ui, &self.members);
    }
}

impl App {
    /// Reads the names and the list of saves of the chosen folder. A folder that only holds saves borrows the names
    /// from an install found elsewhere.
    pub(super) fn load_folder(&mut self) {
        let chosen = self.folders.get(self.folder);
        self.names = chosen.map_or_else(GameData::none, GameData::load);
        if self.names.tables().is_none() {
            let other = self
                .folders
                .iter()
                .filter(|f| f.is_install())
                .map(GameData::load);
            if let Some(names) = other.into_iter().find(|names| names.tables().is_some()) {
                self.names = names;
            }
        }
        self.refresh();
    }

    pub(super) fn remember_folder(&mut self) {
        if let Some(folder) = self.folders.get(self.folder)
            && let Err(e) = paths::remember_folder(&self.env.roots, &folder.dir)
        {
            self.fail(format!("The folder will be forgotten at the end: {e}"));
        }
    }

    /// Reads the list of saves again. If the open one was changed by another program, it is opened again, or marked
    /// as outdated while there are unsaved changes.
    pub(super) fn refresh(&mut self) {
        self.read_slots();
        self.outdated = false;
        let Some(session) = self.session.as_ref().filter(|s| s.changed_on_disk()) else {
            return;
        };
        if session.is_dirty() {
            self.outdated = true;
            return;
        }
        let path = session.path().to_owned();
        self.open(&path);
        if self
            .session
            .as_ref()
            .is_some_and(|s| !s.save().is_read_only() && !s.changed_on_disk())
        {
            self.say(format!(
                "{} was written again, so it was reloaded.",
                file_name(&path)
            ));
        }
    }

    fn read_slots(&mut self) {
        self.looked = Instant::now();
        self.slots.clear();
        let Some(folder) = self.folders.get(self.folder) else {
            return;
        };
        match folder.saves() {
            Ok(files) => {
                let lost = session::lost_slots(&self.env.writer, folder);
                self.slots = files
                    .into_iter()
                    .map(|file| Slot::File {
                        about: read(&file.path, &self.names),
                        file,
                    })
                    .chain(
                        lost.into_iter()
                            .map(|(number, backups)| Slot::Lost { number, backups }),
                    )
                    .collect();
            }
            Err(e) => {
                let text = format!("The folder {} can't be read: {e}", folder.dir.display());
                self.fail(text);
            }
        }
    }

    /// Every few seconds: has the game written, added or removed a save?
    pub(super) fn look_again(&mut self) {
        if self.looked.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.looked = Instant::now();
        let Some(Ok(files)) = self.folders.get(self.folder).map(GameFolder::saves) else {
            return;
        };
        let known = self.slots.iter().filter_map(|s| match s {
            Slot::File { file, .. } => Some(file),
            Slot::Lost { .. } => None,
        });
        if !known.eq(files.iter()) {
            self.refresh();
        }
    }

    pub(super) fn refresh_backups(&mut self) {
        if self.backups.is_none() {
            return;
        }
        let Some(session) = &self.session else { return };
        match self.env.writer.list_backups(session.path()) {
            Ok(list) => {
                let row = |backup: Backup| BackupRow {
                    about: read(&backup.path, &self.names),
                    backup,
                };
                self.backups = Some(list.into_iter().map(row).collect());
            }
            Err(e) => self.fail(e.message),
        }
    }

    pub(super) fn restore(&mut self, backup: &Backup) {
        let Some(session) = &mut self.session else {
            return;
        };
        match session.restore(&self.env.writer, backup) {
            Ok(_) => {
                self.choose(self.who);
                self.refresh();
                self.refresh_backups();
                self.say("The backup is back in place. What it replaced is now a backup too.");
            }
            Err(why) => self.fail(why),
        }
    }

    pub(super) fn side_panel(&mut self, ui: &mut Ui) {
        section(ui, "Game folder");
        self.folder_choice(ui);
        ui.add_space(10.0);
        section(ui, "Saves");
        if self.slots.is_empty() {
            note(ui, "No saves here yet. Save in the game first.");
        }
        let open = self.session.as_ref().map(|s| s.path().to_owned());
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for slot in &self.slots {
                    if let Some(path) = row(ui, slot, open.as_deref()) {
                        clicked = Some(path);
                    }
                    ui.add_space(4.0);
                }
            });
        if let Some(path) = clicked.filter(|path| open.as_ref() != Some(path)) {
            self.request(ui.ctx(), Pending::Open(path));
        }
    }

    fn folder_choice(&mut self, ui: &mut Ui) {
        let mut chosen = self.folder;
        if let Some(folder) = self.folders.get(self.folder) {
            if self.folders.len() > 1 {
                let combo = egui::ComboBox::from_id_salt("folder")
                    .width(ui.available_width())
                    .selected_text(&folder.source)
                    .show_ui(ui, |ui| {
                        for (n, f) in self.folders.iter().enumerate() {
                            ui.selectable_value(&mut chosen, n, &f.source)
                                .on_hover_text(f.dir.display().to_string());
                        }
                    });
                super::style::named(ui, &combo.response, "Game folder");
            } else {
                ui.label(&folder.source);
            }
            note(ui, folder.dir.display().to_string());
        } else {
            warning(ui, "Grimoire wasn't found.");
        }
        if chosen != self.folder {
            self.request(ui.ctx(), Pending::Folder(chosen));
        }
        ui.horizontal(|ui| {
            if ui
                .button("Choose folder…")
                .on_hover_text("The folder with Grimoire.exe and the saves")
                .clicked()
                && let Some(dir) = rfd::FileDialog::new()
                    .set_title("Grimoire's folder")
                    .pick_folder()
            {
                self.choose_folder(ui.ctx(), &dir);
            }
            if ui
                .button("Rescan")
                .on_hover_text("Read the list of saves again")
                .clicked()
            {
                self.refresh();
            }
        });
    }

    pub(super) fn choose_folder(&mut self, ctx: &egui::Context, dir: &Path) {
        match paths::open_folder(&self.env.roots, dir) {
            Ok(folder) => {
                let at = place_of(&mut self.folders, folder);
                self.request(ctx, Pending::Folder(at));
            }
            Err(why) => self.fail(why),
        }
    }

    pub(super) fn backups_window(&mut self, ctx: &egui::Context) {
        let (Some(rows), Some(session)) = (&self.backups, &self.session) else {
            return;
        };
        let mut open = true;
        let mut wanted = None;
        let running = self.env.game.is_running();
        egui::Window::new(format!("Backups of {}", file_name(session.path())))
            .open(&mut open)
            .collapsible(false)
            .default_size([520.0, 420.0])
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                note(
                    ui,
                    format!(
                        "Made before every write, newest first, and never deleted by Grimscribe. They are in {}.",
                        self.env.backup_dir.display()
                    ),
                );
                if rows.is_empty() {
                    ui.label("None yet. The first one is made when you save.");
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for row in rows {
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(380.0);
                                ui.label(RichText::new(age(row.backup.taken)).strong())
                                    .on_hover_text(file_name(&row.backup.path));
                                match &row.about {
                                    Ok(about) => about.show(ui),
                                    Err(why) => note(ui, why),
                                }
                            });
                            let good = row.about.as_ref().is_ok_and(|a| !a.damaged);
                            let button = egui::Button::new("Restore");
                            if ui.add_enabled(good && !running, button).clicked() {
                                wanted = Some(row.backup.clone());
                            }
                        });
                    }
                });
            });
        if !open {
            self.backups = None;
        }
        if let Some(backup) = wanted {
            self.request(ctx, Pending::Restore(backup));
        }
    }
}

/// Draws a row and gives the file to open if it was clicked.
fn row(ui: &mut Ui, slot: &Slot, open: Option<&Path>) -> Option<PathBuf> {
    let (number, path) = match slot {
        Slot::File { file, .. } => (file.number, Some(&file.path)),
        Slot::Lost { number, .. } => (*number, None),
    };
    let selected = path.is_some() && path.map(PathBuf::as_path) == open;
    let fill = if selected {
        ui.visuals().selection.bg_fill.gamma_multiply(0.35)
    } else {
        ui.visuals().faint_bg_color
    };
    let edge = if selected {
        Stroke::new(1.5, accent(ui))
    } else {
        Stroke::NONE
    };
    let title = format!("Slot {number}");
    let frame = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .stroke(edge)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Labels that take no clicks, or they would keep them from the row.
            ui.style_mut().interaction.selectable_labels = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(&title).strong());
                if let Slot::File { file, .. } = slot {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        note(ui, file.modified.map(|t: SystemTime| age(t)).unwrap_or_default());
                    });
                }
            });
            match slot {
                Slot::File { file, about } => {
                    match about {
                        Ok(about) => about.show(ui),
                        Err(why) => {
                            ui.label(RichText::new(why).small().color(bad(ui)));
                        }
                    }
                    if file.place == SavePlace::VirtualStore {
                        note(ui, "Windows keeps this copy in its VirtualStore folder.");
                    }
                    if !file.duplicates.is_empty() {
                        let names: Vec<String> =
                            file.duplicates.iter().map(|p| file_name(p)).collect();
                        warning(
                            ui,
                            format!(
                                "This is {}. The folder also has {}.",
                                file_name(&file.path),
                                names.join(", ")
                            ),
                        );
                    }
                }
                Slot::Lost { backups, .. } => note(
                    ui,
                    format!(
                        "The save is gone, but {backups} of its backups are left. To put one back, save in this slot in \
                         the game first: Grimscribe never makes a new save."
                    ),
                ),
            }
        });
    let response = frame.response.interact(Sense::click());
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Button);
        node.set_label(title.as_str());
    });
    if path.is_some() && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked().then(|| path.cloned()).flatten()
}
