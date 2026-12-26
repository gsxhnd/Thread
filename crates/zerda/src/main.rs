#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod ui;

use cpui::{Bitmap, Options};
use zerda_settings::{Appearance, Settings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = app::Workspace::new(zerda_store::path())?;
    let options = window_options(&app.settings);
    cpui::run(options, app)?;
    Ok(())
}

fn window_options(settings: &Settings) -> Options {
    let mut options = Options::new("Zerda · 沙狐")
        .decorations(false)
        .resizable(true)
        .size(1220, 800)
        .min_size(760, 560)
        .transparent(settings.window_corners)
        .appearance(match settings.appearance {
            Appearance::System => cpui::Appearance::System,
            Appearance::Light => cpui::Appearance::Light,
            Appearance::Dark => cpui::Appearance::Dark,
        })
        .themes(ui::light(settings), ui::dark(settings));
    if let Ok(icon) = Bitmap::from_png(include_bytes!("../assets/icon.png")) {
        options = options.icon(icon);
    }
    ui::with_fonts(options, settings)
}

#[cfg(test)]
mod tests;
