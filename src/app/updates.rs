//! The version menu and the banner that offers an update.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::{self, Align, Layout, RichText, Ui};

use super::style::{accent, bad, good, main_button};
use crate::update::{self, Release};

#[derive(Clone)]
enum State {
    Idle,
    Checking,
    /// A check the player asked for found nothing newer.
    UpToDate,
    Available(Release),
    Installing(Release),
    /// What to start, and its version.
    Installed(PathBuf, String),
    Failed(String),
}

pub struct Updates {
    /// Shared with the thread that checks or installs.
    state: Arc<Mutex<State>>,
    dismissed: bool,
    at_start: bool,
}

impl Updates {
    pub fn new(at_start: bool) -> Self {
        Self {
            state: Arc::new(Mutex::new(State::Idle)),
            dismissed: false,
            at_start,
        }
    }

    fn state(&self) -> State {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }

    /// Runs `work` beside the window and takes its result as the new state.
    fn run(&self, ctx: &egui::Context, work: impl FnOnce() -> State + Send + 'static) {
        let (state, ctx) = (self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let next = work();
            *state.lock().unwrap_or_else(PoisonError::into_inner) = next;
            ctx.request_repaint();
        });
    }

    /// `asked`: by the player. The check at the start says nothing when it fails, such as without a network.
    pub fn check(&mut self, ctx: &egui::Context, asked: bool) {
        if matches!(
            self.state(),
            State::Checking | State::Installing(_) | State::Installed(..)
        ) {
            return;
        }
        self.dismissed = false;
        self.set(State::Checking);
        self.run(ctx, move || {
            match update::check(&update::current_version()) {
                Ok(Some(release)) => State::Available(release),
                Ok(None) if asked => State::UpToDate,
                Err(why) if asked => State::Failed(why),
                _ => State::Idle,
            }
        });
    }

    fn install(&self, ctx: &egui::Context, release: Release) {
        let target = match update::install_target() {
            Ok(target) => target,
            Err(why) => return self.set(State::Failed(why)),
        };
        self.set(State::Installing(release.clone()));
        self.run(ctx, move || match update::install(&release, &target) {
            Ok(start) => State::Installed(start, release.version),
            Err(why) => State::Failed(why),
        });
    }

    /// Called every frame. Restarts into an installed update once nothing unsaved would be lost, and gives a message
    /// if there is one.
    pub fn poll(&mut self, dirty: bool) -> Option<String> {
        match self.state() {
            State::UpToDate => {
                self.set(State::Idle);
                let version = update::current_version();
                Some(format!("You have the latest version, {version}."))
            }
            State::Installed(start, _) if !dirty => {
                match update::relaunch(&start) {
                    Ok(()) => std::process::exit(0),
                    Err(why) => self.set(State::Failed(why)),
                }
                None
            }
            _ => None,
        }
    }

    pub fn is_installing(&self) -> bool {
        matches!(self.state(), State::Installing(_))
    }

    pub fn has_banner(&self) -> bool {
        match self.state() {
            State::Available(_) | State::Failed(_) => !self.dismissed,
            State::Installing(_) | State::Installed(..) => true,
            _ => false,
        }
    }

    pub fn banner(&mut self, ui: &mut Ui, dirty: bool) {
        ui.horizontal(|ui| match self.state() {
            State::Available(release) => {
                let text = format!("Grimscribe {} is available", release.version);
                ui.label(RichText::new(text).strong().color(accent(ui)));
                ui.label(RichText::new(format!("(you have {})", update::current_version())).weak());
                ui.hyperlink_to("What's new", &release.page_url);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Later").clicked() {
                        self.dismissed = true;
                    }
                    if main_button(ui, !dirty, "Update and restart")
                        .on_disabled_hover_text("Save or revert your changes first.")
                        .clicked()
                    {
                        self.install(ui.ctx(), release);
                    }
                });
            }
            State::Installing(release) => {
                ui.spinner();
                ui.label(format!(
                    "Downloading and installing Grimscribe {}…",
                    release.version
                ));
            }
            State::Installed(_, version) => {
                let text = format!("Grimscribe {version} is installed.");
                ui.label(RichText::new(text).strong().color(good(ui)));
                ui.label("It starts once your changes are saved or reverted.");
            }
            State::Failed(why) => {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Dismiss").clicked() {
                        self.dismissed = true;
                    }
                    ui.hyperlink_to("Releases page", update::RELEASES_URL);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let text = RichText::new(format!("Update failed: {why}")).color(bad(ui));
                        ui.add(egui::Label::new(text).truncate())
                            .on_hover_text(&why);
                    });
                });
            }
            _ => {}
        });
    }

    /// Gives the new setting if the check at the start was turned on or off.
    pub fn menu(&mut self, ui: &mut Ui) -> Option<bool> {
        let version = update::current_version();
        let mut changed = None;
        ui.menu_button(format!("v{version}"), |ui| {
            let checking = matches!(self.state(), State::Checking);
            if ui
                .add_enabled(!checking, egui::Button::new("Check for updates now"))
                .clicked()
            {
                self.check(ui.ctx(), true);
                ui.close();
            }
            if ui
                .checkbox(&mut self.at_start, "Check for updates at the start")
                .changed()
            {
                changed = Some(self.at_start);
            }
            ui.hyperlink_to("Releases page", update::RELEASES_URL);
        })
        .response
        .on_hover_text("Version and updates");
        changed
    }
}
