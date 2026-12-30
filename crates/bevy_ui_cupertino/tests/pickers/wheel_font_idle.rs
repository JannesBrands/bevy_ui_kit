//! Wheel font-resolution and idle-write regression tests, split
//! out of `wheel_and_picker.rs` for the per-file LOC limit.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, Node, UiTransform};

use bevy_ui_cupertino::components::pickers::{CupertinoPicker, CupertinoWheelItemText};

use super::common::{children_of, pickers_test_app, root, theme};
use super::helpers::wheel_column;
use super::spawn_picker;

/// Rows spawned after the theme settled must still resolve the
/// registry font: the spawn placeholder is the ambient default
/// font, and only the font sync's projection replaces it — gated
/// on theme/scale edits plus newly added rows, so a late spawn
/// resolves on arrival instead of painting in the default font.
#[test]
fn picker_rows_spawned_late_resolve_registry_font() {
    use bevy::asset::Assets;
    use bevy::text::{Font, FontSource, TextFont};
    use bevy_ui_cupertino::CupertinoFontRegistry;

    let mut app = pickers_test_app();
    app.insert_resource(Assets::<Font>::default());
    let font = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(Vec::new()));
    app.insert_resource(CupertinoFontRegistry::new().with_system_fonts(font.clone(), font.clone()));
    // Warm up past the theme's first-change frame so the font sync
    // is settled when the picker spawns.
    app.update();
    app.update();
    app.update();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["One", "Two", "Three"])
            .initial_index(1),
    );
    app.update();
    let column = wheel_column(&app, picker);
    let row = children_of(&app, column)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.label == "Two")
        })
        .expect("centred row");
    let resolved = app
        .world()
        .entity(row)
        .get::<TextFont>()
        .expect("row font")
        .font
        .clone();
    assert_eq!(
        resolved,
        FontSource::Handle(font),
        "late-spawned rows resolve the registry font on arrival"
    );
}

/// Settled wheels must not mark their painted components changed on
/// idle frames: the paint sync (row tops/scales/colours/padding,
/// overlay fill) and the font sync write only on divergence.
#[test]
fn settled_wheels_do_not_write_on_idle_frames() {
    use bevy::ecs::query::{Changed, With};
    use bevy::ecs::system::Query;
    use bevy::prelude::TextColor;
    use bevy_ui_cupertino::components::pickers::{
        CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime, CupertinoTimerPicker,
        CupertinoTimerPickerMode, CupertinoWheelState,
    };
    use bevy_ui_foundation::scroll::ScrollViewState;

    #[derive(bevy::ecs::resource::Resource, Default)]
    struct IdleProbe {
        frames: Vec<(usize, usize, usize, usize, usize, usize)>,
    }
    fn probe(
        nodes: Query<(), (With<CupertinoWheelItemText>, Changed<Node>)>,
        texts: Query<(), (With<CupertinoWheelItemText>, Changed<Text>)>,
        colors: Query<(), (With<CupertinoWheelItemText>, Changed<TextColor>)>,
        transforms: Query<(), (With<CupertinoWheelItemText>, Changed<UiTransform>)>,
        backgrounds: Query<(), Changed<BackgroundColor>>,
        states: Query<(), (With<CupertinoWheelState>, Changed<ScrollViewState>)>,
        mut probe: bevy::ecs::system::ResMut<IdleProbe>,
    ) {
        probe.frames.push((
            nodes.iter().count(),
            texts.iter().count(),
            colors.iter().count(),
            transforms.iter().count(),
            backgrounds.iter().count(),
            states.iter().count(),
        ));
    }

    let mut app = pickers_test_app();
    app.insert_resource(IdleProbe::default());
    app.add_systems(bevy::app::Last, probe);
    let parent = root(&mut app);
    let theme = theme(&app);
    let _date = {
        let mut commands = app.world_mut().commands();
        CupertinoDatePicker::new(
            CupertinoDatePickerMode::DateAndTime,
            CupertinoDateTime::new(2024, 6, 15, 14, 30, 0),
        )
        .spawn(&mut commands, parent, &theme)
    };
    let _timer = {
        let mut commands = app.world_mut().commands();
        CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661).spawn(
            &mut commands,
            parent,
            &theme,
        )
    };
    // Settle spawn/layout/font projections, then watch clean frames.
    for _ in 0..6 {
        app.update();
    }
    app.world_mut().resource_mut::<IdleProbe>().frames.clear();
    for _ in 0..5 {
        app.update();
    }
    let frames = app.world().resource::<IdleProbe>().frames.clone();
    assert_eq!(frames.len(), 5);
    for (nodes, texts, colors, transforms, backgrounds, states) in &frames {
        assert_eq!(
            (nodes, texts, colors, transforms, backgrounds, states),
            (&0, &0, &0, &0, &0, &0),
            "settled wheels wrote painted components on an idle frame"
        );
    }
}

/// Snapshot of every band copy of one wheel: kind, slot, text, visibility.
fn band_copy_snapshot(
    app: &mut bevy::app::App,
    picker: bevy::ecs::entity::Entity,
) -> Vec<(
    bevy_ui_cupertino::components::pickers::BandContainerKind,
    usize,
    String,
    bevy::prelude::Visibility,
)> {
    use bevy_ui_cupertino::components::pickers::CupertinoWheelBandCopy;
    let mut query = app
        .world_mut()
        .query::<(&CupertinoWheelBandCopy, &Text, &bevy::prelude::Visibility)>();
    query
        .iter(app.world_mut())
        .filter(|(copy, ..)| copy.wheel == picker)
        .map(|(copy, text, visibility)| (copy.kind, copy.slot, text.0.clone(), *visibility))
        .collect()
}

/// Visible copy texts of one band region.
fn visible_band_texts(
    app: &mut bevy::app::App,
    picker: bevy::ecs::entity::Entity,
    kind: bevy_ui_cupertino::components::pickers::BandContainerKind,
) -> Vec<String> {
    band_copy_snapshot(app, picker)
        .into_iter()
        .filter(|(k, _, _, v)| *k == kind && *v == bevy::prelude::Visibility::Visible)
        .map(|(_, _, text, _)| text)
        .collect()
}

/// Parks the (single) wheel `items` item extents from the start.
fn park_wheel_at(app: &mut bevy::app::App, items: f32) {
    use bevy_ui_foundation::scroll::ScrollViewState;
    let mut query = app.world_mut().query::<&mut ScrollViewState>();
    let mut state = query.iter_mut(app.world_mut()).next().expect("wheel state");
    state.offset.y = items * 32.0;
}

/// Asserts no band copy of the wheel carries an accessibility node.
fn assert_copies_have_no_a11y(app: &mut bevy::app::App, picker: bevy::ecs::entity::Entity) {
    use bevy_ui_cupertino::components::pickers::CupertinoWheelBandCopy;
    let mut query = app
        .world_mut()
        .query::<(bevy::ecs::entity::Entity, &CupertinoWheelBandCopy)>();
    let copy_entities: Vec<_> = query
        .iter(app.world_mut())
        .filter(|(_, copy)| copy.wheel == picker)
        .map(|(entity, _)| entity)
        .collect();
    for entity in copy_entities {
        assert!(
            app.world()
                .entity(entity)
                .get::<bevy::a11y::AccessibilityNode>()
                .is_none(),
            "band copies must not add accessibility nodes"
        );
    }
}

/// Alpha of one pool row's original text colour by label.
fn pool_row_alpha(app: &bevy::app::App, column: bevy::ecs::entity::Entity, label: &str) -> f32 {
    use bevy::prelude::TextColor as TextColorComp;
    use bevy_ui_cupertino::components::pickers::CupertinoWheelItemText;
    let row = children_of(app, column)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.label == label)
        })
        .expect("pool row");
    app.world()
        .entity(row)
        .get::<TextColorComp>()
        .expect("row colour")
        .0
        .to_srgba()
        .alpha
}

/// Flutter's `_paintChildWithMagnifier` split (taken for
/// `useMagnifier || overAndUnderCenterOpacity < 1` at every offset):
/// inCenter rows — at rest the centre row and both neighbours —
/// paint through their copies (magnified inside the band, clipped
/// cylindrical outside) and their originals hide; rows outside the
/// centre paint whole. Copies carry no accessibility nodes.
#[test]
fn magnifier_band_copies_follow_flutter_split() {
    use bevy_ui_cupertino::components::pickers::BandContainerKind;

    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..12).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(4)
            .use_magnifier(true)
            .magnification(1.1),
    );

    // At rest (exact offset, m=1.1): Item 3/4/5 are inCenter.
    let column = wheel_column(&app, picker);
    let band_texts = visible_band_texts(&mut app, picker, BandContainerKind::Band);
    for label in ["Item 3", "Item 4", "Item 5"] {
        assert!(
            band_texts.iter().any(|t| t == label),
            "band at rest: {band_texts:?}"
        );
        assert_eq!(
            pool_row_alpha(&app, column, label),
            0.0,
            "{label} original hides at rest"
        );
    }
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::TopOutside),
        vec!["Item 3".to_owned()],
        "top-outside copy at rest"
    );
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::BottomOutside),
        vec!["Item 5".to_owned()],
        "bottom-outside copy at rest (Item 4's below-band part is empty)"
    );
    // Item 2 is outside the centre: its original paints.
    assert!(
        pool_row_alpha(&app, column, "Item 2") > 0.0,
        "outside row paints whole"
    );
    assert_copies_have_no_a11y(&mut app, picker);

    // Park the wheel 0.3 items past Item 4 (zero-dt test clock keeps
    // the fractional offset in place): Item 3 leaves the centre
    // (top above band_top - E) and its original paints again;
    // Item 4/5 straddle the band edges through their copies.
    park_wheel_at(&mut app, 4.3);
    app.update();
    app.update();

    let band_texts = visible_band_texts(&mut app, picker, BandContainerKind::Band);
    for label in ["Item 4", "Item 5"] {
        assert!(
            band_texts.iter().any(|t| t == label),
            "band: {band_texts:?}"
        );
        assert_eq!(
            pool_row_alpha(&app, column, label),
            0.0,
            "{label} original hides"
        );
    }
    assert!(
        !band_texts.iter().any(|t| t == "Item 3"),
        "Item 3 left the band: {band_texts:?}"
    );
    assert!(
        pool_row_alpha(&app, column, "Item 3") > 0.0,
        "Item 3 original paints again"
    );
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::TopOutside),
        vec!["Item 4".to_owned()]
    );
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::BottomOutside),
        vec!["Item 5".to_owned()]
    );
    assert_copies_have_no_a11y(&mut app, picker);

    // Back on an exact item offset the split is static: Item 4/5/6
    // are inCenter through their copies.
    park_wheel_at(&mut app, 5.0);
    app.update();
    app.update();
    let band_texts = visible_band_texts(&mut app, picker, BandContainerKind::Band);
    for label in ["Item 4", "Item 5", "Item 6"] {
        assert!(
            band_texts.iter().any(|t| t == label),
            "band at rest: {band_texts:?}"
        );
    }
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::TopOutside),
        vec!["Item 4".to_owned()]
    );
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::BottomOutside),
        vec!["Item 6".to_owned()]
    );
}

/// The default `CupertinoPicker` (magnifier off, magnification 1.0,
/// centre opacity 0.447) takes Flutter's split path too: between
/// items both straddling rows paint through their copies.
#[test]
fn default_picker_splits_at_band_between_items() {
    use bevy_ui_cupertino::components::pickers::BandContainerKind;

    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..12).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(4),
    );
    park_wheel_at(&mut app, 4.3);
    app.update();
    app.update();

    let column = wheel_column(&app, picker);
    let band_texts = visible_band_texts(&mut app, picker, BandContainerKind::Band);
    for label in ["Item 4", "Item 5"] {
        assert!(
            band_texts.iter().any(|t| t == label),
            "band: {band_texts:?}"
        );
        assert_eq!(
            pool_row_alpha(&app, column, label),
            0.0,
            "{label} original hides"
        );
    }
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::TopOutside),
        vec!["Item 4".to_owned()]
    );
    assert_eq!(
        visible_band_texts(&mut app, picker, BandContainerKind::BottomOutside),
        vec!["Item 5".to_owned()]
    );
    assert!(
        pool_row_alpha(&app, column, "Item 3") > 0.0,
        "outside row paints whole"
    );
}

/// With centre opacity 1 and no magnifier nothing splits and
/// nothing dims (Flutter paints whole cylindrical rows).
#[test]
fn opacity_one_without_magnifier_never_splits() {
    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..12).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(4)
            .over_and_under_center_opacity(1.0),
    );
    park_wheel_at(&mut app, 4.3);
    app.update();
    app.update();

    assert!(
        band_copy_snapshot(&mut app, picker).is_empty(),
        "no band copies spawn without a split path: {:?}",
        band_copy_snapshot(&mut app, picker)
    );
    let column = wheel_column(&app, picker);
    for label in ["Item 4", "Item 5"] {
        let alpha = pool_row_alpha(&app, column, label);
        assert!(
            alpha > 0.9,
            "{label} original paints whole at alpha {alpha}"
        );
    }
}

/// For every row, the visibly painted copies must match Flutter's
/// `_paintChildWithMagnifier` rule reimplemented here from
/// `list_wheel_viewport.dart:937-983`: inCenter rows have exactly
/// one band painter (and their original hides), rows with a visible
/// cylindrical part outside the band have exactly one outside
/// painter on the correct side, and every other row paints through
/// its original alone.
#[test]
fn band_painters_match_flutter_rule_over_full_item() {
    use bevy_ui_cupertino::components::pickers::CupertinoWheelState;

    for magnification in [1.0_f32, 1.119, 1.5, 2.0] {
        let mut app = pickers_test_app();
        let labels: Vec<String> = (0..12).map(|index| format!("Item {index}")).collect();
        let picker = spawn_picker(
            &mut app,
            &CupertinoPicker::new()
                .items(labels.iter().map(String::as_str))
                .initial_index(4)
                .use_magnifier(true)
                .magnification(magnification),
        );
        let column = wheel_column(&app, picker);
        let (height, extent) = {
            let wheel = app
                .world()
                .entity(picker)
                .get::<CupertinoWheelState>()
                .expect("wheel state");
            (wheel.drum_height(), wheel.item_extent())
        };
        let mut offsets: Vec<f32> = Vec::new();
        for step in 0..=20 {
            #[allow(clippy::cast_precision_loss)]
            let fraction = step as f32 * 0.05;
            offsets.push(4.0 + fraction);
            offsets.push(5.0 - fraction);
        }
        offsets.push(0.0);
        offsets.push(11.0);
        for offset in offsets {
            assert_painters_at_offset(
                &mut app,
                picker,
                column,
                offset,
                height,
                extent,
                magnification,
            );
        }
    }
}

/// Flutter's expected painters for one row (see the test above):
/// `(in_band, outside_top, outside_bottom)`.
fn expected_band_painters(
    distance: f32,
    drum_height: f32,
    item_extent: f32,
    magnification: f32,
) -> (bool, bool, bool) {
    let centre = drum_height / 2.0;
    let magnified_extent = item_extent * magnification;
    let band_top = centre - magnified_extent / 2.0;
    let band_bottom = centre + magnified_extent / 2.0;
    let top = distance.mul_add(item_extent, centre) - item_extent / 2.0;
    let in_center = top >= band_top - magnified_extent && top <= band_bottom;
    let outside_top = in_center && top <= band_top && top < band_top;
    let outside_bottom = in_center && top > band_top && top + item_extent > band_bottom;
    (in_center, outside_top, outside_bottom)
}

/// Parks the wheel at `offset` items and asserts every pool row's
/// visible painters match `expected_band_painters`.
fn assert_painters_at_offset(
    app: &mut bevy::app::App,
    picker: bevy::ecs::entity::Entity,
    column: bevy::ecs::entity::Entity,
    offset: f32,
    height: f32,
    extent: f32,
    magnification: f32,
) {
    use bevy::prelude::Visibility;
    use bevy_ui_cupertino::components::pickers::{BandContainerKind, CupertinoWheelItemText};

    park_wheel_at(app, offset);
    app.update();
    app.update();

    let snapshot = band_copy_snapshot(app, picker);
    let visible_count = |kind: BandContainerKind, label: &str| {
        snapshot
            .iter()
            .filter(|(k, _, text, v)| *k == kind && text == label && *v == Visibility::Visible)
            .count()
    };
    let mut expected_band_total = 0_usize;
    let rows = children_of(app, column);
    for row in &rows {
        let Some(item) = app.world().entity(*row).get::<CupertinoWheelItemText>() else {
            continue;
        };
        let Some(index) = item.logical_index else {
            continue;
        };
        let label = item.label.clone();
        #[allow(clippy::cast_precision_loss)]
        let distance = index as f32 - offset;
        let (in_band, outside_top, outside_bottom) =
            expected_band_painters(distance, height, extent, magnification);
        if in_band {
            expected_band_total += 1;
        }
        assert_eq!(
            visible_count(BandContainerKind::Band, &label),
            usize::from(in_band),
            "m={magnification} offset={offset} row={label} band painters"
        );
        assert_eq!(
            visible_count(BandContainerKind::TopOutside, &label),
            usize::from(outside_top),
            "m={magnification} offset={offset} row={label} top-outside painters"
        );
        assert_eq!(
            visible_count(BandContainerKind::BottomOutside, &label),
            usize::from(outside_bottom),
            "m={magnification} offset={offset} row={label} bottom-outside painters"
        );
        let alpha = pool_row_alpha(app, column, &label);
        if in_band {
            assert_eq!(
                alpha, 0.0,
                "m={magnification} offset={offset} row={label} original hides"
            );
        } else if distance.abs() <= 5.0 {
            // Within the cylinder limb (|angle| <= pi/2 at ~6.4
            // items for this drum): farther pool rows legitimately
            // cull to opacity 0.
            assert!(
                alpha > 0.0,
                "m={magnification} offset={offset} row={label} original paints"
            );
        }
    }
    let visible_band_total = snapshot
        .iter()
        .filter(|(k, _, _, v)| *k == BandContainerKind::Band && *v == Visibility::Visible)
        .count();
    assert_eq!(
        visible_band_total, expected_band_total,
        "m={magnification} offset={offset} total band painters"
    );
}

/// Raising the magnification at runtime grows the copy pools on
/// demand (spawn sizing covers only the spawn magnification).
#[test]
fn band_pools_grow_when_magnification_rises_at_runtime() {
    use bevy_ui_cupertino::components::pickers::BandContainerKind;

    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..12).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(4)
            .use_magnifier(true)
            .magnification(1.0),
    );
    {
        let mut query =
            app.world_mut()
                .query::<&mut bevy_ui_cupertino::components::pickers::CupertinoWheelState>();
        for mut wheel in query.iter_mut(app.world_mut()) {
            if wheel.item_count() > 0 {
                *wheel = std::mem::take(&mut *wheel).with_magnification(2.0);
            }
        }
    }
    // At m=2.0 a fractional offset has up to 5 inCenter rows — more
    // than the 3 band slots spawned at m=1.0.
    park_wheel_at(&mut app, 4.5);
    app.update();
    app.update();
    app.update();
    let visible_band = visible_band_texts(&mut app, picker, BandContainerKind::Band);
    assert!(
        visible_band.len() >= 4,
        "band pools grew for m=2.0: {visible_band:?}"
    );
}
