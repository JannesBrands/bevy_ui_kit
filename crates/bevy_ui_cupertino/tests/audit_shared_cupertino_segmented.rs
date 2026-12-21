//! Shared-code regression tests for the classic Cupertino segmented
//! control (audit_shared_cupertino_segmented):
//!
//! - Post-layout measured adoption must never shrink the shared
//!   segment basis below the unwrapped label intrinsic plus the
//!   8 dp-per-side minimum inset (a wrapped first layout must not
//!   lock the segment at its wrapped width).
//! - A disabled+selected segment must keep readable text contrast
//!   (>= 3.0) in both light and dark appearance.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, Node, Val};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedControl, CupertinoSegmentedControlState,
};
use bevy_ui_cupertino::foundations::CupertinoBrightness;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use common::{selection_test_app, spawn_widget, theme};

fn segment_with_part(app: &App, control: Entity, value: u32) -> Entity {
    let children: Vec<Entity> = app
        .world()
        .entity(control)
        .get::<Children>()
        .expect("control children")
        .iter()
        .collect();
    children
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoControlPart>()
                .is_some_and(|part| matches!(part, CupertinoControlPart::Segment(v) if *v == value))
        })
        .expect("segment entity")
}

fn flex_basis_px(app: &App, segment: Entity) -> f32 {
    match app
        .world()
        .entity(segment)
        .get::<Node>()
        .expect("node")
        .flex_basis
    {
        Val::Px(px) => px,
        other => panic!("segment flex_basis must be px, got {other:?}"),
    }
}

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

/// A wrapped first layout (tiny measured width on the widest label)
/// must not shrink the shared basis: every segment keeps at least
/// the widest label's unwrapped approximate intrinsic + 16 dp inset,
/// and all segments share that one basis (Flutter equal-width parity).
#[test]
fn classic_measured_adoption_never_shrinks_below_unwrapped_intrinsic_plus_inset() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    app.world_mut().flush();

    let font_size = theme(&app).text_theme.text.font_size;
    let widest_unwrapped = 5.0 * font_size * 0.55;
    let floor = widest_unwrapped + 16.0;

    let widest = segment_with_part(&app, control, 2);
    let spawn_basis = flex_basis_px(&app, widest);
    assert!(
        spawn_basis >= floor - 0.5,
        "spawn basis {spawn_basis:.1} must reserve 8 dp inset per side beyond \
         the widest unwrapped intrinsic {widest_unwrapped:.1}"
    );

    // Simulate a first layout that wrapped the widest label onto two
    // lines: the shaped layout reports only the wrapped line width.
    app.world_mut().entity_mut(widest).insert(TextLayoutInfo {
        size: Vec2::new(10.0, 40.0),
        scale_factor: 1.0,
        ..TextLayoutInfo::default()
    });
    // And a root layout narrower than the intrinsic total (loose,
    // shrink-wrapped root): adoption must not cap the basis at the
    // root-derived per-segment share either.
    app.world_mut().entity_mut(control).insert(ComputedNode {
        size: Vec2::new(120.0, 28.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    app.update();

    for value in 0..3_u32 {
        let segment = segment_with_part(&app, control, value);
        let _ = segment; // basis read below via shared state comparison
        let basis = flex_basis_px(&app, segment);
        assert!(
            basis >= floor - 0.5,
            "segment {value} basis {basis:.1} shrank below unwrapped intrinsic \
             + inset floor {floor:.1} after wrapped-layout adoption"
        );
        assert!(
            (basis - spawn_basis).abs() <= 1.0,
            "segment {value} basis {basis:.1} must stay at the shared widest \
             basis {spawn_basis:.1} (equal segments)"
        );
    }
}

/// Disabled+selected contrast must hold in dark appearance too, not
/// only for the default light theme pinned by B8.
#[test]
fn disabled_selected_segment_contrast_holds_in_dark_appearance() {
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "Auto"), (1, "Light"), (2, "Dark")], Some(1))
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
    let tc = resolved.resolved_color(&text).to_srgba();
    let text_rgb = [
        tc.red * tc.alpha + bg_rgb[0] * (1.0 - tc.alpha),
        tc.green * tc.alpha + bg_rgb[1] * (1.0 - tc.alpha),
        tc.blue * tc.alpha + bg_rgb[2] * (1.0 - tc.alpha),
    ];
    let ratio = contrast(text_rgb, bg_rgb);
    assert!(
        ratio >= 3.0,
        "dark disabled+selected contrast {ratio:.2} (bg {bg_rgb:?}, text {text_rgb:?}) must be >= 3.0"
    );
}
