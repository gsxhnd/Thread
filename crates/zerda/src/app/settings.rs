//! Preferences of the whole application: applying them, storing them and the settings window.

use super::Workspace;
use cpui::{Appearance as Mode, Options, Ui, Window};
use zerda_model::Draft;
use zerda_settings::{Accent, Appearance, Density, Palette};
use zerda_store as store;

/// What the themes of the windows were last built from.
pub(super) type Applied = (Appearance, Palette, Accent, Density, u32, u32, bool);

/// The window the settings open in, apart from the main one.
pub fn settings_window() -> Window {
    Window::named("settings")
}

fn mode(appearance: Appearance) -> Mode {
    match appearance {
        Appearance::System => Mode::System,
        Appearance::Light => Mode::Light,
        Appearance::Dark => Mode::Dark,
    }
}

impl Workspace {
    /// Applies the preferences to every window and stores them once they change. Windows share
    /// their themes, so a change made in the settings window reaches the main one at once.
    pub fn apply_settings(&mut self, ui: &mut Ui<'_>) {
        let settings = &self.settings;
        let applied = (
            settings.appearance,
            settings.palette,
            settings.accent,
            settings.density,
            settings.font_size,
            settings.radius,
            settings.motion,
        );
        if self.applied != Some(applied) {
            self.applied = Some(applied);
            ui.set_themes(crate::ui::light(settings), crate::ui::dark(settings));
            ui.set_appearance(mode(settings.appearance));
        }
        if self.settings == self.saved_settings {
            return;
        }
        let settings = self.settings.clone().sanitized();
        self.settings = settings.clone();
        self.saved_settings = settings.clone();
        if !self.capture.active() {
            self.capture.proxy.port = settings.proxy_port;
        }
        self.refresh_blank();
        self.filter_saved();
        match store::save_settings(&self.settings_path, &settings) {
            Ok(()) => {}
            Err(e) => {
                ui.toast(format_args!("无法保存设置：{e}")).danger();
            }
        }
    }

    /// Opens the settings window, or brings it to the front when it is already open.
    pub fn open_settings(&mut self, ui: &mut Ui<'_>) {
        let options = Options::new("Zerda · 设置")
            .size(980, 680)
            .min_size(780, 540)
            .decorations(false)
            .transparent(self.settings.window_corners)
            .parent(Window::MAIN);
        ui.open_window(
            settings_window(),
            crate::ui::with_fonts(options, &self.settings),
        );
    }

    /// The values a request starts with when nothing else is known about it.
    pub fn refresh_blank(&mut self) {
        self.blank = Draft {
            timeout: self.settings.default_timeout,
            follow_redirects: self.settings.follow_redirects,
            ..Draft::default()
        };
    }

    pub fn history_limit(&self) -> usize {
        self.settings.history_limit as usize
    }
}
