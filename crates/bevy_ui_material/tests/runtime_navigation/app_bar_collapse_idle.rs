//! Regression tests for idle-frame rewrites of collapsible app bars
//! (issue #63): `sync_app_bar_collapse_system` must not rewrite the
//! root/toolbar-row geometry, the title typography, the title-body
//! padding, or the safe-area base on frames where the collapse
//! fraction (and every other input) is unchanged, while every real
//! change — fraction, variant, safe-area inset, theme, text scale —
//! still arrives in the same frame it did before the guard existed.
//!
//! A `Last`-schedule probe counts `Changed<Node>`,
//! `Changed<ThemeTypography>`, and `Changed<Md3SafeAreaBase>` over the
//! bar root, toolbar row, title body, and title entity each frame.

use super::common::{children_of, node, spawn_ui, test_app, tick};

use bevy::app::{App, Last};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::Node;
use bevy::text::{FontSize, TextFont};
use bevy::ui::Val;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarCollapse, Md3AppBarState, Md3AppBarTitle, Md3AppBarToolbarRow,
    Md3AppBarVariant,
};
use bevy_ui_material::foundations::breakpoints::{Md3ViewportContext, SafeAreaInsets};
use bevy_ui_material::foundations::safe_area_sync::Md3SafeAreaBase;
use bevy_ui_material::foundations::theme::Md3Theme;
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use std::time::Duration;

/// Entities whose collapse-owned components changed during the last frame.
#[derive(Resource, Default)]
struct ChangedCollapseLog {
    nodes: Vec<Entity>,
    typographies: Vec<Entity>,
    bases: Vec<Entity>,
}

fn record_changed(
    nodes: Query<Entity, Changed<Node>>,
    typographies: Query<Entity, Changed<ThemeTypography>>,
    bases: Query<Entity, Changed<Md3SafeAreaBase>>,
    mut log: ResMut<ChangedCollapseLog>,
) {
    log.nodes = nodes.iter().collect();
    log.typographies = typographies.iter().collect();
    log.bases = bases.iter().collect();
}

fn install_probe(app: &mut App) {
    app.init_resource::<ChangedCollapseLog>();
    app.add_systems(Last, record_changed);
}

/// The four entities the collapse sync writes: bar root, toolbar row,
/// title body, and the title text entity.
struct CollapseTargets {
    root: Entity,
    row: Entity,
    body: Entity,
    title: Entity,
}

impl CollapseTargets {
    const fn all(&self) -> [Entity; 4] {
        [self.root, self.row, self.body, self.title]
    }
}

fn targets_of(app: &mut App, bar: Entity) -> CollapseTargets {
    let row = children_of(app, bar)
        .into_iter()
        .find(|entity| app.world().get::<Md3AppBarToolbarRow>(*entity).is_some())
        .expect("toolbar row");
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3AppBarTitle>>();
    let title = query.iter(world).next().expect("app-bar title entity");
    let body = world
        .get::<ChildOf>(title)
        .expect("title body parent")
        .parent();
    CollapseTargets {
        root: bar,
        row,
        body,
        title,
    }
}

/// Counts probe hits restricted to the collapse-written entities.
fn changed_counts(app: &App, targets: &CollapseTargets) -> (usize, usize, usize) {
    let log = app.world().resource::<ChangedCollapseLog>();
    let all = targets.all();
    (
        all.iter().filter(|e| log.nodes.contains(e)).count(),
        all.iter().filter(|e| log.typographies.contains(e)).count(),
        all.iter().filter(|e| log.bases.contains(e)).count(),
    )
}

fn assert_idle(app: &App, targets: &CollapseTargets, context: &str) {
    let (nodes, typographies, bases) = changed_counts(app, targets);
    assert_eq!(
        (nodes, typographies, bases),
        (0, 0, 0),
        "{context}: resting collapsible bar must not be rewritten \
         (Changed<Node>={nodes}, Changed<ThemeTypography>={typographies}, \
          Changed<Md3SafeAreaBase>={bases})"
    );
}

/// Runs long enough for spawn-time capture/observer paints to settle.
fn settle(app: &mut App) {
    for _ in 0..12 {
        tick(app, Duration::from_millis(100));
    }
}

fn primed_app() -> App {
    let mut app = test_app();
    app.update();
    app
}

fn set_safe_area_top(app: &mut App, top: f32) {
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .safe_area = SafeAreaInsets::new(top, 0.0, 0.0, 0.0);
}

fn spawn_collapsible(app: &mut App, variant: Md3AppBarVariant, fraction: f32) -> Entity {
    let bar = spawn_ui(app, |parent, theme| {
        Md3AppBar::new("Large")
            .variant(variant)
            .spawn(parent, theme)
    });
    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarCollapse::new(fraction));
    bar
}

fn height_px(app: &App, entity: Entity) -> f32 {
    match node(app, entity).height {
        Val::Px(px) => px,
        other => panic!("expected px height, got {other:?}"),
    }
}

fn token_of(app: &App, title: Entity) -> TypeScaleToken {
    app.world()
        .get::<ThemeTypography>(title)
        .expect("title token")
        .0
}

fn bottom_padding_px(app: &App, body: Entity) -> f32 {
    match node(app, body).padding.bottom {
        Val::Px(px) => px,
        other => panic!("expected px bottom padding, got {other:?}"),
    }
}

#[test]
fn collapsible_bar_at_rest_is_not_rewritten_on_idle_frames() {
    // Large flexible: 152 expanded -> 64 collapsed
    // (`app_bar.dart:2603-2615`); each resting fraction must stay
    // byte-stable across frames, including the half-collapsed rest.
    let cases = [
        (0.0, 152.0, TypeScaleToken::HeadlineMedium, 28.0),
        (0.5, 108.0, TypeScaleToken::TitleLarge, 14.0),
        (1.0, 64.0, TypeScaleToken::TitleLarge, 0.0),
    ];
    for (fraction, expected_height, expected_token, expected_padding) in cases {
        let mut app = primed_app();
        install_probe(&mut app);
        let bar = spawn_collapsible(&mut app, Md3AppBarVariant::LargeFlexible, fraction);
        settle(&mut app);
        let targets = targets_of(&mut app, bar);

        assert_eq!(
            height_px(&app, bar),
            expected_height,
            "fraction {fraction}: root height"
        );
        assert_eq!(
            node(&app, targets.row).min_height,
            Val::Px(expected_height),
            "fraction {fraction}: toolbar row follows the root"
        );
        assert_eq!(
            token_of(&app, targets.title),
            expected_token,
            "fraction {fraction}: title token"
        );
        assert_eq!(
            bottom_padding_px(&app, targets.body),
            expected_padding,
            "fraction {fraction}: expanded-title bottom padding"
        );

        for _ in 0..3 {
            tick(&mut app, Duration::from_millis(16));
            assert_idle(&app, &targets, "idle frame at rest");
        }
        assert_eq!(
            height_px(&app, bar),
            expected_height,
            "fraction {fraction}: height survives idle frames"
        );
    }
}

#[test]
fn fraction_and_variant_changes_arrive_same_frame_then_rest() {
    let mut app = primed_app();
    install_probe(&mut app);
    let bar = spawn_collapsible(&mut app, Md3AppBarVariant::LargeFlexible, 0.0);
    settle(&mut app);
    let targets = targets_of(&mut app, bar);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &targets, "settled expanded bar");

    // Fraction: one step must already paint the interpolated height,
    // the halfway token swap, and the scaled padding in that frame.
    app.world_mut()
        .get_mut::<Md3AppBarCollapse>(bar)
        .expect("collapse")
        .fraction = 0.5;
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height_px(&app, bar), 108.0, "half-collapsed same frame");
    assert_eq!(
        token_of(&app, targets.title),
        TypeScaleToken::TitleLarge,
        "token swaps at the halfway point"
    );
    assert_eq!(bottom_padding_px(&app, targets.body), 14.0);

    app.world_mut()
        .get_mut::<Md3AppBarCollapse>(bar)
        .expect("collapse")
        .fraction = 1.0;
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height_px(&app, bar), 64.0, "collapsed same frame");
    assert_eq!(node(&app, targets.row).min_height, Val::Px(64.0));

    app.world_mut()
        .get_mut::<Md3AppBarCollapse>(bar)
        .expect("collapse")
        .fraction = 0.25;
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height_px(&app, bar), 130.0, "quarter-collapsed same frame");
    assert_eq!(
        token_of(&app, targets.title),
        TypeScaleToken::HeadlineMedium,
        "expanded token restored below the halfway point"
    );
    assert_eq!(bottom_padding_px(&app, targets.body), 21.0);

    // Variant (size) at an unchanged fraction: the compare-before-write
    // guard must not remember the fraction and skip the new pair
    // (medium flexible: 112 -> 64, so 0.25 lands at 100).
    app.world_mut()
        .get_mut::<Md3AppBarState>(bar)
        .expect("bar state")
        .variant = Md3AppBarVariant::MediumFlexible;
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(
        height_px(&app, bar),
        100.0,
        "variant change repaints at the same fraction"
    );

    settle(&mut app);
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert_idle(&app, &targets, "idle frame after variant change");
    }
}

#[test]
fn safe_area_inset_change_at_rest_arrives_same_frame_then_rests() {
    let mut app = primed_app();
    install_probe(&mut app);
    let bar = spawn_collapsible(&mut app, Md3AppBarVariant::LargeFlexible, 0.5);
    settle(&mut app);
    let targets = targets_of(&mut app, bar);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &targets, "settled half-collapsed bar");

    // Notch inset: Flutter's `SafeArea(bottom: false)` wrap
    // (`app_bar.dart:1189-1190`) grows the collapsed height and the
    // top padding by the inset in the same frame.
    set_safe_area_top(&mut app, 24.0);
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height_px(&app, bar), 132.0, "108 + 24 dp top inset");
    assert_eq!(node(&app, bar).min_height, Val::Px(132.0));
    assert_eq!(node(&app, bar).padding.top, Val::Px(24.0));
    let (nodes, _, _) = changed_counts(&app, &targets);
    assert!(
        nodes >= 1,
        "inset change must rewrite the root in its frame (changed={nodes})"
    );

    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert_idle(&app, &targets, "idle frame under a notch inset");
        assert_eq!(height_px(&app, bar), 132.0, "folded height is stable");
        assert_eq!(
            node(&app, bar).padding.top,
            Val::Px(24.0),
            "folded top padding must not accrete the inset per frame"
        );
    }

    // A smaller inset re-derives from the same base in one frame.
    set_safe_area_top(&mut app, 10.0);
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height_px(&app, bar), 118.0, "108 + 10 dp top inset");
    assert_eq!(node(&app, bar).padding.top, Val::Px(10.0));

    settle(&mut app);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &targets, "idle frame after inset shrink");

    // Collapsing under an inset keeps the inset on top of the new
    // height, however many frames it takes.
    for step in 1_u8..=8 {
        app.world_mut()
            .get_mut::<Md3AppBarCollapse>(bar)
            .expect("collapse")
            .fraction = f32::from(step).mul_add(0.0625, 0.5);
        tick(&mut app, Duration::from_millis(16));
    }
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(height_px(&app, bar), 74.0, "64 + 10 dp top inset");
    assert_eq!(node(&app, bar).padding.top, Val::Px(10.0));
}

#[test]
fn theme_and_text_scale_changes_at_rest_arrive_same_frame_then_rest() {
    let mut app = primed_app();
    install_probe(&mut app);
    let bar = spawn_collapsible(&mut app, Md3AppBarVariant::Small, 0.0);
    settle(&mut app);
    let targets = targets_of(&mut app, bar);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &targets, "settled small bar");

    // Text scale 2.0: Flutter caps the app-bar title at 1.34
    // (`app_bar.dart:1083-1097`), applied by the typography sync in
    // the same frame; the collapse geometry must not move.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    app.update();
    let font_size = match app
        .world()
        .get::<TextFont>(targets.title)
        .expect("title font")
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("expected px font size, got {other:?}"),
    };
    assert!(
        (font_size - 22.0 * 1.34).abs() < 0.01,
        "title capped at 1.34x in the scale-change frame, got {font_size}"
    );
    assert_eq!(height_px(&app, bar), 64.0, "collapse geometry untouched");

    settle(&mut app);
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert_idle(&app, &targets, "idle frame after text-scale change");
    }
}
