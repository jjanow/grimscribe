//! Grimscribe: character editor for Grimoire: Heralds of the Winged Exemplar.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::ViewportBuilder;
use grimscribe::app::{App, Env};
use grimscribe::update;

fn main() -> eframe::Result {
    update::cleanup_leftovers();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Grimscribe")
            .with_app_id("grimscribe")
            .with_inner_size([1180.0, 800.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Grimscribe",
        options,
        Box::new(|cc| {
            let env = Env::system();
            env.game.start(cc.egui_ctx.clone());
            Ok(Box::new(App::new(&cc.egui_ctx, env)))
        }),
    )
}
