//! md-nav WP-11 acceptance tests: scroll-coupled app bar
//! (`SliverAppBar` stand-in) — pinned fractions from
//! `ScrollPosition`, the scrolled-under fill, floating+snap
//! settling, bounded stretch, and the flexible-space alpha swap.
//! Flutter refs inline (`material/app_bar.dart:1567-1613` sliver
//! flags/asserts, `:855-857` `_scrolledUnder`, `:1597` stretch
//! trigger; snap 300 ms/`Curves.ease` in
//! `rendering/sliver_persistent_header.dart:491-492`).

use super::common::{children_of, spawn_ui, test_app, tick};

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::prelude::Node;
use bevy::ui::{PositionType, ScrollPosition, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarCollapse, Md3AppBarState, Md3AppBarToolbarRow, Md3AppBarVariant,
    Md3SliverLink, Md3SliverLinkOptions,
};
use bevy_ui_material::foundations::theme::{ThemeBackgroundColor, ThemeColorAlpha};

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

fn spawn_scroll(app: &mut bevy::app::App) -> Entity {
    app.world_mut()
        .spawn((Node::default(), ScrollPosition(Vec2::ZERO)))
        .id()
}

fn set_offset(app: &mut bevy::app::App, scroll: Entity, y: f32) {
    app.world_mut()
        .entity_mut(scroll)
        .get_mut::<ScrollPosition>()
        .expect("scroll position")
        .0 = Vec2::new(0.0, y);
}

fn height(app: &bevy::app::App, bar: Entity) -> f32 {
    match node(app, bar).height {
        Val::Px(px) => px,
        other => panic!("expected px height, got {other:?}"),
    }
}

/// Height assert with float tolerance (fractions like 112/48 do not
/// round-trip exactly through the interpolation).
fn assert_height(app: &bevy::app::App, bar: Entity, expected: f32) {
    let actual = height(app, bar);
    assert!(
        (actual - expected).abs() < 1e-4,
        "height {actual} != {expected}"
    );
}

#[test]
fn wp11_options_default_to_flutter_sliver_defaults() {
    // `SliverAppBar` defaults: pinned/floating/snap/stretch off,
    // stretchTriggerOffset 100 (`app_bar.dart:1593-1597`).
    let options = Md3SliverLinkOptions::default();
    assert!(!options.pinned);
    assert!(!options.floating);
    assert!(!options.snap);
    assert!(!options.stretch);
    assert_eq!(options.stretch_range_dp, 100.0);
    assert!(options.flexible_space.is_none());
}

#[test]
fn wp11_pinned_link_collapses_and_sets_scrolled_under() {
    // Medium bar 112 -> 64 (`app_bar.dart:2580-2615`): range 48, so
    // offset 56 fully collapses; `_scrolledUnder` is extentBefore > 0
    // (`app_bar.dart:855-857`).
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .sliver_link(scroll, Md3SliverLinkOptions::default().pinned(true))
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(height(&app, bar), 112.0);

    set_offset(&mut app, scroll, 56.0);
    app.update();
    app.update();
    let collapse = app
        .world()
        .entity(bar)
        .get::<Md3AppBarCollapse>()
        .expect("adapter writes the collapse fraction");
    assert_eq!(collapse.fraction, 1.0);
    assert_eq!(height(&app, bar), 64.0);
    let state = app
        .world()
        .entity(bar)
        .get::<Md3AppBarState>()
        .expect("app bar state");
    assert!(state.scrolled, "offset > 0 is scrolled-under");
    // The tonal scrolled-under fill follows the state
    // (`surface` -> `surfaceContainer`, `app_bar.dart:934-951`).
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .expect("fill token")
            .0,
        SemanticToken::SurfaceContainer
    );

    set_offset(&mut app, scroll, 0.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 112.0);
    let state = app
        .world()
        .entity(bar)
        .get::<Md3AppBarState>()
        .expect("app bar state");
    assert!(!state.scrolled);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .expect("fill token")
            .0,
        SemanticToken::Surface
    );
}

#[test]
fn wp11_floating_snap_settles_both_ways() {
    // Floating + snap: resting scroll tweens the fraction to the
    // end the last travel direction points at (300 ms ease,
    // `sliver_persistent_header.dart:491-492`).
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .sliver_link(
                scroll,
                Md3SliverLinkOptions::default()
                    .pinned(true)
                    .floating(true)
                    .snap(true),
            )
            .spawn(parent, theme)
    });
    app.update();

    // Down-travel to half-way, rest: snaps shut to 64.
    set_offset(&mut app, scroll, 24.0);
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height(&app, bar), 88.0);
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(height(&app, bar), 64.0, "snap settled collapsed");

    // Up-travel back to half-way, rest: snaps open to 112.
    set_offset(&mut app, scroll, 0.0);
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height(&app, bar), 88.0);
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(height(&app, bar), 112.0, "snap settled expanded");
}

#[test]
fn wp11_stretch_grows_past_expanded_bounded() {
    // Bouncing overscroll -24 stretches 112 -> 136 (linear
    // extrapolation); the adapter bounds the negative fraction at
    // -1.0, so -500 still caps at 160 (`stretchTriggerOffset` 100
    // is the foundation-side range, `app_bar.dart:1597`).
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .sliver_link(
                scroll,
                Md3SliverLinkOptions::default().pinned(true).stretch(true),
            )
            .spawn(parent, theme)
    });
    app.update();

    set_offset(&mut app, scroll, -24.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 136.0);

    set_offset(&mut app, scroll, -500.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 160.0, "stretch bounded at fraction -1");
    let collapse = app
        .world()
        .entity(bar)
        .get::<Md3AppBarCollapse>()
        .expect("collapse");
    assert_eq!(collapse.fraction, -1.0);
}

#[test]
fn wp11_flexible_space_alpha_swaps_at_halfway() {
    // Endpoint crossfade (WP-6 pending): the supplied flexible
    // entity becomes the bar's first child and fades out once the
    // fraction crosses the existing 0.5 collapse-token threshold.
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let flexible = app
        .world_mut()
        .spawn(Node {
            position_type: PositionType::Absolute,
            ..Default::default()
        })
        .id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .sliver_link(
                scroll,
                Md3SliverLinkOptions::default()
                    .pinned(true)
                    .flexible_space(flexible),
            )
            .spawn(parent, theme)
    });
    app.update();
    let kids = children_of(&app, bar);
    assert_eq!(
        kids[0], flexible,
        "flexible space sits behind the toolbar row"
    );
    let alpha = |app: &bevy::app::App| {
        app.world()
            .entity(flexible)
            .get::<ThemeColorAlpha>()
            .expect("flexible alpha")
            .0
    };
    assert_eq!(alpha(&app), 1.0);

    set_offset(&mut app, scroll, 56.0);
    app.update();
    app.update();
    assert_eq!(alpha(&app), 0.0, "collapsed past 0.5: flexible faded out");

    set_offset(&mut app, scroll, 0.0);
    app.update();
    app.update();
    assert_eq!(alpha(&app), 1.0, "expanded again: flexible back");
}

#[test]
fn wp11_bar_without_link_has_no_link_components() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Plain").spawn(parent, theme)
    });
    app.update();
    assert!(app.world().entity(bar).get::<Md3SliverLink>().is_none());
    assert!(app.world().entity(bar).get::<Md3AppBarCollapse>().is_none());
}

#[test]
#[should_panic(expected = "larger than or equal to toolbarHeight")]
fn wp11_collapsed_below_toolbar_asserts_in_debug() {
    // Flutter: "`collapsedHeight` has to be larger than or equal to
    // [toolbarHeight]" (`app_bar.dart:1612-1613`). Medium collapses
    // to 64, so an explicit 80 dp toolbar violates it.
    let _ = Md3AppBar::new("Medium")
        .variant(Md3AppBarVariant::MediumFlexible)
        .toolbar_height_dp(80.0)
        .sliver_link(Entity::PLACEHOLDER, Md3SliverLinkOptions::default());
}

fn toolbar_row(app: &bevy::app::App, bar: Entity) -> Entity {
    children_of(app, bar)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3AppBarToolbarRow>()
                .is_some()
        })
        .expect("toolbar row")
}

fn alpha(app: &bevy::app::App, entity: Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<ThemeColorAlpha>()
        .expect("alpha")
        .0
}

#[test]
fn wp21_for_variant_defaults_match_flutter_named_constructors() {
    // Base `SliverAppBar`: all flags off (`app_bar.dart:1593-1597`).
    // `SliverAppBar.medium`/`.large`: `pinned = true` additionally
    // (`:1665,1736`); floating/snap/stretch stay off everywhere.
    for variant in [
        Md3AppBarVariant::Small,
        Md3AppBarVariant::CenterAligned,
        Md3AppBarVariant::SearchAppBar,
    ] {
        let options = Md3SliverLinkOptions::for_variant(variant);
        assert!(!options.pinned, "{variant:?}");
        assert!(!options.floating && !options.snap && !options.stretch);
        assert_eq!(options.stretch_range_dp, 100.0);
    }
    for variant in [
        Md3AppBarVariant::MediumFlexible,
        Md3AppBarVariant::LargeFlexible,
    ] {
        let options = Md3SliverLinkOptions::for_variant(variant);
        assert!(options.pinned, "{variant:?}");
        assert!(!options.floating && !options.snap && !options.stretch);
    }
}

#[test]
fn wp21_small_sliver_collapses_to_toolbar_height_then_scrolls_off() {
    // WP-21-2 (NAV-03): small expanded 64 (M3 height) collapses to
    // the 56 dp toolbar height (`kToolbarHeight`, `app_bar.dart:1600`),
    // then an unpinned bar scrolls fully off (fraction 8 = 64/8).
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Small")
            .sliver_link(scroll, Md3SliverLinkOptions::default())
            .spawn(parent, theme)
    });
    app.update();
    let row = toolbar_row(&app, bar);
    assert_eq!(height(&app, bar), 64.0);
    assert_eq!(node(&app, row).min_height, Val::Px(64.0));

    set_offset(&mut app, scroll, 8.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 56.0, "collapsed to the toolbar height");
    assert_eq!(node(&app, row).min_height, Val::Px(56.0));

    set_offset(&mut app, scroll, 64.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 0.0, "unpinned small bar scrolled off");
    assert_eq!(node(&app, row).min_height, Val::Px(0.0));
    let collapse = app
        .world()
        .entity(bar)
        .get::<Md3AppBarCollapse>()
        .expect("collapse");
    assert_eq!(collapse.fraction, 8.0);
}

#[test]
fn wp21_small_sliver_with_explicit_toolbar_height_scrolls_off() {
    // Explicit `toolbarHeight` 80 on a small bar: collapsed follows
    // the toolbar (`collapsedHeight ?? toolbarHeight`,
    // `app_bar.dart:2093`), so range is 0 and scrolling off shrinks
    // 80 -> 0 over the full expanded height.
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Small")
            .toolbar_height_dp(80.0)
            .sliver_link(scroll, Md3SliverLinkOptions::default())
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(height(&app, bar), 80.0);

    set_offset(&mut app, scroll, 40.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 40.0);

    set_offset(&mut app, scroll, 80.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 0.0);
}

#[test]
fn wp21_medium_bottom_opacities_follow_delegate_formulas() {
    // Medium totals with a 48 dp bottom: expanded 160, collapsed
    // 112, toolbar 64 (`app_bar.dart:1371-1372,1416,2580-2581`).
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bottom = app
        .world_mut()
        .spawn(Node {
            height: Val::Px(48.0),
            ..Default::default()
        })
        .id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .bottom(bottom, 48.0)
            .sliver_link(scroll, Md3SliverLinkOptions::default())
            .spawn(parent, theme)
    });
    app.update();
    let row = toolbar_row(&app, bar);
    assert_eq!(alpha(&app, row), 1.0);
    assert_eq!(alpha(&app, bottom), 1.0);

    // Collapsed (shrink 48): visible main 112, both opaque.
    set_offset(&mut app, scroll, 48.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 112.0);
    assert_eq!(node(&app, row).min_height, Val::Px(64.0));
    assert_eq!(alpha(&app, row), 1.0);
    assert_eq!(alpha(&app, bottom), 1.0);

    // Toolbar scrolled off (shrink 112): visible main 48 (the
    // bottom), toolbar alpha 0, bottom still opaque.
    set_offset(&mut app, scroll, 112.0);
    app.update();
    app.update();
    assert_height(&app, bar, 48.0);
    assert_eq!(alpha(&app, row), 0.0);
    assert_eq!(alpha(&app, bottom), 1.0);

    // Halfway through the bottom (shrink 136): visible main 24,
    // raw bottom opacity 0.5 painted through
    // `Interval(0.25, 1.0, fastOutSlowIn)` -> ~0.4573.
    set_offset(&mut app, scroll, 136.0);
    app.update();
    app.update();
    assert_height(&app, bar, 24.0);
    assert_eq!(alpha(&app, row), 0.0);
    let bottom_alpha = alpha(&app, bottom);
    assert!(
        (bottom_alpha - 0.4573).abs() < 0.01,
        "bottom alpha {bottom_alpha}"
    );

    // Fully scrolled off: both alphas 0, root height 0.
    set_offset(&mut app, scroll, 160.0);
    app.update();
    app.update();
    assert_height(&app, bar, 0.0);
    assert_eq!(alpha(&app, bottom), 0.0);
}

#[test]
fn wp21_pinned_floating_bottom_keeps_bottom_opaque() {
    // Pinned+floating+bottom opacity-fade case
    // (`app_bar.dart:1369-1372,1416`): the toolbar portion scrolls
    // away, the bottom strip stays at height 48 and opacity 1.
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bottom = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .bottom(bottom, 48.0)
            .sliver_link(
                scroll,
                Md3SliverLinkOptions::default().pinned(true).floating(true),
            )
            .spawn(parent, theme)
    });
    app.update();
    let row = toolbar_row(&app, bar);

    set_offset(&mut app, scroll, 500.0);
    app.update();
    app.update();
    assert_height(&app, bar, 48.0);
    assert_eq!(alpha(&app, row), 0.0);
    assert_eq!(alpha(&app, bottom), 1.0);
}

#[test]
fn wp21_static_toolbar_and_bottom_opacity_use_painting_transform() {
    // `AppBar.toolbarOpacity`/`bottomOpacity` default 1.0
    // (`app_bar.dart:217-218`); 0.5 paints through
    // `Interval(0.25, 1.0, fastOutSlowIn)` -> ~0.4573
    // (`:984-989,1173-1182`).
    let mut app = test_app();
    let bottom = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Small")
            .toolbar_opacity(0.5)
            .bottom_opacity(0.5)
            .bottom(bottom, 48.0)
            .spawn(parent, theme)
    });
    app.update();
    let row = toolbar_row(&app, bar);
    for entity in [row, bottom] {
        let value = alpha(&app, entity);
        assert!((value - 0.4573).abs() < 0.01, "alpha {value}");
    }
    let bar_node = node(&app, bar);
    assert_eq!(
        bar_node.min_height,
        Val::Px(112.0),
        "64 toolbar + 48 bottom"
    );
}

#[test]
fn wp21_unpinned_floating_snap_hides_the_bar() {
    // Floating+snap without pinned: resting scroll snaps fully
    // hidden (height 0), unlike the pinned+floating case above
    // which settles at the collapsed height (WP-21-2).
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .sliver_link(
                scroll,
                Md3SliverLinkOptions::default().floating(true).snap(true),
            )
            .spawn(parent, theme)
    });
    app.update();
    set_offset(&mut app, scroll, 24.0);
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height(&app, bar), 88.0);
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_height(&app, bar, 0.0);
}

#[test]
fn wp21_explicit_collapsed_height_wins_over_toolbar_default() {
    // `SliverAppBar.collapsedHeight` 80 on a medium bar: range
    // 112 - 80 = 32, so offset 32 collapses to 80 (and the row
    // with it), not to the 64 dp toolbar default.
    let mut app = test_app();
    let scroll = spawn_scroll(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Medium")
            .variant(Md3AppBarVariant::MediumFlexible)
            .sliver_link(
                scroll,
                Md3SliverLinkOptions::default()
                    .pinned(true)
                    .collapsed_height_dp(80.0),
            )
            .spawn(parent, theme)
    });
    app.update();
    set_offset(&mut app, scroll, 32.0);
    app.update();
    app.update();
    assert_eq!(height(&app, bar), 80.0);
    let row = toolbar_row(&app, bar);
    assert_eq!(node(&app, row).min_height, Val::Px(80.0));
}

#[test]
#[should_panic(expected = "makes sense for floating")]
fn wp11_snap_without_floating_asserts_in_debug() {
    // Flutter: "The snap argument only makes sense for floating app
    // bars" (`app_bar.dart:1609`).
    let _ = Md3AppBar::new("Medium")
        .variant(Md3AppBarVariant::MediumFlexible)
        .sliver_link(
            Entity::PLACEHOLDER,
            Md3SliverLinkOptions::default().snap(true),
        );
}
