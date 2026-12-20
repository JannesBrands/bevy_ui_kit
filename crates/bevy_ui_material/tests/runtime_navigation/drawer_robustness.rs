//! md-nav WP-3 acceptance tests (NAV-06, NAV-19, NAV-F6, NAV-F7):
//! the always-scrollable standard drawer, the symmetric Dialog-role
//! reset, the configurable drawer width / drag-start behaviour, and
//! the completed `UserAccountsDrawerHeader` fields. Flutter values are
//! cited inline at each assertion site.

use super::common::{children_of, pointer, spawn_ui, test_app, test_app_with_keyboard};
use super::{destinations, finish_drawer_settle, subtree, text_entity};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::events::PointerDrag;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{
    BackgroundColor, Display, JustifyContent, Overflow, PositionType, ScrollPosition, UiRect,
    UiTransform, Val,
};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    DragStartBehavior, Md3NavigationDrawer, Md3NavigationDrawerEdgeStrip,
    Md3NavigationDrawerRevealMode, Md3NavigationItem, Md3NavigationState,
    Md3UserAccountsDrawerHeader,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeTextColor};

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

/// Returns the scroll wrapper inside `drawer`.
fn scroll_wrapper(app: &bevy::app::App, drawer: Entity) -> Entity {
    subtree(app, drawer)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3ScrollViewport>()
                .is_some()
        })
        .expect("drawer scroll wrapper")
}

/// Returns every rendered destination item below `root`, in order.
fn items_below(app: &bevy::app::App, root: Entity) -> Vec<Entity> {
    let mut items: Vec<(Entity, usize)> = subtree(app, root)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3NavigationItem>()
                .map(|item| (entity, item.index))
        })
        .collect();
    items.sort_by_key(|(_, index)| *index);
    items.into_iter().map(|(entity, _)| entity).collect()
}

/// Horizontal pixel translation of a drawer panel.
fn translation_x(app: &bevy::app::App, drawer: Entity) -> f32 {
    match app
        .world()
        .entity(drawer)
        .get::<UiTransform>()
        .expect("drawer transform")
        .translation
        .x
    {
        Val::Px(x) => x,
        other => panic!("translation in pixels, got {other:?}"),
    }
}

/// NAV-06: the standard (plain-destinations) drawer scrolls exactly
/// like the entries drawer — Flutter's `NavigationDrawer` is
/// `Column[header, Expanded(ListView), footer]`
/// (`material/navigation_drawer.dart:193-206`), so 12 plain
/// destinations nest in the `scroll_y` wrapper while header/footer
/// stay outside it.
#[test]
fn wp3_plain_destinations_scroll_in_wrapper_with_header_footer_outside() {
    let mut app = test_app();
    let header = app.world_mut().spawn(Node::default()).id();
    let footer = app.world_mut().spawn(Node::default()).id();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(12))
            .header(header)
            .footer(footer)
            .spawn(parent, theme)
    });
    app.update();

    let wrapper = scroll_wrapper(&app, drawer);
    let wrapper_node = node(&app, wrapper);
    assert_eq!(wrapper_node.overflow, Overflow::scroll_y());
    assert_eq!(wrapper_node.flex_grow, 1.0);
    assert_eq!(wrapper_node.min_height, Val::Px(0.0));
    assert_eq!(wrapper_node.width, Val::Percent(100.0));
    assert_eq!(
        app.world()
            .entity(wrapper)
            .get::<ScrollPosition>()
            .expect("wrapper scroll position")
            .0,
        bevy::math::Vec2::ZERO
    );

    // All 12 plain destinations are direct items of the wrapper.
    let items = items_below(&app, wrapper);
    assert_eq!(items.len(), 12);
    for item in &items {
        assert_eq!(
            app.world()
                .entity(*item)
                .get::<ChildOf>()
                .expect("item parent")
                .parent(),
            wrapper,
            "plain destinations mount inside the scroll wrapper"
        );
    }

    // Header and footer stay outside the wrapper (direct children of
    // the drawer root, in order around it).
    let wrapper_parent = app
        .world()
        .entity(wrapper)
        .get::<ChildOf>()
        .expect("wrapper parent")
        .parent();
    assert_eq!(wrapper_parent, drawer);
    assert!(!subtree(&app, wrapper).contains(&header));
    assert!(!subtree(&app, wrapper).contains(&footer));
    let kids = children_of(&app, drawer);
    assert_eq!(kids.first(), Some(&header));
    assert_eq!(kids.last(), Some(&footer));
    assert_eq!(kids.len(), 3, "header, scroll wrapper, footer");
}

/// NAV-19: a modal drawer opened at runtime carries the Dialog role,
/// and closing it resets the role to Navigation symmetrically
/// (Flutter scopes the open modal drawer as a route,
/// `material/drawer.dart:270-274`; a closed drawer is plain
/// navigation again).
#[test]
fn wp3_modal_drawer_dialog_role_resets_to_navigation_on_close() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(bevy_ui_material::components::navigation::Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    let role = |app: &bevy::app::App| {
        app.world()
            .entity(drawer)
            .get::<Md3A11yMeta>()
            .expect("drawer meta")
            .role
    };
    assert_eq!(role(&app), Md3A11yRole::Dialog, "open modal drawer");

    // Close: while the settle runs the panel (and role) stay mounted;
    // once settled closed the role is Navigation again.
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    finish_drawer_settle(&mut app);
    assert_eq!(
        node(&app, drawer).display,
        Display::None,
        "settled-closed panel hides"
    );
    assert_eq!(
        role(&app),
        Md3A11yRole::Navigation,
        "closed drawer drops the Dialog role"
    );

    // Runtime reopen restores Dialog, and a second close resets again.
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(true);
    finish_drawer_settle(&mut app);
    assert_eq!(role(&app), Md3A11yRole::Dialog, "runtime-reopened drawer");
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    finish_drawer_settle(&mut app);
    assert_eq!(role(&app), Md3A11yRole::Navigation, "second close resets");
}

/// NAV-F6: `width_dp(240)` lands on the root's width/max-width
/// (Flutter `Drawer.width`, `BoxConstraints.expand(width: … _kWidth)`
/// with `_kWidth = 304.0`, `material/drawer.dart:61,276`) and drives
/// the slide offset and drag conversion; invalid widths fall back
/// to 304 dp.
#[test]
fn wp3_width_dp_sizes_root_slide_and_drag() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(bevy_ui_material::components::navigation::Md3NavigationDrawerVariant::Modal)
            .open(false)
            .width_dp(240.0)
            // Translation opt-in: this test asserts slide geometry for
            // `width_dp` (WP-21-1 made WidthFactor the default; its
            // width allocation is covered by `md_nav_wp21`).
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let root_node = node(&app, drawer);
    assert_eq!(root_node.width, Val::Px(240.0), "width_dp on the root");
    assert_eq!(root_node.max_width, Val::Px(240.0));
    assert_eq!(
        translation_x(&app, drawer),
        -240.0,
        "the closed panel rests one configured width off-edge"
    );

    // A 120 dp panel drag covers half of a 240 dp drawer.
    app.world_mut().trigger(PointerDrag {
        entity: drawer,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(120.0, 0.0),
        delta: bevy::math::Vec2::new(120.0, 0.0),
    });
    app.update();
    let dragged = translation_x(&app, drawer);
    assert!(
        (dragged - (-120.0)).abs() < 2.0,
        "120 dp of a 240 dp drawer -> half revealed, got {dragged}"
    );

    // Sanitisation: non-positive widths fall back to Flutter's 304 dp.
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .width_dp(0.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, drawer).width, Val::Px(304.0));
}

/// NAV-F6 (simplified): `DragStartBehavior::Start` (Flutter's default,
/// `material/drawer.dart:335`) debits the pre-acceptance travel and
/// applies only the event delta, while `Down` replays the total
/// distance from the down position (`:366-369`). Verified on both the
/// panel drag and the closed drawer's edge strip.
#[test]
fn wp3_drag_start_behavior_down_replays_pending_travel() {
    use bevy::ecs::query::With;

    // One drag event whose total distance (200 dp from down) far
    // exceeds its incremental delta (40 dp past acceptance).
    let drag = |app: &mut bevy::app::App, entity: Entity| {
        app.world_mut().trigger(PointerDrag {
            entity,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: bevy::math::Vec2::new(200.0, 0.0),
            delta: bevy::math::Vec2::new(40.0, 0.0),
        });
        app.update();
    };

    // Start (default): only the 40 dp delta applies -> -304 + 40.
    // Translation opt-in: asserts slide geometry (see `md_nav_wp21`
    // for the default WidthFactor drag painting).
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(bevy_ui_material::components::navigation::Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(translation_x(&app, drawer), -304.0);
    drag(&mut app, drawer);
    let started = translation_x(&app, drawer);
    assert!(
        (started - (-264.0)).abs() < 2.0,
        "Start debits the pre-acceptance travel, got {started}"
    );

    // Down on the panel: the 200 dp total travel replays -> -304 + 200.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(bevy_ui_material::components::navigation::Md3NavigationDrawerVariant::Modal)
            .open(false)
            .drag_start_behavior(DragStartBehavior::Down)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    drag(&mut app, drawer);
    let down = translation_x(&app, drawer);
    assert!(
        (down - (-104.0)).abs() < 2.0,
        "Down replays the total distance from down, got {down}"
    );

    // Down on the edge strip follows the same rule.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(bevy_ui_material::components::navigation::Md3NavigationDrawerVariant::Modal)
            .open(false)
            .drag_start_behavior(DragStartBehavior::Down)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    let strip = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3NavigationDrawerEdgeStrip>>();
        query.iter(world).next().expect("edge strip")
    };
    drag(&mut app, strip);
    let strip_down = translation_x(&app, drawer);
    assert!(
        (strip_down - (-104.0)).abs() < 2.0,
        "edge-strip Down replays the total distance, got {strip_down}"
    );
}

/// NAV-F7 / re-audit NAV-18: the completed `UserAccountsDrawerHeader`
/// fields — other pictures (40 dp default, at most three), picture
/// sizes, arrow colour, decoration layer, and margin
/// (`material/user_accounts_drawer_header.dart:290-339`).
#[test]
fn wp3_user_accounts_header_complete_fields() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let picture = app.world_mut().spawn(Node::default()).id();
    let others: Vec<Entity> = (0..4)
        .map(|_| app.world_mut().spawn(Node::default()).id())
        .collect();
    let decoration = app.world_mut().spawn(BackgroundColor(scheme.primary)).id();
    let margin = UiRect::new(Val::Px(1.0), Val::Px(2.0), Val::Px(3.0), Val::Px(4.0));
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3UserAccountsDrawerHeader::new()
            .account_name("Ada Lovelace")
            .account_email("ada@example.com")
            .picture(picture)
            .current_picture_size_dp(56.0)
            .other_pictures(others.clone())
            .other_pictures_size_dp(32.0)
            .details(true)
            .arrow_color(SemanticToken::Primary)
            .decoration(decoration)
            .margin(margin)
            .spawn(parent, theme)
    });
    app.update();

    // Margin (`UserAccountsDrawerHeader.margin`, `:291`).
    assert_eq!(node(&app, header).margin, margin);

    // Decoration: full-bleed absolute first layer behind the content.
    assert!(subtree(&app, header).contains(&decoration));
    let decoration_node = node(&app, decoration);
    assert_eq!(decoration_node.position_type, PositionType::Absolute);
    assert_eq!(decoration_node.width, Val::Percent(100.0));
    assert_eq!(decoration_node.height, Val::Percent(100.0));
    assert_eq!(
        app.world()
            .entity(decoration)
            .get::<ChildOf>()
            .expect("decoration parent")
            .parent(),
        header
    );

    // Current picture at the configured 56 dp square
    // (`currentAccountPictureSize`, `:296` — here 72 -> 56).
    let picture_box = app
        .world()
        .entity(picture)
        .get::<ChildOf>()
        .expect("picture parent")
        .parent();
    let picture_node = node(&app, picture_box);
    assert_eq!(picture_node.width, Val::Px(56.0));
    assert_eq!(picture_node.height, Val::Px(56.0));

    // Other pictures: `otherAccountsPicturesSize` 32 dp boxes
    // (`:297`), at most three mounted (`take(3)`, `:43`).
    for (index, other) in others.iter().enumerate() {
        if index < 3 {
            assert!(
                subtree(&app, header).contains(other),
                "other picture {index} mounted"
            );
            let box_entity = app
                .world()
                .entity(*other)
                .get::<ChildOf>()
                .expect("other picture parent")
                .parent();
            let box_node = node(&app, box_entity);
            assert_eq!(box_node.width, Val::Px(32.0));
            assert_eq!(box_node.height, Val::Px(32.0));
            // The row sits at the end edge (Flutter `PositionedDirectional
            // end: 0`, `:42-44`).
            let row = app
                .world()
                .entity(box_entity)
                .get::<ChildOf>()
                .expect("other box parent")
                .parent();
            assert_eq!(node(&app, row).justify_content, JustifyContent::FlexEnd);
            assert_eq!(node(&app, row).width, Val::Percent(100.0));
        } else {
            assert!(
                !subtree(&app, header).contains(other),
                "a fourth other picture is dropped like Flutter's take(3)"
            );
        }
    }

    let _ = text_entity(&mut app, "Ada Lovelace");
    let _ = text_entity(&mut app, "ada@example.com");

    // Arrow colour token reaches the details glyph (`arrowColor`,
    // `:301`).
    let details_button = subtree(&app, header)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3A11yMeta>()
                .is_some_and(|meta| meta.label.as_deref() == Some("Account details"))
        })
        .expect("details button");
    let glyph = children_of(&app, details_button)[0];
    assert_eq!(
        app.world()
            .entity(glyph)
            .get::<ThemeTextColor>()
            .expect("arrow token")
            .0,
        SemanticToken::Primary
    );
    let glyph_color = app
        .world()
        .entity(glyph)
        .get::<bevy::text::TextColor>()
        .expect("arrow colour")
        .0;
    assert_eq!(glyph_color, scheme.color(SemanticToken::Primary));
}
