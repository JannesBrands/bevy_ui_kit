//! md-nav WP-9 acceptance tests: SearchBar slots/constraints/border,
//! panel geometry, Close glyph, and the AppBar search field embed.

use super::common::shared::node;
use super::common::{children_of, search_state, settle, spawn_ui, test_app, type_text};
use super::{click_pointer, descendants, find_marked};

use bevy::ecs::entity::Entity;
use bevy::prelude::{Node, Text};
use bevy::ui::{BorderRadius, UiRect, Val};

use bevy_ui_material::components::navigation::{Md3AppBar, Md3AppBarSearchField, Md3AppBarVariant};
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchBarContainer, Md3SearchBarHoverLayer, Md3SearchClearButton, Md3SearchItem,
    Md3SearchQueryText, Md3SearchState, Md3SearchStyle, Md3SearchViewDivider, Md3SearchViewHeader,
    Md3SearchViewPanel, Md3TextFieldValueScrollView, search_view_min_width_dp,
    search_view_resolved_max_width_dp,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::{SemanticToken, ThemeTextColor};

fn bar_container(app: &bevy::app::App, owner: Entity) -> Entity {
    find_marked::<Md3SearchBarContainer>(app, owner).expect("bar container")
}

#[test]
fn wp9_contained_bar_constraints_border_and_elevation() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, search);
    let bar_node = node(&app, bar);
    assert_eq!(bar_node.min_width, Val::Px(360.0));
    assert_eq!(bar_node.max_width, Val::Px(800.0));
    assert_eq!(
        bar_node.border.left,
        Val::Px(0.0),
        "contained default has no border"
    );
    assert_eq!(
        bar_node.padding.left,
        Val::Px(20.0),
        "no leading slot keeps 20 dp"
    );
    assert!(
        app.world().entity(search).get::<ThemeElevation>().is_none(),
        "elevation moved off the column root"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("bar elevation")
            .level,
        ElevationLevel::Level3
    );

    // Divided style keeps its 1 dp border.
    let divided = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .style(Md3SearchStyle::Divided)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, divided);
    assert_eq!(node(&app, bar).border.left, Val::Px(1.0));
}

#[test]
fn wp9_leading_and_trailing_slots_mount_in_order() {
    let mut app = test_app();
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing_a = app.world_mut().spawn(Node::default()).id();
    let trailing_b = app.world_mut().spawn(Node::default()).id();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading))
            .trailing(vec![trailing_a, trailing_b])
            .spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, search);
    let children = children_of(&app, bar);
    // The hover overlay layer mounts first (painted behind the bar
    // content); the leading slot follows it.
    let hover_layer = children.first().expect("hover layer");
    assert!(
        app.world()
            .get::<Md3SearchBarHoverLayer>(*hover_layer)
            .is_some(),
        "hover layer is first"
    );
    assert_eq!(children.get(1), Some(&leading), "leading slot follows");
    assert_eq!(
        node(&app, bar).padding.left,
        Val::Px(8.0),
        "leading narrows padding"
    );
    // WP-28-1/TXT-04 rest: the query text lives inside the internal
    // horizontal value viewport, which still sits ahead of the
    // trailing slots in the bar flow.
    let query_viewport =
        find_marked::<Md3TextFieldValueScrollView>(&app, search).expect("query viewport");
    let query = find_marked::<Md3SearchQueryText>(&app, search).expect("query text");
    assert_eq!(
        app.world()
            .entity(query)
            .get::<bevy::ecs::hierarchy::ChildOf>()
            .map(bevy::ecs::hierarchy::ChildOf::parent),
        Some(query_viewport),
        "query text is the viewport's child"
    );
    let query_pos = children
        .iter()
        .position(|child| *child == query_viewport)
        .expect("query viewport");
    let trailing_pos = children
        .iter()
        .position(|child| *child == trailing_a)
        .expect("trailing a");
    assert!(
        trailing_pos > query_pos,
        "trailing slots follow the query viewport"
    );
    assert!(children.contains(&trailing_b));
}

/// Flutter paints the search bar's leading icon `onSurface` and its
/// trailing icons `onSurfaceVariant` (`search_anchor.dart:1878-1895`:
/// the leading `IconTheme` defaults to `colorScheme.onSurface`, the
/// trailing map to `onSurfaceVariant`; a custom icon theme overrides
/// both). The slot foreground pass must keep that split.
#[test]
fn wp9_leading_slot_is_on_surface_trailing_is_on_surface_variant() {
    let mut app = test_app();
    let leading = app
        .world_mut()
        .spawn((
            Text::new("search"),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        ))
        .id();
    let trailing = app
        .world_mut()
        .spawn((
            Text::new("close"),
            ThemeTextColor::new(SemanticToken::OnSurface),
        ))
        .id();
    let _search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading))
            .trailing(vec![trailing])
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(
        app.world().get::<ThemeTextColor>(leading).expect("token").0,
        SemanticToken::OnSurface,
        "leading slot foreground is onSurface"
    );
    assert_eq!(
        app.world()
            .get::<ThemeTextColor>(trailing)
            .expect("token")
            .0,
        SemanticToken::OnSurfaceVariant,
        "trailing slot foreground is onSurfaceVariant"
    );
    let scheme = app
        .world()
        .resource::<bevy_ui_material::Md3Theme>()
        .color_scheme();
    assert_eq!(
        app.world()
            .get::<bevy::text::TextColor>(leading)
            .expect("color")
            .0,
        scheme.color(SemanticToken::OnSurface),
        "leading glyph paints the onSurface colour"
    );
    assert_eq!(
        app.world()
            .get::<bevy::text::TextColor>(trailing)
            .expect("color")
            .0,
        scheme.color(SemanticToken::OnSurfaceVariant),
        "trailing glyph paints the onSurfaceVariant colour"
    );
}

#[test]
fn wp9_clear_button_uses_close_glyph() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .query("abc")
            .clear_button(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let clear = find_marked::<Md3SearchClearButton>(&app, search).expect("clear button");
    let glyph_text = descendants(&app, clear)
        .into_iter()
        .find_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Text>()
                .map(|t| t.0.clone())
        })
        .expect("clear glyph text");
    // Material Symbols `close` glyph (surface.rs `Md3IconId::Close`).
    assert_eq!(glyph_text, "\u{E5CD}");
    let _ = Md3IconId::Close;
    assert_ne!(glyph_text, "\u{2715}");
}

#[test]
fn wp9_panel_geometry_min_radius_elevation_and_cap() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");
    let panel_node = node(&app, panel);
    assert_eq!(
        panel_node.min_height,
        Val::Px(240.0),
        "Flutter panel minimum"
    );
    assert_eq!(panel_node.max_height, Val::Px(560.0), "default panel cap");
    assert_eq!(panel_node.border_radius, BorderRadius::all(Val::Px(28.0)));
    assert_eq!(
        app.world()
            .entity(panel)
            .get::<ThemeElevation>()
            .expect("panel elevation")
            .level,
        ElevationLevel::Level3
    );
    let _ = SemanticToken::Surface;
}

#[test]
fn wp9_app_bar_search_field_is_editable_search_with_hint() {
    let mut app = test_app();
    let leading = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .search_hint("Find files")
            .search_query("init")
            .search_leading(leading)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let field = subtree_find::<Md3AppBarSearchField>(&app, bar).expect("search field marker");
    let state = search_state(&app, field);
    assert_eq!(state.query, "init");
    assert!(
        descendants(&app, field).iter().any(|entity| {
            app.world()
                .entity(*entity)
                .get::<Text>()
                .is_some_and(|text| text.0.contains("init"))
        }),
        "initial query renders in the field"
    );
    // Leading slot mounted inside the bar container.
    let container = bar_container(&app, field);
    assert!(children_of(&app, container).contains(&leading));

    // Editing through the native text-input path updates the query.
    let query_text = find_marked::<Md3SearchQueryText>(&app, field).expect("query text");
    click_pointer(&mut app, query_text);
    settle(&mut app);
    type_text(&mut app, "!");
    settle(&mut app);
    assert_eq!(search_state(&app, field).query, "init!");
}

/// NAV-16: view constraint resolvers follow Flutter's formulas —
/// `maxWidth = min(viewMaxWidth, screen)` (`search_anchor.dart:1138`)
/// and `minWidth = min(constraint.minWidth, _viewRect.width)`
/// (`search_anchor.dart:1104`).
#[test]
fn wp21_search_view_constraint_resolvers() {
    assert_eq!(search_view_resolved_max_width_dp(720.0, 600.0), 600.0);
    assert_eq!(search_view_resolved_max_width_dp(720.0, 1024.0), 720.0);
    assert_eq!(
        search_view_resolved_max_width_dp(f32::INFINITY, 600.0),
        600.0
    );
    assert_eq!(search_view_resolved_max_width_dp(720.0, f32::NAN), 720.0);
    assert_eq!(search_view_resolved_max_width_dp(f32::NAN, f32::NAN), 0.0);
    assert_eq!(search_view_min_width_dp(360.0, 320.0), 320.0);
    assert_eq!(search_view_min_width_dp(360.0, 800.0), 360.0);
    assert_eq!(search_view_min_width_dp(360.0, f32::INFINITY), 360.0);
    assert_eq!(search_view_min_width_dp(360.0, f32::NAN), 360.0);
    // The bar/divider heights themselves are asserted on the spawned
    // nodes in `wp21_search_view_full_screen_geometry_and_divider`.
}

/// NAV-16: full-screen views open under a `72 dp` header bar with
/// square, unpadded panels and a `1 dp` divider first; the explicit
/// flag wins over the touch-profile/platform default
/// (`search_anchor.dart:558-564, 1127-1129, 1156-1160, 1951-1953`).
/// The anchor bar itself keeps the `56 dp` SearchBar minimum in both
/// modes (`search_anchor.dart:1911-1912` defaults); `72 dp` is the
/// view's own header bar height, which the panel here does not
/// render as a separate row.
#[test]
fn wp21_search_view_full_screen_geometry_and_divider() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .full_screen(true)
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, search);
    assert_eq!(node(&app, bar).min_height, Val::Px(56.0));
    // Full-screen panels live under the viewport host, so the panel
    // is found by its owner marker rather than by descent.
    let panel = {
        let mut query = app.world_mut().query::<(Entity, &Md3SearchViewPanel)>();
        query
            .iter(app.world())
            .find(|(_, marker)| marker.owner == search)
            .map(|(entity, _)| entity)
            .expect("panel")
    };
    let panel_node = node(&app, panel);
    assert_eq!(panel_node.border_radius, BorderRadius::all(Val::Px(0.0)));
    assert_eq!(panel_node.padding, UiRect::ZERO);
    // Full-screen widths clamp the 360 dp view minimum to the
    // viewport (`min(minWidth, _viewRect.width)`) and the height is
    // the route rect itself, so neither dp floor applies there.
    assert_eq!(panel_node.min_width, Val::Percent(100.0));
    assert_eq!(panel_node.min_height, Val::Px(0.0));
    let divider = find_marked::<Md3SearchViewDivider>(&app, panel).expect("divider");
    let panel_children = children_of(&app, panel);
    assert!(
        app.world()
            .get::<Md3SearchViewHeader>(panel_children[0])
            .is_some(),
        "the header row is the panel's first child"
    );
    assert_eq!(
        panel_children.get(1),
        Some(&divider),
        "the divider follows the header"
    );
    assert_eq!(node(&app, divider).height, Val::Px(1.0));

    // Explicit floating wins over a touch-profile host hint.
    let floating = spawn_ui(&mut app, |parent, theme| {
        let mut touch_theme = theme.clone();
        touch_theme.preferred_touch_profile = Some(true);
        Md3Search::new()
            .full_screen(false)
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, &touch_theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, floating);
    assert_eq!(node(&app, bar).min_height, Val::Px(56.0));
    let panel = find_marked::<Md3SearchViewPanel>(&app, floating).expect("panel");
    assert_eq!(
        node(&app, panel).border_radius,
        BorderRadius::all(Val::Px(28.0))
    );

    // Without an explicit flag the touch hint resolves mobile hosts to
    // full-screen.
    let touch = spawn_ui(&mut app, |parent, theme| {
        let mut touch_theme = theme.clone();
        touch_theme.preferred_touch_profile = Some(true);
        Md3Search::new()
            .expanded(true)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, &touch_theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, touch);
    assert_eq!(
        node(&app, bar).min_height,
        Val::Px(56.0),
        "the anchor bar keeps 56 dp even when the view resolves full-screen"
    );
    let state = search_state(&app, touch);
    assert!(state.resolved_full_screen(Some(true)));
    assert!(!Md3SearchState::new().resolved_full_screen(Some(false)));
}

/// NAV-16: custom view constraints and the resolved maximum width land
/// on the panel node; a runtime full-screen toggle repaints the
/// recycled panel like a respawn.
#[test]
fn wp21_search_view_custom_constraints_and_runtime_toggle() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .view_constraints(300.0, 200.0)
            .view_max_width_dp(720.0, 600.0)
            .suggestions([Md3SearchItem::new("Documents")])
            .spawn(parent, theme)
    });
    settle(&mut app);
    let panel = find_marked::<Md3SearchViewPanel>(&app, search).expect("panel");
    let panel_node = node(&app, panel);
    assert_eq!(panel_node.min_width, Val::Px(300.0));
    assert_eq!(panel_node.max_width, Val::Px(600.0));
    assert_eq!(panel_node.min_height, Val::Px(200.0));
    assert_eq!(search_state(&app, search).view_max_width_dp, Some(600.0));

    app.world_mut()
        .get_mut::<Md3SearchState>(search)
        .expect("search state")
        .is_full_screen = Some(true);
    settle(&mut app);
    let panel_node = node(&app, panel);
    assert_eq!(
        panel_node.border_radius,
        BorderRadius::all(Val::Px(0.0)),
        "runtime full-screen toggle repaints the recycled panel"
    );
    assert!(
        find_marked::<Md3SearchViewDivider>(&app, search).is_some(),
        "the divider survives the recycling reconcile"
    );
}

fn subtree_find<C: bevy::ecs::component::Component>(
    app: &bevy::app::App,
    root: Entity,
) -> Option<Entity> {
    descendants(app, root)
        .into_iter()
        .find(|entity| app.world().entity(*entity).get::<C>().is_some())
        .or_else(|| app.world().entity(root).get::<C>().map(|_| root))
}

/// WP-30-1: narrow parents clamp SearchBar's `minWidth: 360` floor to the
/// available width instead of overflowing; wide parents keep configured
/// bounds (`ConstrainedBox` constraint enforcement).
#[test]
fn wp30_search_bar_constraints_clamp_to_narrow_parent() {
    use bevy::math::Vec2;
    use bevy::ui::ComputedNode;

    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });
    settle(&mut app);
    app.world_mut().entity_mut(search).insert(ComputedNode {
        size: Vec2::new(300.0, 600.0),
        content_size: Vec2::new(300.0, 600.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    let bar = bar_container(&app, search);
    let narrow = node(&app, bar);
    assert_eq!(narrow.min_width, Val::Px(300.0));
    assert_eq!(narrow.max_width, Val::Px(300.0));

    app.world_mut().entity_mut(search).insert(ComputedNode {
        size: Vec2::new(1000.0, 600.0),
        content_size: Vec2::new(1000.0, 600.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    let wide = node(&app, bar);
    assert_eq!(wide.min_width, Val::Px(360.0));
    assert_eq!(wide.max_width, Val::Px(800.0));

    // Broad parent with horizontal padding: the clamp uses the parent's
    // content box (400 - 2 * 50 = 300), not its border-box size.
    app.world_mut().entity_mut(search).insert(ComputedNode {
        size: Vec2::new(400.0, 600.0),
        content_size: Vec2::new(400.0, 600.0),
        padding: bevy::ui::prelude::BorderRect::all(50.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    let padded = node(&app, bar);
    assert_eq!(padded.min_width, Val::Px(300.0));
    assert_eq!(padded.max_width, Val::Px(300.0));
}
