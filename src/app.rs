//! The window. Everything it does to files goes through [`crate::session`]; what it asks of the system comes in
//! through [`Env`], so tests can drive it without a display, a game or a network.

mod advanced;
mod equipment;
mod health;
mod inventory;
mod looks;
mod profession;
mod saves;
mod skills;
mod spells;
mod stats;
mod style;
mod updates;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Layout, Margin, RichText, ThemePreference, Ui, Vec2};

use crate::backup::{self, Backup, GameState, SafeWriter};
use crate::document::Document;
use crate::paths::{self, GameFolder, Roots};
use crate::record::{FieldError, RecordMut};
use crate::rules::GameData;
use crate::session::Session;
use crate::transfer::{self, Copied, Place};
use style::{accent, bad, good, main_button, note};
use updates::Updates;

/// What the window needs from the system.
pub struct Env {
    pub roots: Roots,
    pub backup_dir: PathBuf,
    pub writer: SafeWriter,
    pub game: GameWatch,
    /// Whether to look for a new version at the start, if the settings don't say otherwise.
    pub check_updates: bool,
}

impl Env {
    /// The real thing.
    pub fn system() -> Self {
        let backup_dir = backup::default_backup_dir()
            .unwrap_or_else(|| std::env::temp_dir().join("grimscribe").join("backups"));
        Self {
            roots: Roots::system(),
            writer: SafeWriter::new(backup_dir.clone()),
            backup_dir,
            game: GameWatch::default(),
            // Builds straight from cargo don't ask GitHub unless the update itself is being tried.
            check_updates: !cfg!(debug_assertions) || crate::update::fake_version().is_some(),
        }
    }
}

/// Whether the game runs, as last seen. Looking through all programs takes too long for the window's own thread.
#[derive(Clone, Default)]
pub struct GameWatch(Arc<AtomicU8>);

impl GameWatch {
    pub fn set(&self, state: GameState) {
        let number = match state {
            GameState::NotRunning => 0,
            GameState::Running => 1,
            GameState::Unknown => 2,
        };
        self.0.store(number, Ordering::Relaxed);
    }

    pub fn is_running(&self) -> bool {
        self.0.load(Ordering::Relaxed) == 1
    }

    /// Looks again every two seconds for as long as the program runs, and redraws the window on a change.
    pub fn start(&self, ctx: egui::Context) {
        let watch = self.clone();
        std::thread::spawn(move || {
            loop {
                let before = watch.is_running();
                watch.set(backup::game_state());
                if watch.is_running() != before {
                    ctx.request_repaint();
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Stats,
    Skills,
    Spells,
    Profession,
    Health,
    Equipment,
    Inventory,
    Appearance,
    Advanced,
}

type Edit = Box<dyn FnOnce(&mut RecordMut<'_>) -> Result<(), FieldError>>;
type FileEdit = Box<dyn FnOnce(&mut Document, usize, &GameData) -> Result<(), String>>;
type PartyEdit = Box<dyn Fn(&mut RecordMut<'_>) -> Result<(), FieldError>>;

/// What a tab wants done. Tabs only read the save; the changes are made after they are drawn.
enum Change {
    Edit(Edit),
    /// The same edit for everybody in the party.
    Party(PartyEdit),
    Gold(i32),
    /// Something beyond one record, given the character's place.
    File(FileEdit),
    /// Input that wasn't taken, as a message.
    Refused(String),
}

impl Change {
    fn edit(f: impl FnOnce(&mut RecordMut<'_>) -> Result<(), FieldError> + 'static) -> Self {
        Self::Edit(Box::new(f))
    }

    fn file(
        f: impl FnOnce(&mut Document, usize, &GameData) -> Result<(), String> + 'static,
    ) -> Self {
        Self::File(Box::new(f))
    }

    /// An edit that can't fail.
    fn set(f: impl FnOnce(&mut RecordMut<'_>) + 'static) -> Self {
        Self::edit(move |r| {
            f(r);
            Ok(())
        })
    }
}

/// What is typed or chosen in the tabs but not part of the save.
struct TabState {
    name: String,
    level: u8,
    raise_to: i8,
    new_skill: usize,
    new_base: i8,
    find: String,
    spells: spells::State,
    profession: profession::State,
    equipment: equipment::State,
    inventory: inventory::State,
    looks: looks::State,
}

/// Something that would drop unsaved changes, waiting for a yes.
#[derive(Clone)]
enum Pending {
    Open(PathBuf),
    Folder(usize),
    Restore(Backup),
    Close,
}

struct Status {
    text: String,
    error: bool,
    at: Instant,
}

pub struct App {
    env: Env,
    folders: Vec<GameFolder>,
    folder: usize,
    names: GameData,
    slots: Vec<saves::Slot>,
    looked: Instant,
    session: Option<Session>,
    /// The open file was changed by another program while there are unsaved changes.
    outdated: bool,
    /// The chosen character's place in the party.
    who: usize,
    tab: Tab,
    state: TabState,
    /// A character to put into this file or another one.
    copied: Option<Copied>,
    /// Whether worn items come along.
    copy_items: bool,
    /// The list of backups, while its window is open.
    backups: Option<Vec<saves::BackupRow>>,
    pending: Option<Pending>,
    closing: bool,
    status: Option<Status>,
    theme: ThemePreference,
    updates: Updates,
}

impl App {
    pub fn new(ctx: &egui::Context, env: Env) -> Self {
        style::set_up(ctx);
        let text = |key| paths::setting(&env.roots, key);
        let theme = match text("theme").as_ref().and_then(|v| v.as_str()) {
            Some("dark") => ThemePreference::Dark,
            Some("light") => ThemePreference::Light,
            _ => ThemePreference::System,
        };
        ctx.set_theme(theme);
        let at_start = text("check_updates")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let mut updates = Updates::new(at_start);
        if at_start && env.check_updates {
            updates.check(ctx, false);
        }

        let mut folders = paths::find_installs(&env.roots);
        let mut folder = 0;
        if let Some(chosen) = paths::remembered_folder(&env.roots)
            .and_then(|dir| paths::open_folder(&env.roots, &dir).ok())
        {
            folder = saves::place_of(&mut folders, chosen);
        }
        let mut app = Self {
            env,
            folders,
            folder,
            names: GameData::none(),
            slots: Vec::new(),
            looked: Instant::now(),
            session: None,
            outdated: false,
            who: 0,
            tab: Tab::Stats,
            state: TabState {
                name: String::new(),
                level: 1,
                raise_to: 50,
                new_skill: 0,
                new_base: 1,
                find: String::new(),
                spells: Default::default(),
                profession: Default::default(),
                equipment: Default::default(),
                inventory: Default::default(),
                looks: Default::default(),
            },
            copied: None,
            copy_items: true,
            backups: None,
            pending: None,
            closing: false,
            status: None,
            theme,
            updates,
        };
        app.load_folder();
        app
    }

    fn say(&mut self, text: impl Into<String>) {
        self.set_status(text.into(), false);
    }

    fn fail(&mut self, text: impl Into<String>) {
        self.set_status(text.into(), true);
    }

    fn set_status(&mut self, text: String, error: bool) {
        self.status = Some(Status {
            text,
            error,
            at: Instant::now(),
        });
    }

    fn is_dirty(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_dirty)
    }

    /// Does it at once, or asks first if changes would be lost.
    fn request(&mut self, ctx: &egui::Context, what: Pending) {
        if self.is_dirty() {
            self.pending = Some(what);
        } else {
            self.go(ctx, what);
        }
    }

    fn go(&mut self, ctx: &egui::Context, what: Pending) {
        self.pending = None;
        match what {
            Pending::Open(path) => self.open(&path),
            Pending::Folder(folder) => {
                self.folder = folder;
                self.session = None;
                self.backups = None;
                self.load_folder();
                self.remember_folder();
            }
            Pending::Restore(backup) => self.restore(&backup),
            Pending::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn open(&mut self, path: &std::path::Path) {
        match Session::open(path) {
            Ok(session) => {
                let problem = session.save().problem();
                self.session = Some(session);
                self.outdated = false;
                self.backups = None;
                self.choose(self.who);
                let name = saves::file_name(path);
                match problem {
                    Some(why) => self.fail(format!("{name} can only be looked at. {why}")),
                    None => self.say(format!("Opened {name}.")),
                }
            }
            Err(why) => self.fail(why),
        }
    }

    /// Chooses the character at this place, or the first one if nobody is there.
    fn choose(&mut self, who: usize) {
        let Some(session) = &self.session else { return };
        let file = session.save();
        let there = |&n: &usize| file.character(n).is_some();
        let Some(who) = std::iter::once(who).chain(0..file.places()).find(there) else {
            return;
        };
        self.who = who;
        self.state.profession = Default::default();
        self.state.equipment = Default::default();
        self.state.looks.forget_choice();
        if let Some(r) = session.save().character(who) {
            self.state.name = r.name();
            self.state.level = r.level().saturating_add(1);
        }
    }

    fn write(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        match session.write(&self.env.writer) {
            Ok(written) => {
                self.refresh();
                self.refresh_backups();
                self.say(format!(
                    "Saved. The old file is in {}.",
                    written.backup.display()
                ));
            }
            Err(why) => self.fail(why),
        }
    }

    fn revert(&mut self) {
        if let Some(session) = &mut self.session {
            if self.outdated {
                // The state that was opened is gone from the disk; show what is there now.
                let path = session.path().to_owned();
                return self.open(&path);
            }
            session.revert();
            self.choose(self.who);
            self.say("Changes dropped.");
        }
    }

    fn apply(&mut self, changes: Vec<Change>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let mut refused = None;
        for change in changes {
            let done = match change {
                Change::Gold(gold) => (session.save_mut().as_save_mut())
                    .and_then(|save| save.set_gold(gold))
                    .map_err(|e| e.to_string()),
                Change::File(edit) => edit(session.save_mut(), self.who, &self.names),
                Change::Refused(why) => Err(why),
                Change::Party(edit) => (0..session.save().places()).try_for_each(|n| {
                    if session.save().character(n).is_none() {
                        return Ok(());
                    }
                    let mut r = session
                        .save_mut()
                        .character_mut(n)
                        .map_err(|e| e.to_string())?;
                    edit(&mut r).map_err(|e| e.to_string())
                }),
                Change::Edit(edit) => match session.save_mut().character_mut(self.who) {
                    Ok(mut r) => edit(&mut r).map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                },
            };
            if let Err(why) = done {
                refused = Some(why);
            }
        }
        if let Some(why) = refused {
            self.fail(why);
        }
    }

    // Parts of the window

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let color = accent(ui);
            ui.label(RichText::new("Grimscribe").size(20.0).strong().color(color));
            ui.label(RichText::new("character editor for Grimoire").weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(on) = self.updates.menu(ui) {
                    self.store("check_updates", on.into());
                }
                let before = self.theme;
                let text = |theme| match theme {
                    ThemePreference::Dark => "Dark",
                    ThemePreference::Light => "Light",
                    ThemePreference::System => "Match system",
                };
                let combo = egui::ComboBox::from_id_salt("theme")
                    .selected_text(text(before))
                    .show_ui(ui, |ui| {
                        for theme in [
                            ThemePreference::System,
                            ThemePreference::Dark,
                            ThemePreference::Light,
                        ] {
                            ui.selectable_value(&mut self.theme, theme, text(theme));
                        }
                    });
                style::named(ui, &combo.response, "Theme");
                if self.theme != before {
                    ui.ctx().set_theme(self.theme);
                    let name = match self.theme {
                        ThemePreference::Dark => "dark",
                        ThemePreference::Light => "light",
                        ThemePreference::System => "system",
                    };
                    self.store("theme", name.into());
                }
            });
        });
    }

    fn store(&mut self, key: &str, value: serde_json::Value) {
        if let Err(e) = paths::store_setting(&self.env.roots, key, value) {
            self.fail(format!("The setting couldn't be stored: {e}"));
        }
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        let running = self.env.game.is_running();
        let dirty = self.is_dirty();
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = main_button(ui, dirty && !running, "Save changes");
                if running {
                    save.on_disabled_hover_text("Close the game first.");
                } else if save.clicked() {
                    self.write();
                }
                if ui.add_enabled(dirty, egui::Button::new("Revert")).clicked() {
                    self.revert();
                }
                let open = self.session.is_some();
                if ui
                    .add_enabled(open, egui::Button::new("Backups"))
                    .on_hover_text("Every state this save had before you changed it here")
                    .clicked()
                {
                    self.backups = Some(Vec::new());
                    self.refresh_backups();
                }
                if dirty {
                    ui.label(RichText::new("Unsaved changes").color(accent(ui)));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (text, color) = match &self.status {
                        _ if running => (
                            "Grimoire is running. Close the game before saving here.",
                            bad(ui),
                        ),
                        Some(s) if s.error => (s.text.as_str(), bad(ui)),
                        Some(s) => (s.text.as_str(), good(ui)),
                        None => (
                            "Close the game before saving. Every save makes a backup first.",
                            ui.visuals().weak_text_color(),
                        ),
                    };
                    ui.add(egui::Label::new(RichText::new(text).color(color)).truncate())
                        .on_hover_text(text);
                });
            });
        });
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            let title = if self.folders.is_empty() {
                "Grimoire wasn't found"
            } else {
                "Pick a save on the left"
            };
            ui.label(RichText::new(title).size(22.0).strong());
            ui.add_space(8.0);
            if self.folders.is_empty() {
                ui.label("Choose the game's folder: the one with Grimoire.exe and your saves, 001.SVG to 012.SVG.");
            } else {
                ui.label("Close the game before you save changes here, and load the save afterwards.");
            }
            if !self.folders.is_empty()
                && let Some(why) = self.names.problem()
            {
                ui.add_space(12.0);
                note(
                    ui,
                    format!("Names and game rules are missing, so there are numbers instead: {why}."),
                );
            }
        });
    }

    fn editor(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        let save = session.save();
        let mut chosen = None;
        let mut reload = false;
        if self.outdated {
            ui.horizontal(|ui| {
                let text =
                    "This save was written again, probably by the game, since you opened it.";
                ui.label(RichText::new(text).color(bad(ui)));
                reload = ui.button("Reload").clicked();
            });
        }
        let path = session.path().to_owned();
        ui.horizontal_wrapped(|ui| {
            for (n, r) in save.characters() {
                let class = self.names.class_label(r.class().into());
                let mut text = format!("{}\n{class} {}", r.name(), r.level());
                if r.is_recruited() {
                    text += " · NPC";
                }
                if !r.is_alive() {
                    text += " · dead";
                }
                let button = egui::Button::selectable(n == self.who, text)
                    .min_size(Vec2::new(120.0, 44.0))
                    .frame_when_inactive(true);
                if ui.add(button).clicked() {
                    chosen = Some(n);
                }
            }
        });
        if let Some(why) = save.problem() {
            ui.label(RichText::new(format!("Read only. {why}")).color(bad(ui)));
            note(ui, "A backup can still be put back over it.");
        }
        let copying = copy_bar(
            ui,
            save,
            self.who,
            self.copied.as_ref(),
            &mut self.copy_items,
        );
        ui.add_space(4.0);
        // Wrapped, or the last tabs are out of reach in a small window.
        ui.horizontal_wrapped(|ui| {
            for (tab, name) in [
                (Tab::Stats, "Stats"),
                (Tab::Skills, "Skills"),
                (Tab::Spells, "Spells"),
                (Tab::Profession, "Profession"),
                (Tab::Health, "Health"),
                (Tab::Equipment, "Equipment"),
                (Tab::Inventory, "Inventory"),
                (Tab::Appearance, "Appearance"),
                (Tab::Advanced, "Advanced"),
            ] {
                // The Library has no party.
                if tab != Tab::Inventory || !save.is_library() {
                    ui.selectable_value(&mut self.tab, tab, name);
                }
            }
        });
        ui.separator();
        let mut changes = Vec::new();
        if save.is_library() && self.tab == Tab::Inventory {
            self.tab = Tab::Stats;
        }
        match save.character(self.who) {
            None => note(ui, "There is nobody here."),
            Some(r) => {
                let show = match self.tab {
                    Tab::Stats => stats::show,
                    Tab::Skills => skills::show,
                    Tab::Spells => spells::show,
                    Tab::Profession => profession::show,
                    Tab::Health => health::show,
                    Tab::Equipment => equipment::show,
                    Tab::Inventory => inventory::show,
                    Tab::Appearance => looks::show,
                    Tab::Advanced => advanced::show,
                };
                egui::ScrollArea::vertical()
                    .id_salt((self.who, self.tab as u8))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        show(ui, save, &r, &self.names, &mut self.state, &mut changes);
                    });
            }
        }
        self.apply(changes);
        if let Some(what) = copying {
            self.copy_or_paste(what);
        }
        if let Some(who) = chosen {
            self.choose(who);
        }
        if reload {
            self.request(ui.ctx(), Pending::Open(path));
        }
    }

    fn copy_or_paste(&mut self, what: Copying) {
        let Some(session) = &mut self.session else {
            return;
        };
        let place = match what {
            Copying::Copy => {
                let Some(r) = session.save().character(self.who) else {
                    return;
                };
                match transfer::copy(&r) {
                    Ok(copied) => {
                        let name = copied.name.clone();
                        self.copied = Some(copied);
                        self.say(format!(
                            "{name} is copied. Open another save or the Library to put a copy there."
                        ));
                    }
                    Err(why) => self.fail(why),
                }
                return;
            }
            Copying::Add => Place::New,
            Copying::Replace => Place::Over(self.who),
        };
        let Some(copied) = &self.copied else { return };
        let name = copied.name.clone();
        let tables = self.names.tables();
        match transfer::paste(session.save_mut(), copied, place, self.copy_items, tables) {
            Ok(who) => {
                self.choose(who);
                self.say(format!("{name} is here now. Save changes to keep it."));
            }
            Err(why) => self.fail(why),
        }
    }

    fn pending_dialog(&mut self, ctx: &egui::Context) {
        let Some(what) = self.pending.clone() else {
            return;
        };
        let (question, yes) = match &what {
            Pending::Open(_) => (
                "Open the other file and lose them?",
                "Drop changes and open",
            ),
            Pending::Folder(_) => (
                "Go to the other folder and lose them?",
                "Drop changes and go",
            ),
            Pending::Restore(_) => (
                "Put the backup back and lose them?",
                "Drop changes and restore",
            ),
            Pending::Close => ("Close Grimscribe and lose them?", "Drop changes and close"),
        };
        let mut answer = None;
        egui::Window::new("Unsaved changes")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("You have unsaved changes. {question}"));
                ui.horizontal(|ui| {
                    if ui.button(yes).clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Keep editing").clicked() {
                        answer = Some(false);
                    }
                });
            });
        if let Some(yes) = answer {
            self.pending = None;
            if yes {
                self.go(ctx, what);
            }
        }
    }

    /// One frame of the whole window.
    pub fn show(&mut self, ui: &mut Ui) {
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if ui.input(|i| i.viewport().close_requested()) {
            let stay = egui::ViewportCommand::CancelClose;
            if self.updates.is_installing() {
                // Stopping between its two renames would leave no program to start.
                ui.ctx().send_viewport_cmd(stay);
                self.closing = false;
                self.say("An update is being installed. Close the window when it is done.");
            } else if self.is_dirty() && !self.closing {
                ui.ctx().send_viewport_cmd(stay);
                self.pending = Some(Pending::Close);
            }
        }
        let done = |s: &Status| !s.error && s.at.elapsed() > Duration::from_secs(15);
        if self.status.as_ref().is_some_and(done) {
            self.status = None;
        }
        self.look_again();
        let dirty = self.is_dirty();
        if let Some(text) = self.updates.poll(dirty) {
            self.say(text);
        }

        let bar = |ui: &Ui, y| {
            egui::Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(14, y))
        };
        egui::Panel::top("top")
            .frame(bar(ui, 10))
            .show(ui, |ui| self.top_bar(ui));
        if self.updates.has_banner() {
            egui::Panel::top("update")
                .frame(bar(ui, 8))
                .show(ui, |ui| self.updates.banner(ui, dirty));
        }
        egui::Panel::bottom("bottom")
            .frame(bar(ui, 10))
            .show(ui, |ui| self.bottom_bar(ui));
        egui::Panel::left("saves")
            .resizable(true)
            .default_size(300.0)
            .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(Margin::same(12)))
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(Margin::same(14)))
            .show(ui, |ui| {
                if self.session.is_some() {
                    self.editor(ui);
                } else {
                    self.welcome(ui);
                }
            });
        self.backups_window(ui.ctx());
        self.pending_dialog(ui.ctx());
    }
}

/// What the copy bar was asked to do.
#[derive(Clone, Copy)]
enum Copying {
    Copy,
    Add,
    Replace,
}

/// Copying a character, within a file or into another one.
fn copy_bar(
    ui: &mut Ui,
    file: &Document,
    who: usize,
    copied: Option<&Copied>,
    with_items: &mut bool,
) -> Option<Copying> {
    let r = file.character(who);
    let on = !file.is_read_only();
    let mut what = None;
    ui.horizontal_wrapped(|ui| {
        let npc = r.is_some_and(|r| r.is_recruited() || r.npc_number() != 0);
        let copy = ui
            .add_enabled(r.is_some() && !npc, egui::Button::new("Copy character"))
            .on_hover_text("To put a copy into another save or the Library")
            .on_disabled_hover_text("A recruited character can't be copied.");
        if copy.clicked() {
            what = Some(Copying::Copy);
        }
        let Some(copied) = copied else { return };
        let add = egui::Button::new(format!("Add {} here", copied.name));
        if ui.add_enabled(on, add).clicked() {
            what = Some(Copying::Add);
        }
        if let Some(r) = r {
            let text = format!("Replace {} with {}", r.name(), copied.name);
            let hint = if file.is_library() {
                "What the old character wears is gone."
            } else {
                "What the old character wears goes to the party's items."
            };
            if ui
                .add_enabled(on && !npc, egui::Button::new(text))
                .on_hover_text(hint)
                .clicked()
            {
                what = Some(Copying::Replace);
            }
        }
        ui.checkbox(with_items, "With worn items")
            .on_hover_text("Items a quest needs are never copied.");
    });
    what
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests;
