//! md-nav WP-5 acceptance tests: honest toolbar height, slot widths and
//! spacing, in-flow centred title, host-driven collapse, the 1.34 title
//! scale cap, and the bottom slot. Flutter refs inline.

use super::common::{children_of, spawn_ui, test_app};
use super::{subtree, text_entity};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;
use bevy::text::{FontSize, TextFont};
use bevy::ui::{PositionType, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarCollapse, Md3AppBarTitle, Md3AppBarToolbarRow, Md3AppBarVariant,
};
use bevy_ui_material::foundations::theme::Md3Theme;
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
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

fn title_entity(app: &mut bevy::app::App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, bevy::ecs::query::With<Md3AppBarTitle>>();
    query.iter(world).next().expect("title")
}

#[test]
fn wp5_small_bar_measures_64_by_default_and_80_when_configured() {
    let mut app = test_app();
    let small = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title").spawn(parent, theme)
    });
    app.update();
    let row = toolbar_row(&app, small);
    assert_eq!(node(&app, row).height, Val::Px(64.0));
    assert_eq!(node(&app, small).min_height, Val::Px(64.0));
    assert_eq!(
        Md3AppBar::new("Title").preferred_height_dp(),
        64.0,
        "framework default (app_bar.dart toolbarHeight 64)"
    );

    let mut app = test_app();
    let gallery = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .toolbar_height_dp(80.0)
            .spawn(parent, theme)
    });
    app.update();
    let row = toolbar_row(&app, gallery);
    assert_eq!(node(&app, row).height, Val::Px(80.0));
    assert_eq!(node(&app, gallery).min_height, Val::Px(80.0));
    assert_eq!(
        Md3AppBar::new("Title")
            .toolbar_height_dp(80.0)
            .preferred_height_dp(),
        80.0
    );
}

#[test]
fn wp5_slots_carry_leading_width_title_spacing_and_actions_padding() {
    let mut app = test_app();
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .leading(leading)
            .trailing(trailing)
            .spawn(parent, theme)
    });
    app.update();
    let leading_slot = app
        .world()
        .entity(leading)
        .get::<ChildOf>()
        .expect("leading slot")
        .parent();
    assert_eq!(
        node(&app, leading_slot).width,
        Val::Px(56.0),
        "leadingWidth default 56"
    );
    let trailing_slot = app
        .world()
        .entity(trailing)
        .get::<ChildOf>()
        .expect("trailing slot")
        .parent();
    assert_eq!(node(&app, trailing_slot).padding.right, Val::Px(0.0));

    // Title body carries the 16 dp titleSpacing on both sides.
    let title = title_entity(&mut app);
    let body = app
        .world()
        .entity(title)
        .get::<ChildOf>()
        .expect("body")
        .parent();
    assert_eq!(node(&app, body).margin.left, Val::Px(16.0));
    assert_eq!(node(&app, body).margin.right, Val::Px(16.0));
    let _ = bar;

    // Explicit slot parameters win.
    let mut app = test_app();
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing = app.world_mut().spawn(Node::default()).id();
    spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .leading(leading)
            .trailing(trailing)
            .leading_width_dp(72.0)
            .title_spacing_dp(4.0)
            .actions_padding_dp(8.0)
            .spawn(parent, theme)
    });
    app.update();
    let leading_slot = app
        .world()
        .entity(leading)
        .get::<ChildOf>()
        .expect("leading slot")
        .parent();
    assert_eq!(node(&app, leading_slot).width, Val::Px(72.0));
    let trailing_slot = app
        .world()
        .entity(trailing)
        .get::<ChildOf>()
        .expect("trailing slot")
        .parent();
    assert_eq!(node(&app, trailing_slot).padding.right, Val::Px(8.0));
    let title = title_entity(&mut app);
    let body = app
        .world()
        .entity(title)
        .get::<ChildOf>()
        .expect("body")
        .parent();
    assert_eq!(node(&app, body).margin.left, Val::Px(4.0));
}

#[test]
fn wp5_centered_title_is_in_flow_between_slots() {
    let mut app = test_app();
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("A very long centred title that must not paint over actions")
            .variant(Md3AppBarVariant::CenterAligned)
            .leading(leading)
            .trailing(trailing)
            .spawn(parent, theme)
    });
    app.update();
    let title = title_entity(&mut app);
    let body = app
        .world()
        .entity(title)
        .get::<ChildOf>()
        .expect("body")
        .parent();
    let body_node = node(&app, body);
    assert_eq!(
        body_node.position_type,
        PositionType::Relative,
        "centred title is in-flow now, not a full-width overlay"
    );
    assert!(body_node.flex_grow > 0.0);
    // Row order: leading slot, body, trailing slot.
    let row = toolbar_row(&app, bar);
    let row_children = children_of(&app, row);
    assert_eq!(row_children.len(), 3);
    assert_eq!(row_children[1], body);
}

#[test]
fn wp5_collapse_fraction_interpolates_height_token_and_padding() {
    // Large flexible: 152 expanded -> 64 collapsed
    // (`app_bar.dart:2603-2615`); fraction 0.5 lands at 108.
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Large")
            .variant(Md3AppBarVariant::LargeFlexible)
            .spawn(parent, theme)
    });
    app.update();
    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarCollapse::new(0.0));
    app.update();
    assert_eq!(node(&app, bar).height, Val::Px(152.0));
    // WP-21-2: the toolbar row follows the interpolated height
    // instead of keeping its 152 dp spawn minimum.
    let row = toolbar_row(&app, bar);
    assert_eq!(node(&app, row).min_height, Val::Px(152.0));
    let title = title_entity(&mut app);
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTypography>()
            .expect("title token")
            .0,
        TypeScaleToken::HeadlineMedium,
        "expanded large title token"
    );

    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Md3AppBarCollapse>()
        .expect("collapse")
        .fraction = 0.5;
    app.update();
    assert_eq!(node(&app, bar).height, Val::Px(108.0));
    let body = app
        .world()
        .entity(title)
        .get::<ChildOf>()
        .expect("body")
        .parent();
    assert_eq!(
        node(&app, body).padding.bottom,
        Val::Px(14.0),
        "expandedTitlePadding 28 scaled by (1 - 0.5)"
    );

    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Md3AppBarCollapse>()
        .expect("collapse")
        .fraction = 1.0;
    app.update();
    assert_eq!(node(&app, bar).height, Val::Px(64.0));
    assert_eq!(
        node(&app, row).min_height,
        Val::Px(64.0),
        "collapsed row holds the 64 dp toolbar height, not 152"
    );
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTypography>()
            .expect("title token")
            .0,
        TypeScaleToken::TitleLarge,
        "collapsed title token"
    );
}

#[test]
fn wp5_title_scale_is_capped_at_1_34() {
    // Flutter caps the app-bar title text scale at 1.34
    // (`app_bar.dart:1083-1097`); at theme scale 2.0 the 22 sp title
    // must measure 22 * 1.34, not 44.
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Scaled").spawn(parent, theme)
    });
    let _ = text_entity(&mut app, "Scaled");
    app.update();
    app.update();
    let title = title_entity(&mut app);
    let font_size = match app
        .world()
        .entity(title)
        .get::<TextFont>()
        .expect("title font")
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("expected px font size, got {other:?}"),
    };
    assert!(
        (font_size - 22.0 * 1.34).abs() < 0.01,
        "title capped at 1.34x, got {font_size}"
    );
    let _ = bar;
}

#[test]
fn wp5_bottom_slot_adds_its_height_to_the_preferred_total() {
    let mut app = test_app();
    let bottom = app
        .world_mut()
        .spawn(Node {
            height: Val::Px(48.0),
            ..Default::default()
        })
        .id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .bottom(bottom, 48.0)
            .spawn(parent, theme)
    });
    app.update();
    let kids = children_of(&app, bar);
    assert_eq!(kids.len(), 2, "toolbar row plus bottom slot");
    assert_eq!(kids[1], bottom);
    assert_eq!(
        node(&app, bar).min_height,
        Val::Px(112.0),
        "64 toolbar + 48 bottom"
    );
    assert_eq!(
        Md3AppBar::new("Title")
            .bottom(bottom, 48.0)
            .preferred_height_dp(),
        112.0
    );
    let _ = SemanticToken::Surface;
    let _ = subtree(&app, bar);
}

#[test]
fn wp5_search_variant_stacked_height_is_honest() {
    assert_eq!(Md3AppBarVariant::SearchAppBar.height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::SearchAppBar.stacked_height_dp(), 128.0);
    assert_eq!(Md3AppBarVariant::Small.stacked_height_dp(), 64.0);
}
