//! Preferences of the application as a whole, kept beside the default collection.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// Which appearance the windows follow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

/// Where the response pane sits beside the request editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResponsePosition {
    #[default]
    Bottom,
    Right,
}

/// Body text size in logical pixels.
pub const FONT_SIZE: RangeInclusive<u32> = 12..=18;
/// Corner radius of controls in logical pixels; panels and the window scale with it.
pub const RADIUS: RangeInclusive<u32> = 0..=20;
/// Seconds a new request waits for its response.
pub const TIMEOUT: RangeInclusive<u32> = 1..=300;
/// How many exchanges the session history keeps.
pub const HISTORY: RangeInclusive<u32> = 10..=200;
/// Ports the local capture proxy may listen on.
pub const PORT: RangeInclusive<u16> = 1024..=65535;

/// Everything the settings window changes. Unknown fields are ignored and missing ones take
/// their default, so a file written by an older version still loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub font_size: u32,
    /// Corner radius of the interface, in logical pixels.
    pub radius: u32,
    /// Whether the built-in transitions play.
    pub motion: bool,
    /// Whether the windows draw their own rounded corners over a transparent frame. Decided when
    /// a window opens, so changing it applies to windows opened afterwards.
    pub window_corners: bool,
    pub show_examples: bool,
    pub default_timeout: u32,
    pub follow_redirects: bool,
    pub history_limit: u32,
    pub proxy_port: u16,
    /// Where the response pane sits: below the request editor or beside it on the right.
    pub response_position: ResponsePosition,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            font_size: 14,
            radius: 12,
            motion: true,
            window_corners: true,
            show_examples: true,
            default_timeout: 30,
            follow_redirects: false,
            history_limit: 50,
            proxy_port: 8888,
            response_position: ResponsePosition::Bottom,
        }
    }
}

impl Settings {
    /// Brings every field back into the range the interface offers.
    pub fn sanitized(mut self) -> Self {
        let clamp = |value: &mut u32, range: RangeInclusive<u32>| {
            *value = (*value).clamp(*range.start(), *range.end());
        };
        clamp(&mut self.font_size, FONT_SIZE);
        clamp(&mut self.radius, RADIUS);
        clamp(&mut self.default_timeout, TIMEOUT);
        clamp(&mut self.history_limit, HISTORY);
        self.proxy_port = self.proxy_port.clamp(*PORT.start(), *PORT.end());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unknown_fields_out_and_fills_missing_ones() {
        let stored: Settings =
            serde_json::from_str(r#"{"radius":40,"font_size":3,"unknown":true}"#).unwrap();
        let settings = stored.sanitized();
        assert_eq!(settings.radius, *RADIUS.end());
        assert_eq!(settings.font_size, *FONT_SIZE.start());
        assert_eq!(settings.history_limit, Settings::default().history_limit);
    }

    #[test]
    fn round_trips_through_json() {
        let settings = Settings {
            appearance: Appearance::Dark,
            radius: 20,
            proxy_port: 9000,
            ..Settings::default()
        };
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);
    }
}
