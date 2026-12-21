//! Shared-widget handoff tests for the Material Foundations sample audit
//! (batches 15–17). Each test here pins a defect in the *widget* layer
//! that the samples cannot fix locally; they are expected to FAIL until
//! the shared fix lands. Sample-side fixes and their tests live in
//! `crates/widget_samples/tests/audit_material_foundations.rs` and in the
//! sample routes under `crates/widget_samples/src/samples/material/foundations/`.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::too_many_lines
)]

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
use common::{spawn_ui_frame, spawn_widget_frame, test_app_with_ui};

use bevy::prelude::{Node, Val};
use bevy::ui_widgets::ModalDialogBarrier;

use bevy_ui_material::components::actions::{
    Md3ButtonVariant, Md3CommonButton, Md3SegmentedButton, Md3SegmentedButtonState, SegmentedButton,
};
use bevy_ui_material::components::containment::Md3Dialog;

/// B16-03 (shared): `Md3SegmentedButton::selected([1])` sets only
/// `spec.selected`; the width measurement in `segmented_segment_width`
/// reserves the leading checkmark slot only for seeds whose
/// `segment.selected` flag is set, so a group selected purely via
/// `.selected(..)` is measured too narrow and the selected segment's
/// checkmark+label overflows into its neighbour.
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
    // Max intrinsic over all segments with the selected segment's slot
    // shown: padding (24) + icon (18) + gap (8) + the longest label
    // ("Month"/"Week") clears 80dp once the checkmark slot is reserved.
    assert!(
        widths.iter().all(|width| *width >= 80.0),
        "segments selected via .selected([1]) must reserve checkmark+gap width, got {widths:?}"
    );
}

/// F21 (shared): `Md3IconId::Share` is a named builtin, but the canonical
/// `MATERIAL_SYMBOL_GLYPHS` table has no "share" entry, so the default
/// registry resolves it to `Missing` and `material_symbol_glyph` falls
/// back to the bullet the Material Symbols font does not contain (tofu).
#[cfg(feature = "default-assets")]
#[test]
fn share_icon_resolves_to_a_glyph_in_the_default_registry() {
    use bevy_ui_material::core::assets::{Md3IconId, Md3IconRegistry, Md3IconResolution};
    use bevy_ui_material::material_symbol_glyph;
    let registry = Md3IconRegistry::with_default_assets();
    assert!(
        matches!(
            registry.resolve(&Md3IconId::Share),
            Md3IconResolution::Glyph(_)
        ),
        "Share must resolve to a glyph in the default registry, got {:?}",
        registry.resolve(&Md3IconId::Share)
    );
    assert_ne!(
        material_symbol_glyph(&Md3IconId::Share),
        "\u{2022}",
        "Share must resolve to its Material Symbols codepoint, not the bullet fallback"
    );
}

/// B16-06 (shared): spawning a *closed* dialog installs the modal scrim
/// (and with it the `ModalDialogBarrier`/focus trap) anyway, which logs
/// `NoFocusableEntities` because no visible focusable exists at rest.
/// A closed dialog must not install a modal barrier.
#[test]
fn closed_dialog_installs_no_modal_barrier() {
    let mut app = test_app_with_ui();
    let _dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .open(false)
            .title("Themed dialog")
            .supporting_text("Closed dialogs should stay inert.")
            .actions([
                bevy_ui_material::components::containment::Md3DialogAction::new("Cancel"),
                bevy_ui_material::components::containment::Md3DialogAction::new("Confirm"),
            ])
            .spawn(parent, theme)
    });
    let world = app.world_mut();
    let mut barriers = world.query::<&ModalDialogBarrier>();
    assert_eq!(
        barriers.iter(world).count(),
        0,
        "a closed dialog must not install a ModalDialogBarrier/focus trap"
    );
}

/// Systemic button-wrap (shared root cause, batches 15–17): the common
/// button footprint root has no `flex_shrink: 0` and its label may
/// shrink, so a wrap row crushes buttons mid-label instead of wrapping
/// whole buttons. The sample routes work around this in
/// `helpers::action_button`; the widget itself must not shrink.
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
