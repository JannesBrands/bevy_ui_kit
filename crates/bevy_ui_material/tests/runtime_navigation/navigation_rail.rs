use super::common::{
    activate, children_of, current_theme, settle, spawn_ui, test_app_with_keyboard,
    test_app_with_ui, tick,
};

use super::{
    destinations, indicator_of, items_of, label_node, navigation_items, observe_dismissed,
    observe_selection, scrims, selected_indicator_count,
};

use bevy::app::App;
use bevy::color::Color;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;

use bevy::picking::Pickable;

use bevy::prelude::Node;
use bevy::prelude::Text;

use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, ComputedNode, Display, FlexDirection, PositionType,
    UiGlobalTransform, UiRect, Val,
};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarVariant, Md3NavigationIndicator, Md3NavigationRail,
    Md3NavigationRailIndicator, Md3NavigationRailMode, Md3NavigationScrim, Md3NavigationState,
};

use bevy_ui_material::core::events::DismissReason;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::state_layer::{srgb_blended_color, srgb_matched_color_to};
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};

/// Advances past the 200 ms rail expansion / destination controllers.
fn finish_rail_animation(app: &mut App) {
    for _ in 0..3 {
        tick(app, Duration::from_millis(100));
    }
}

#[test]
fn navigation_rail_selects_and_keeps_the_collapsed_pill_in_sync() {
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(4)).spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(rail)
        .get::<Md3NavigationState>()
        .expect("rail state");
    assert_eq!(state.selected_index, 0);
    assert!(!state.rail_expanded);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .min_width,
        Val::Px(80.0),
        "collapsed rail min width is 80 dp (`NAVIGATION_RAIL_COLLAPSED_WIDTH_DP`)"
    );

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 4);
    // Collapsed rails show the icon pill plus a label that is spawned in the
    // hidden state, so a runtime expand can reveal it without rebuilding the
    // item tree.
    let first_item_children = children_of(&app, items[0].0);
    assert_eq!(first_item_children.len(), 2);
    let collapsed_label = first_item_children[1];
    assert_eq!(
        app.world()
            .entity(collapsed_label)
            .get::<Node>()
            .expect("label node")
            .display,
        Display::None,
        "collapsed rail labels are hidden, not absent"
    );
    let first_pill = indicator_of(&app, items[0].0).expect("collapsed pill");
    assert!(
        app.world()
            .entity(first_pill)
            .get::<Md3NavigationIndicator>()
            .expect("indicator")
            .selected
    );

    let selections = observe_selection(&mut app, rail);
    activate(&mut app, items[2].0);

    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Md3NavigationState>()
            .expect("rail state")
            .selected_index,
        2
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
    assert_eq!(selected_indicator_count(&mut app), 1);
    let second_pill = indicator_of(&app, items[2].0).expect("collapsed pill 2");
    assert!(
        app.world()
            .entity(second_pill)
            .get::<Md3NavigationIndicator>()
            .expect("indicator")
            .selected
    );
    assert!(
        !app.world()
            .entity(first_pill)
            .get::<Md3NavigationIndicator>()
            .expect("indicator")
            .selected
    );

    activate(&mut app, items[2].0);
    assert_eq!(selections.lock().expect("selection log").len(), 1);
}

/// Spawns a collapsed rail in a fixed host with the given main axis and
/// returns `(rail, first destination)`.
fn spawn_rail_in_host(app: &mut App, flex_direction: FlexDirection) -> (Entity, Entity) {
    let theme = current_theme(app);
    let mut ids = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    {
        let mut commands = app.world_mut().commands();
        let host = commands
            .spawn(Node {
                width: Val::Px(176.0),
                height: Val::Px(312.0),
                flex_direction,
                ..Default::default()
            })
            .id();
        commands.entity(host).with_children(|parent| {
            let rail = Md3NavigationRail::new(destinations(3))
                .selected_index(0)
                .spawn(parent, &theme);
            ids.0 = rail;
            ids.1 = Entity::PLACEHOLDER;
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();
    let items = navigation_items(app);
    ids.1 = items[0].0;
    ids
}

fn computed_width(app: &App, entity: Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<ComputedNode>()
        .expect("computed node")
        .size()
        .x
}

fn centre_x(app: &App, entity: Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        .x
}

#[test]
fn rail_fills_a_loose_column_width_and_centres_its_group() {
    // Flutter under loose bounded constraints (the parity harness
    // offers 128 dp): the rail column expands to the maximum width and
    // the `Align(0, groupAlignment)` slot centres the 80 dp destination
    // group in it (`navigation_rail.dart:593-595`).
    let mut app = test_app_with_ui();
    let (rail, first) = spawn_rail_in_host(&mut app, FlexDirection::Column);
    assert!(
        (computed_width(&app, rail) - 176.0).abs() < 0.6,
        "rail takes the loose width, got {}",
        computed_width(&app, rail)
    );
    // Half the 176 dp host width = group centre 88.
    assert!(
        (centre_x(&app, first) - 88.0).abs() < 0.6,
        "destination group centres in the loose width, got {}",
        centre_x(&app, first)
    );
}

#[test]
fn rail_shrink_wraps_in_a_row_layout() {
    // In a normal row the main-axis constraint is unbounded, so the
    // Flutter rail column shrink-wraps to its `minWidth`
    // (`navigation_rail.dart:593-595` under an unbounded cross/main
    // constraint from `Row`): the group stays at the rail's left edge.
    let mut app = test_app_with_ui();
    let (rail, first) = spawn_rail_in_host(&mut app, FlexDirection::Row);
    assert!(
        (computed_width(&app, rail) - 80.0).abs() < 0.6,
        "rail shrink-wraps to minWidth in a row, got {}",
        computed_width(&app, rail)
    );
    // Half the 80 dp rail = centre 40.
    assert!(
        (centre_x(&app, first) - 40.0).abs() < 0.6,
        "destination group stays at the rail width centre, got {}",
        centre_x(&app, first)
    );
}

#[test]
fn rail_hover_overlay_is_primary_over_the_pill_like_flutter() {
    // Flutter rail hover: `primary` at 4 %
    // (`navigation_rail.dart:973-975`) over `secondaryContainer`,
    // painted on the indicator rect.
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();
    let _ = rail;
    let items = navigation_items(&mut app);
    let item = items[0].0;
    let pill = indicator_of(&app, item).expect("selected pill");
    app.world_mut()
        .entity_mut(item)
        .insert(bevy::picking::hover::PickingInteraction::Hovered);
    app.update();
    app.update();

    let backdrop = scheme.secondary_container;
    let foreground = scheme.primary;
    let expected = srgb_matched_color_to(
        foreground,
        backdrop,
        srgb_blended_color(foreground, backdrop, 0.04),
        0.04,
    );
    let overlay = children_of(&app, pill)
        .into_iter()
        .find_map(|child| {
            app.world()
                .entity(child)
                .get::<BackgroundColor>()
                .map(|bg| bg.0)
        })
        .expect("rail pill overlay node");
    assert_eq!(overlay, expected, "rail hover overlay tint");
    assert_eq!(
        app.world()
            .entity(pill)
            .get::<BackgroundColor>()
            .expect("pill background")
            .0,
        backdrop,
        "the pill fill itself stays at the indicator colour"
    );
}

#[test]
fn navigation_rail_rounds_its_background_to_the_host_inner_radius() {
    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let mut rail = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let host = commands
            .spawn((
                Node {
                    width: Val::Px(80.0),
                    height: Val::Px(280.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..Default::default()
                },
                BackgroundColor(Color::WHITE),
            ))
            .id();
        commands.entity(host).with_children(|children| {
            rail = Md3NavigationRail::new(destinations(3)).spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    app.update();

    // Bevy's `Overflow::clip` is rectangular, so a full-size rail would paint
    // its square `surface` over the host's rounded border. Mirroring the host's
    // inner radius (12 - 1 dp border) keeps the frame visible all the way
    // around, which is Flutter's `Clip.antiAlias` behaviour.
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .border_radius,
        BorderRadius::px(11.0, 11.0, 11.0, 11.0),
        "the rail background follows the host's inner corner radius"
    );

    // A rail outside a rounded host keeps square corners.
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(plain)
            .get::<Node>()
            .expect("plain rail node")
            .border_radius,
        BorderRadius::px(0.0, 0.0, 0.0, 0.0)
    );
}

#[test]
fn expanded_rail_reveals_labels_and_its_modal_scrim_dismisses() {
    let mut app = test_app_with_keyboard();

    // Expanded, non-modal: labels appear, no scrim
    // (`destinations.rs:535-555`).
    let expanded = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(expanded)
        .get::<Md3NavigationState>()
        .expect("expanded rail state");
    assert!(state.rail_expanded);
    assert_eq!(
        app.world()
            .entity(expanded)
            .get::<Node>()
            .expect("expanded rail node")
            .min_width,
        Val::Px(256.0),
        "expanded rail min width is 256 dp (`NAVIGATION_RAIL_EXPANDED_WIDTH_DP`)"
    );
    let items = navigation_items(&mut app);
    // Expanded items carry the indicator pill *and* the label
    // (`destinations.rs:1200-1224`).
    assert_eq!(children_of(&app, items[0].0).len(), 2);
    assert!(
        indicator_of(&app, items[0].0).is_none(),
        "the expanded rail uses its own indicator marker, not the collapsed icon pill"
    );
    let expanded_pill = children_of(&app, items[1].0)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<Md3NavigationRailIndicator>()
                .is_some()
        })
        .expect("expanded rail indicator");
    assert!(
        app.world()
            .entity(expanded_pill)
            .get::<Md3NavigationRailIndicator>()
            .expect("rail indicator")
            .selected
    );
    assert_eq!(
        app.world()
            .entity(expanded_pill)
            .get::<BackgroundColor>()
            .expect("expanded pill background")
            .0,
        app.world()
            .resource::<Md3Theme>()
            .color_scheme()
            .secondary_container
    );
    assert!(scrims(&mut app).is_empty());

    // Modal expansion adds exactly one scrim (`destinations.rs:554-556`).
    let modal = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .mode(Md3NavigationRailMode::Modal)
            .spawn(parent, theme)
    });
    app.update();
    let modal_scrims = scrims(&mut app);
    assert_eq!(modal_scrims.len(), 1);
    let scrim = modal_scrims[0];
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Md3NavigationScrim>()
            .expect("scrim")
            .owner,
        modal
    );

    let dismissals = observe_dismissed(&mut app, modal);
    activate(&mut app, scrim);

    let state = *app
        .world()
        .entity(modal)
        .get::<Md3NavigationState>()
        .expect("dismissed rail state");
    assert!(!state.rail_expanded);
    assert!(!state.drawer_open, "the scrim clears both surface flags");
    // The rail and its scrim stay mounted for the whole 200 ms collapse;
    // dismissal only flips the flag (and unpickables the scrim).
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("closing rail node")
            .display,
        Display::Flex,
        "the owner stays mounted while the close animation runs"
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("closing scrim node")
            .display,
        Display::Flex
    );
    finish_rail_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("hidden rail node")
            .display,
        Display::None,
        "the owner hides once the expansion progress reaches zero"
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("hidden scrim node")
            .display,
        Display::None
    );
    assert_eq!(
        app.world().entity(scrim).get::<Pickable>(),
        Some(&Pickable::IGNORE),
        "the dismissed scrim stops receiving pointer input"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );
}

#[test]
fn navigation_rail_runtime_state_replacement_updates_width_visibility_and_scrim() {
    let mut app = test_app_with_keyboard();

    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .min_width,
        Val::Px(80.0)
    );

    app.world_mut()
        .entity_mut(rail)
        .insert(Md3NavigationState::new(0).with_rail_expanded(true));
    // A zero-dt frame freezes the 200 ms controller at its start: the rail
    // has not swapped layout yet (no first-frame jump to the extended row).
    settle(&mut app);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .min_width,
        Val::Px(80.0),
        "the expansion does not snap on a frozen frame"
    );
    finish_rail_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .min_width,
        Val::Px(256.0),
        "rail_expanded resizes the rail at runtime"
    );
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .align_items,
        AlignItems::Center,
        "the root cross axis stays centred expanded (Flutter `Column`, \
         `navigation_rail.dart:559-571`): leading/trailing slots centre \
         in the rail width instead of gluing to the start edge"
    );

    let modal = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .mode(Md3NavigationRailMode::Modal)
            .spawn(parent, theme)
    });
    app.update();
    let modal_scrims = scrims(&mut app);
    assert_eq!(modal_scrims.len(), 1);
    let scrim = modal_scrims[0];

    app.world_mut()
        .entity_mut(modal)
        .insert(Md3NavigationState::new(0).with_rail_expanded(false));
    settle(&mut app);
    // Mid-collapse the modal rail and its scrim remain mounted.
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("collapsing modal rail node")
            .display,
        Display::Flex,
        "a collapsing modal rail stays mounted during the animation"
    );
    finish_rail_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("collapsed modal rail node")
            .min_width,
        Val::Px(80.0)
    );
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("collapsed modal rail node")
            .display,
        Display::None,
        "a collapsed modal rail is no longer an overlay"
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("hidden scrim")
            .display,
        Display::None
    );

    app.world_mut()
        .entity_mut(modal)
        .insert(Md3NavigationState::new(0).with_rail_expanded(true));
    settle(&mut app);
    assert_eq!(
        app.world()
            .entity(modal)
            .get::<Node>()
            .expect("re-expanded modal rail node")
            .display,
        Display::Flex
    );
    assert_eq!(
        app.world()
            .entity(scrim)
            .get::<Node>()
            .expect("re-shown scrim")
            .display,
        Display::Flex
    );
}

#[test]
fn center_aligned_app_bar_pins_trailing_to_the_right_edge() {
    let mut app = test_app_with_keyboard();
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Centered")
            .variant(Md3AppBarVariant::CenterAligned)
            .leading(leading)
            .trailing(trailing)
            .spawn(parent, theme)
    });
    settle(&mut app);

    // WP-5: the root is a column whose toolbar row holds
    // [leading slot, growing in-flow title body, trailing slot].
    let bar_children = children_of(&app, bar);
    assert_eq!(bar_children.len(), 1, "root holds only the toolbar row");
    let row_children = children_of(&app, bar_children[0]);
    assert_eq!(row_children.len(), 3);
    let leading_slot = app
        .world()
        .entity(leading)
        .get::<ChildOf>()
        .expect("leading slot")
        .parent();
    let trailing_slot = app
        .world()
        .entity(trailing)
        .get::<ChildOf>()
        .expect("trailing slot")
        .parent();
    assert_eq!(row_children.first(), Some(&leading_slot));
    assert_eq!(
        row_children.last(),
        Some(&trailing_slot),
        "trailing actions sit in the trailing slot at the row end"
    );
    assert!(
        app.world()
            .entity(row_children[1])
            .get::<Node>()
            .is_some_and(|node| {
                node.flex_grow > 0.0 && node.position_type == PositionType::Relative
            }),
        "the in-flow title body grows between the slots"
    );
}

#[test]
fn rail_runtime_expansion_reveals_spawned_labels_and_back() {
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    settle(&mut app);

    let items = items_of(&app, rail);
    let first = items[0].0;
    let label = children_of(&app, first)
        .into_iter()
        .find(|child| app.world().entity(*child).get::<Text>().is_some())
        .expect("the collapsed rail still spawns its label");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<Node>()
            .expect("label node")
            .display,
        Display::None
    );
    assert_eq!(
        app.world()
            .entity(first)
            .get::<Node>()
            .expect("item node")
            .flex_direction,
        FlexDirection::Column
    );

    app.world_mut()
        .entity_mut(rail)
        .insert(Md3NavigationState::new(0).with_rail_expanded(true));
    finish_rail_animation(&mut app);

    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("expanded rail node")
            .min_width,
        Val::Px(256.0)
    );
    let item_node = app
        .world()
        .entity(first)
        .get::<Node>()
        .expect("expanded item node");
    assert_eq!(item_node.flex_direction, FlexDirection::Row);
    assert_eq!(item_node.width, Val::Percent(100.0));
    assert_eq!(
        app.world()
            .entity(label)
            .get::<Node>()
            .expect("revealed label node")
            .display,
        Display::Flex,
        "expanding at runtime reveals the label spawned at build time"
    );

    app.world_mut()
        .entity_mut(rail)
        .insert(Md3NavigationState::new(0).with_rail_expanded(false));
    finish_rail_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("collapsed rail node")
            .min_width,
        Val::Px(80.0)
    );
    assert_eq!(
        app.world()
            .entity(label)
            .get::<Node>()
            .expect("hidden label node")
            .display,
        Display::None
    );
}

#[test]
fn expanded_rail_fades_labels_in_with_the_width_animation() {
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    let items = items_of(&app, rail);
    let label = label_node(&app, items[0].0).expect("rail label");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<Node>()
            .expect("collapsed rail label")
            .display,
        Display::None
    );

    app.world_mut()
        .entity_mut(rail)
        .insert(Md3NavigationState::new(0).with_rail_expanded(true));
    // The extended transition is 200 ms (`kThemeAnimationDuration`) sampled
    // through `Curves.easeInOut`; the label fade is `Interval(0.0, 0.25)` on
    // that *curved* value (`navigation_rail.dart:762-772`). At 20 ms the raw
    // progress is 0.1, `easeInOut(0.1) ≈ 0.0197`, so the fade is only
    // ≈0.079 — not 40 % of the raw progress.
    tick(&mut app, Duration::from_millis(20));
    assert_eq!(
        app.world()
            .entity(label)
            .get::<Node>()
            .expect("revealed rail label")
            .display,
        Display::Flex
    );
    let alpha = app
        .world()
        .entity(label)
        .get::<ThemeColorAlpha>()
        .expect("rail label fade")
        .get();
    assert!(
        (alpha - 0.0789).abs() < 0.01,
        "the label fades over the first quarter of the curved value, got {alpha}"
    );
    let rail_width = app
        .world()
        .entity(rail)
        .get::<Node>()
        .expect("expanding rail node")
        .min_width;
    let Val::Px(width_dp) = rail_width else {
        panic!("rail min width is in pixels");
    };
    // 80 + (256 − 80)·easeInOut(0.1) ≈ 83.5 dp.
    assert!(
        (width_dp - 83.5).abs() < 0.5,
        "the rail min width follows Curves.easeInOut, got {width_dp}"
    );

    tick(&mut app, Duration::from_millis(100));
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (app.world()
            .entity(label)
            .get::<ThemeColorAlpha>()
            .expect("rail label fade")
            .get()
            - 1.0)
            .abs()
            < f32::EPSILON
    );
}

#[test]
fn navigation_rail_label_type_and_indicator_toggle_follow_flutter() {
    use bevy_ui_material::components::navigation::Md3NavigationRailLabelType;

    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .selected_index(1)
            .label_type(Md3NavigationRailLabelType::Selected)
            .use_indicator(false)
            .min_width(96.0)
            .min_extended_width(280.0)
            .background(SemanticToken::SurfaceContainerHigh)
            .elevation(ElevationLevel::Level2)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("rail node")
            .min_width,
        Val::Px(96.0)
    );
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<ThemeBackgroundColor>()
            .expect("rail background token")
            .0,
        SemanticToken::SurfaceContainerHigh
    );
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<ThemeElevation>()
            .expect("rail elevation")
            .level,
        ElevationLevel::Level2
    );
    // `NavigationRail.useIndicator: false` suppresses the active pill.
    assert_eq!(selected_indicator_count(&mut app), 0);

    let items = items_of(&app, rail);
    let display = |app: &App, item: Entity| {
        app.world()
            .entity(label_node(app, item).expect("rail label"))
            .get::<Node>()
            .expect("label node")
            .display
    };
    // `NavigationRailLabelType.selected` shows only the active label.
    assert_eq!(display(&app, items[0].0), Display::None);
    assert_eq!(display(&app, items[1].0), Display::Flex);
    assert_eq!(display(&app, items[2].0), Display::None);

    // Runtime expansion uses the overridden extended width.
    app.world_mut()
        .entity_mut(rail)
        .get_mut::<Md3NavigationState>()
        .expect("rail state")
        .set_rail_expanded(true);
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Node>()
            .expect("expanded rail node")
            .min_width,
        Val::Px(280.0)
    );
    assert_eq!(display(&app, items[0].0), Display::Flex);

    let colored = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .indicator(SemanticToken::TertiaryContainer)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let colored_items = items_of(&app, colored);
    let pill = indicator_of(&app, colored_items[0].0).expect("rail indicator");
    assert_eq!(
        app.world()
            .entity(pill)
            .get::<BackgroundColor>()
            .expect("rail indicator fill")
            .0,
        scheme.tertiary_container
    );
    assert_eq!(
        app.world()
            .entity(pill)
            .get::<ThemeBackgroundColor>()
            .expect("rail indicator token")
            .0,
        SemanticToken::TertiaryContainer
    );
}

#[test]
fn rail_destination_controllers_fade_labels_and_pill_over_200ms() {
    use bevy_ui_material::components::navigation::Md3NavigationRailLabelType;

    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .label_type(Md3NavigationRailLabelType::Selected)
            .spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, rail);
    let label_alpha = |app: &App, item: Entity| {
        app.world()
            .entity(label_node(app, item).expect("rail label"))
            .get::<ThemeColorAlpha>()
            .map_or(1.0, |alpha| alpha.get())
    };
    let label_display = |app: &App, item: Entity| {
        app.world()
            .entity(label_node(app, item).expect("rail label"))
            .get::<Node>()
            .expect("label node")
            .display
    };

    activate(&mut app, items[1].0);
    // Both labels are laid out while their controllers cross.
    assert_eq!(label_display(&app, items[0].0), Display::Flex);
    assert_eq!(label_display(&app, items[1].0), Display::Flex);

    // Half-way through the 200 ms controllers: the incoming label is at
    // Interval(0.25, 0.75) midpoint (0.5); the outgoing label has already
    // faded out over Interval(0.75, 1.0) of its reverse.
    tick(&mut app, Duration::from_millis(100));
    assert!(
        label_alpha(&app, items[1].0) > 0.25 && label_alpha(&app, items[1].0) < 0.75,
        "incoming rail label is mid-fade over its interval, got {}",
        label_alpha(&app, items[1].0)
    );
    assert!(
        label_alpha(&app, items[0].0).abs() < 0.02,
        "outgoing rail label fades out first"
    );
    let pill = indicator_of(&app, items[1].0).expect("incoming rail pill");
    let Val::Px(pill_width) = app
        .world()
        .entity(pill)
        .get::<Node>()
        .expect("pill node")
        .width
    else {
        panic!("pill width in pixels");
    };
    assert!(
        pill_width > 50.0 && pill_width < 56.0,
        "the rail pill scales with its 200 ms controller, got {pill_width}"
    );

    finish_rail_animation(&mut app);
    assert_eq!(label_display(&app, items[0].0), Display::None);
    assert_eq!(label_display(&app, items[1].0), Display::Flex);
    assert_eq!(label_alpha(&app, items[1].0), 1.0);
}

/// Smoke: `md_navigation_rail` spawns the rail root state and its items.
#[test]
fn md_navigation_rail_wrapper_spawns_root_state() {
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        bevy_ui_material::components::navigation::md_navigation_rail(parent, theme, destinations(3))
    });
    app.update();
    let state = *app
        .world()
        .entity(rail)
        .get::<Md3NavigationState>()
        .expect("md_navigation_rail root state");
    assert_eq!(state.selected_index, 0);
    let items = items_of(&app, rail);
    assert_eq!(items.len(), 3);
}
