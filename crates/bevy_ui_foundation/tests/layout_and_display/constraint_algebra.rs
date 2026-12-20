//! WP-1 constraint algebra, quick-win spawn mappings, and sanitizing tests.
//!
//! Expected values mirror Flutter's `rendering/box.dart` (`BoxConstraints`),
//! `rendering/flex.dart` (`VerticalDirection` flips), `widgets/basic.dart`
//! (Flex.clipBehavior / Spacer flex assert), and
//! `rendering/shifted_box.dart` (directional padding resolution).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::math::Vec2;
use bevy::ui::{AlignItems, FlexDirection, Overflow, UiRect, Val};
use bevy_ui_foundation::prelude::*;

use super::common::{node, spawn_root, test_app};

#[test]
fn box_constraints_new_normalizes_like_flutter() {
    // Flutter `normalize()` (`rendering/box.dart:632`): the maximum rises to
    // the minimum, it does not lower the minimum. The doc example at
    // `box.dart:536` calls min 100 / max 90 non-normalized. `min > max` is
    // normalized away without asserting (WP-1/C26 simplification); a
    // negative extent would assert in debug — see the should-panic tests
    // below and the release-clamp counterpart.
    let normalized = BoxConstraints::new(100.0, 90.0, 0.0, 50.0);
    assert_eq!(normalized.min_width, 100.0);
    assert_eq!(normalized.max_width, 100.0);
    assert_eq!(normalized.min_height, 0.0);
    assert_eq!(normalized.max_height, 50.0);
    assert!(normalized.is_normalized());

    // A struct literal bypasses `new`, so `normalize()` sanitizes it and
    // `is_normalized()` reports the raw state first.
    let literal = BoxConstraints {
        min_width: 100.0,
        max_width: 90.0,
        min_height: -5.0,
        max_height: 50.0,
    };
    assert!(!literal.is_normalized());
    assert_eq!(literal.normalize(), normalized);
    assert!(BoxConstraints::loose(10.0, 10.0).is_normalized());
}

#[test]
fn box_constraints_deflate_loosen_tighten_enforce_match_flutter() {
    // `deflate` (`box.dart:200-213`): minima drop by the edge totals floored
    // at 0, maxima drop by the totals but never below the deflated minimum.
    let deflated = BoxConstraints::new(10.0, 100.0, 5.0, 50.0).deflate(20.0, 10.0);
    assert_eq!(deflated, BoxConstraints::new(0.0, 80.0, 0.0, 40.0));
    let floored = BoxConstraints::new(10.0, 15.0, 0.0, 10.0).deflate(20.0, 20.0);
    assert_eq!(floored, BoxConstraints::new(0.0, 0.0, 0.0, 0.0));

    // `loosen` (`box.dart:215`): minima become 0, maxima are kept.
    assert_eq!(
        BoxConstraints::new(10.0, 100.0, 5.0, 50.0).loosen(),
        BoxConstraints::new(0.0, 100.0, 0.0, 50.0)
    );

    // `tighten` (`box.dart:234`): given extents clamp into the interval and
    // become tight; omitted axes keep their interval.
    let tightened = BoxConstraints::loose(100.0, 50.0).tighten(Some(150.0), Some(25.0));
    assert_eq!(tightened, BoxConstraints::tight(100.0, 25.0));
    let tightened_lo = BoxConstraints::loose(100.0, 50.0).tighten(None, Some(-10.0));
    assert_eq!(tightened_lo, BoxConstraints::new(0.0, 100.0, 0.0, 0.0));

    // `enforce` (`box.dart:222-228`): every bound clamps into the other
    // interval, which is how `ConstrainedBox` respects incoming bounds.
    assert_eq!(
        BoxConstraints::tight(200.0, 200.0).enforce(BoxConstraints::loose(100.0, 100.0)),
        BoxConstraints::tight(100.0, 100.0)
    );
    assert_eq!(
        BoxConstraints::loose(500.0, 600.0).enforce(BoxConstraints::tight(100.0, 50.0)),
        BoxConstraints::tight(100.0, 50.0)
    );
    assert_eq!(
        BoxConstraints::new(10.0, 90.0, 10.0, 90.0)
            .enforce(BoxConstraints::new(20.0, 80.0, 20.0, 80.0)),
        BoxConstraints::new(20.0, 80.0, 20.0, 80.0)
    );
}

#[test]
fn box_constraints_constrain_biggest_smallest_and_bounds_match_flutter() {
    // `constrainWidth`/`constrainHeight`/`constrain`/`biggest`/`smallest`
    // (`box.dart:263-367`) clamp into the interval per axis.
    let constraints = BoxConstraints::new(10.0, 100.0, 20.0, 200.0);
    assert_eq!(constraints.constrain_width(150.0), 100.0);
    assert_eq!(constraints.constrain_width(5.0), 10.0);
    assert_eq!(constraints.constrain_height(f32::INFINITY), 200.0);
    assert_eq!(
        constraints.constrain_size(150.0, 10.0),
        Vec2::new(100.0, 20.0)
    );
    assert_eq!(
        constraints.constrain_dimensions(150.0, 10.0),
        Vec2::new(100.0, 20.0)
    );
    assert_eq!(constraints.biggest(), Vec2::new(100.0, 200.0));
    assert_eq!(constraints.smallest(), Vec2::new(10.0, 20.0));

    // Unbounded maxima stay infinite in `biggest`, like Flutter.
    let unbounded = BoxConstraints::loose(f32::INFINITY, f32::INFINITY).biggest();
    assert!(!unbounded.x.is_finite() && !unbounded.y.is_finite());

    // `hasBoundedWidth`/`hasBoundedHeight`/`hasTightWidth`/`isTight`
    // (`box.dart:370-395`).
    assert!(constraints.has_bounded_width() && constraints.has_bounded_height());
    let finite = BoxConstraints::tight_for_finite(None, Some(50.0));
    assert!(!finite.has_bounded_width() && finite.has_bounded_height());
    assert!(BoxConstraints::tight(10.0, 20.0).is_tight());
    assert!(!BoxConstraints::loose(100.0, 100.0).is_tight());
    let width_tight = BoxConstraints::new(10.0, 10.0, 0.0, 50.0);
    assert!(width_tight.has_tight_width() && !width_tight.has_tight_height());
}

#[test]
fn box_constraints_tight_for_finite_and_expand_for_match_flutter() {
    // `tightForFinite` (`box.dart:136-148`): infinite extents are loose.
    assert_eq!(
        BoxConstraints::tight_for_finite(None, None),
        BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY)
    );
    assert_eq!(
        BoxConstraints::tight_for_finite(Some(f32::INFINITY), Some(50.0)),
        BoxConstraints::new(0.0, f32::INFINITY, 50.0, 50.0)
    );
    assert_eq!(
        BoxConstraints::tight_for_finite(Some(10.0), Some(20.0)),
        BoxConstraints::tight(10.0, 20.0)
    );
    // `tightFor` keeps the contrasting tight-infinity behavior.
    let tight_for = BoxConstraints::tight_for(Some(f32::INFINITY), None);
    assert_eq!(tight_for.min_width, f32::INFINITY);

    // `expand({width, height})` (`box.dart:155-159`): a given axis is tight
    // at the extent, an omitted axis is tight at infinity.
    assert_eq!(
        BoxConstraints::expand_for(None, None),
        BoxConstraints::expand()
    );
    assert_eq!(
        BoxConstraints::expand_for(Some(50.0), None),
        BoxConstraints::new(50.0, 50.0, f32::INFINITY, f32::INFINITY)
    );
    assert_eq!(
        BoxConstraints::expand_for(None, Some(25.0)),
        BoxConstraints::new(f32::INFINITY, f32::INFINITY, 25.0, 25.0)
    );
}

#[test]
fn box_constraints_with_copies_normalize_like_flutter_copy_with() {
    // Flutter `copyWith` (`box.dart:185`) via the Rust `with_*` helpers;
    // each copy is normalized like `new`. (A negative replacement asserts
    // in debug — see the should-panic tests below — and clamps in release.)
    let base = BoxConstraints::loose(100.0, 100.0);
    assert_eq!(
        base.with_min_width(10.0).with_max_height(50.0),
        BoxConstraints::new(10.0, 100.0, 0.0, 50.0)
    );
    // Raising a minimum above the maximum lifts the maximum (`normalize`).
    assert_eq!(
        base.with_min_width(200.0),
        BoxConstraints::new(200.0, 200.0, 0.0, 100.0)
    );
    assert_eq!(base.with_min_height(5.0).min_height, 5.0);
    assert_eq!(base.with_max_width(40.0).max_width, 40.0);
}

#[test]
fn box_constraints_copy_with_matches_flutter() {
    // Flutter `BoxConstraints.copyWith()` test vectors
    // (`test/rendering/box_constraints_test.dart:17-33`, algorithm at
    // `rendering/box.dart:185-197`): no fields = identical copy, every
    // field replaced verbatim.
    let constraints = BoxConstraints::new(3.0, 7.0, 11.0, 17.0);
    assert_eq!(constraints.copy_with(None, None, None, None), constraints);
    let copied = constraints.copy_with(Some(13.0), Some(17.0), Some(111.0), Some(117.0));
    assert_eq!(copied, BoxConstraints::new(13.0, 17.0, 111.0, 117.0));
    assert_ne!(copied, constraints);

    // Partial replacement keeps the other three bounds, like Dart's
    // named-parameter `copyWith`.
    assert_eq!(
        constraints.copy_with(Some(1.0), None, None, Some(99.0)),
        BoxConstraints::new(1.0, 7.0, 11.0, 99.0)
    );
    // The result is normalized through `new`: a minimum raised above its
    // maximum lifts the maximum instead of lowering the minimum.
    assert_eq!(
        BoxConstraints::loose(100.0, 100.0).copy_with(Some(200.0), None, None, None),
        BoxConstraints::new(200.0, 200.0, 0.0, 100.0)
    );
}

#[test]
fn box_constraints_operators_match_flutter() {
    // Flutter operator test vectors
    // (`test/rendering/box_constraints_test.dart:35-58`, algorithms at
    // `rendering/box.dart:437-474`) on `3.0, 7.0, 11.0, 17.0`.
    let constraints = BoxConstraints::new(3.0, 7.0, 11.0, 17.0);
    let doubled = constraints * 2.0;
    assert_eq!(doubled, BoxConstraints::new(6.0, 14.0, 22.0, 34.0));
    assert_eq!(doubled / 2.0, constraints);
    // Dart `~/` truncates per bound: 3~/2=1, 7~/2=3, 11~/2=5, 17~/2=8.
    assert_eq!(
        constraints.int_divide(2.0),
        BoxConstraints::new(1.0, 3.0, 5.0, 8.0)
    );
    // Dart `%` is Euclidean: 3%3=0, 7%3=1, 11%3=2, 17%3=2.
    assert_eq!(constraints % 3.0, BoxConstraints::new(0.0, 1.0, 2.0, 2.0));

    // The named `const fn` methods agree with the operator impls.
    assert_eq!(constraints.scaled(2.0), doubled);
    assert_eq!(doubled.divided_by(2.0), constraints);
    assert_eq!(constraints.remainder(3.0), constraints % 3.0);

    // Euclidean `%` stays non-negative for a negative divisor too
    // (Dart: 5.0 % -3.0 == 2.0), unlike a sign-of-dividend remainder.
    assert_eq!(
        constraints.remainder(-3.0),
        BoxConstraints::new(0.0, 1.0, 2.0, 2.0)
    );

    // Unbounded maxima stay unbounded under scaling/int-division (the
    // documented deviation from Dart `~/`, which throws on infinity).
    let unbounded = BoxConstraints::loose(f32::INFINITY, 100.0);
    assert_eq!(
        unbounded * 2.0,
        BoxConstraints::new(0.0, f32::INFINITY, 0.0, 200.0)
    );
    assert_eq!(
        unbounded.int_divide(2.0),
        BoxConstraints::new(0.0, f32::INFINITY, 0.0, 50.0)
    );
}

#[test]
fn box_constraints_infinite_and_satisfied_match_flutter() {
    // `hasInfiniteWidth`/`hasInfiniteHeight` (`rendering/box.dart:410,425`)
    // test the *minimum*: an infinite maximum alone is unbounded, not
    // infinite (contrast `hasBoundedWidth`/`hasBoundedHeight`).
    let expand = BoxConstraints::expand();
    assert!(expand.has_infinite_width() && expand.has_infinite_height());
    assert!(!expand.has_bounded_width() && !expand.has_bounded_height());

    let loose_infinite = BoxConstraints::loose(f32::INFINITY, f32::INFINITY);
    assert!(!loose_infinite.has_infinite_width() && !loose_infinite.has_infinite_height());
    assert!(!loose_infinite.has_bounded_width() && !loose_infinite.has_bounded_height());

    let width_infinite = BoxConstraints::new(f32::INFINITY, f32::INFINITY, 0.0, 50.0);
    assert!(width_infinite.has_infinite_width() && !width_infinite.has_infinite_height());

    // `isSatisfiedBy` (`rendering/box.dart:428-434`): bounds are inclusive.
    let constraints = BoxConstraints::new(10.0, 100.0, 20.0, 200.0);
    assert!(constraints.is_satisfied_by(10.0, 200.0));
    assert!(constraints.is_satisfied_by(100.0, 20.0));
    assert!(!constraints.is_satisfied_by(9.0, 100.0));
    assert!(!constraints.is_satisfied_by(50.0, 201.0));
    assert!(!constraints.is_satisfied_by(f32::NAN, 100.0));
    assert!(loose_infinite.is_satisfied_by(1_000_000.0, 0.0));
}

#[test]
fn box_constraints_preserve_aspect_ratio_matches_flutter() {
    // Flutter `constrainSizeAndAttemptToPreserveAspectRatio`
    // (`rendering/box.dart:317-361`): tight -> smallest, empty -> plain
    // constrain, then width cap, height cap, min-width raise,
    // min-height raise, final per-axis clamp (in that order).
    let cases: [(BoxConstraints, f32, f32, Vec2); 10] = [
        // Tight constraints ignore the size entirely (`smallest`).
        (
            BoxConstraints::tight(100.0, 100.0),
            200.0,
            50.0,
            Vec2::new(100.0, 100.0),
        ),
        // Width cap: 1600x400 (ratio 4) in 800x600 -> 800x200.
        (
            BoxConstraints::loose(800.0, 600.0),
            1600.0,
            400.0,
            Vec2::new(800.0, 200.0),
        ),
        // Height cap: 400x1600 (ratio 0.25) in 800x600 -> 150x600.
        (
            BoxConstraints::loose(800.0, 600.0),
            400.0,
            1600.0,
            Vec2::new(150.0, 600.0),
        ),
        // Both caps chain: 200x200 in 100x50 -> 100x100 -> 50x50.
        (
            BoxConstraints::loose(100.0, 50.0),
            200.0,
            200.0,
            Vec2::new(50.0, 50.0),
        ),
        // Min-width raise recomputes height from the ratio: 50x50 -> 100x100.
        (
            BoxConstraints::new(100.0, 800.0, 0.0, 600.0),
            50.0,
            50.0,
            Vec2::new(100.0, 100.0),
        ),
        // Min-height raise recomputes width from the ratio: 50x50 -> 100x100.
        (
            BoxConstraints::new(0.0, 800.0, 100.0, 600.0),
            50.0,
            50.0,
            Vec2::new(100.0, 100.0),
        ),
        // The final clamp can break the ratio: 200x50 (ratio 4) capped to
        // 100x25, raised by min-height 90 to 360x90, clamped to 100x90.
        (
            BoxConstraints::new(0.0, 100.0, 90.0, 100.0),
            200.0,
            50.0,
            Vec2::new(100.0, 90.0),
        ),
        // A size already inside passes through unchanged.
        (
            BoxConstraints::loose(800.0, 600.0),
            200.0,
            100.0,
            Vec2::new(200.0, 100.0),
        ),
        // Doubly unbounded fallback (no throw in the helper itself; the
        // throw lives in `RenderAspectRatio`, proxy_box.dart:525-534):
        // a finite size is constrained, minima raise both axes in ratio.
        (
            BoxConstraints::default(),
            123.0,
            45.0,
            Vec2::new(123.0, 45.0),
        ),
        (
            BoxConstraints::new(10.0, f32::INFINITY, 20.0, f32::INFINITY),
            5.0,
            5.0,
            Vec2::new(20.0, 20.0),
        ),
    ];
    for (constraints, width, height, expected) in cases {
        assert_eq!(
            constraints.constrain_size_and_attempt_to_preserve_aspect_ratio(width, height),
            expected,
            "{constraints:?} for {width}x{height}"
        );
    }

    // Empty-size branch (`size.isEmpty` -> `constrain(size)`): the Flutter
    // regression case (`test/rendering/box_constraints_test.dart:210-222`).
    let constraints = BoxConstraints::new(10.0, 20.0, 10.0, 20.0);
    assert_eq!(
        constraints.constrain_size_and_attempt_to_preserve_aspect_ratio(15.0, 0.0),
        Vec2::new(15.0, 10.0)
    );
    assert_eq!(
        constraints.constrain_size_and_attempt_to_preserve_aspect_ratio(0.0, 15.0),
        Vec2::new(10.0, 15.0)
    );
}

#[test]
fn box_constraints_apply_to_normalizes_struct_literals_at_spawn() {
    let mut app = test_app();

    // Fields are public, so this literal holds min > max and a negative
    // minimum; spawning must apply Flutter's `normalize` (max rises to min).
    let literal = BoxConstraints {
        min_width: 100.0,
        max_width: 90.0,
        min_height: -5.0,
        max_height: 50.0,
    };
    let constrained = spawn_root(&mut app, ConstrainedBox::new(literal));
    let constrained_node = node(&app, constrained);
    assert_eq!(constrained_node.min_width, Val::Px(100.0));
    assert_eq!(constrained_node.max_width, Val::Px(100.0));
    assert_eq!(constrained_node.min_height, Val::Px(0.0));
    assert_eq!(constrained_node.max_height, Val::Px(50.0));

    let container = spawn_root(&mut app, Container::new().constraints(literal));
    let container_node = node(&app, container);
    assert_eq!(container_node.min_width, Val::Px(100.0));
    assert_eq!(container_node.max_width, Val::Px(100.0));
}

#[test]
fn styled_opacity_materializes_on_layout_containers() {
    // Flutter's `RenderOpacity` (`rendering/proxy_box.dart:886`) paints with
    // alpha; the styled opacity must reach a `UiOpacity` component on every
    // container now, not only on display/motion widgets.
    let mut app = test_app();

    let sized = spawn_root(&mut app, SizedBox::new().opacity(0.5));
    assert_eq!(
        app.world().get::<UiOpacity>(sized).map(|value| value.0),
        Some(0.5)
    );

    let container = spawn_root(&mut app, Container::new().opacity(0.25));
    assert_eq!(
        app.world().get::<UiOpacity>(container).map(|value| value.0),
        Some(0.25)
    );

    // `Styled::opacity` clamps into 0.0..=1.0 before materializing.
    let clamped = spawn_root(&mut app, Container::new().opacity(2.0));
    assert_eq!(
        app.world().get::<UiOpacity>(clamped).map(|value| value.0),
        Some(1.0)
    );

    // Without a styled opacity no component is attached.
    let plain = spawn_root(&mut app, Container::new());
    assert!(app.world().get::<UiOpacity>(plain).is_none());

    // Widgets that also call `attach_local_opacity` insert the same
    // component with the same value: replacement, never double attenuation.
    let placeholder = spawn_root(
        &mut app,
        Placeholder::new(10.0, 10.0, bevy::color::Color::WHITE).opacity(0.5),
    );
    assert_eq!(
        app.world()
            .get::<UiOpacity>(placeholder)
            .map(|value| value.0),
        Some(0.5)
    );

    // The dedicated `Opacity` widget still overrides the styled value with
    // its combined local opacity (0.5 * 0.5) after spawn.
    let opacity = spawn_root(&mut app, Opacity::new(0.5).opacity(0.5));
    assert_eq!(
        app.world().get::<UiOpacity>(opacity).map(|value| value.0),
        Some(0.25)
    );
}

#[test]
fn flex_vertical_direction_maps_like_flutter() {
    // Flutter `Flex.verticalDirection` (`widgets/basic.dart:5380`, default
    // `down`) flips the main axis for vertical flex and the cross axis for
    // horizontal flex (`rendering/flex.dart:855-870`).
    let mut app = test_app();

    let column_up = spawn_root(
        &mut app,
        Column::new().vertical_direction(VerticalDirection::Up),
    );
    assert_eq!(
        node(&app, column_up).flex_direction,
        FlexDirection::ColumnReverse
    );

    let column_down = spawn_root(
        &mut app,
        Column::new().vertical_direction(VerticalDirection::Down),
    );
    assert_eq!(
        node(&app, column_down).flex_direction,
        FlexDirection::Column
    );

    let row_up_start = spawn_root(
        &mut app,
        Row::new()
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .vertical_direction(VerticalDirection::Up),
    );
    let row_node = node(&app, row_up_start);
    assert_eq!(row_node.flex_direction, FlexDirection::Row);
    assert_eq!(row_node.align_items, AlignItems::FlexEnd);

    let row_up_end = spawn_root(
        &mut app,
        Row::new()
            .cross_axis_alignment(CrossAxisAlignment::End)
            .vertical_direction(VerticalDirection::Up),
    );
    assert_eq!(node(&app, row_up_end).align_items, AlignItems::FlexStart);

    let row_up_center = spawn_root(
        &mut app,
        Row::new()
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .vertical_direction(VerticalDirection::Up),
    );
    assert_eq!(node(&app, row_up_center).align_items, AlignItems::Center);

    // `Flex` resolves against its own direction, reversing a reverse axis.
    let flex_up = spawn_root(
        &mut app,
        Flex::new(FlexDirection::ColumnReverse).vertical_direction(VerticalDirection::Up),
    );
    assert_eq!(node(&app, flex_up).flex_direction, FlexDirection::Column);

    let flex_row_up = spawn_root(
        &mut app,
        Flex::row()
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .vertical_direction(VerticalDirection::Up),
    );
    assert_eq!(node(&app, flex_row_up).align_items, AlignItems::FlexEnd);

    // RTL and up flip different axes of a column independently: `up`
    // still reverses the flex direction (no `Node` equivalent), while
    // RTL now rides on `Node.direction` instead of mirroring `align_items`
    // (Taffy flips the horizontal cross axis itself).
    let both = spawn_root(
        &mut app,
        Column::new()
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .text_direction(TextDirection::Rtl)
            .vertical_direction(VerticalDirection::Up),
    );
    let both_node = node(&app, both);
    assert_eq!(both_node.flex_direction, FlexDirection::ColumnReverse);
    assert_eq!(both_node.align_items, AlignItems::FlexStart);
    assert_eq!(both_node.direction, bevy::ui::InlineDirection::Rtl);
}

#[test]
fn padding_directional_resolves_start_end_against_text_direction() {
    // Flutter resolves `EdgeInsetsDirectional` through the ambient
    // `TextDirection` (`rendering/shifted_box.dart:126`): start is left in
    // LTR and right in RTL; physical insets never move.
    let mut app = test_app();

    let ltr = spawn_root(&mut app, Padding::directional(10.0, 1.0, 20.0, 2.0));
    let ltr_node = node(&app, ltr);
    assert_eq!(ltr_node.padding.left, Val::Px(10.0));
    assert_eq!(ltr_node.padding.right, Val::Px(20.0));
    assert_eq!(ltr_node.padding.top, Val::Px(1.0));
    assert_eq!(ltr_node.padding.bottom, Val::Px(2.0));

    let rtl = spawn_root(
        &mut app,
        Padding::directional(10.0, 1.0, 20.0, 2.0).text_direction(TextDirection::Rtl),
    );
    let rtl_node = node(&app, rtl);
    assert_eq!(rtl_node.padding.left, Val::Px(20.0));
    assert_eq!(rtl_node.padding.right, Val::Px(10.0));

    let physical = spawn_root(
        &mut app,
        Padding::only(10.0, 1.0, 20.0, 2.0).text_direction(TextDirection::Rtl),
    );
    let physical_node = node(&app, physical);
    assert_eq!(physical_node.padding.left, Val::Px(10.0));
    assert_eq!(physical_node.padding.right, Val::Px(20.0));
}

#[test]
fn wrap_and_flex_clip_and_wrap_cross_alignment_match_flutter() {
    // `Wrap.clipBehavior` / `Flex.clipBehavior` map to the node overflow;
    // `WrapCrossAlignment` (`rendering/wrap.dart:131-167`) knows only
    // start/end/center while the generic cross setter stays as extension.
    let mut app = test_app();

    let clipped_wrap = spawn_root(&mut app, Wrap::new().clip(true));
    assert_eq!(node(&app, clipped_wrap).overflow, Overflow::clip());
    let visible_wrap = spawn_root(&mut app, Wrap::new().clip(false));
    assert_eq!(node(&app, visible_wrap).overflow, Overflow::DEFAULT);

    for (alignment, expected) in [
        (WrapCrossAlignment::Start, AlignItems::FlexStart),
        (WrapCrossAlignment::End, AlignItems::FlexEnd),
        (WrapCrossAlignment::Center, AlignItems::Center),
    ] {
        let wrap = spawn_root(&mut app, Wrap::new().wrap_cross_alignment(alignment));
        assert_eq!(node(&app, wrap).align_items, expected);
    }

    // Later setter wins when the extension and the Flutter enum mix.
    let stretch_last = spawn_root(
        &mut app,
        Wrap::new()
            .wrap_cross_alignment(WrapCrossAlignment::End)
            .cross_alignment(CrossAxisAlignment::Stretch),
    );
    assert_eq!(node(&app, stretch_last).align_items, AlignItems::Stretch);
    let enum_last = spawn_root(
        &mut app,
        Wrap::new()
            .cross_alignment(CrossAxisAlignment::Stretch)
            .wrap_cross_alignment(WrapCrossAlignment::End),
    );
    assert_eq!(node(&app, enum_last).align_items, AlignItems::FlexEnd);

    for row in [
        spawn_root(&mut app, Row::new().clip(true)),
        spawn_root(&mut app, Column::new().clip(true)),
        spawn_root(&mut app, Flex::row().clip(true)),
    ] {
        assert_eq!(node(&app, row).overflow, Overflow::clip());
    }
    let unclipped = spawn_root(&mut app, Row::new().clip(true).clip(false));
    assert_eq!(node(&app, unclipped).overflow, Overflow::DEFAULT);
}

#[test]
fn styled_px_setters_accept_valid_values_and_negative_margins() {
    // Positive extents pass through untouched; a finite negative margin is
    // legitimate layout input and stays negative (Flutter allows negative
    // margins while sizes/insets assert non-negative).
    let mut app = test_app();
    let entity = spawn_root(
        &mut app,
        Container::new()
            .size_px(10.0, 20.0)
            .min_size_px(1.0, 2.0)
            .padding(3.0)
            .padding_xy(4.0, 5.0)
            .gap(6.0)
            .flex_grow(2.0)
            .margin(-8.0),
    );
    let node = node(&app, entity);
    assert_eq!(node.flex_grow, 2.0);
    assert_eq!(node.width, Val::Px(10.0));
    assert_eq!(node.height, Val::Px(20.0));
    assert_eq!(node.min_width, Val::Px(1.0));
    assert_eq!(node.min_height, Val::Px(2.0));
    assert_eq!(node.padding.left, Val::Px(4.0));
    assert_eq!(node.padding.top, Val::Px(5.0));
    assert_eq!(node.row_gap, Val::Px(6.0));
    assert_eq!(node.margin.left, Val::Px(-8.0));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Styled width must be finite")]
fn styled_negative_width_asserts_in_debug() {
    let _ = Container::new().w_px(-1.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Styled gap must be finite")]
fn styled_negative_gap_asserts_in_debug() {
    let _ = Container::new().gap(-1.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "BoxConstraints extents must not be NaN or negative")]
fn box_constraints_negative_extent_asserts_in_debug() {
    // Flutter `debugAssertIsValid` (`rendering/box.dart:594-599`): a
    // negative minimum is invalid (WP-1/C26 asserts it in `new`).
    let _ = BoxConstraints::new(0.0, 100.0, -1.0, 50.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "BoxConstraints extents must not be NaN or negative")]
fn box_constraints_nan_extent_asserts_in_debug() {
    // Flutter `debugAssertIsValid` (`rendering/box.dart:565`): NaN extents
    // are invalid (`min > max` alone is not asserted — `new` normalizes).
    let _ = BoxConstraints::new(f32::NAN, 100.0, 0.0, 50.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "BoxConstraints with_min_height must not be NaN or negative")]
fn box_constraints_with_negative_replacement_asserts_in_debug() {
    let _ = BoxConstraints::loose(100.0, 100.0).with_min_height(-5.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "BoxConstraints extents must not be NaN or negative")]
fn box_constraints_copy_with_negative_replacement_asserts_in_debug() {
    let _ = BoxConstraints::loose(100.0, 100.0).copy_with(None, None, Some(-5.0), None);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "BoxConstraints extents must not be NaN or negative")]
fn box_constraints_scaled_by_negative_asserts_in_debug() {
    // A negative factor produces negative bounds, which `new` rejects.
    let _ = BoxConstraints::loose(100.0, 100.0) * -1.0;
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Styled flex_grow must be finite")]
fn styled_negative_flex_grow_asserts_in_debug() {
    let _ = Container::new().flex_grow(-1.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Styled flex_grow must be finite")]
fn styled_nan_flex_grow_asserts_in_debug() {
    let _ = Container::new().flex_grow(f32::NAN);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Spacer flex must be finite")]
fn spacer_non_positive_flex_asserts_in_debug() {
    // Flutter asserts `flex > 0` (`widgets/spacer.dart:45`).
    let _ = Spacer::flex(0.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Expanded flex must be finite")]
fn expanded_negative_flex_asserts_in_debug() {
    // WP-4/C27: `0.0` is the legal inflexible factor; negative and
    // non-finite factors assert (and clamp to inflexible in release).
    let _ = Expanded::with_flex(-1.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Flexible flex must be finite")]
fn flexible_nan_flex_asserts_in_debug() {
    let _ = Flexible::new(f32::NAN);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Grid columns must be > 0")]
fn grid_zero_columns_asserts_in_debug() {
    let _ = Grid::new(0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "AspectRatio ratio must be finite")]
fn aspect_ratio_invalid_asserts_in_debug() {
    let _ = AspectRatio::new(-1.0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "Padding rect edges must be finite")]
fn padding_rect_negative_edge_asserts_in_debug() {
    let _ = Padding::rect(UiRect::px(-1.0, 0.0, 0.0, 0.0));
}

#[cfg(not(debug_assertions))]
#[test]
fn styled_and_flex_sanitizers_clamp_in_release() {
    // Release counterparts of the debug asserts above: invalid values clamp
    // (sizes/insets/gaps/border/radius to 0, spacer flex and grid columns
    // to their floors, invalid ratios off, margins finite-or-0).
    let mut app = test_app();

    let entity = spawn_root(
        &mut app,
        Container::new()
            .w_px(-5.0)
            .h_px(f32::INFINITY)
            .min_size_px(-1.0, 10.0)
            .padding(-4.0)
            .padding_xy(-1.0, 5.0)
            .gap(-2.0)
            .border(-3.0, bevy::color::Color::WHITE)
            .rounded(-6.0)
            .margin(f32::NAN),
    );
    let entity_node = node(&app, entity);
    assert_eq!(entity_node.width, Val::Px(0.0));
    assert_eq!(entity_node.height, Val::Px(0.0));
    assert_eq!(entity_node.min_width, Val::Px(0.0));
    assert_eq!(entity_node.min_height, Val::Px(10.0));
    assert_eq!(entity_node.padding.left, Val::Px(0.0));
    assert_eq!(entity_node.padding.top, Val::Px(5.0));
    assert_eq!(entity_node.row_gap, Val::Px(0.0));
    assert_eq!(entity_node.column_gap, Val::Px(0.0));
    assert_eq!(entity_node.border.left, Val::Px(0.0));
    assert_eq!(entity_node.border_radius.top_left, Val::Px(0.0).into());
    assert_eq!(entity_node.margin.left, Val::Px(0.0));

    let spacer = spawn_root(&mut app, Spacer::flex(-3.0));
    assert_eq!(node(&app, spacer).flex_grow, 0.0);

    let grid = spawn_root(&mut app, Grid::new(0));
    assert_eq!(node(&app, grid).grid_template_columns.len(), 1);

    let ratio = spawn_root(&mut app, AspectRatio::new(-1.0));
    assert_eq!(node(&app, ratio).aspect_ratio, None);

    let padding = spawn_root(
        &mut app,
        Padding::rect(UiRect {
            left: Val::Px(-5.0),
            right: Val::Percent(50.0),
            top: Val::Px(1.0),
            bottom: Val::Auto,
        }),
    );
    let padding_node = node(&app, padding);
    assert_eq!(padding_node.padding.left, Val::Px(0.0));
    assert_eq!(padding_node.padding.right, Val::Percent(50.0));
    assert_eq!(padding_node.padding.bottom, Val::Auto);

    // WP-1/C25+C26 release counterparts: `BoxConstraints::new` sanitizes
    // negative/NaN extents and still normalizes `min > max`; `with_*` /
    // `copy_with` replacements sanitize the same way; operator products
    // that become negative/`NaN` sanitize to 0-derived intervals.
    assert_eq!(
        BoxConstraints::new(100.0, 90.0, -5.0, 50.0),
        BoxConstraints::new(100.0, 100.0, 0.0, 50.0)
    );
    assert_eq!(
        BoxConstraints::new(f32::NAN, 100.0, 0.0, 50.0),
        BoxConstraints::new(0.0, 100.0, 0.0, 50.0)
    );
    assert_eq!(
        BoxConstraints::loose(100.0, 100.0).with_min_height(-5.0),
        BoxConstraints::loose(100.0, 100.0)
    );
    assert_eq!(
        BoxConstraints::loose(100.0, 100.0).copy_with(Some(-5.0), None, Some(f32::NAN), None),
        BoxConstraints::loose(100.0, 100.0)
    );
    assert_eq!(
        BoxConstraints::loose(100.0, 50.0) * -1.0,
        BoxConstraints::new(0.0, 0.0, 0.0, 0.0)
    );
    assert_eq!(
        BoxConstraints::loose(f32::INFINITY, f32::INFINITY).scaled(0.0),
        BoxConstraints::new(0.0, 0.0, 0.0, 0.0)
    );

    // `Styled::flex_grow` sanitizes onto the node (negative/NaN -> 0).
    let negative_grow = spawn_root(&mut app, Container::new().flex_grow(-2.0));
    assert_eq!(node(&app, negative_grow).flex_grow, 0.0);
    let nan_grow = spawn_root(&mut app, Container::new().flex_grow(f32::NAN));
    assert_eq!(node(&app, nan_grow).flex_grow, 0.0);
}

#[test]
fn box_constraints_flipped_width_height_and_deflated_match_flutter() {
    // Flutter `flipped()` swaps the axes (`rendering/box.dart`); the
    // tight-for-finite case pins infinity staying loose (never tight).
    let flipped = BoxConstraints::tight_for_finite(None, Some(50.0)).flipped();
    assert_eq!(flipped, BoxConstraints::new(50.0, 50.0, 0.0, f32::INFINITY));

    let constraints = BoxConstraints::new(10.0, 100.0, 20.0, 200.0);
    assert_eq!(
        constraints.width_constraints(),
        BoxConstraints::new(10.0, 100.0, 0.0, f32::INFINITY)
    );
    assert_eq!(
        constraints.height_constraints(),
        BoxConstraints::new(0.0, f32::INFINITY, 20.0, 200.0)
    );
    assert_eq!(constraints.loosened(), constraints.loosen());

    // `deflate(EdgeInsets)` (`rendering/box.dart`): horizontal total is
    // left+right (4+6=10), vertical is top+bottom (2+8=10).
    let deflated = constraints.deflated(SafeAreaInsets::new(2.0, 6.0, 8.0, 4.0));
    assert_eq!(deflated, BoxConstraints::new(0.0, 90.0, 10.0, 190.0));
}
