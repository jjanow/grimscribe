//! The Profession tab.

use eframe::egui::Ui;

use super::style::note;
use super::{Change, TabState};
use crate::record::Record;
use crate::rules::GameData;
use crate::save::Save;

/// What is typed or chosen in this tab but not part of the save.
#[derive(Default)]
pub struct State {}

pub fn show(
    ui: &mut Ui,
    _save: &Save,
    _r: &Record<'_>,
    _names: &GameData,
    _state: &mut TabState,
    _changes: &mut Vec<Change>,
) {
    note(ui, "Not built yet.");
}
