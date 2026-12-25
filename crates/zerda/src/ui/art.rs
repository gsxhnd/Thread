//! Small, resolution-independent illustrations drawn with the same palette as the window.
use cpui::{Color, FillRule, LineCap, Path, Rect, StrokeStyle, Ui};

fn shape(points: &[(f32, f32)]) -> Path {
    let mut path = Path::new();
    path.move_to(points[0].0, points[0].1);
    for &(x, y) in &points[1..] {
        path.line_to(x, y);
    }
    path.close();
    path
}

pub fn fox(ui: &mut Ui<'_>) {
    ui.canvas(34, 34).pointer_events_none().paint(|p| {
        let dark = Color::hex(0xc44518);
        let light = Color::hex(0xff9649);
        let orange = Color::hex(0xf56327);
        let ink = Color::hex(0x442d22);
        for flip in [false, true] {
            let x = |n: f32| if flip { 34. - n } else { n };
            for (points, color) in [
                ([(x(1.), 2.), (x(14.), 10.), (x(4.), 19.)], orange),
                ([(x(5.), 8.), (x(11.), 12.), (x(6.), 16.)], dark),
                (
                    [(x(4.), 17.), (17., 9.), (17., 31.)],
                    if flip { orange } else { light },
                ),
                (
                    [(x(4.), 17.), (x(2.), 22.), (17., 31.)],
                    Color::hex(0xffbd85),
                ),
                ([(x(8.), 17.), (x(13.), 19.), (x(13.), 21.)], ink),
            ] {
                p.fill_path(&shape(&points), FillRule::NonZero, color);
            }
        }
        p.fill_path(
            &shape(&[(14., 27.), (20., 27.), (17., 31.)]),
            FillRule::NonZero,
            ink,
        );
    });
}

pub fn flight(ui: &mut Ui<'_>) {
    ui.canvas(244, 96).pointer_events_none().paint(|p| {
        let t = *p.theme();
        let subtle = t.surface.mix(t.foreground, 0.13);
        for i in 0..17 {
            for j in 0..7 {
                let x = 10. + i as f32 * 14.;
                let y = 6. + j as f32 * 14.;
                let fade = ((x - 122.) / 124.).powi(2) + ((y - 48.) / 56.).powi(2);
                if fade < 1. {
                    p.rounded(Rect::new(x, y, 2., 2.), 1., subtle.mix(t.surface, fade));
                }
            }
        }
        let mut trail = Path::new();
        trail
            .move_to(14., 54.)
            .cubic_to(38., 89., 87., 67., 71., 50.)
            .cubic_to(54., 33., 42., 98., 108., 62.);
        p.stroke_path(
            &trail,
            StrokeStyle::new(1.8)
                .cap(LineCap::Round)
                .dash(&[3., 5.], 0.),
            t.surface.mix(t.accent, 0.65),
        );
        let tip = (160., 13.);
        for (points, color) in [
            ([(92., 39.), (113., 49.), tip], 0xffab71),
            ([(113., 49.), (116., 72.), tip], 0xd44318),
            ([(120., 55.), (116., 72.), (133., 61.)], 0xffb378),
            ([(120., 55.), (145., 70.), tip], 0xff6b2f),
        ] {
            p.fill_path(&shape(&points), FillRule::NonZero, Color::hex(color));
        }
        for (x, y, r) in [(88., 21., 3.5), (174., 60., 3.), (189., 32., 5.)] {
            p.line((x - r, y), (x + r, y), 1.6, t.accent);
            p.line((x, y - r), (x, y + r), 1.6, t.accent);
        }
    });
}
