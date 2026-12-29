use super::common::shared::effective_extent;
use super::common::{
    children_of, current_theme, node, spawn_parent, spawn_tree_with_theme, test_app,
};

use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy::ui::Val;

use bevy::ui_widgets::{Button, Checkbox, RadioButton};

use bevy_ui_material::components::actions::{
    Md3ButtonSize, Md3CommonButton, Md3ExtendedFab, Md3ExtendedFabSize, Md3Fab, Md3FabSize,
    Md3IconButton, Md3IconButtonWidth,
};

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationDrawer, Md3NavigationItem,
    Md3NavigationRail, Md3Tabs, NAVIGATION_BAR_HEIGHT_DP, NAVIGATION_DRAWER_WIDTH_DP,
    NAVIGATION_ITEM_HEIGHT_DP, NAVIGATION_RAIL_COLLAPSED_WIDTH_DP,
    NAVIGATION_RAIL_DESTINATION_HEIGHT_DP, NAVIGATION_RAIL_EXPANDED_WIDTH_DP, TAB_MIN_WIDTH_DP,
    TABS_HEIGHT_DP,
};

use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3Chip, Md3ChipKind, Md3RadioButton, Md3Switch, SELECTION_TOUCH_TARGET_DP,
};
use bevy_ui_material::core::a11y::{MIN_TOUCH_TARGET_DP, enforce_min_touch_target};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::layout::Md3LayoutSpec;

/// Asserts that a common button paints at `painted_height` while its
/// pickable root reserves the 48 dp tap-target footprint (md-buttons
/// WP-2: outer footprint node plus centred painted surface).
///
/// Flutter paints the `Material` at the `minimumSize` height and pads the
/// tap target outside it (`button_style_button.dart` › `_InputPadding`):
/// the painted surface's `min_height` equals the painted tier height,
/// carries no margin, and the outer root's floored border box reaches
/// the minimum target with the painted surface centred inside it.
fn assert_painted_height_with_tap_target_footprint(app: &App, entity: Entity, painted_height: f32) {
    // `node` resolves through `Md3ActionPaintedSurface` to the painted
    // inner surface (the historical painted geometry).
    let painted = node(app, entity);
    assert_eq!(
        painted.min_height,
        Val::Px(painted_height),
        "entity {entity:?} painted min_height must equal the painted height"
    );
    assert_eq!(
        painted.margin,
        bevy::ui::UiRect::ZERO,
        "entity {entity:?} painted surface must not reserve tap-target margin"
    );
    let outer = app
        .world()
        .entity(entity)
        .get::<bevy::prelude::Node>()
        .expect("action root node");
    let footprint = effective_extent(outer.height, outer.min_height);
    assert!(
        footprint >= MIN_TOUCH_TARGET_DP,
        "entity {entity:?} tap-target footprint {footprint} is below {MIN_TOUCH_TARGET_DP}"
    );
}

/// Asserts that an entity satisfies the MD3 minimum touch target.
///
/// The footprint is the root node's own extent (for action widgets the
/// outer tap-target footprint node, md-buttons WP-2) plus positive
/// tap-target margins (negative segment margins do not shrink it below
/// the painted extent). Non-action widgets carry no painted redirect,
/// so their root node is the painted node itself.
fn assert_min_target(app: &App, entity: Entity, minimum: f32) {
    let node = app
        .world()
        .entity(entity)
        .get::<bevy::prelude::Node>()
        .expect("entity node");
    let px = |value: Val| match value {
        Val::Px(px) => px.max(0.0),
        _ => 0.0,
    };
    let width =
        effective_extent(node.width, node.min_width) + px(node.margin.left) + px(node.margin.right);
    let height = effective_extent(node.height, node.min_height)
        + px(node.margin.top)
        + px(node.margin.bottom);
    assert!(
        width >= minimum && height >= minimum,
        "entity {entity:?} hit target {width}x{height} is below {minimum}"
    );
}

/// Builds a stable destination list for navigation widgets.
fn navigation_destinations(count: usize) -> Vec<Md3NavigationDestination> {
    let icons = [Md3IconId::Home, Md3IconId::Settings, Md3IconId::Star];
    (0..count)
        .map(|index| {
            Md3NavigationDestination::new(
                index as u32,
                format!("Destination {index}"),
                icons[index % icons.len()].clone(),
            )
        })
        .collect()
}

#[test]
fn buttons_icon_buttons_and_fabs_meet_the_48dp_touch_target() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let sizes = [
        Md3ButtonSize::Xs,
        Md3ButtonSize::Small,
        Md3ButtonSize::Medium,
    ];
    let mut buttons = Vec::new();
    for size in sizes {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("Action")
                .size(size)
                .spawn(&mut commands, parent, &theme)
        };
        buttons.push((entity, size));
    }

    let icon_default = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Settings).spawn(&mut commands, parent, &theme)
    };
    let icon_narrow = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .width(Md3IconButtonWidth::Narrow)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Standard)
            .spawn(&mut commands, parent, &theme)
    };
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create")
            .size(Md3ExtendedFabSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for (entity, size) in buttons {
        // Painted height is the tier's Flutter `minimumSize` height token;
        // the 48 dp minimum is the tap-target footprint around it.
        assert_painted_height_with_tap_target_footprint(&app, entity, size.height_dp());
        let node = node(&app, entity);
        assert_eq!(node.height, Val::Auto, "{size:?} auto height");
        assert_eq!(
            node.min_height,
            Val::Px(size.height_dp()),
            "{size:?} painted height floor"
        );
        // The gallery reference (`actions.dart` `_ActionSize.minWidth`, which
        // mirrors the crate) keeps Flutter's 64 dp minimum width for the
        // baseline tier and sizes every expressive tier down to the 48 dp
        // touch target.
        let expected_min_width = if size == Md3ButtonSize::Baseline {
            64.0
        } else {
            MIN_TOUCH_TARGET_DP
        };
        assert_eq!(
            node.min_width,
            Val::Px(expected_min_width),
            "{size:?} ButtonStyle minimum width"
        );
    }

    for (icon, painted_width) in [(icon_default, 40.0), (icon_narrow, 32.0)] {
        assert_min_target(&app, icon, MIN_TOUCH_TARGET_DP);
        assert_eq!(node(&app, icon).width, Val::Px(painted_width));
    }

    let fab_node = node(&app, fab);
    assert_eq!(fab_node.width, Val::Px(Md3FabSize::Standard.diameter_dp()));
    assert_eq!(fab_node.height, Val::Px(Md3FabSize::Standard.diameter_dp()));
    assert_min_target(&app, fab, MIN_TOUCH_TARGET_DP);

    assert_min_target(&app, extended, MIN_TOUCH_TARGET_DP);
    let extended_node = node(&app, extended);
    assert_eq!(
        extended_node.height,
        Val::Px(Md3ExtendedFabSize::Small.height_dp())
    );
    assert_eq!(
        effective_extent(extended_node.width, extended_node.min_width),
        Md3ExtendedFabSize::Small.height_dp()
    );
}

#[test]
fn selection_controls_cover_the_target_and_keep_compact_rows_compact() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .label("Four-wheel drive")
            .spawn(&mut commands, parent, &theme)
    };
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .label("Option A")
            .spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .label("Headlights")
            .spawn(&mut commands, parent, &theme)
    };
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Winter wheat", Md3ChipKind::Filter)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for control in [checkbox, radio] {
        assert_min_target(&app, control, SELECTION_TOUCH_TARGET_DP);
        let node = node(&app, control);
        assert_eq!(node.width, Val::Px(SELECTION_TOUCH_TARGET_DP));
        assert_eq!(node.height, Val::Px(SELECTION_TOUCH_TARGET_DP));
    }
    assert!(app.world().get::<Checkbox>(checkbox).is_some());
    assert!(app.world().get::<RadioButton>(radio).is_some());

    // The switch root is Flutter's padded tap-target box: 60 dp wide
    // (52 dp track + 4 dp horizontal padding per side, WP-3/S1) by the
    // 48 dp minimum touch target, with the 32 dp track centred inside
    // (`switch.dart:582-595` `_getSwitchSize` padded branch).
    // The chip keeps its compact 32 dp minimum height.
    assert_min_target(&app, switch, SELECTION_TOUCH_TARGET_DP);
    let switch_node = node(&app, switch);
    assert_eq!(switch_node.width, Val::Px(60.0));
    assert_eq!(switch_node.height, Val::Px(SELECTION_TOUCH_TARGET_DP));
    assert!(app.world().get::<Checkbox>(switch).is_some());

    // The chip root is the 48 dp tap target; its paint child is the
    // visual chip surface (38 dp painted height at standard density).
    let chip_node = node(&app, chip);
    assert_eq!(chip_node.min_height, Val::Px(48.0));
    let paint = children_of(&app, chip)[0];
    assert_eq!(node(&app, paint).min_height, Val::Px(38.0));
    assert!(app.world().get::<Button>(chip).is_some());

    let mut spec = Md3LayoutSpec::default()
        .with_width(bevy_ui_material::core::layout::Md3SizeMode::Fixed(32.0))
        .with_height(bevy_ui_material::core::layout::Md3SizeMode::Fixed(32.0));
    assert!(enforce_min_touch_target(&mut spec));
    assert_eq!(spec.min_width, Some(MIN_TOUCH_TARGET_DP));
    assert_eq!(spec.min_height, Some(MIN_TOUCH_TARGET_DP));
    assert_eq!(
        spec.width,
        bevy_ui_material::core::layout::Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP)
    );
    assert_eq!(
        spec.height,
        bevy_ui_material::core::layout::Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP)
    );
}

/// Collects every `Md3NavigationItem` below `owner` by subtree
/// walk (md-nav WP-26-6/NAV-01: non-scrollable rail destinations
/// nest below the alignment wrapper, whose spacers are the only
/// other descendants of the group).
fn navigation_item_descendants(app: &App, owner: Entity) -> Vec<Entity> {
    let mut items = Vec::new();
    let mut stack = children_of(app, owner);
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .entity(entity)
            .get::<Md3NavigationItem>()
            .is_some()
        {
            items.push(entity);
        }
        stack.extend(children_of(app, entity));
    }
    items
}

#[test]
fn navigation_destinations_and_tabs_keep_the_minimum_target() {
    let mut app = test_app();
    let mut bar = Entity::PLACEHOLDER;
    let mut collapsed_rail = Entity::PLACEHOLDER;
    let mut expanded_rail = Entity::PLACEHOLDER;
    let mut drawer = Entity::PLACEHOLDER;
    let mut tabs = Entity::PLACEHOLDER;

    spawn_tree_with_theme(&mut app, |parent, theme| {
        bar = Md3NavigationBar::new(navigation_destinations(4)).spawn(parent, theme);
        collapsed_rail = Md3NavigationRail::new(navigation_destinations(4)).spawn(parent, theme);
        expanded_rail = Md3NavigationRail::new(navigation_destinations(4))
            .expanded(true)
            .spawn(parent, theme);
        drawer = Md3NavigationDrawer::new(navigation_destinations(4)).spawn(parent, theme);
        tabs = Md3Tabs::new(["Documents", "Devices", "Log"]).spawn(parent, theme);
    });

    let bar_node = node(&app, bar);
    assert_eq!(bar_node.height, Val::Px(NAVIGATION_BAR_HEIGHT_DP));
    assert_eq!(bar_node.min_height, Val::Px(NAVIGATION_BAR_HEIGHT_DP));
    assert_eq!(bar_node.width, Val::Percent(100.0));
    let bar_items = children_of(&app, bar);
    assert_eq!(bar_items.len(), 4);
    for item in bar_items {
        let item_node = node(&app, item);
        assert_eq!(item_node.min_height, Val::Px(72.0));
        assert_eq!(item_node.flex_grow, 1.0);
    }

    assert_eq!(
        node(&app, collapsed_rail).min_width,
        Val::Px(NAVIGATION_RAIL_COLLAPSED_WIDTH_DP)
    );
    let collapsed_items = navigation_item_descendants(&app, collapsed_rail);
    assert_eq!(collapsed_items.len(), 4, "every rail destination is nested");
    for item in collapsed_items {
        let item_node = node(&app, item);
        // Flutter `_RailDestination` (labelType none,
        // `navigation_rail.dart:740-768`): the destination spans the
        // full 80 dp `minWidth` and pitches 44 dp (6 + 32 + 6). The
        // 44 dp height is below the 48 dp guideline, but it is
        // Flutter's actual destination box — the destinations tile the
        // rail column, so the guideline floor cannot apply per item
        // without breaking the pitch.
        assert_eq!(item_node.width, Val::Px(NAVIGATION_RAIL_COLLAPSED_WIDTH_DP));
        assert_eq!(
            item_node.min_height,
            Val::Px(NAVIGATION_RAIL_DESTINATION_HEIGHT_DP)
        );
    }

    assert_eq!(
        node(&app, expanded_rail).min_width,
        Val::Px(NAVIGATION_RAIL_EXPANDED_WIDTH_DP)
    );
    const { assert!(NAVIGATION_RAIL_EXPANDED_WIDTH_DP >= MIN_TOUCH_TARGET_DP) };
    let expanded_items = navigation_item_descendants(&app, expanded_rail);
    assert_eq!(expanded_items.len(), 4, "every rail destination is nested");
    for item in expanded_items {
        let item_node = node(&app, item);
        assert_eq!(item_node.width, Val::Percent(100.0));
        // Extended destinations keep the 44 dp icon part height
        // (`navigation_rail.dart:749-820`).
        assert_eq!(
            item_node.min_height,
            Val::Px(NAVIGATION_RAIL_DESTINATION_HEIGHT_DP)
        );
    }

    assert_eq!(
        node(&app, drawer).width,
        Val::Px(NAVIGATION_DRAWER_WIDTH_DP)
    );
    const { assert!(NAVIGATION_DRAWER_WIDTH_DP >= MIN_TOUCH_TARGET_DP) };
    // Md-nav WP-3 (NAV-06): drawer destinations nest below the scroll
    // wrapper, so collect them by subtree walk instead of direct
    // children (the wrapper itself is the only direct child).
    let mut drawer_items = Vec::new();
    let mut stack = children_of(&app, drawer);
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .entity(entity)
            .get::<Md3NavigationItem>()
            .is_some()
        {
            drawer_items.push(entity);
        }
        stack.extend(children_of(&app, entity));
    }
    assert_eq!(drawer_items.len(), 4, "every drawer destination is nested");
    for item in drawer_items {
        let item_node = node(&app, item);
        assert_eq!(item_node.width, Val::Percent(100.0));
        assert_eq!(item_node.min_height, Val::Px(NAVIGATION_ITEM_HEIGHT_DP));
    }

    let tabs_node = node(&app, tabs);
    // Strip height = 46 dp tab content + raw indicator weight 2 (Flutter
    // `TabBar.preferredSize`); the painted 3 dp bar is not added again.
    assert_eq!(tabs_node.height, Val::Px(TABS_HEIGHT_DP));
    let tab_items: Vec<_> = children_of(&app, tabs)
        .into_iter()
        .filter(|child| {
            app.world()
                .entity(*child)
                .get::<bevy_ui_material::components::navigation::Md3TabItem>()
                .is_some()
        })
        .collect();
    assert_eq!(tab_items.len(), 3);
    for tab in tab_items {
        let tab_node = node(&app, tab);
        // Fixed tabs are Flutter `Expanded` slots with no minimum width
        // (`material/tabs.dart:2109-2111`); the 90 dp figure is only the
        // unmeasured-layout fallback now (md-nav WP-12, re-audit NAV-08).
        assert_eq!(tab_node.min_width, Val::Px(0.0));
        assert_eq!(tab_node.height, Val::Percent(100.0));
        const { assert!(TAB_MIN_WIDTH_DP >= MIN_TOUCH_TARGET_DP) };
        const { assert!(TABS_HEIGHT_DP >= MIN_TOUCH_TARGET_DP) };
    }
}
