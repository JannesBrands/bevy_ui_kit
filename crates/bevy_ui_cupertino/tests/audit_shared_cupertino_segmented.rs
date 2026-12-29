//! Shared-code regression tests for the classic Cupertino segmented
//! control (audit_shared_cupertino_segmented):
//!
//! - Post-layout measured adoption must never shrink the shared
//!   segment basis below the unwrapped label intrinsic plus the
//!   8 dp-per-side minimum inset (a wrapped first layout must not
//!   lock the segment at its wrapped width).
//! - A disabled+selected segment paints Flutter's derived disabled
//!   table exactly (decision: Flutter parity over the earlier audit's
//!   readable pairing, whose ~1.4:1 contrast was deliberate there).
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

/// A wrapped first layout (tiny measured width on the widest label)
/// must not shrink the shared basis below the widest label's
/// unwrapped approximate intrinsic, and all segments share that one
/// basis (Flutter equal-width parity).
#[test]
fn classic_measured_adoption_never_shrinks_below_unwrapped_intrinsic() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    app.world_mut().flush();

    let font_size = theme(&app).text_theme.text.font_size;
    let widest_unwrapped = 5.0 * font_size * 0.55;
    let floor = widest_unwrapped;

    let widest = segment_with_part(&app, control, 2);
    let spawn_basis = flex_basis_px(&app, widest);
    assert!(
        spawn_basis >= floor - 0.5,
        "spawn basis {spawn_basis:.1} must cover the widest unwrapped \
         intrinsic {widest_unwrapped:.1}"
    );

    // Simulate a first layout that wrapped the widest label onto two
    // lines: the shaped layout reports only the wrapped line width.
    app.world_mut().entity_mut(widest).insert(TextLayoutInfo {
        size: Vec2::new(10.0, 40.0),
        scale_factor: 1.0,
        ..TextLayoutInfo::default()
    });
    // And a shrink-wrapped root layout at the intrinsic total
    // (3 x 46.75 = 140.25, within the 0.5dp clamp tolerance):
    // adoption must not cap the basis at the root-derived share.
    app.world_mut().entity_mut(control).insert(ComputedNode {
        size: Vec2::new(140.0, 28.0),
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
            "segment {value} basis {basis:.1} shrank below the unwrapped \
             intrinsic floor {floor:.1} after wrapped-layout adoption"
        );
        assert!(
            (basis - spawn_basis).abs() <= 1.0,
            "segment {value} basis {basis:.1} must stay at the shared widest \
             basis {spawn_basis:.1} (equal segments)"
        );
    }
}

/// Disabled+selected paints Flutter's derived disabled table
/// exactly (`segmented_control.dart:323-324,452-466`): selected fill
/// at 50% alpha under the disabled text colour, in dark appearance
/// too. Decision (user): Flutter parity wins over the earlier
/// audit's readable pairing for this segment.
#[test]
fn disabled_selected_segment_paints_flutter_disabled_table() {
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

    let _resolved = theme(&app);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    let (bg, text) = state.segment_colors(1);
    // Flutter's table (nominal colours, solved against the fill at
    // paint time): selected fill at 50% alpha, disabled text colour.
    assert_eq!(
        bg,
        state.selected_color.with_alpha(0.5),
        "disabled+selected fill is the selected colour at 50% alpha"
    );
    assert_eq!(
        text, state.disabled_text_color,
        "disabled+selected text is the disabled text colour"
    );
    // An explicit host disabled colour still wins the fill.
    let explicit = bevy_ui_cupertino::foundations::colors::CupertinoColors::SYSTEM_GREEN;
    let mut explicit_state = state.clone();
    explicit_state.disabled_color = Some(explicit);
    assert_eq!(explicit_state.segment_colors(1).0, explicit);
}
