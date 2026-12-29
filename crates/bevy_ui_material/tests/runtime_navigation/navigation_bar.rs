use super::common::{
    activate, assert_close, children_of, click_pointer, current_theme, settle, spawn_ui,
    test_app_with_keyboard, test_app_with_ui, tick,
};

use super::{
    destinations, indicator_of, items_of, label_node, navigation_items, observe_selection,
    selected_indicator_count, subtree,
};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use std::time::Duration;

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Text;
use bevy::prelude::{MinimalPlugins, Node};
use bevy::text::TextColor;

use bevy::ui::{BackgroundColor, BoxShadow, Display, InteractionDisabled, UiTransform, Val};

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationDrawer, Md3NavigationIcon,
    Md3NavigationLabelBehavior, Md3NavigationPlugin, Md3NavigationRail, Md3NavigationState,
};
use bevy_ui_material::{Md3A11yPlugin, Md3CorePlugin, Md3Plugin, SemanticToken};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::foundations::elevation::ThemeElevation;
use bevy_ui_material::foundations::state_layer::{
    disabled_color_for, srgb_blended_color, srgb_matched_color_to,
};

use bevy_ui_material::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor,
};

use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
/// Advances past the 500 ms navigation-bar selection controller.
fn finish_navigation_bar_selection(app: &mut App) {
    for _ in 0..5 {
        tick(app, Duration::from_millis(100));
    }
}

#[test]
fn navigation_bar_activate_selects_emits_and_moves_the_indicator() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Material: three to five destinations; exactly one active destination
    // (`NAVIGATION_BAR_MIN_DESTINATIONS..=NAVIGATION_BAR_MAX_DESTINATIONS`,
    // `destinations.rs:42-46`).
    assert!(Md3NavigationBar::<()>::supports_count(3));
    assert!(Md3NavigationBar::<()>::supports_count(5));
    assert!(!Md3NavigationBar::<()>::supports_count(2));
    assert!(!Md3NavigationBar::<()>::supports_count(6));

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(4))
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3NavigationState>()
        .expect("navigation state");
    assert_eq!(state.selected_index, 1);
    assert_eq!(children_of(&app, bar).len(), 4);
    assert_eq!(selected_indicator_count(&mut app), 1);

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 4);
    assert!(
        app.world()
            .entity(items[1].0)
            .get::<Md3Selected>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(items[0].0)
            .get::<Md3Selected>()
            .is_none()
    );

    let item_one_indicator = indicator_of(&app, items[1].0).expect("pill for item 1");
    assert_eq!(
        app.world()
            .entity(item_one_indicator)
            .get::<BackgroundColor>()
            .expect("pill background")
            .0,
        scheme.secondary_container,
        "selected pill uses secondaryContainer (`destinations.rs:1170-1192`)"
    );
    assert_eq!(
        app.world()
            .entity(item_one_indicator)
            .get::<ThemeBackgroundColor>()
            .expect("pill token")
            .0,
        SemanticToken::SecondaryContainer
    );

    let selections = observe_selection(&mut app, bar);

    // Activate is the crate's click contract: `on_navigation_item_activated`
    // updates the owner, repaints every sibling, and emits from the owner
    // (`destinations.rs:1614-1650`).
    activate(&mut app, items[2].0);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        2
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
    assert!(
        app.world()
            .entity(items[2].0)
            .get::<Md3Selected>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(items[1].0)
            .get::<Md3Selected>()
            .is_none()
    );
    assert_eq!(selected_indicator_count(&mut app), 1);

    let item_two_indicator = indicator_of(&app, items[2].0).expect("pill for item 2");
    // The selection flag flips immediately, but the pill paint follows the
    // 500 ms controller + 100 ms fade from its current value: at the frozen
    // first frame the incoming pill is still transparent and the outgoing
    // one has not faded yet.
    assert_eq!(
        app.world()
            .entity(item_two_indicator)
            .get::<BackgroundColor>()
            .expect("new pill background")
            .0,
        Color::NONE,
        "the incoming pill starts faded out (`navigation_bar.dart:863-880`)"
    );
    assert_eq!(
        app.world()
            .entity(item_one_indicator)
            .get::<BackgroundColor>()
            .expect("old pill background")
            .0,
        scheme.secondary_container,
        "the outgoing pill reverses from its current value"
    );
    finish_navigation_bar_selection(&mut app);
    assert_eq!(
        app.world()
            .entity(item_two_indicator)
            .get::<BackgroundColor>()
            .expect("settled pill background")
            .0,
        scheme.secondary_container,
        "the settled pill reaches full secondaryContainer"
    );
    assert_eq!(
        app.world()
            .entity(item_one_indicator)
            .get::<BackgroundColor>()
            .expect("cleared pill background")
            .0,
        Color::NONE,
        "the previous indicator is cleared once its reverse completes"
    );

    activate(&mut app, items[3].0);
    assert_eq!(*selections.lock().expect("selection log"), vec![2, 3]);

    // Re-activating the active destination is a no-op: `select` returns false
    // before the event is queued (`destinations.rs:159-165`, `:1633-1635`).
    activate(&mut app, items[3].0);
    assert_eq!(selections.lock().expect("selection log").len(), 2);

    // Selection is ECS state, not a transient frame value: it stays stable over
    // arbitrary idle updates and never emits idle events.
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("stable navigation state")
            .selected_index,
        3
    );
    assert_eq!(selections.lock().expect("selection log").len(), 2);
    assert_eq!(selected_indicator_count(&mut app), 1);
}

#[test]
fn disabled_navigation_destination_blocks_pointer_and_direct_activate() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(4)).spawn(parent, theme)
    });
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    let items = items_of(&app, bar);
    let target = items[3].0;
    // The crate has no `disabled` flag on `Md3NavigationDestination`; the
    // supported markers are Bevy's `InteractionDisabled` on the item button
    // (`bevy_ui_widgets-0.20.1/src/button.rs:60-113`) and the crate's
    // `Md3Disabled`. Both are enforced by the selection observer.
    app.world_mut()
        .entity_mut(target)
        .insert((InteractionDisabled, Md3Disabled));
    app.update();

    let selections = observe_selection(&mut app, bar);
    click_pointer(&mut app, target);

    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        0,
        "a disabled destination must ignore the pointer path"
    );
    assert!(selections.lock().expect("selection log").is_empty());
    assert!(app.world().entity(target).get::<Md3Disabled>().is_some());

    // A semantic `Activate` (accessibility click, keyboard activation, or a
    // direct trigger) must hit the same gate: the pointer-only
    // `bevy_ui_widgets` contract is not enough.
    activate(&mut app, target);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        0,
        "a disabled destination must ignore a direct Activate"
    );
    assert!(selections.lock().expect("selection log").is_empty());

    // Once the disabled markers are gone the same item selects normally.
    app.world_mut()
        .entity_mut(target)
        .remove::<(InteractionDisabled, Md3Disabled)>();
    app.update();
    activate(&mut app, target);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        3
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![3]);

    // Rail and drawer use the same `on_navigation_item_activated` observer and
    // the same disabled gate.
    for owner in [rail, drawer] {
        let owner_items = items_of(&app, owner);
        let disabled_item = owner_items[1].0;
        app.world_mut()
            .entity_mut(disabled_item)
            .insert(InteractionDisabled);
        app.update();
        let owner_selections = observe_selection(&mut app, owner);
        click_pointer(&mut app, disabled_item);
        activate(&mut app, disabled_item);
        assert_eq!(
            app.world()
                .entity(owner)
                .get::<Md3NavigationState>()
                .expect("owner state")
                .selected_index,
            0,
            "disabled activation must not select"
        );
        assert!(
            owner_selections.lock().expect("selection log").is_empty(),
            "no selection event for a disabled activation"
        );
    }
}

#[test]
fn navigation_item_hover_paints_the_state_layer_and_disabled_suppresses_it() {
    let mut app = test_app_with_keyboard();
    let _bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(4)).spawn(parent, theme)
    });
    app.update();
    let items = navigation_items(&mut app);
    let item = items[0].0;

    let background_before = app
        .world()
        .entity(item)
        .get::<BackgroundColor>()
        .expect("item background")
        .0;
    assert_eq!(background_before, Color::NONE);

    // `sync_bevy_ui_interaction_system` creates `Md3InteractionState` on demand
    // and unions `PickingInteraction` into hover/press
    // (`src/backend/bevy_ui/sync.rs:126-164`).
    app.world_mut()
        .entity_mut(item)
        .insert(PickingInteraction::Hovered);
    app.update();
    let hovered = *app
        .world()
        .entity(item)
        .get::<Md3InteractionState>()
        .expect("interaction state");
    assert!(hovered.hovered);
    assert!(!hovered.pressed);

    // WP-3 (N-21): the hover layer paints the indicator pill's overlay
    // node, not the whole item (Flutter restricts the highlight to the
    // indicator rect, `navigation_bar.dart:638-645`). The bar hover is
    // `ThemeData.hoverColor` — black at 4 % in light
    // (`theme_data.dart:562`) — over `secondaryContainer`.
    let pill = indicator_of(&app, item).expect("hovered item pill");
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let hovered_background = app
        .world()
        .entity(pill)
        .get::<BackgroundColor>()
        .expect("hovered pill background")
        .0;
    assert_eq!(
        hovered_background, scheme.secondary_container,
        "the pill fill stays at the indicator colour under the overlay"
    );
    let backdrop = scheme.secondary_container;
    let expected = srgb_matched_color_to(
        Color::BLACK,
        backdrop,
        srgb_blended_color(Color::BLACK, backdrop, 0.04),
        0.04,
    );
    let overlay_background = children_of(&app, pill)
        .into_iter()
        .find_map(|child| {
            app.world()
                .entity(child)
                .get::<BackgroundColor>()
                .map(|bg| bg.0)
        })
        .expect("hovered pill overlay node");
    assert_eq!(
        overlay_background, expected,
        "hover overlay lands on Flutter's sRGB blend over the pill"
    );
    assert_eq!(
        app.world()
            .entity(item)
            .get::<BackgroundColor>()
            .expect("hovered item background")
            .0,
        Color::NONE,
        "the item surface itself stays unpainted"
    );

    app.world_mut()
        .entity_mut(item)
        .insert(PickingInteraction::None);
    app.update();
    assert_eq!(
        app.world()
            .entity(item)
            .get::<BackgroundColor>()
            .expect("restored background")
            .0,
        Color::NONE,
        "leaving the item clears the state layer again"
    );
    assert_eq!(
        app.world()
            .entity(pill)
            .get::<BackgroundColor>()
            .expect("restored pill background")
            .0,
        scheme.secondary_container,
        "leaving restores the settled pill colour"
    );

    // A disabled item suppresses both the interaction state and the repaint
    // (`sync.rs:144-149`).
    let disabled = items[1].0;
    let disabled_before = app
        .world()
        .entity(disabled)
        .get::<BackgroundColor>()
        .expect("disabled background")
        .0;
    app.world_mut()
        .entity_mut(disabled)
        .insert((InteractionDisabled, PickingInteraction::Hovered));
    app.update();
    let disabled_state = *app
        .world()
        .entity(disabled)
        .get::<Md3InteractionState>()
        .expect("disabled interaction state");
    assert!(!disabled_state.hovered);
    assert_eq!(
        app.world()
            .entity(disabled)
            .get::<BackgroundColor>()
            .expect("disabled background")
            .0,
        disabled_before
    );
}

#[test]
fn navigation_bar_uses_tonal_surface_without_a_drop_shadow() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    settle(&mut app);

    // M3 NavigationBar uses elevation 3 only for the tonal `surfaceContainer`
    // role and keeps `shadowColor: transparent`
    // (`navigation_bar_defaults_m3.g.dart:14-29`).
    assert!(
        app.world().entity(bar).get::<ThemeElevation>().is_none(),
        "the bar must not carry a shadow elevation"
    );
    let shadow_is_empty = app
        .world()
        .entity(bar)
        .get::<BoxShadow>()
        .is_none_or(|shadow| shadow.0.is_empty());
    assert!(shadow_is_empty, "the navigation bar paints no BoxShadow");
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .expect("tonal token")
            .0,
        SemanticToken::SurfaceContainer,
        "the tonal fill stays on surfaceContainer"
    );
}

#[test]
fn disabled_navigation_destination_builder_blocks_and_dims() {
    let mut app = test_app_with_keyboard();
    let destinations = vec![
        Md3NavigationDestination::new(0, "Start", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Disabled", Md3IconId::Star).disabled(true),
        Md3NavigationDestination::new(2, "End", Md3IconId::Settings),
    ];
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations).spawn(parent, theme)
    });
    settle(&mut app);

    let items = items_of(&app, bar);
    let disabled = items[1].0;
    assert_eq!(items.len(), 3);
    assert!(app.world().entity(disabled).get::<Md3Disabled>().is_some());
    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );

    let disabled_label = children_of(&app, disabled)
        .into_iter()
        .find(|child| app.world().entity(*child).get::<Text>().is_some())
        .expect("disabled destination label");
    // WP-29-1 (NAV-12): disabled labels bind the disabled role with an
    // alpha multiplier instead of freezing a static colour, so host
    // typography/text themes cannot overwrite the 38 % dim.
    assert_eq!(
        app.world()
            .entity(disabled_label)
            .get::<ThemeTextColor>()
            .expect("disabled label role binding")
            .0,
        SemanticToken::OnSurfaceVariant
    );
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let expected = disabled_color_for(&scheme, scheme.color(SemanticToken::OnSurfaceVariant), 0.38);
    assert_eq!(
        app.world()
            .entity(disabled_label)
            .get::<ThemeColorAlpha>()
            .expect("disabled label alpha binding")
            .get(),
        expected.to_srgba().alpha
    );
    let alpha = app
        .world()
        .entity(disabled_label)
        .get::<TextColor>()
        .expect("disabled label colour")
        .0
        .to_srgba()
        .alpha;
    assert!(
        (alpha - expected.to_srgba().alpha).abs() < 0.001,
        "disabled labels dim to the solved 38 % onSurfaceVariant, got {alpha}"
    );

    let selections = observe_selection(&mut app, bar);
    activate(&mut app, disabled);
    click_pointer(&mut app, disabled);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        0
    );
    assert!(selections.lock().expect("selection log").is_empty());
}

#[test]
fn navigation_bar_label_behavior_is_the_three_state_flutter_contract() {
    let mut app = test_app_with_keyboard();

    // Flutter's `NavigationDestinationLabelBehavior` has three states
    // (`material/navigation_bar.dart`); the crate's `labels(bool)` stays as the
    // two-state convenience form.
    assert_eq!(
        Md3NavigationLabelBehavior::ALL,
        [
            Md3NavigationLabelBehavior::AlwaysShow,
            Md3NavigationLabelBehavior::AlwaysHide,
            Md3NavigationLabelBehavior::OnlyShowSelected
        ]
    );
    assert!(Md3NavigationLabelBehavior::AlwaysShow.shows_label(false));
    assert!(!Md3NavigationLabelBehavior::AlwaysHide.shows_label(true));
    assert!(!Md3NavigationLabelBehavior::OnlyShowSelected.shows_label(false));
    assert!(Md3NavigationLabelBehavior::OnlyShowSelected.shows_label(true));
    assert!(Md3NavigationLabelBehavior::OnlyShowSelected.is_selection_dependent());

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .selected_index(1)
            .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let items = items_of(&app, bar);
    let display = |app: &App, item: Entity| {
        app.world()
            .entity(label_node(app, item).expect("destination label"))
            .get::<Node>()
            .expect("label node")
            .display
    };
    let label_alpha = |app: &App, item: Entity| {
        app.world()
            .entity(label_node(app, item).expect("destination label"))
            .get::<ThemeColorAlpha>()
            .map_or(1.0, |alpha| alpha.get())
    };
    // Flutter lays every label out and fades it (`FadeTransition`); only the
    // selected destination's fade is complete.
    for (item, _) in &items {
        assert_eq!(
            display(&app, *item),
            Display::Flex,
            "onlyShowSelected labels stay laid out while faded"
        );
    }
    assert_eq!(label_alpha(&app, items[0].0), 0.0);
    assert_eq!(label_alpha(&app, items[1].0), 1.0);
    assert_eq!(label_alpha(&app, items[2].0), 0.0);

    // Selecting another destination fades the visible label over with the
    // 500 ms selection animation.
    activate(&mut app, items[2].0);
    assert_eq!(display(&app, items[1].0), Display::Flex);
    assert_eq!(display(&app, items[2].0), Display::Flex);
    finish_navigation_bar_selection(&mut app);
    assert_eq!(label_alpha(&app, items[1].0), 0.0);
    assert_eq!(label_alpha(&app, items[2].0), 1.0);

    // `alwaysHide` spawns no label at all, and the bar height stays constant.
    let hidden = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .labels(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let hidden_items = items_of(&app, hidden);
    for (item, _) in hidden_items {
        assert!(label_node(&app, item).is_none());
    }
    assert_eq!(
        app.world()
            .entity(hidden)
            .get::<Node>()
            .expect("hidden-label bar")
            .height,
        Val::Px(80.0)
    );
}

#[test]
fn navigation_bar_style_overrides_recolor_indicator_and_height() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .background(SemanticToken::SurfaceContainerHigh)
            .indicator(SemanticToken::TertiaryContainer)
            .height_dp(96.0)
            .label_style(TypeScaleToken::HeadlineSmall)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Node>()
            .expect("bar node")
            .height,
        Val::Px(96.0)
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("bar fill")
            .0,
        scheme.surface_container_high
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .expect("bar token")
            .0,
        SemanticToken::SurfaceContainerHigh
    );

    let items = items_of(&app, bar);
    let indicator = indicator_of(&app, items[0].0).expect("active indicator");
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<BackgroundColor>()
            .expect("indicator fill")
            .0,
        scheme.tertiary_container
    );
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<ThemeBackgroundColor>()
            .expect("indicator token")
            .0,
        SemanticToken::TertiaryContainer
    );
    let label = label_node(&app, items[0].0).expect("destination label");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<ThemeTypography>()
            .expect("label typography")
            .0,
        TypeScaleToken::HeadlineSmall
    );
}

#[test]
fn navigation_bar_swaps_the_selected_icon() {
    use bevy_ui_material::components::actions::Md3ButtonIcon;

    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        // WP-4: the debug build asserts the supported 3..=5 range.
        Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "One", Md3IconId::Home).selected_icon(Md3IconId::Star),
            Md3NavigationDestination::new(1, "Two", Md3IconId::Settings),
            Md3NavigationDestination::new(2, "Three", Md3IconId::Search),
        ])
        .spawn(parent, theme)
    });
    settle(&mut app);

    let icon_of = |app: &App, item: Entity| -> Md3IconId {
        subtree(app, item)
            .into_iter()
            .find_map(|entity| {
                app.world()
                    .entity(entity)
                    .get::<Md3ButtonIcon>()
                    .map(|icon| icon.icon.clone())
            })
            .expect("destination icon")
    };

    let items = items_of(&app, bar);
    // The initially selected destination paints its selectedIcon.
    assert_eq!(icon_of(&app, items[0].0), Md3IconId::Star);
    assert_eq!(icon_of(&app, items[1].0), Md3IconId::Settings);

    activate(&mut app, items[1].0);
    // Leaving the destination restores its plain icon.
    assert_eq!(icon_of(&app, items[0].0), Md3IconId::Home);
}

#[test]
fn navigation_bar_selection_animation_fades_scales_and_shifts_the_indicator() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)
            .spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, bar);
    let pill_y = |app: &App, item: Entity| match app
        .world()
        .entity(indicator_of(app, item).expect("indicator pill"))
        .get::<UiTransform>()
        .map(|transform| transform.translation.y)
    {
        Some(Val::Px(y)) => y,
        _ => f32::NAN,
    };
    let label_alpha = |app: &App, item: Entity| {
        app.world()
            .entity(label_node(app, item).expect("destination label"))
            .get::<ThemeColorAlpha>()
            .map_or(1.0, |alpha| alpha.get())
    };

    // Settled: the shown group needs no shift; the hidden pill moves down
    // by half the label extent (16 dp line height + 4 dp gap) / 2 = 10.
    assert_eq!(pill_y(&app, items[0].0), 0.0);
    assert!((pill_y(&app, items[1].0) - 10.0).abs() < 0.01);

    activate(&mut app, items[1].0);
    // Both labels stay laid out; alphas still reflect the frozen controllers.
    assert_eq!(label_alpha(&app, items[0].0), 1.0);
    assert_eq!(label_alpha(&app, items[1].0), 0.0);

    // 125 ms into the 500 ms controller: raw progress 0.25, emphasized
    // eased ≈0.773. The 100 ms fade has completed, so the pill is opaque
    // but scaled to ≈0.864 of its width.
    tick(&mut app, Duration::from_millis(125));
    let pill = indicator_of(&app, items[1].0).expect("incoming pill");
    let pill_node = app.world().entity(pill).get::<Node>().expect("pill node");
    let Val::Px(pill_width) = pill_node.width else {
        panic!("pill width in pixels");
    };
    assert!(
        pill_width > 44.8 && pill_width < 64.0,
        "the pill scales 0.4→1 along the emphasized curve past halfway, got {pill_width}"
    );
    assert!(
        label_alpha(&app, items[1].0) > 0.5 && label_alpha(&app, items[1].0) < 1.0,
        "the incoming label fades on the emphasized curve past halfway"
    );
    assert!(
        label_alpha(&app, items[0].0) < 0.5,
        "the outgoing label fades out on the same curve past halfway"
    );
    assert!(
        pill_y(&app, items[1].0) > 0.0 && pill_y(&app, items[1].0) < 10.0,
        "the indicator eases from the hidden towards the shown centre past halfway"
    );
    assert_eq!(
        label_node(&app, items[1].0).map(|label| {
            app.world()
                .entity(label)
                .get::<Node>()
                .expect("label node")
                .display
        }),
        Some(Display::Flex),
        "the fading label stays laid out"
    );

    finish_navigation_bar_selection(&mut app);
    assert_eq!(label_alpha(&app, items[1].0), 1.0);
    assert_eq!(label_alpha(&app, items[0].0), 0.0);
    assert_eq!(pill_y(&app, items[1].0), 0.0);
    assert!((pill_y(&app, items[0].0) - 10.0).abs() < 0.01);
    assert_eq!(
        app.world()
            .entity(pill)
            .get::<BackgroundColor>()
            .expect("settled pill")
            .0,
        scheme.secondary_container
    );
}

use bevy_ui_material::core::a11y::Md3A11yMeta;

/// Runtime selection flips the accessibility `selected` flag on both the
/// navigation-bar destinations and the tab items, in step with the visual
/// selection markers.
#[test]
fn navigation_and_tab_accesskit_selected_follows_runtime_selection() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .selected_index(0)
            .spawn(parent, theme)
    });
    let tabs = spawn_ui(&mut app, |parent, theme| {
        bevy_ui_material::components::navigation::Md3Tabs::new(["One", "Two", "Three"])
            .spawn(parent, theme)
    });
    app.update();

    let selected_flags = |app: &App, items: &[Entity]| -> Vec<bool> {
        items
            .iter()
            .map(|item| {
                // Navigation destinations carry their meta on the item
                // itself; tab items carry it on the shrink-wrapped content
                // child (Flutter's tab semantics), so fall back to the
                // direct child holding the meta.
                let meta_entity = if app.world().get::<Md3A11yMeta>(*item).is_some() {
                    *item
                } else {
                    app.world()
                        .get::<bevy::ecs::hierarchy::Children>(*item)
                        .expect("item children")
                        .iter()
                        .copied()
                        .find(|child| app.world().get::<Md3A11yMeta>(*child).is_some())
                        .expect("nav/tab item a11y meta")
                };
                app.world()
                    .get::<Md3A11yMeta>(meta_entity)
                    .expect("nav/tab item a11y meta")
                    .selected
            })
            .collect()
    };

    let bar_items: Vec<Entity> = items_of(&app, bar)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(selected_flags(&app, &bar_items), vec![true, false, false]);

    activate(&mut app, bar_items[2]);
    app.update();
    assert_eq!(
        selected_flags(&app, &bar_items),
        vec![false, false, true],
        "activating a destination flips its a11y selected flag"
    );
    assert!(app.world().get::<Md3Selected>(bar_items[2]).is_some());
    assert!(app.world().get::<Md3Selected>(bar_items[0]).is_none());

    let tab_entities: Vec<Entity> = super::tab_items(&mut app)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(tab_entities.len(), 3);
    assert_eq!(
        selected_flags(&app, &tab_entities),
        vec![true, false, false]
    );

    super::select_tab(&mut app, tabs, tab_entities[1]);
    app.update();
    assert_eq!(
        selected_flags(&app, &tab_entities),
        vec![false, true, false],
        "a runtime tab selection flips its a11y selected flag"
    );
}

/// Smoke: `md_navigation_bar` spawns the bar root state and its items.
#[test]
fn md_navigation_bar_wrapper_spawns_root_state() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        bevy_ui_material::components::navigation::md_navigation_bar(parent, theme, destinations(3))
    });
    app.update();
    let state = *app
        .world()
        .entity(bar)
        .get::<Md3NavigationState>()
        .expect("md_navigation_bar root state");
    assert_eq!(state.selected_index, 0);
    assert_eq!(children_of(&app, bar).len(), 3);
}

/// The drop-in bundle registers the navigation destination systems, while
/// the accessibility plugin on its own does not: navigation animation
/// lives in `Md3NavigationPlugin`, not inside `Md3A11yPlugin`.
#[test]
fn md3_plugin_registers_navigation_plugin_and_a11y_plugin_alone_does_not() {
    let mut bundled = App::new();
    bundled.add_plugins(MinimalPlugins);
    bundled.add_plugins(Md3Plugin);
    assert!(
        bundled.is_plugin_added::<Md3NavigationPlugin>(),
        "Md3Plugin registers Md3NavigationPlugin"
    );
    assert!(
        bundled.is_plugin_added::<Md3A11yPlugin>(),
        "Md3Plugin also registers Md3A11yPlugin through the core bundle"
    );

    let mut a11y_only = App::new();
    a11y_only.add_plugins(MinimalPlugins);
    a11y_only.add_plugins(Md3A11yPlugin);
    assert!(
        a11y_only.is_plugin_added::<Md3A11yPlugin>(),
        "the a11y-only app carries the accessibility plugin"
    );
    assert!(
        !a11y_only.is_plugin_added::<Md3NavigationPlugin>(),
        "Md3A11yPlugin alone does not register the navigation systems"
    );
}

/// A core-only host gets the accessibility systems through `Md3CorePlugin`
/// but must opt into the navigation destination systems explicitly.
#[test]
fn core_only_app_requires_explicit_navigation_plugin() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(Md3CorePlugin);
    assert!(
        app.is_plugin_added::<Md3A11yPlugin>(),
        "Md3CorePlugin registers Md3A11yPlugin"
    );
    assert!(
        !app.is_plugin_added::<Md3NavigationPlugin>(),
        "Md3CorePlugin alone leaves the navigation systems unregistered"
    );

    app.add_plugins(Md3NavigationPlugin);
    app.update();
    assert!(
        app.is_plugin_added::<Md3NavigationPlugin>(),
        "adding Md3NavigationPlugin explicitly registers the systems"
    );
}

/// Returns the laid-out centre and size of `entity` in logical pixels.
fn laid_out(app: &App, entity: Entity) -> (bevy::math::Vec2, bevy::math::Vec2) {
    let node = app
        .world()
        .get::<bevy::ui::ComputedNode>(entity)
        .expect("computed node");
    let transform = app
        .world()
        .get::<bevy::ui::UiGlobalTransform>(entity)
        .expect("global transform");
    (transform.translation, node.size())
}

/// Spawns a navigation bar under a fixed 400 x 720 root with real layout.
fn spawn_bar_with_layout(
    app: &mut App,
    behavior: Md3NavigationLabelBehavior,
    text_scale: f32,
) -> Entity {
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(text_scale);
    let theme = current_theme(app);
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(720.0),
                flex_direction: bevy::ui::FlexDirection::Column,
                ..Node::default()
            })
            .id();
        commands.entity(root).with_children(|parent| {
            bar = Md3NavigationBar::new(destinations(3))
                .label_behavior(behavior)
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    app.update();
    bar
}

/// Headless apps have no default font, so text measures zero height.
/// Install the crate's Noto Sans on the labels so their box has the real,
/// text-scale-dependent extent the Flutter delegate measures.
fn install_label_font(app: &mut App) {
    let font = bevy::text::Font::from_bytes(
        include_bytes!("../../assets/fonts/NotoSans-Regular.ttf").to_vec(),
    );
    let handle = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(font);
    let world = app.world_mut();
    let mut query = world
        .query_filtered::<&mut bevy::text::TextFont, bevy::ecs::query::Without<Md3NavigationIcon>>(
        );
    for mut text_font in query.iter_mut(world) {
        text_font.font = bevy::text::FontSource::Handle(handle.clone());
    }
}

/// Returns `(pill, glyph, label)` of one destination.
fn destination_parts(app: &App, item: Entity) -> (Entity, Entity, Option<Entity>) {
    let pill = indicator_of(app, item).expect("indicator pill");
    let glyph = subtree(app, item)
        .into_iter()
        .find(|entity| app.world().get::<Md3NavigationIcon>(*entity).is_some())
        .expect("destination icon");
    let label = children_of(app, item)
        .into_iter()
        .find(|entity| app.world().get::<Text>(*entity).is_some());
    (pill, glyph, label)
}

#[test]
fn navigation_bar_icon_stays_centred_in_its_indicator_for_every_label_behavior() {
    // Flutter's `_NavigationDestinationLayoutDelegate` centres the icon alone
    // at animation 0 and the icon+label group at 1
    // (`navigation_bar.dart:1124-1160`), and the indicator is drawn around
    // the icon rect (`_IndicatorInkWell.getRectCallback`,
    // `navigation_bar.dart:655-666`). So:
    //   pill centre = item centre - value * (label extent) / 2,
    //   label centre = pill centre + pill/2 + labelPadding top + label/2,
    // for every label behaviour and text scale.
    for text_scale in [1.0, 2.0] {
        for behavior in [
            Md3NavigationLabelBehavior::AlwaysShow,
            Md3NavigationLabelBehavior::OnlyShowSelected,
            Md3NavigationLabelBehavior::AlwaysHide,
        ] {
            let mut app = test_app_with_ui();
            let bar = spawn_bar_with_layout(&mut app, behavior, text_scale);
            install_label_font(&mut app);
            app.update();
            // Select the middle destination so onlyShowSelected animates.
            let items = navigation_items(&mut app);
            activate(&mut app, items[1].0);

            let check = |app: &mut App, expected_value: &dyn Fn(usize) -> f32, what: &str| {
                for (item, index) in navigation_items(app) {
                    let (pill, glyph, label) = destination_parts(app, item);
                    let (item_centre, _) = laid_out(app, item);
                    let (pill_centre, _) = laid_out(app, pill);
                    let (glyph_centre, _) = laid_out(app, glyph);
                    assert_close(
                        pill_centre.y,
                        glyph_centre.y,
                        // Bevy rounds node edges to whole pixels.
                        0.51,
                        &format!("{what} {behavior:?} item{index}: glyph in pill"),
                    );
                    let Some(label) = label else {
                        assert_close(
                            pill_centre.y,
                            item_centre.y,
                            0.75,
                            &format!("{what} {behavior:?} item{index}: icon alone centred"),
                        );
                        continue;
                    };
                    let (label_centre, label_size) = laid_out(app, label);
                    // Flutter's labelSize is the text box plus its top
                    // `labelPadding`; the crate keeps the 4 dp on the item.
                    let extent = 4.0 + label_size.y;
                    let value = expected_value(index);
                    let expected_pill = item_centre.y - value * extent * 0.5;
                    assert_close(
                        pill_centre.y,
                        expected_pill,
                        0.75,
                        &format!("{what} {behavior:?} item{index}: pill"),
                    );
                    let expected_label = pill_centre.y + 16.0 + 4.0 + label_size.y * 0.5;
                    assert_close(
                        label_centre.y,
                        expected_label,
                        0.75,
                        &format!("{what} {behavior:?} item{index}: label"),
                    );
                }
            };

            if behavior == Md3NavigationLabelBehavior::OnlyShowSelected {
                // Mid-flight: the incoming item's value is between 0 and 1.
                tick(&mut app, Duration::from_millis(125));
                let items = navigation_items(&mut app);
                for (item, _) in [items[0], items[1]] {
                    let (pill, _, label) = destination_parts(&app, item);
                    let (item_centre, _) = laid_out(&app, item);
                    let (pill_centre, _) = laid_out(&app, pill);
                    let label = label.expect("mid-animation label");
                    let (label_centre, label_size) = laid_out(&app, label);
                    let extent = 4.0 + label_size.y;
                    assert!(
                        pill_centre.y > item_centre.y - extent * 0.5
                            && pill_centre.y < item_centre.y,
                        "{behavior:?} scale{text_scale} mid: pill {pill_centre:?} between the hidden and shown centres",
                    );
                    assert_close(
                        label_centre.y,
                        pill_centre.y + 16.0 + 4.0 + label_size.y * 0.5,
                        0.75,
                        "mid: label follows the pill",
                    );
                }
            }
            for _ in 0..5 {
                tick(&mut app, Duration::from_millis(100));
            }

            let expected = move |index: usize| match behavior {
                Md3NavigationLabelBehavior::AlwaysShow => 1.0,
                Md3NavigationLabelBehavior::OnlyShowSelected if index == 1 => 1.0,
                _ => 0.0,
            };
            check(&mut app, &expected, &format!("scale{text_scale} settled"));
            assert!(app.world().get::<Md3NavigationState>(bar).is_some());
        }
    }
}
