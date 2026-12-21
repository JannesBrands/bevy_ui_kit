//! Shared-fix regression tests for `cupertino_controls_shared`
//! (wave-shared handoff): dark-mode disabled-button contrast (F02,
//! companion to `audit_cupertino_actions_feedback::f02_*` which pins
//! the light appearance) and the menu trigger row structure
//! (B10/B11: label text + `CupertinoIcon::Chevron` glyph laid out as
//! a row, chevron after the label).
//!
//! The B2/B4/B7/B10/B11/F02 light-appearance expectations and the
//! F06 sample-switch expectation live in the pre-existing audit
//! files; this file pins the two aspects they do not cover. The
//! menu-layout test is red before the shared fix (no chevron glyph
//! entity exists and the trigger label carries U+25BE); the dark
//! contrast test is a guard that must stay green through the fix.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};

use bevy_ui_cupertino::components::actions::{
    CupertinoButton, CupertinoButtonLabel, CupertinoButtonSize,
};
use bevy_ui_cupertino::components::selection::{CupertinoControlPart, CupertinoMenuAnchor};
use bevy_ui_cupertino::foundations::CupertinoBrightness;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_cupertino::{CupertinoIcon, CupertinoIconGlyph};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{actions_test_app, children_of, spawn_widget, test_app_with_ui};

fn linearize(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: (f32, f32, f32)) -> f32 {
    0.2126 * linearize(rgb.0) + 0.7152 * linearize(rgb.1) + 0.0722 * linearize(rgb.2)
}

fn composite_over(fg: Color, bg: (f32, f32, f32)) -> (f32, f32, f32) {
    let c = fg.to_srgba();
    (
        c.red.mul_add(c.alpha, bg.0 * (1.0 - c.alpha)),
        c.green.mul_add(c.alpha, bg.1 * (1.0 - c.alpha)),
        c.blue.mul_add(c.alpha, bg.2 * (1.0 - c.alpha)),
    )
}

fn contrast(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    let (hi, lo) = if luminance(a) >= luminance(b) {
        (luminance(a), luminance(b))
    } else {
        (luminance(b), luminance(a))
    };
    (hi + 0.05) / (lo + 0.05)
}

/// F02 (dark appearance): disabled plain/tinted/filled labels must
/// also reach >= 2.5:1 in the dark appearance (composited over
/// black, mirroring the light test's white base).
#[test]
fn f02_dark_disabled_buttons_keep_readable_labels() {
    let mut app = actions_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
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
        let black = (0.0, 0.0, 0.0);
        let bg = app
            .world()
            .get::<BackgroundColor>(button)
            .map_or(black, |bg| composite_over(bg.0, black));
        let label = children_of(&app, button)
            .into_iter()
            .find(|child| {
                app.world().get::<CupertinoButtonLabel>(*child).is_some()
                    && app.world().get::<TextColor>(*child).is_some()
            })
            .expect("button label child");
        let fg = app
            .world()
            .get::<TextColor>(label)
            .expect("label TextColor")
            .0;
        let effective_fg = composite_over(fg, bg);
        let ratio = contrast(effective_fg, bg);
        assert!(
            ratio >= 2.5,
            "F02 dark: disabled {name} button label contrast {ratio:.2} < 2.5 (fg {fg:?} on {bg:?})"
        );
    }
}

/// B10/B11 structure: the menu trigger is a row whose children are
/// the label text and a `CupertinoIcon::Chevron` glyph entity laid
/// out after the label (real Taffy layout); the label carries no
/// U+25BE codepoint.
#[test]
fn menu_trigger_row_lays_out_label_then_chevron() {
    let mut app = test_app_with_ui();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoMenuAnchor::new("Menu Anchor")
            .items(["Archive", "Duplicate", "Flag"])
            .spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        app.update();
    }
    // Find the trigger (owner-scoped part walk over the whole world).
    let trigger = {
        let world = app.world_mut();
        let mut query = world.query::<(
            Entity,
            &CupertinoControlPart,
            &bevy_ui_cupertino::components::selection::CupertinoMenuOwner,
        )>();
        let world = &*world;
        query
            .iter(world)
            .find_map(|(entity, part, owner)| {
                (owner.0 == menu && *part == CupertinoControlPart::MenuTrigger).then_some(entity)
            })
            .expect("menu trigger")
    };
    let children: Vec<Entity> = children_of(&app, trigger);
    assert!(
        !children.is_empty(),
        "menu trigger must be a row container with label + chevron children, got none"
    );
    let label = children
        .iter()
        .copied()
        .find_map(|child| {
            let text = app.world().get::<Text>(child)?;
            (text.0 == "Menu Anchor").then_some(child)
        })
        .unwrap_or_else(|| {
            panic!("trigger row must contain the plain label text child, children {children:?}")
        });
    let chevron = children
        .iter()
        .copied()
        .find(|child| {
            app.world()
                .get::<CupertinoIconGlyph>(*child)
                .is_some_and(|glyph| glyph.0 == CupertinoIcon::Chevron)
        })
        .unwrap_or_else(|| panic!("trigger row must contain a CupertinoIcon::Chevron glyph child, children {children:?}"));

    let x_of = |app: &App, entity: Entity| {
        app.world()
            .get::<UiGlobalTransform>(entity)
            .map_or(f32::NAN, |t| t.translation.x)
    };
    // `UiGlobalTransform` translations are node centres: compare edges.
    let width_of = |app: &App, entity: Entity| {
        app.world()
            .get::<ComputedNode>(entity)
            .map_or(0.0, |c| c.size.x)
    };
    let label_right = x_of(&app, label) + width_of(&app, label) * 0.5;
    let chevron_left = x_of(&app, chevron) - width_of(&app, chevron) * 0.5;
    assert!(
        chevron_left >= label_right - 1.0,
        "chevron glyph must lay out after the label (label right edge {label_right}, chevron left edge {chevron_left})"
    );
    // The label text itself must not smuggle the missing glyph back in.
    let text = app
        .world()
        .get::<Text>(label)
        .expect("label text")
        .0
        .clone();
    assert!(
        !text.contains('\u{25be}'),
        "trigger label must not contain U+25BE, got {text:?}"
    );
}
