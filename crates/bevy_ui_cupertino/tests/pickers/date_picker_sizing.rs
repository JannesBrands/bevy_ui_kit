//! Date picker sizing + medium-column unboundedness tests
//! (CUP-03/CUP-04, WP-23-8), split out of `date_picker.rs` to
//! keep that file under the 1,000-line limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::math::Vec2;
use bevy::ui::{Node, Val};

use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDatePickerState,
    CupertinoDateTime, CupertinoWheelLayout, DATE_PICKER_HEIGHT, DEFAULT_ITEM_EXTENT,
};

use super::common::{pickers_test_app, wheel};
use super::date_picker::{date_column_wheel, spawn_date_picker};
use super::{drag, settle};

#[test]
fn medium_date_column_is_unbounded_and_pivot_rebased() {
    // CUP-04 (Flutter `date_picker.dart:877-898,753`): the medium
    // column is an unbounded builder — `total_count: None` on the
    // snap — pivoted onto the spawn selection, so its live offset
    // sits at 0 px instead of ≈140M px (where `f32` spacing is
    // 16 px = half a 32 px item). No node materializes the
    // ≈233M px domain extent; the symbolic pixel range lives in
    // the pinned scroll extents only.
    use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollViewState};

    let mut app = pickers_test_app();
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(
            CupertinoDatePickerMode::DateAndTime,
            CupertinoDateTime::new(2024, 6, 15, 13, 30, 0),
        ),
    );
    let date_wheel = date_column_wheel(&app, picker, CupertinoDateColumn::Date);
    let wheel_state = wheel(&app, date_wheel);
    let selected = wheel_state.selected_index();
    assert!(
        selected > 4_000_000,
        "domain index far from zero: {selected}"
    );

    let snap = app
        .world()
        .entity(date_wheel)
        .get::<FixedExtentSnap>()
        .expect("date wheel snap");
    assert_eq!(snap.total_count, None, "medium column snap is unbounded");
    assert_eq!(snap.index_offset, i64::try_from(selected).unwrap());
    // Precision at the pivot: one item is exactly 32 px, no 16 px
    // `f32` quantization of the ≈140M px spawn offset.
    assert_eq!(
        snap.offset_for_index(snap.index_offset + 1) - snap.offset_for_index(snap.index_offset),
        DEFAULT_ITEM_EXTENT
    );
    assert_eq!(
        snap.selected_index(DEFAULT_ITEM_EXTENT),
        Some(snap.index_offset + 1)
    );

    let scroll = app
        .world()
        .entity(date_wheel)
        .get::<ScrollViewState>()
        .expect("date wheel scroll state");
    assert_eq!(scroll.offset.y, 0.0, "spawn offset rebased onto the pivot");
    assert_eq!(wheel_state.offset_px(), 0.0);
    // The symbolic domain range: a negative minimum at the first
    // representable day, content ending at the last row + viewport.
    assert_eq!(scroll.min_extent.y, snap.offset_for_index(0));
    assert!(scroll.min_extent.y < -100_000_000.0);
    assert_eq!(
        scroll.content_extent.y,
        snap.offset_for_index(i64::try_from(wheel_state.item_count() - 1).unwrap())
            + DATE_PICKER_HEIGHT
    );

    // The spacer node is one drum tall — nothing materializes the
    // 233M px extent in layout.
    let layout = app
        .world()
        .entity(date_wheel)
        .get::<CupertinoWheelLayout>()
        .expect("date wheel layout");
    let spacer = app.world().entity(layout.spacer).get::<Node>().unwrap();
    assert_eq!(spacer.height, Val::Px(DATE_PICKER_HEIGHT));

    // Scroll/snap behaviour is unchanged around the pivot: a
    // one-item drag advances the medium date by exactly one day
    // and settles at exactly +32 px (the 1 px mouse hit-slop is
    // snapped away by the fixed-extent settle over `settle`).
    drag(&mut app, date_wheel, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    app.update();
    // Release the drag (zero-velocity) so the fixed-extent snap
    // settles the remaining 1 px slop onto the item boundary.
    app.world_mut()
        .trigger(bevy::picking::events::PointerDragEnd {
            entity: date_wheel,
            pointer: super::pointer(),
            button: bevy::picking::pointer::PointerButton::Primary,
            distance: Vec2::new(0.0, -DEFAULT_ITEM_EXTENT),
        });
    app.update();
    settle(&mut app);
    assert_eq!(wheel(&app, date_wheel).selected_index(), selected + 1);
    assert_eq!(wheel(&app, date_wheel).offset_px(), DEFAULT_ITEM_EXTENT);
    let state = app
        .world()
        .entity(picker)
        .get::<CupertinoDatePickerState>()
        .expect("date picker state");
    assert_eq!(
        state.date_time(),
        CupertinoDateTime::new(2024, 6, 16, 13, 30, 0)
    );
}

#[test]
fn date_picker_sizes_to_parent_by_default() {
    // CUP-03 (Flutter `date_picker.dart:232-233`): sizes itself to
    // its parent by default; explicit builder sizes win.
    let mut app = pickers_test_app();
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::DateAndTime, initial),
    );
    let node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));

    let picker = spawn_date_picker(
        &mut app,
        &CupertinoDatePicker::new(CupertinoDatePickerMode::DateAndTime, initial)
            .width(400.0)
            .height(150.0),
    );
    let node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(400.0));
    assert_eq!(node.height, Val::Px(150.0));
}
