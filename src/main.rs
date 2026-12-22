//! Grimscribe: character editor for Grimoire: Heralds of the Winged Exemplar.
//!
//! Only the empty window exists so far; PLAN.md lists what comes next.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

struct App;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.centered_and_justified(|ui| ui.label("Grimscribe: nothing to edit yet."));
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "Grimscribe",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(App))),
    )
}
