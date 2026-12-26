use cpui::{BaseColor, Color, IconName as Icon, Theme, Ui};
use zerda_settings::{Accent, Density, Palette, Settings};

/// A ready-made theme: a family of grays together with the accent it starts with.
#[derive(Clone, Copy)]
pub struct ThemePreset {
    pub name: &'static str,
    pub palette: Palette,
    pub accent: Accent,
}

/// The complete themes offered in the settings, each a different mood in light and dark.
pub const THEMES: [ThemePreset; 8] = [
    ThemePreset {
        name: "沙狐",
        palette: Palette::Fox,
        accent: Accent::Palette,
    },
    ThemePreset {
        name: "深海",
        palette: Palette::Ocean,
        accent: Accent::Palette,
    },
    ThemePreset {
        name: "青竹",
        palette: Palette::Sage,
        accent: Accent::Palette,
    },
    ThemePreset {
        name: "松石",
        palette: Palette::Gray,
        accent: Accent::Palette,
    },
    ThemePreset {
        name: "暖纸",
        palette: Palette::Sepia,
        accent: Accent::Palette,
    },
    ThemePreset {
        name: "紫藤",
        palette: Palette::Zinc,
        accent: Accent::Violet,
    },
    ThemePreset {
        name: "樱雾",
        palette: Palette::Blossom,
        accent: Accent::Palette,
    },
    ThemePreset {
        name: "极简",
        palette: Palette::Neutral,
        accent: Accent::Palette,
    },
];

/// The index of the theme preset the settings currently match, if any.
pub fn preset(settings: &Settings) -> Option<usize> {
    THEMES
        .iter()
        .position(|p| p.palette == settings.palette && p.accent == settings.accent)
}

/// The palettes offered, with the names they are shown under.
pub const PALETTES: [(Palette, &str); 10] = [
    (Palette::Fox, "沙狐"),
    (Palette::Ocean, "深海"),
    (Palette::Sage, "青竹"),
    (Palette::Gray, "松石"),
    (Palette::Sepia, "暖纸"),
    (Palette::Blossom, "樱雾"),
    (Palette::Zinc, "锌灰"),
    (Palette::Slate, "石板"),
    (Palette::Stone, "暖石"),
    (Palette::Neutral, "极简"),
];

/// The accents offered, with the names they are shown under.
pub const ACCENTS: [(Accent, &str); 9] = [
    (Accent::Palette, "跟随主题"),
    (Accent::Orange, "橙"),
    (Accent::Amber, "琥珀"),
    (Accent::Green, "绿"),
    (Accent::Teal, "青"),
    (Accent::Blue, "蓝"),
    (Accent::Indigo, "靛"),
    (Accent::Violet, "紫"),
    (Accent::Pink, "粉"),
];

/// The accent a palette brings on its own.
pub fn palette_accent(palette: Palette, dark: bool) -> Color {
    Color::hex(match (palette, dark) {
        (Palette::Fox, false) => 0xe95526,
        (Palette::Fox, true) => 0xff8658,
        (Palette::Zinc, false) => 0x2563eb,
        (Palette::Zinc, true) => 0x3b82f6,
        (Palette::Slate, false) => 0x4f46e5,
        (Palette::Slate, true) => 0x818cf8,
        (Palette::Stone, false) => 0x16a34a,
        (Palette::Stone, true) => 0x4ade80,
        (Palette::Gray, false) => 0x0d9488,
        (Palette::Gray, true) => 0x2dd4bf,
        (Palette::Ocean, false) => 0x2563eb,
        (Palette::Ocean, true) => 0x60a5fa,
        (Palette::Sage, false) => 0x15803d,
        (Palette::Sage, true) => 0x4ade80,
        (Palette::Blossom, false) => 0xdb2777,
        (Palette::Blossom, true) => 0xf472b6,
        (Palette::Sepia, false) => 0xd97706,
        (Palette::Sepia, true) => 0xfbbf24,
        (Palette::Neutral, false) => 0x171717,
        (Palette::Neutral, true) => 0xe5e5e5,
    })
}

/// The accent chosen over the one the palette brings, or `None` when the palette keeps its own.
fn chosen_accent(accent: Accent, dark: bool) -> Option<Color> {
    let hex = match (accent, dark) {
        (Accent::Palette, _) => return None,
        (Accent::Orange, false) => 0xea580c,
        (Accent::Orange, true) => 0xfb923c,
        (Accent::Amber, false) => 0xd97706,
        (Accent::Amber, true) => 0xfbbf24,
        (Accent::Green, false) => 0x16a34a,
        (Accent::Green, true) => 0x4ade80,
        (Accent::Teal, false) => 0x0d9488,
        (Accent::Teal, true) => 0x2dd4bf,
        (Accent::Blue, false) => 0x2563eb,
        (Accent::Blue, true) => 0x60a5fa,
        (Accent::Indigo, false) => 0x4f46e5,
        (Accent::Indigo, true) => 0x818cf8,
        (Accent::Violet, false) => 0x7c3aed,
        (Accent::Violet, true) => 0xa78bfa,
        (Accent::Pink, false) => 0xdb2777,
        (Accent::Pink, true) => 0xf472b6,
    };
    Some(Color::hex(hex))
}

/// The accent the interface takes.
pub fn accent(settings: &Settings, dark: bool) -> Color {
    chosen_accent(settings.accent, dark).unwrap_or_else(|| palette_accent(settings.palette, dark))
}

/// A hand-tuned family of surfaces and semantic colors, for the palettes that are not one of
/// cpui's neutral grays.
struct Grays {
    background: u32,
    surface: u32,
    foreground: u32,
    muted_foreground: u32,
    muted: u32,
    secondary: u32,
    border: u32,
    border_strong: u32,
    success: u32,
    warning: u32,
    danger: u32,
}

fn custom(base: Theme, g: Grays) -> Theme {
    let dark = base.is_dark();
    Theme {
        background: Color::hex(g.background),
        surface: Color::hex(g.surface),
        foreground: Color::hex(g.foreground),
        muted_foreground: Color::hex(g.muted_foreground),
        muted: Color::hex(g.muted),
        secondary: Color::hex(g.secondary),
        secondary_foreground: Color::hex(g.foreground),
        border: Color::hex(g.border),
        border_strong: Color::hex(g.border_strong),
        tooltip: Color::hex(g.foreground),
        tooltip_foreground: Color::hex(if dark { g.background } else { 0xfafafa }),
        success: Color::hex(g.success),
        warning: Color::hex(g.warning),
        danger: Color::hex(g.danger),
        ..base
    }
}

/// The grays the interface takes.
fn grays(base: Theme, palette: Palette) -> Theme {
    let dark = base.is_dark();
    match (palette, dark) {
        (Palette::Fox, true) => custom(
            base,
            Grays {
                background: 0x141517,
                surface: 0x212224,
                foreground: 0xf0f0ef,
                muted_foreground: 0xa2a3a6,
                muted: 0x2e2f32,
                secondary: 0x38393c,
                border: 0x35363a,
                border_strong: 0x494a4d,
                success: 0x50cba3,
                warning: 0xeeb75a,
                danger: 0xff737c,
            },
        ),
        (Palette::Fox, false) => custom(
            base,
            Grays {
                background: 0xecece9,
                surface: 0xffffff,
                foreground: 0x252729,
                muted_foreground: 0x747679,
                muted: 0xeaeae7,
                secondary: 0xeeefec,
                border: 0xe2e2df,
                border_strong: 0xccccca,
                success: 0x08805e,
                warning: 0xb16805,
                danger: 0xd43b47,
            },
        ),
        (Palette::Ocean, true) => custom(
            base,
            Grays {
                background: 0x0c1522,
                surface: 0x131f30,
                foreground: 0xe9f2fc,
                muted_foreground: 0x95abc5,
                muted: 0x1b2a3e,
                secondary: 0x1d2d42,
                border: 0x24364d,
                border_strong: 0x364f6c,
                success: 0x4fcfa5,
                warning: 0xeeb85b,
                danger: 0xff737c,
            },
        ),
        (Palette::Ocean, false) => custom(
            base,
            Grays {
                background: 0xf2f7fd,
                surface: 0xffffff,
                foreground: 0x10223a,
                muted_foreground: 0x5c728d,
                muted: 0xe6eef8,
                secondary: 0xe9f1fa,
                border: 0xd5e2f1,
                border_strong: 0xb7cbe3,
                success: 0x0f7a5a,
                warning: 0xb46908,
                danger: 0xd13b4a,
            },
        ),
        (Palette::Sage, true) => custom(
            base,
            Grays {
                background: 0x101913,
                surface: 0x18231b,
                foreground: 0xeaf3eb,
                muted_foreground: 0x9bb19f,
                muted: 0x202f24,
                secondary: 0x223227,
                border: 0x293b2e,
                border_strong: 0x3c5542,
                success: 0x55cf8f,
                warning: 0xe8b75b,
                danger: 0xff7a80,
            },
        ),
        (Palette::Sage, false) => custom(
            base,
            Grays {
                background: 0xf1f6f1,
                surface: 0xffffff,
                foreground: 0x16251b,
                muted_foreground: 0x5f7364,
                muted: 0xe5eee6,
                secondary: 0xe9f1ea,
                border: 0xd5e4d7,
                border_strong: 0xb7ceba,
                success: 0x15803d,
                warning: 0xa8620a,
                danger: 0xd1434d,
            },
        ),
        (Palette::Blossom, true) => custom(
            base,
            Grays {
                background: 0x1b1418,
                surface: 0x241b20,
                foreground: 0xf9edf2,
                muted_foreground: 0xba9bab,
                muted: 0x2f232a,
                secondary: 0x2d2228,
                border: 0x3b2c34,
                border_strong: 0x533e4a,
                success: 0x50cba3,
                warning: 0xeeb75a,
                danger: 0xff788f,
            },
        ),
        (Palette::Blossom, false) => custom(
            base,
            Grays {
                background: 0xfbf4f7,
                surface: 0xffffff,
                foreground: 0x2c1821,
                muted_foreground: 0x835f6e,
                muted: 0xf4e8ee,
                secondary: 0xf6ebf0,
                border: 0xecd9e2,
                border_strong: 0xd8b9c6,
                success: 0x0f8062,
                warning: 0xb16805,
                danger: 0xd43b5c,
            },
        ),
        (Palette::Sepia, true) => custom(
            base,
            Grays {
                background: 0x191612,
                surface: 0x221e18,
                foreground: 0xf3ebdf,
                muted_foreground: 0xad9e89,
                muted: 0x2d261e,
                secondary: 0x2f281f,
                border: 0x3a3226,
                border_strong: 0x534736,
                success: 0x5bc99f,
                warning: 0xeeb75a,
                danger: 0xff7a70,
            },
        ),
        (Palette::Sepia, false) => custom(
            base,
            Grays {
                background: 0xf6f2e9,
                surface: 0xfffdf8,
                foreground: 0x2b241b,
                muted_foreground: 0x7a6c58,
                muted: 0xeee8dc,
                secondary: 0xf1eadf,
                border: 0xe2d9c8,
                border_strong: 0xc9baa4,
                success: 0x177a52,
                warning: 0xb06606,
                danger: 0xd0433f,
            },
        ),
        (Palette::Zinc, _) => base.with_base_color(BaseColor::Zinc),
        (Palette::Slate, _) => base.with_base_color(BaseColor::Slate),
        (Palette::Stone, _) => base.with_base_color(BaseColor::Stone),
        (Palette::Gray, _) => base.with_base_color(BaseColor::Gray),
        (Palette::Neutral, _) => base.with_base_color(BaseColor::Neutral),
    }
}

fn build(dark: bool, settings: &Settings) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() };
    let theme = grays(base, settings.palette)
        .with_font_size(settings.font_size as f32)
        .with_radius(settings.radius as f32)
        .with_accent(accent(settings, dark));
    let theme = match settings.density {
        Density::Comfortable => theme,
        Density::Compact => theme.compact(),
    };
    Theme {
        motion: if settings.motion { 0.12 } else { 0. },
        ..theme
    }
}

pub fn light(settings: &Settings) -> Theme {
    build(false, settings)
}

pub fn dark(settings: &Settings) -> Theme {
    build(true, settings)
}

pub fn tint(t: Theme) -> Color {
    t.surface
        .mix(t.accent, if t.is_dark() { 0.17 } else { 0.11 })
}

pub fn accent_ink(t: Theme) -> Color {
    if t.is_dark() {
        t.accent
    } else {
        t.accent.mix(Color::hex(0x000000), 0.16)
    }
}

pub fn quiet(t: Theme) -> Color {
    t.surface
        .mix(t.foreground, if t.is_dark() { 0.035 } else { 0.025 })
}

/// The sidebar sits flush against the window shell, a shade quieter than the main card.
pub fn sidebar(t: Theme) -> Color {
    t.surface
        .mix(t.background, if t.is_dark() { 0.55 } else { 0.45 })
}

pub fn method_color(t: Theme, label: &str) -> Color {
    let (light, dark) = match label {
        "GET" | "WS" => return t.success,
        "POST" => (0xb56900, 0xf3be6c),
        "MQTT" => (0x007d94, 0x61cee1),
        "DELETE" => return t.danger,
        "GQL" => (0xc03481, 0xff8ec9),
        "PATCH" | "gRPC" => (0x8355bd, 0xcba6fa),
        _ => (0x346aca, 0x80b0ff),
    };
    Color::hex(if t.is_dark() { dark } else { light })
}

pub fn method(ui: &mut Ui<'_>, label: &str) {
    let t = ui.theme();
    ui.text(label)
        .mono()
        .font_bold()
        .text_size((t.font_size - 2.).min(13.))
        .text_color(method_color(t, label));
}

pub fn dot(ui: &mut Ui<'_>, color: Color) {
    ui.row()
        .size(7, 7)
        .rounded_full()
        .bg(color)
        .children(|_| {});
}

/// A count or a short state next to a label, on the same pill as its section.
pub fn chip(ui: &mut Ui<'_>, text: impl std::fmt::Display, active: bool) {
    let t = ui.theme();
    let color = if active {
        accent_ink(t)
    } else {
        t.muted_foreground
    };
    ui.row()
        .h(18)
        .px(6)
        .center()
        .rounded_full()
        .bg(if active { t.surface } else { t.muted })
        .children(|ui| {
            ui.text(text).text_sm().font_semibold().text_color(color);
        });
}

/// Request sections use the same selected marker in every protocol editor: a pill that takes
/// the accent tint, with the label and its count inside.
pub fn sections<T: Copy + PartialEq>(
    ui: &mut Ui<'_>,
    selected: &mut T,
    items: &[(T, Icon, &str, usize)],
) {
    let t = ui.theme();
    let compact = ui.available_width() < 560. && items.len() > 3;
    ui.flow()
        .w_fill()
        .gap(if compact { 2 } else { 4 })
        .gap_y(4)
        .items_center()
        .children(|ui| {
            for &(id, icon, label, count) in items {
                let active = *selected == id;
                let color = if active {
                    accent_ink(t)
                } else {
                    t.muted_foreground
                };
                let (_, r) = ui
                    .row()
                    .h(t.control_height)
                    .px(if compact { 8 } else { 11 })
                    .gap(6)
                    .items_center()
                    .rounded(t.radius)
                    .when(active, |s| s.bg(tint(t)))
                    .hover(|s| s.bg(if active { tint(t) } else { quiet(t) }))
                    .children_with_response(|ui| {
                        if !compact {
                            ui.icon(icon).size(15).text_color(color);
                        }
                        ui.text(label).font_medium().text_color(color);
                        if count > 0 {
                            chip(ui, count, active);
                        }
                    });
                if r.clicked() {
                    *selected = id;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_distinct_and_recognized() {
        let mut palettes = Vec::new();
        for (index, choice) in THEMES.iter().enumerate() {
            assert!(
                !palettes.contains(&choice.palette),
                "重复的主题配色：{}",
                choice.name
            );
            palettes.push(choice.palette);
            let settings = Settings {
                palette: choice.palette,
                accent: choice.accent,
                ..Settings::default()
            };
            assert_eq!(preset(&settings), Some(index));
            assert!(!light(&settings).is_dark());
            assert!(dark(&settings).is_dark());
        }
        let custom = Settings {
            palette: Palette::Fox,
            accent: Accent::Blue,
            ..Settings::default()
        };
        assert_eq!(preset(&custom), None);
    }

    #[test]
    fn every_palette_has_a_distinct_background_and_an_accent() {
        let mut lights = Vec::new();
        let mut darks = Vec::new();
        for (palette, _) in PALETTES {
            let settings = Settings {
                palette,
                accent: Accent::Palette,
                ..Settings::default()
            };
            let light = light(&settings);
            let dark = dark(&settings);
            assert!(!lights.contains(&light));
            assert!(!darks.contains(&dark));
            assert_ne!(light.accent, light.surface);
            lights.push(light);
            darks.push(dark);
        }
        assert_eq!(lights.len(), PALETTES.len());
        assert_eq!(darks.len(), PALETTES.len());
    }
}
