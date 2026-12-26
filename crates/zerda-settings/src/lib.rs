//! 应用偏好的类型、默认值和取值范围。文件读写交给 `zerda-store`。
#![deny(missing_docs)]

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// Which appearance the windows follow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// 跟随系统外观。
    #[default]
    System,
    /// 始终使用浅色。
    Light,
    /// 始终使用深色。
    Dark,
}

/// Where the response pane sits beside the request editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResponsePosition {
    /// 请求编辑器下方。
    #[default]
    Bottom,
    /// 请求编辑器右侧，窗口过窄时可回退到底部。
    Right,
}

/// The family of grays the interface is painted with, and the accent each one brings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Palette {
    /// The warm grays and the orange of the application itself.
    #[default]
    Fox,
    /// 锌灰色系。
    Zinc,
    /// 蓝灰色系。
    Slate,
    /// 暖石灰色系。
    Stone,
    /// 灰色系。
    Gray,
    /// 中性灰色系。
    Neutral,
    /// Cool, blue-tinted grays.
    Ocean,
    /// Soft, green-tinted grays.
    Sage,
    /// Light, rose-tinted grays.
    Blossom,
    /// Warm parchment grays.
    Sepia,
}

/// The accent of the interface: the one the palette brings, or one chosen over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    /// 沿用配色方案的强调色。
    #[default]
    Palette,
    /// 橙色。
    Orange,
    /// 琥珀色。
    Amber,
    /// 绿色。
    Green,
    /// 青绿色。
    Teal,
    /// 蓝色。
    Blue,
    /// 靛蓝色。
    Indigo,
    /// 紫色。
    Violet,
    /// 粉色。
    Pink,
}

/// How much room the controls take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    /// 标准控件间距。
    #[default]
    Comfortable,
    /// 缩小控件间距。
    Compact,
}

/// The family of the text of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiFont {
    /// 默认界面字体。
    #[default]
    System,
    /// 苹方简体。
    PingFang,
    /// 微软雅黑。
    YaHei,
    /// Noto Sans CJK SC。
    NotoSans,
    /// Helvetica Neue。
    HelveticaNeue,
    /// Segoe UI。
    SegoeUi,
}

impl UiFont {
    /// The name the system resolves the family by, or `None` for its own font.
    pub fn family(self) -> Option<&'static str> {
        match self {
            UiFont::System => None,
            UiFont::PingFang => Some("PingFang SC"),
            UiFont::YaHei => Some("Microsoft YaHei"),
            UiFont::NotoSans => Some("Noto Sans CJK SC"),
            UiFont::HelveticaNeue => Some("Helvetica Neue"),
            UiFont::SegoeUi => Some("Segoe UI"),
        }
    }
}

/// The family of the text that lines up, such as bodies, headers and code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonoFont {
    /// 默认等宽字体。
    #[default]
    System,
    /// SF Mono。
    SfMono,
    /// Menlo。
    Menlo,
    /// JetBrains Mono。
    JetBrainsMono,
    /// Cascadia Code。
    CascadiaCode,
    /// Consolas。
    Consolas,
    /// Fira Code。
    FiraCode,
    /// DejaVu Sans Mono。
    DejaVuSansMono,
}

impl MonoFont {
    /// The name the system resolves the family by, or `None` for its own font.
    pub fn family(self) -> Option<&'static str> {
        match self {
            MonoFont::System => None,
            MonoFont::SfMono => Some("SF Mono"),
            MonoFont::Menlo => Some("Menlo"),
            MonoFont::JetBrainsMono => Some("JetBrains Mono"),
            MonoFont::CascadiaCode => Some("Cascadia Code"),
            MonoFont::Consolas => Some("Consolas"),
            MonoFont::FiraCode => Some("Fira Code"),
            MonoFont::DejaVuSansMono => Some("DejaVu Sans Mono"),
        }
    }
}

/// Body text size in logical pixels.
pub const FONT_SIZE: RangeInclusive<u32> = 12..=18;
/// Narrowest usable activity bar in logical pixels. On macOS it must fit the three window buttons.
#[cfg(target_os = "macos")]
pub const RAIL_MIN: u32 = 68;
/// Narrowest usable activity bar in logical pixels.
#[cfg(not(target_os = "macos"))]
pub const RAIL_MIN: u32 = 36;
/// Width of the activity bar in logical pixels.
pub const RAIL: RangeInclusive<u32> = RAIL_MIN..=72;
/// Width of the side panel in logical pixels.
pub const SIDEBAR: RangeInclusive<u32> = 180..=360;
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
    /// 浅色、深色或跟随系统。
    pub appearance: Appearance,
    /// The grays of the interface and the accent they bring.
    pub palette: Palette,
    /// The accent chosen over the one the palette brings.
    pub accent: Accent,
    /// How much room the controls take.
    pub density: Density,
    /// 界面字号（逻辑像素）。
    pub font_size: u32,
    /// The family of the text of the interface; read when a window opens.
    pub ui_font: UiFont,
    /// The family of the text that lines up; read when a window opens.
    pub mono_font: MonoFont,
    /// Width of the activity bar along the left edge, in logical pixels.
    pub rail_width: u32,
    /// Width of the side panel, in logical pixels.
    pub sidebar_width: u32,
    /// Corner radius of the interface, in logical pixels.
    pub radius: u32,
    /// Whether the built-in transitions play.
    pub motion: bool,
    /// Whether the windows draw their own rounded corners over a transparent frame. Decided when
    /// a window opens, so changing it applies to windows opened afterwards.
    pub window_corners: bool,
    /// 是否在集合列表中显示内置示例。
    pub show_examples: bool,
    /// 新请求的默认超时（秒）。
    pub default_timeout: u32,
    /// 新请求是否默认跟随同源重定向。
    pub follow_redirects: bool,
    /// 会话内保留的历史记录条数。
    pub history_limit: u32,
    /// 本地 HTTP 抓包代理的监听端口。
    pub proxy_port: u16,
    /// Where the response pane sits: below the request editor or beside it on the right.
    pub response_position: ResponsePosition,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            palette: Palette::Fox,
            accent: Accent::Palette,
            density: Density::Comfortable,
            font_size: 14,
            ui_font: UiFont::System,
            mono_font: MonoFont::System,
            rail_width: RAIL_MIN,
            sidebar_width: 262,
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
        clamp(&mut self.rail_width, RAIL);
        clamp(&mut self.sidebar_width, SIDEBAR);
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
        let stored: Settings = serde_json::from_str(
            r#"{"radius":40,"font_size":3,"rail_width":200,"sidebar_width":900,"unknown":true}"#,
        )
        .unwrap();
        let settings = stored.sanitized();
        assert_eq!(settings.radius, *RADIUS.end());
        assert_eq!(settings.font_size, *FONT_SIZE.start());
        assert_eq!(settings.rail_width, *RAIL.end());
        assert_eq!(settings.sidebar_width, *SIDEBAR.end());
        assert_eq!(settings.history_limit, Settings::default().history_limit);
        assert_eq!(settings.palette, Palette::Fox);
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

    #[test]
    fn every_palette_and_accent_round_trips() {
        for palette in [
            Palette::Fox,
            Palette::Zinc,
            Palette::Slate,
            Palette::Stone,
            Palette::Gray,
            Palette::Neutral,
            Palette::Ocean,
            Palette::Sage,
            Palette::Blossom,
            Palette::Sepia,
        ] {
            let settings = Settings {
                palette,
                accent: Accent::Palette,
                ..Settings::default()
            };
            let text = serde_json::to_string(&settings).unwrap();
            assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), settings);
        }
    }
}
