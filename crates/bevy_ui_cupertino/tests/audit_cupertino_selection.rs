//! Shared-widget regression tests for the Cupertino selection sample
//! audit (batch 29), covering the findings whose fix must land in
//! `bevy_ui_cupertino` itself (B2, B4 box, B7, B8, B10, B11).
//!
//! Every test here is EXPECTED TO FAIL against the current widget paint
//! tables; they encode the audit expectations and stay as the
//! regression tests for the shared fixes (see the fix report's
//! Shared-Fix-Handoff). Sample-side findings live in
//! `crates/widget_samples/tests/audit_cupertino_selection.rs`.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::{BackgroundColor, BorderColor, Text};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use bevy_ui_cupertino::components::selection::{
    CupertinoCheckbox, CupertinoControlPart, CupertinoMenuAnchor, CupertinoRadio,
    CupertinoSegmentedControl, CupertinoSegmentedControlState, CupertinoSlider,
};
use bevy_ui_cupertino::{CupertinoIcon, CupertinoIconGlyph};

use common::{node, px, selection_test_app, spawn_widget, theme};

/// Finds the descendant of `root` (walked breadth-first through
/// `Children`) carrying `part`.
fn descendant_with_part(app: &App, root: Entity, part: CupertinoControlPart) -> Entity {
    let mut queue = vec![root];
    while let Some(current) = queue.pop() {
        if let Some(children) = app.world().entity(current).get::<Children>() {
            for child in children.iter() {
                let candidate = app
                    .world()
                    .entity(*child)
                    .get::<CupertinoControlPart>()
                    .copied();
                if candidate == Some(part) {
                    return *child;
                }
                queue.push(*child);
            }
        }
    }
    panic!("no descendant with part {part:?} under {root:?}")
}

/// The `BackgroundColor` of an entity.
fn background(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .map(|bg| bg.0)
        .unwrap_or(Color::NONE)
}

/// The `BorderColor` of an entity.
fn border_color(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<BorderColor>()
        .map(|border| border.top)
        .unwrap_or(Color::NONE)
}

fn alpha(color: Color) -> f32 {
    color.to_srgba().alpha
}

/// sRGB channels of `fg` composited over opaque white.
fn over_white(fg: Color) -> [f32; 3] {
    let c = fg.to_srgba();
    [
        c.red * c.alpha + (1.0 - c.alpha),
        c.green * c.alpha + (1.0 - c.alpha),
        c.blue * c.alpha + (1.0 - c.alpha),
    ]
}

fn linearize(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * linearize(rgb[0]) + 0.7152 * linearize(rgb[1]) + 0.0722 * linearize(rgb[2])
}

fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (hi, lo) = {
        let (la, lb) = (luminance(a), luminance(b));
        if la >= lb { (la, lb) } else { (lb, la) }
    };
    (hi + 0.05) / (lo + 0.05)
}

/// B2 (Medium): an unselected checkmark-style radio must paint a visible
/// resting affordance (ring fill or border). Currently every paint
/// channel is `NONE`/0, so the control — and its custom active colour —
/// is completely invisible until selected.
#[test]
fn b2_unselected_checkmark_radio_paints_visible_ring() {
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(30)
            .use_checkmark_style()
            .spawn(commands, parent, theme)
    });
    app.update();
    let ring = descendant_with_part(&app, radio, CupertinoControlPart::RadioRing);
    let fill_visible = alpha(background(&app, ring)) > 0.0;
    let border_visible =
        alpha(border_color(&app, ring)) > 0.0 && px(node(&app, ring).border.left) > 0.0;
    assert!(
        fill_visible || border_visible,
        "unselected checkmark radio must show a visible ring (fill alpha {}, border alpha {})",
        alpha(background(&app, ring)),
        alpha(border_color(&app, ring))
    );
}

/// B4 (Low, widget part): the disabled unchecked checkbox border
/// (black at alpha 13/255) composited over the white sample card is
/// below any usable visibility threshold (contrast >= 1.5 required).
#[test]
fn b4_disabled_checkbox_border_is_visible_on_white() {
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .disabled()
            .spawn(commands, parent, theme)
    });
    app.update();
    let indicator = descendant_with_part(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    let ratio = contrast(over_white(border_color(&app, indicator)), [1.0, 1.0, 1.0]);
    assert!(
        ratio >= 1.5,
        "disabled checkbox border contrast vs white card is {ratio:.2}, must be >= 1.5"
    );
}

/// B7 (Low): a disabled slider must paint distinguishably from an
/// enabled one at the same value. Currently the active track colour is
/// identical, so state is only readable from surrounding sample text.
#[test]
fn b7_disabled_slider_active_track_differs_from_enabled() {
    let mut app = selection_test_app();
    let enabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.35).spawn(commands, parent, theme)
    });
    let disabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.35)
            .disabled()
            .spawn(commands, parent, theme)
    });
    app.update();
    let enabled_track =
        descendant_with_part(&app, enabled, CupertinoControlPart::SliderActiveTrack);
    let disabled_track =
        descendant_with_part(&app, disabled, CupertinoControlPart::SliderActiveTrack);
    assert_ne!(
        background(&app, disabled_track),
        background(&app, enabled_track),
        "disabled slider active track must differ from the enabled track"
    );
}

/// B8 (Medium): selected+disabled segment text must stay readable
/// (contrast >= 3.0 against its own fill over the white card). The
/// current 50%-alpha primary fill under 45%-alpha grey text measures
/// far below that.
#[test]
fn b8_disabled_selected_segment_text_has_readable_contrast() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0_u32, "Auto"), (1, "Light"), (2, "Dark")], Some(1))
            .disabled()
            .spawn(commands, parent, theme)
    });
    app.update();
    let resolved = theme(&app);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    let (bg, text) = state.segment_colors(1);
    let bg_rgb = over_white(resolved.resolved_color(&bg));
    // Composite the (possibly translucent) text over the effective fill.
    let text_color = resolved.resolved_color(&text);
    let tc = text_color.to_srgba();
    let text_rgb = [
        tc.red * tc.alpha + bg_rgb[0] * (1.0 - tc.alpha),
        tc.green * tc.alpha + bg_rgb[1] * (1.0 - tc.alpha),
        tc.blue * tc.alpha + bg_rgb[2] * (1.0 - tc.alpha),
    ];
    let ratio = contrast(text_rgb, bg_rgb);
    assert!(
        ratio >= 3.0,
        "selected+disabled segment contrast is {ratio:.2} (bg {bg_rgb:?}, text {text_rgb:?}), must be >= 3.0"
    );
}

/// Whether any entity in the world carries the chevron-down icon glyph.
fn has_chevron_icon_mut(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut query = world.query::<&CupertinoIconGlyph>();
    let world = &*world;
    query
        .iter(world)
        .any(|glyph| glyph.0 == CupertinoIcon::Chevron)
}

/// B10 (High): the menu trigger must not append U+25BE (▾) to its text —
/// the sample/theme fonts in use lack that codepoint and render tofu.
/// The chevron must come from the icon font (`CupertinoIcon::Chevron`)
/// on its own entity instead.
#[test]
fn b10_menu_trigger_does_not_use_missing_glyph_codepoint() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoMenuAnchor::new("Menu Anchor")
            .items(["Archive", "Duplicate", "Flag"])
            .spawn(commands, parent, theme)
    });
    app.update();
    let trigger = descendant_with_part(&app, menu, CupertinoControlPart::MenuTrigger);
    // The trigger is a row container (label text + chevron icon
    // children) since the B10 fix, so the visible label is read from
    // the row's text child instead of the container itself. The
    // expectation is unchanged: no U+25BE in the visible label.
    let text = {
        let children = app
            .world()
            .entity(trigger)
            .get::<Children>()
            .expect("trigger row children");
        children
            .iter()
            .find_map(|child| app.world().entity(*child).get::<Text>())
            .map(|text| text.0.clone())
            .expect("trigger label text child")
    };
    assert!(
        !text.contains('\u{25be}'),
        "trigger text must not contain U+25BE (missing-glyph risk), got {text:?}"
    );
    assert!(
        has_chevron_icon_mut(&mut app),
        "the downward chevron must be a CupertinoIcon::Chevron glyph entity"
    );
}

/// B11 (Low): the menu trigger needs a visible affordance — a chevron
/// icon or its own background/border. Currently it is bare text with a
/// 44 dp hit area, so it reads as a heading until B10 lands.
#[test]
fn b11_menu_trigger_has_visible_affordance() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoMenuAnchor::new("Menu Anchor")
            .items(["Archive", "Duplicate", "Flag"])
            .spawn(commands, parent, theme)
    });
    app.update();
    let trigger = descendant_with_part(&app, menu, CupertinoControlPart::MenuTrigger);
    let has_surface = alpha(background(&app, trigger)) > 0.0
        || alpha(border_color(&app, trigger)) > 0.0
        || node(&app, trigger).border_radius != bevy::ui::BorderRadius::ZERO;
    assert!(
        has_surface || has_chevron_icon_mut(&mut app),
        "menu trigger must show a button affordance (surface or chevron icon)"
    );
}
