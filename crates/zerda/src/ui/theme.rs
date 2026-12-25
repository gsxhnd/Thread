use cpui::{Color, IconName as Icon, Theme, Ui};
use zerda_core::settings::Settings;

pub fn light(settings: &Settings) -> Theme {
    Theme {
        background: Color::hex(0xecece9),
        surface: Color::hex(0xffffff),
        foreground: Color::hex(0x252729),
        muted_foreground: Color::hex(0x747679),
        muted: Color::hex(0xeaeae7),
        secondary: Color::hex(0xeeefec),
        border: Color::hex(0xe2e2df),
        border_strong: Color::hex(0xccccca),
        success: Color::hex(0x08805e),
        warning: Color::hex(0xb16805),
        danger: Color::hex(0xd43b47),
        accent_foreground: Color::hex(0xffffff),
        motion: if settings.motion { 0.12 } else { 0. },
        ..Theme::light()
            .with_font_size(settings.font_size as f32)
            .with_radius(settings.radius as f32)
            .with_accent(Color::hex(0xe95526))
    }
}

pub fn dark(settings: &Settings) -> Theme {
    Theme {
        background: Color::hex(0x141517),
        surface: Color::hex(0x212224),
        foreground: Color::hex(0xf0f0ef),
        muted_foreground: Color::hex(0xa2a3a6),
        muted: Color::hex(0x2e2f32),
        secondary: Color::hex(0x38393c),
        border: Color::hex(0x35363a),
        border_strong: Color::hex(0x494a4d),
        success: Color::hex(0x50cba3),
        warning: Color::hex(0xeeb75a),
        danger: Color::hex(0xff737c),
        accent_foreground: Color::hex(0x231c15),
        motion: if settings.motion { 0.12 } else { 0. },
        ..Theme::dark()
            .with_font_size(settings.font_size as f32)
            .with_radius(settings.radius as f32)
            .with_accent(Color::hex(0xff8658))
    }
}

pub fn tint(t: Theme) -> Color {
    t.surface
        .mix(t.accent, if t.is_dark() { 0.17 } else { 0.11 })
}

pub fn accent_ink(t: Theme) -> Color {
    if t.is_dark() {
        t.accent
    } else {
        Color::hex(0xc74419)
    }
}

pub fn quiet(t: Theme) -> Color {
    t.surface
        .mix(t.foreground, if t.is_dark() { 0.035 } else { 0.025 })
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
