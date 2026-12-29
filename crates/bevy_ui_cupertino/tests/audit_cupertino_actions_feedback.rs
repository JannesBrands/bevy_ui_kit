//! Audit Batch 30 shared-widget regression tests (Cupertino actions +
//! feedback). These pin the expectations that the sample audit found
//! violated *inside* the shared widgets, so they stay red until the
//! shared code is fixed (handoff tests, see the fix report):
//!
//! - F02: disabled button foregrounds follow Flutter's tuple
//!   (maintainer decision over the former readable-grey pin).
//! - F05/F08/F16: classic segmented segments must be wide enough for
//!   their single-line labels (and, F16, equally wide).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::asset::Assets;
use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::text::{Font, LetterSpacing, TextFont};
use bevy::ui::{ComputedNode, FlexDirection, Node, Val};
use common::shared::composite_over;

use bevy_ui_cupertino::components::actions::{
    CupertinoButton, CupertinoButtonLabel, CupertinoButtonSize,
};
use bevy_ui_cupertino::components::selection::{CupertinoControlPart, CupertinoSegmentedControl};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{actions_test_app, children_of, spawn_widget, test_app_with_ui, theme};

/// sRGB channels of a colour, for inline composite expectations.
fn srgb_channels(color: Color) -> (f32, f32, f32) {
    let c = color.to_srgba();
    (c.red, c.green, c.blue)
}

/// Flutter's sRGB composite of `fg` at `alpha` over opaque `bg`.
fn srgb_blend(fg: (f32, f32, f32), bg: (f32, f32, f32), alpha: f32) -> (f32, f32, f32) {
    (
        alpha.mul_add(fg.0 - bg.0, bg.0),
        alpha.mul_add(fg.1 - bg.1, bg.1),
        alpha.mul_add(fg.2 - bg.2, bg.2),
    )
}

/// Bevy's linear-space blend of `fg` over opaque `bg`, back in
/// sRGB channels — how the solved foreground actually paints.
fn painted_rgb(fg: Color, bg: Color) -> (f32, f32, f32) {
    let f = fg.to_linear();
    let b = bg.to_linear();
    let encode = |linear: f32| {
        if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055f32.mul_add(linear.powf(1.0 / 2.4), -0.055)
        }
    };
    (
        encode(f.alpha.mul_add(f.red - b.red, b.red)),
        encode(f.alpha.mul_add(f.green - b.green, b.green)),
        encode(f.alpha.mul_add(f.blue - b.blue, b.blue)),
    )
}

/// Reads (effective background over white, label colour) for a spawned
/// button, the way the screenshot pixel-composites them.
fn button_surface(app: &App, button: Entity) -> ((f32, f32, f32), Color) {
    let white = (1.0, 1.0, 1.0);
    let bg = app
        .world()
        .get::<BackgroundColor>(button)
        .map_or(white, |bg| composite_over(bg.0, white));
    let label = children_of(app, button)
        .into_iter()
        .find(|child| {
            app.world().get::<CupertinoButtonLabel>(*child).is_some()
                && app.world().get::<TextColor>(*child).is_some()
        })
        .expect("button label child");
    let fg = *app
        .world()
        .get::<TextColor>(label)
        .expect("label TextColor");
    (bg, fg.0)
}

/// F02: disabled foregrounds are Flutter's (maintainer decision
/// to follow Flutter over the former readable-grey deviation):
/// plain/tinted paint tertiaryLabel over their fill, filled keeps
/// the contrasting colour (`button.dart:494-499`).
#[test]
fn f02_disabled_buttons_paint_flutters_foregrounds() {
    use bevy::color::Alpha as _;

    use bevy_ui_cupertino::foundations::colors::CupertinoColors;

    let mut app = actions_test_app();
    let theme = theme(&app);
    let tertiary = theme.resolved_color(&CupertinoColors::TERTIARY_LABEL);
    let white = (1.0, 1.0, 1.0);
    let cases: [(&str, CupertinoButton); 3] = [
        (
            "plain",
            CupertinoButton::new("Disabled plain").disabled(true),
        ),
        (
            "tinted",
            CupertinoButton::tinted("Disabled tinted").disabled(true),
        ),
        (
            "filled",
            CupertinoButton::filled("Disabled filled").disabled(true),
        ),
    ];
    for (name, builder) in cases {
        let builder = builder.size(CupertinoButtonSize::Small);
        let button = spawn_widget(&mut app, |commands, parent, theme| {
            builder.spawn(commands, parent, &theme)
        });
        app.update();
        let (bg, fg) = button_surface(&app, button);
        let (expected, backdrop) = match name {
            "filled" => ((1.0, 1.0, 1.0), Color::srgb(bg.0, bg.1, bg.2)),
            "plain" => (
                srgb_blend(srgb_channels(tertiary), white, tertiary.alpha()),
                Color::WHITE,
            ),
            _ => {
                let fill = theme.resolved_color(&builder.disabled_color);
                let fill_painted = srgb_blend(srgb_channels(fill), white, fill.alpha());
                (
                    srgb_blend(srgb_channels(tertiary), fill_painted, tertiary.alpha()),
                    Color::srgb(fill_painted.0, fill_painted.1, fill_painted.2),
                )
            }
        };
        let effective_fg = painted_rgb(fg, backdrop);
        for (got, want) in [effective_fg.0, effective_fg.1, effective_fg.2]
            .iter()
            .zip([expected.0, expected.1, expected.2])
        {
            assert!(
                (got - want).abs() <= 0.02,
                "F02: disabled {name} painted foreground {effective_fg:?}, Flutter {expected:?}"
            );
        }
    }
}

/// Spawns a classic segmented control in the real-layout harness,
/// runs layout, and returns per-segment
/// `(segment computed width, measured label width)`. The measured
/// width shapes the very same label with the very same `TextFont` /
/// `LetterSpacing` in an unconstrained row, so it is the single-line
/// advance the segment must accommodate.
fn segmented_measurements(
    app: &mut App,
    items: &'static [(u32, &'static str)],
    selected: u32,
) -> Vec<(f32, f32)> {
    let control = spawn_widget(app, |commands, parent, theme| {
        CupertinoSegmentedControl::new(items.iter().copied(), Some(selected))
            .spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        app.update();
    }
    let segments: Vec<Entity> = children_of(app, control)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<CupertinoControlPart>(*child)
                .is_some_and(|part| matches!(part, CupertinoControlPart::Segment(_)))
        })
        .collect();
    assert_eq!(segments.len(), items.len(), "one segment per item");

    let mut measurements = Vec::new();
    for (index, segment) in segments.into_iter().enumerate() {
        let segment_width = app
            .world()
            .get::<ComputedNode>(segment)
            .expect("segment ComputedNode")
            .size
            .x;
        let label = children_of(app, segment)
            .first()
            .copied()
            .expect("segment label child");
        let segment_font = app
            .world()
            .get::<TextFont>(label)
            .expect("segment TextFont is the label font")
            .clone();
        let segment_spacing = app.world().get::<LetterSpacing>(label).cloned();
        let label = items[index].1;
        let measured = {
            let mut commands = app.world_mut().commands();
            let wide = commands
                .spawn(Node {
                    width: Val::Px(4000.0),
                    flex_direction: FlexDirection::Row,
                    ..default()
                })
                .id();
            let mut text_cmd = commands.spawn((
                Text::new(label),
                segment_font,
                Node::default(),
                ChildOf(wide),
            ));
            if let Some(spacing) = segment_spacing {
                text_cmd.insert(spacing);
            }
            let text_entity = text_cmd.id();
            app.world_mut().flush();
            for _ in 0..3 {
                app.update();
            }
            let measured = app
                .world()
                .get::<ComputedNode>(text_entity)
                .expect("standalone label ComputedNode")
                .size
                .x;
            let mut commands = app.world_mut().commands();
            commands.entity(wide).despawn();
            app.world_mut().flush();
            measured
        };
        measurements.push((segment_width, measured));
    }
    measurements
}

fn segmented_app_with_inter() -> App {
    let mut app = test_app_with_ui();
    // Mirror the sample runtime: the bundled Inter face backs the
    // theme's text style, so the segments shape with the same font
    // the audit screenshots used.
    let handle = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    app.world_mut()
        .resource_mut::<bevy_ui_cupertino::CupertinoThemeData>()
        .text_theme
        .text
        .font_family = Some(handle);
    app
}

fn assert_labels_fit(measurements: &[(f32, f32)], context: &str) {
    for (index, (segment_width, measured)) in measurements.iter().enumerate() {
        assert!(
            *measured > 5.0,
            "{context} segment {index}: measured label width must be non-trivial, got {measured}"
        );
        assert!(
            *segment_width >= measured - 1.0,
            "{context} segment {index}: segment width {segment_width:.1} wraps its \
             single-line label (measured {measured:.1})"
        );
    }
}

/// F05 (activity colour control labels).
#[test]
fn f05_segmented_color_labels_fit_one_line() {
    let mut app = segmented_app_with_inter();
    let measurements = segmented_measurements(
        &mut app,
        &[
            (0, "Default"),
            (1, "System red"),
            (2, "System green"),
            (3, "System blue"),
        ],
        0,
    );
    assert_labels_fit(&measurements, "F05");
}

/// F08 (linear height + colour labels).
#[test]
fn f08_segmented_height_and_color_labels_fit_one_line() {
    let mut app = segmented_app_with_inter();
    let heights = segmented_measurements(
        &mut app,
        &[(0, "2 dp"), (1, "4.5 dp"), (2, "8 dp"), (3, "12 dp")],
        1,
    );
    assert_labels_fit(&heights, "F08 height");
    let colors = segmented_measurements(
        &mut app,
        &[
            (0, "Active blue"),
            (1, "System green"),
            (2, "System orange"),
            (3, "System red"),
        ],
        0,
    );
    assert_labels_fit(&colors, "F08 color");
}

/// F16 (sliver preset labels): segments are equally wide (Flutter
/// gives every segment the widest label's width) and fit their labels.
#[test]
fn f16_segmented_preset_segments_equal_and_fit() {
    let mut app = segmented_app_with_inter();
    let measurements =
        segmented_measurements(&mut app, &[(0, "Default"), (1, "Compact"), (2, "Tall")], 0);
    assert_labels_fit(&measurements, "F16");
    let first = measurements[0].0;
    assert!(
        measurements
            .iter()
            .all(|(width, _)| (width - first).abs() <= 1.0),
        "F16: segment widths must be equal under loose constraints, got {measurements:?}"
    );
}
