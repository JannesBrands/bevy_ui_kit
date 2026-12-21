//! Shared-fix regression tests for material actions (handoff from
//! `material_actions.md` / `material_foundations.md`).
//!
//! The two expectations below mirror the `audit_material_foundations.rs`
//! handoff tests (that file also covers share-icon/dialog findings owned
//! by other agents), so the segmented and common-button-root defects can
//! be confirmed and fixed in isolation from those findings.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic, clippy::too_many_lines)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{spawn_widget_frame, test_app_with_ui};

use bevy::prelude::{Node, Val};

use bevy_ui_material::components::actions::{
    Md3ButtonVariant, Md3CommonButton, Md3SegmentedButton, Md3SegmentedButtonState, SegmentedButton,
};

#[test]
fn segmented_selected_indices_reserve_the_checkmark_slot() {
    let mut app = test_app_with_ui();
    let group = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .selected([1])
            .spawn(commands, parent, theme)
    });
    let spec = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("segmented button spec");
    assert_eq!(spec.selected, vec![1]);
    let widths: Vec<f32> = spec
        .items
        .iter()
        .map(|item| {
            match app
                .world()
                .entity(*item)
                .get::<Node>()
                .expect("segment node")
                .width
            {
                Val::Px(px) => px,
                other => panic!("segment width should be fixed px, got {other:?}"),
            }
        })
        .collect();
    assert!(
        widths.iter().all(|width| *width >= 80.0),
        "segments selected via .selected([1]) must reserve checkmark+gap width, got {widths:?}"
    );
}

#[test]
fn common_button_root_does_not_shrink_below_intrinsic_width() {
    let mut app = test_app_with_ui();
    let button = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3CommonButton::new("Toggle light / dark")
            .variant(Md3ButtonVariant::Tonal)
            .spawn(commands, parent, theme)
    });
    let node = app
        .world()
        .entity(button)
        .get::<Node>()
        .expect("button root node");
    assert_eq!(
        node.flex_shrink, 0.0,
        "common button root must opt out of flex shrinking so wrap rows wrap whole buttons"
    );
}
