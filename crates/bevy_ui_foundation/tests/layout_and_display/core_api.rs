//! Core composition API tests, split from `layout_and_display`.
//!
//! Direct coverage for the `core` surface the widget-level suites only
//! exercise indirectly: [`UiStyle::to_node`], [`UiStyle::spawn_node_entity`],
//! [`AnyUiElement::from_fn`] (and [`AnyUiElement::new`]), and
//! [`RenderOnce::spawn_once`].

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignContent, AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, BoxSizing,
    Display, FlexDirection, FlexWrap, GridAutoFlow, GridPlacement, GridTrack, InlineDirection,
    JustifyContent, JustifyItems, JustifySelf, Node, Overflow, OverflowClipMargin, PositionType,
    RepeatedGridTrack, UiRect, Val, VisualBox, ZIndex,
};
use bevy_ui_foundation::prelude::*;

use super::common::{node, spawn_root, test_app};

/// Marker proving a custom spawn closure ran.
#[derive(Component)]
struct ProbeMarker;

#[test]
fn ui_style_to_node_carries_every_layout_field() {
    let style = UiStyle {
        display: Display::Grid,
        box_sizing: BoxSizing::ContentBox,
        position_type: PositionType::Absolute,
        top: Val::Px(1.0),
        right: Val::Px(2.0),
        bottom: Val::Px(3.0),
        left: Val::Px(4.0),
        width: Val::Px(10.0),
        height: Val::Percent(50.0),
        min_width: Val::Px(5.0),
        min_height: Val::Px(6.0),
        max_width: Val::Px(500.0),
        max_height: Val::Px(600.0),
        aspect_ratio: Some(2.0),
        padding: UiRect::all(Val::Px(7.0)),
        margin: UiRect::all(Val::Px(8.0)),
        border: UiRect::all(Val::Px(9.0)),
        border_radius: BorderRadius::all(Val::Px(11.0)),
        flex_direction: FlexDirection::Column,
        flex_wrap: FlexWrap::Wrap,
        flex_grow: 1.5,
        flex_shrink: 0.5,
        flex_basis: Val::Px(0.0),
        align_items: AlignItems::Center,
        justify_items: JustifyItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        align_content: AlignContent::SpaceBetween,
        direction: InlineDirection::Rtl,
        align_self: AlignSelf::FlexEnd,
        justify_self: JustifySelf::End,
        row_gap: Val::Px(12.0),
        column_gap: Val::Px(13.0),
        overflow: Overflow::clip(),
        scrollbar_width: 7.5,
        overflow_clip_margin: OverflowClipMargin {
            visual_box: VisualBox::BorderBox,
            margin: 3.0,
        },
        grid_auto_flow: GridAutoFlow::ColumnDense,
        grid_template_rows: vec![RepeatedGridTrack::px(2_u16, 40.0)],
        grid_template_columns: vec![RepeatedGridTrack::flex(3_u16, 1.0)],
        grid_auto_rows: vec![GridTrack::px::<GridTrack>(12.0)],
        grid_auto_columns: vec![GridTrack::px::<GridTrack>(14.0)],
        grid_row: GridPlacement::start(2),
        grid_column: GridPlacement::start(3),
        ..UiStyle::default()
    };

    let node = style.to_node();
    assert_eq!(node.display, Display::Grid);
    assert_eq!(node.box_sizing, BoxSizing::ContentBox);
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.top, Val::Px(1.0));
    assert_eq!(node.right, Val::Px(2.0));
    assert_eq!(node.bottom, Val::Px(3.0));
    assert_eq!(node.left, Val::Px(4.0));
    assert_eq!(node.width, Val::Px(10.0));
    assert_eq!(node.height, Val::Percent(50.0));
    assert_eq!(node.min_width, Val::Px(5.0));
    assert_eq!(node.min_height, Val::Px(6.0));
    assert_eq!(node.max_width, Val::Px(500.0));
    assert_eq!(node.max_height, Val::Px(600.0));
    assert_eq!(node.aspect_ratio, Some(2.0));
    assert_eq!(node.padding, UiRect::all(Val::Px(7.0)));
    assert_eq!(node.margin, UiRect::all(Val::Px(8.0)));
    assert_eq!(node.border, UiRect::all(Val::Px(9.0)));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(11.0)));
    assert_eq!(node.flex_direction, FlexDirection::Column);
    assert_eq!(node.flex_wrap, FlexWrap::Wrap);
    assert_eq!(node.flex_grow, 1.5);
    assert_eq!(node.flex_shrink, 0.5);
    assert_eq!(node.flex_basis, Val::Px(0.0));
    assert_eq!(node.align_items, AlignItems::Center);
    assert_eq!(node.justify_items, JustifyItems::Center);
    assert_eq!(node.justify_content, JustifyContent::SpaceBetween);
    assert_eq!(node.align_content, AlignContent::SpaceBetween);
    assert_eq!(node.direction, InlineDirection::Rtl);
    assert_eq!(node.align_self, AlignSelf::FlexEnd);
    assert_eq!(node.justify_self, JustifySelf::End);
    assert_eq!(node.row_gap, Val::Px(12.0));
    assert_eq!(node.column_gap, Val::Px(13.0));
    assert_eq!(node.overflow, Overflow::clip());
    assert_eq!(node.scrollbar_width, 7.5);
    assert_eq!(
        node.overflow_clip_margin,
        OverflowClipMargin {
            visual_box: VisualBox::BorderBox,
            margin: 3.0,
        }
    );
    assert_eq!(node.grid_auto_flow, GridAutoFlow::ColumnDense);
    assert_eq!(
        node.grid_template_rows,
        vec![RepeatedGridTrack::px(2_u16, 40.0)]
    );
    assert_eq!(
        node.grid_template_columns,
        vec![RepeatedGridTrack::flex(3_u16, 1.0)]
    );
    assert_eq!(node.grid_auto_rows, vec![GridTrack::px::<GridTrack>(12.0)]);
    assert_eq!(
        node.grid_auto_columns,
        vec![GridTrack::px::<GridTrack>(14.0)]
    );
    assert_eq!(node.grid_row, GridPlacement::start(2));
    assert_eq!(node.grid_column, GridPlacement::start(3));

    // The default style converts to the stock flex-row node.
    let default_node = UiStyle::default().to_node();
    assert_eq!(default_node.display, Display::Flex);
    assert_eq!(default_node.flex_direction, FlexDirection::Row);
    assert_eq!(default_node.width, Val::Auto);
    assert_eq!(default_node.overflow, Overflow::DEFAULT);
    assert_eq!(default_node.box_sizing, BoxSizing::DEFAULT);
    assert_eq!(default_node.direction, InlineDirection::Ltr);
    assert_eq!(default_node.justify_items, JustifyItems::DEFAULT);
    assert_eq!(default_node.justify_self, JustifySelf::DEFAULT);
    assert_eq!(default_node.align_content, AlignContent::DEFAULT);
    assert_eq!(default_node.scrollbar_width, 0.0);
    assert_eq!(
        default_node.overflow_clip_margin,
        OverflowClipMargin::DEFAULT
    );
    assert_eq!(default_node.grid_auto_flow, GridAutoFlow::DEFAULT);
    assert!(default_node.grid_template_rows.is_empty());
    assert!(default_node.grid_template_columns.is_empty());
    assert!(default_node.grid_auto_rows.is_empty());
    assert!(default_node.grid_auto_columns.is_empty());
    assert_eq!(default_node.grid_row, GridPlacement::DEFAULT);
    assert_eq!(default_node.grid_column, GridPlacement::DEFAULT);
}

#[test]
fn styled_setters_carry_grid_and_direction_fields_without_post_patch() {
    let mut app = test_app();

    // Grid placement, self justification, container justification and
    // inline direction all land on the spawned `Node` purely through
    // the fluent `Styled` setters (the fields `UiStyle` used to lack,
    // forcing post-spawn patches in Table/Wrap/CrossFade).
    let entity = spawn_root(
        &mut app,
        Container::new()
            .direction(InlineDirection::Rtl)
            .box_sizing(BoxSizing::ContentBox)
            .justify_items(JustifyItems::Center)
            .justify_self(JustifySelf::End)
            .align_content(AlignContent::SpaceBetween)
            .grid_column(GridPlacement::start(3))
            .grid_row(GridPlacement::start(2)),
    );
    let styled_node = node(&app, entity);
    assert_eq!(styled_node.direction, InlineDirection::Rtl);
    assert_eq!(styled_node.box_sizing, BoxSizing::ContentBox);
    assert_eq!(styled_node.justify_items, JustifyItems::Center);
    assert_eq!(styled_node.justify_self, JustifySelf::End);
    assert_eq!(styled_node.align_content, AlignContent::SpaceBetween);
    assert_eq!(styled_node.grid_column, GridPlacement::start(3));
    assert_eq!(styled_node.grid_row, GridPlacement::start(2));

    // A grid container's tracks travel on the style itself now.
    let grid = spawn_root(&mut app, Grid::new(2));
    let grid_node = node(&app, grid);
    assert_eq!(grid_node.display, Display::Grid);
    assert_eq!(
        grid_node.grid_template_columns,
        vec![RepeatedGridTrack::flex(2_u16, 1.0)]
    );
}

#[test]
fn spawn_node_entity_attaches_parent_and_visual_components() {
    let mut app = test_app();
    let parent = app.world_mut().spawn(Node::default()).id();

    let style = UiStyle {
        width: Val::Px(33.0),
        background: Some(Color::srgb(1.0, 0.0, 0.0)),
        border_color: Some(Color::srgb(0.0, 0.0, 1.0)),
        z_index: Some(ZIndex(7)),
        pickable_ignore: true,
        ..UiStyle::default()
    };
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = style.spawn_node_entity(&mut commands, Some(parent));
        app.world_mut().flush();
        entity
    };

    assert_eq!(node(&app, entity).width, Val::Px(33.0));
    assert_eq!(
        app.world().get::<ChildOf>(entity).unwrap().parent(),
        parent,
        "the parent argument becomes the ChildOf link"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(entity).unwrap().0,
        Color::srgb(1.0, 0.0, 0.0)
    );
    let border = app.world().get::<BorderColor>(entity).unwrap();
    assert_eq!(border.top, Color::srgb(0.0, 0.0, 1.0));
    assert_eq!(border.left, Color::srgb(0.0, 0.0, 1.0));
    assert_eq!(app.world().get::<ZIndex>(entity).unwrap().0, 7);
    assert_eq!(
        *app.world().get::<Pickable>(entity).unwrap(),
        Pickable::IGNORE
    );

    // Without the optional fields and parent, no `ChildOf` or `ZIndex` is
    // attached and the (bundle-required) background stays transparent.
    let bare = {
        let mut commands = app.world_mut().commands();
        let entity = UiStyle::default().spawn_node_entity(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let world = app.world().entity(bare);
    assert!(world.contains::<Node>());
    assert!(!world.contains::<ChildOf>());
    if let Some(z_index) = world.get::<ZIndex>() {
        assert_eq!(z_index.0, 0, "bundle-default ZIndex, not the styled one");
    }
    if let Some(background) = world.get::<BackgroundColor>() {
        assert_eq!(background.0, Color::NONE);
    }
}

#[test]
fn any_ui_element_from_fn_and_new_spawn_through_their_closures() {
    let mut app = test_app();
    let parent = app.world_mut().spawn(Node::default()).id();

    // `from_fn`: the closure receives commands + parent and owns the spawn.
    let from_fn = AnyUiElement::from_fn(|commands, parent| {
        let mut entity_commands = commands.spawn((
            Node {
                width: Val::Px(44.0),
                ..Node::default()
            },
            ProbeMarker,
        ));
        if let Some(parent) = parent {
            entity_commands.insert(ChildOf(parent));
        }
        entity_commands.id()
    });
    let custom = {
        let mut commands = app.world_mut().commands();
        let entity = from_fn.spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        entity
    };
    assert_eq!(node(&app, custom).width, Val::Px(44.0));
    assert!(app.world().entity(custom).contains::<ProbeMarker>());
    assert_eq!(app.world().get::<ChildOf>(custom).unwrap().parent(), parent);

    // `new`: wrapping a concrete element defers to its `spawn_into`.
    let wrapped = spawn_root(
        &mut app,
        AnyUiElement::new(Container::new().size_px(10.0, 20.0)),
    );
    assert_eq!(node(&app, wrapped).width, Val::Px(10.0));
    assert_eq!(node(&app, wrapped).height, Val::Px(20.0));

    // `into_any` erases the same way, parented under the given parent.
    let erased = {
        let mut commands = app.world_mut().commands();
        let entity = Container::new()
            .size_px(15.0, 25.0)
            .into_any()
            .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        entity
    };
    assert_eq!(node(&app, erased).width, Val::Px(15.0));
    assert_eq!(app.world().get::<ChildOf>(erased).unwrap().parent(), parent);
}

/// Stateless recipe used to exercise [`RenderOnce::spawn_once`].
struct Badge;

impl RenderOnce for Badge {
    type Output = Container;

    fn render(self) -> Container {
        Container::new()
            .size_px(24.0, 12.0)
            .bg(Color::srgb(0.0, 0.0, 1.0))
    }
}

#[test]
fn render_once_spawn_once_builds_the_rendered_tree() {
    let mut app = test_app();
    let parent = app.world_mut().spawn(Node::default()).id();

    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = Badge.spawn_once(&mut commands, Some(parent));
        app.world_mut().flush();
        entity
    };

    assert_eq!(node(&app, entity).width, Val::Px(24.0));
    assert_eq!(node(&app, entity).height, Val::Px(12.0));
    assert_eq!(
        app.world().get::<BackgroundColor>(entity).unwrap().0,
        Color::srgb(0.0, 0.0, 1.0),
        "the rendered container's background lands on the spawned entity"
    );
    assert_eq!(
        app.world().get::<ChildOf>(entity).unwrap().parent(),
        parent,
        "spawn_once forwards the parent to the rendered output"
    );

    // `render` itself is usable standalone through `IntoUiElement`.
    let direct = {
        let mut commands = app.world_mut().commands();
        let entity = Badge.render().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert_eq!(node(&app, direct).width, Val::Px(24.0));
    assert_ne!(direct, Entity::PLACEHOLDER);
}
