use super::common::{
    activate, assert_close, children_of, current_theme, interaction, node, painted_of, ripple,
    root, test_app, tick,
};

use super::{
    background_color, click_pointer, custom_child, hover, observe_activate, observe_toggled,
    press_pointer, release_pointer, top_left_radius,
};

use std::sync::atomic::Ordering;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::InputFocus;
use std::time::Duration;

use bevy::prelude::{Color, Text, Val};

use bevy::text::TextColor;

use bevy::ui::{InteractionDisabled, Pressed};

use bevy_ui_material::components::actions::{
    CommonButton, IconButton, Md3ButtonIcon, Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant,
    Md3CommonButton, Md3Fab, Md3HoverElevation, Md3IconAlignment, Md3IconButton,
    Md3IconButtonVariant, Md3TapTargetSize,
};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::effects::{
    Md3ActionPaletteTransition, Md3ShapeMorphState, RADIUS_MORPH_DURATION_SECS,
};

use bevy_ui_material::foundations::elevation::ElevationLevel;

use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};

use bevy_ui_material::SemanticToken;

/// Parity classification evidence (`elevated_button_click`): every
/// common-button variant spawns through the same `spawn_action_parts`
/// path with a native `Button` root, so an `Elevated` variant emits the
/// same `Activate` on click as `Filled` (the event the parity driver maps
/// to `onPressed`). The parity-run miss was the driver's unresolved
/// target — no click was ever delivered — not widget emission.
#[test]
fn elevated_button_emits_activate_like_other_variants() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let elevated = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Elevated")
            .variant(Md3ButtonVariant::Elevated)
            .spawn(&mut commands, parent, &theme)
    };
    let filled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Filled")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let elevated_activations = observe_activate(&mut app, elevated);
    let filled_activations = observe_activate(&mut app, filled);

    click_pointer(&mut app, elevated);
    click_pointer(&mut app, filled);

    assert_eq!(elevated_activations.load(Ordering::SeqCst), 1);
    assert_eq!(filled_activations.load(Ordering::SeqCst), 1);
}

#[test]
fn click_pipeline_toggles_toggle_buttons_only() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Pin")
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Start")
            .variant(Md3ButtonVariant::Tonal)
            .spawn(&mut commands, parent, &theme)
    };
    let icon_toggle = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let toggle_activations = observe_activate(&mut app, toggle);
    let plain_activations = observe_activate(&mut app, plain);
    let icon_activations = observe_activate(&mut app, icon_toggle);
    let toggle_events = observe_toggled(&mut app, toggle);
    let plain_events = observe_toggled(&mut app, plain);
    let icon_events = observe_toggled(&mut app, icon_toggle);

    // Toggle common button: M3 toggle buttons alternate selected/unselected.
    // The crate's observer flips `CommonButton::selected`, maintains the
    // `Md3Selected` marker, and emits `Md3Toggled`
    // (`on_common_button_activate` in `components/actions/buttons/common.rs`).
    click_pointer(&mut app, toggle);
    assert_eq!(toggle_activations.load(Ordering::SeqCst), 1);
    assert_eq!(
        *toggle_events.lock().expect("toggle log"),
        vec![true],
        "first activation selects"
    );
    assert!(app.world().entity(toggle).get::<Md3Selected>().is_some());
    assert!(
        app.world()
            .entity(toggle)
            .get::<CommonButton>()
            .expect("toggle spec")
            .is_selected()
    );
    assert!(interaction(&app, toggle).selected);

    click_pointer(&mut app, toggle);
    assert_eq!(
        *toggle_events.lock().expect("toggle log"),
        vec![true, false],
        "second activation clears the selection"
    );
    assert!(app.world().entity(toggle).get::<Md3Selected>().is_none());
    assert!(!interaction(&app, toggle).selected);

    // A non-toggle button activates but never changes selection
    // (no observer is attached, the common-button spawn in `components/actions/buttons/common.rs`).
    click_pointer(&mut app, plain);
    assert_eq!(plain_activations.load(Ordering::SeqCst), 1);
    assert!(plain_events.lock().expect("toggle log").is_empty());
    assert!(app.world().entity(plain).get::<Md3Selected>().is_none());
    assert!(
        !app.world()
            .entity(plain)
            .get::<CommonButton>()
            .expect("plain spec")
            .is_selected()
    );

    // Icon buttons use the same toggle contract
    // (`on_icon_button_activate` in `components/actions/buttons/icon_actions.rs`).
    click_pointer(&mut app, icon_toggle);
    assert_eq!(icon_activations.load(Ordering::SeqCst), 1);
    assert_eq!(*icon_events.lock().expect("toggle log"), vec![true]);
    assert!(
        app.world()
            .entity(icon_toggle)
            .get::<Md3Selected>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(icon_toggle)
            .get::<IconButton>()
            .expect("icon spec")
            .is_selected()
    );

    click_pointer(&mut app, icon_toggle);
    assert_eq!(*icon_events.lock().expect("toggle log"), vec![true, false]);
}

#[test]
fn disabled_actions_block_hover_press_and_click() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Disabled")
            .toggle(true)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let button_activations = observe_activate(&mut app, button);
    let icon_activations = observe_activate(&mut app, icon);
    let fab_activations = observe_activate(&mut app, fab);
    let toggles = observe_toggled(&mut app, button);

    for entity in [button, icon, fab] {
        // `spawn_action_parts` inserts `Md3Disabled` + `InteractionDisabled`
        // for disabled surfaces (`spawn_action_parts` in `components/actions/buttons/surface.rs`).
        assert!(app.world().entity(entity).get::<Md3Disabled>().is_some());
        assert!(
            app.world()
                .entity(entity)
                .get::<InteractionDisabled>()
                .is_some(),
            "disabled action surfaces block the stock button plugin"
        );

        // Hover is suppressed by the interaction bridge
        // (`src/backend/bevy_ui/sync.rs:144-149`), and the ripple system keeps
        // the overlay at zero (`src/effects/ripple.rs:356-367`).
        hover(&mut app, entity, true);
        let state = interaction(&app, entity);
        assert!(!state.hovered, "disabled widgets must not report hover");
        assert!(state.disabled);
        assert_close(
            state.state_layer_alpha(),
            0.0,
            1.0e-5,
            "disabled state-layer alpha",
        );
        assert_close(
            ripple(&app, entity).state_alpha,
            0.0,
            1.0e-5,
            "disabled overlay",
        );
        assert_close(
            ripple(&app, entity).ripple_progress,
            1.0,
            1.0e-5,
            "disabled widgets never start a ripple",
        );

        // Press is blocked before the `Pressed` marker can be inserted
        // (`bevy_ui_widgets-0.20.1/src/button.rs:91-99`).
        press_pointer(&mut app, entity);
        assert!(
            app.world().entity(entity).get::<Pressed>().is_none(),
            "disabled widgets never become Pressed"
        );
        assert_close(
            ripple(&app, entity).ripple_progress,
            1.0,
            1.0e-5,
            "disabled press must not restart the ripple",
        );

        click_pointer(&mut app, entity);
        assert!(
            app.world().entity(entity).get::<Pressed>().is_none(),
            "release leaves disabled widgets untouched"
        );
    }

    assert_eq!(button_activations.load(Ordering::SeqCst), 0);
    assert_eq!(icon_activations.load(Ordering::SeqCst), 0);
    assert_eq!(fab_activations.load(Ordering::SeqCst), 0);

    // Even a direct semantic activation is rejected by the toggle observer
    // (`disabled.is_some() || button.disabled` in `components/actions/buttons/common.rs`). The event
    // itself is still delivered — `Activate` is the caller's notification — but
    // the widget must not react to it.
    let semantic_activations = observe_activate(&mut app, button);
    activate(&mut app, button);
    assert_eq!(
        semantic_activations.load(Ordering::SeqCst),
        1,
        "a directly triggered Activate is observed"
    );
    assert!(toggles.lock().expect("toggle log").is_empty());
    assert!(app.world().entity(button).get::<Md3Selected>().is_some());
    assert!(
        app.world()
            .entity(button)
            .get::<CommonButton>()
            .expect("button spec")
            .is_selected()
    );
}

#[test]
fn common_button_icon_alignment_orders_the_label_and_icon() {
    // `ButtonStyle.iconAlignment` defaults to start; `IconAlignment.end` puts
    // the icon after the label (`button_style.dart`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let start = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Start")
            .icon(Md3IconId::Add)
            .icon_alignment(Md3IconAlignment::Start)
            .spawn(&mut commands, parent, &theme)
    };
    let end = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("End")
            .icon(Md3IconId::Add)
            .icon_alignment(Md3IconAlignment::End)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let start_children = children_of(&app, painted_of(&app, start));
    assert_eq!(start_children.len(), 2);
    assert!(
        app.world()
            .get::<Md3ButtonIcon>(start_children[0])
            .is_some(),
        "start alignment spawns the icon first"
    );

    let end_children = children_of(&app, painted_of(&app, end));
    assert_eq!(end_children.len(), 2);
    assert!(
        app.world().get::<Md3ButtonIcon>(end_children[1]).is_some(),
        "end alignment spawns the icon after the label"
    );
    assert_eq!(
        app.world().get::<Text>(end_children[0]).expect("label").0,
        "End"
    );
}

#[test]
fn pressing_keeps_the_button_outline_and_toggling_morphs() {
    // Flutter resolves `ButtonStyle.shape` without the `pressed` state:
    // `filled_button_defaults_m3.g.dart` and `elevated_button_defaults_m3.g.dart`
    // return a constant `StadiumBorder()`, so a round button keeps its pill
    // while held. Expressive toggles still morph when selected
    // (`elevated_button_defaults_m3e.g.dart` › `shape`, `WidgetState.selected`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let medium = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Morph")
            .size(Md3ButtonSize::Medium)
            .shape(Md3ButtonShape::Round)
            .spawn(&mut commands, parent, &theme)
    };
    let baseline = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Baseline")
            .size(Md3ButtonSize::Baseline)
            .shape(Md3ButtonShape::Round)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Add)
            .size(Md3ButtonSize::Medium)
            .shape(Md3ButtonShape::Round)
            .spawn(&mut commands, parent, &theme)
    };
    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Toggle")
            .size(Md3ButtonSize::Medium)
            .shape(Md3ButtonShape::Round)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let square_toggle = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Square")
            .size(Md3ButtonSize::Medium)
            .shape(Md3ButtonShape::Square)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let baseline_toggle = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("BaselineToggle")
            .size(Md3ButtonSize::Baseline)
            .shape(Md3ButtonShape::Round)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(top_left_radius(&app, medium), Val::Px(28.0));
    press_pointer(&mut app, medium);
    assert_eq!(
        top_left_radius(&app, medium),
        Val::Px(28.0),
        "a pressed stadium must stay a stadium"
    );
    release_pointer(&mut app, medium);
    assert_eq!(top_left_radius(&app, medium), Val::Px(28.0));

    // The Flutter M3 baseline keeps its stadium while pressed too. The
    // painted surface is 40 dp tall, so the stadium radius is 20 dp (not
    // half of the 48 dp tap-target footprint).
    press_pointer(&mut app, baseline);
    assert_eq!(top_left_radius(&app, baseline), Val::Px(20.0));
    release_pointer(&mut app, baseline);

    // Icon buttons follow the same stable press outline.
    assert_eq!(top_left_radius(&app, icon), Val::Px(28.0));
    press_pointer(&mut app, icon);
    assert_eq!(
        top_left_radius(&app, icon),
        Val::Px(28.0),
        "a pressed round icon button stays circular"
    );
    release_pointer(&mut app, icon);

    // Selection morphs the radii over 200 ms (`Material` shape animation,
    // `Curves.fastOutSlowIn`): the outline starts from the resting radius,
    // passes strictly between the endpoints at 100 ms, and settles on the
    // 16 dp selected radius.
    click_pointer(&mut app, toggle);
    assert_eq!(
        top_left_radius(&app, toggle),
        Val::Px(28.0),
        "the morph starts from the resting radius"
    );
    let morph = app
        .world()
        .entity(toggle)
        .get::<Md3ShapeMorphState>()
        .expect("shape morph state");
    assert!(morph.radii_is_active(), "toggle retargets the shape morph");
    assert_eq!(morph.to_radii_px, [16.0; 4]);
    tick(
        &mut app,
        Duration::from_secs_f32(RADIUS_MORPH_DURATION_SECS / 2.0),
    );
    let Val::Px(mid_radius) = top_left_radius(&app, toggle) else {
        panic!("mid radius is not in pixels");
    };
    assert!(
        mid_radius > 16.0 && mid_radius < 28.0,
        "radii are intermediate at 100 ms: {mid_radius}"
    );
    tick(
        &mut app,
        Duration::from_secs_f32(RADIUS_MORPH_DURATION_SECS / 2.0),
    );
    assert_eq!(
        top_left_radius(&app, toggle),
        Val::Px(16.0),
        "a selected round toggle uses the 16 dp selected radius"
    );
    press_pointer(&mut app, toggle);
    assert_eq!(
        top_left_radius(&app, toggle),
        Val::Px(16.0),
        "pressing a selected toggle keeps its selected outline"
    );
    release_pointer(&mut app, toggle);
    assert_eq!(top_left_radius(&app, toggle), Val::Px(16.0));

    click_pointer(&mut app, toggle);
    tick(
        &mut app,
        Duration::from_secs_f32(RADIUS_MORPH_DURATION_SECS),
    );
    assert_eq!(top_left_radius(&app, toggle), Val::Px(28.0));

    click_pointer(&mut app, square_toggle);
    tick(
        &mut app,
        Duration::from_secs_f32(RADIUS_MORPH_DURATION_SECS),
    );
    assert_eq!(
        top_left_radius(&app, square_toggle),
        Val::Px(28.0),
        "a selected square toggle becomes a stadium"
    );

    // The Flutter M3 baseline has no selected shape morph either.
    click_pointer(&mut app, baseline_toggle);
    assert_eq!(top_left_radius(&app, baseline_toggle), Val::Px(20.0));
}

#[test]
fn hover_elevation_target_respects_pressed_and_disabled_priority() {
    // The explicit hover binding mirrors Flutter's state resolution order:
    // disabled/pressed keep the resting elevation, hover raises.
    let binding = Md3HoverElevation::new(ElevationLevel::Level0, ElevationLevel::Level1);
    assert_eq!(binding.target(true, false, false), ElevationLevel::Level1);
    assert_eq!(
        binding.target(true, true, false),
        ElevationLevel::Level0,
        "pressed wins over hovered"
    );
    assert_eq!(
        binding.target(true, false, true),
        ElevationLevel::Level0,
        "disabled wins over hovered"
    );
}

/// Returns the resolved text colour of `entity`.
fn resolved_text_color(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<TextColor>()
        .expect("text colour")
        .0
}

#[test]
fn common_buttons_accept_an_arbitrary_child_entity() {
    // Flutter's `child` is an arbitrary widget; in ECS terms the crate accepts
    // an arbitrary pre-spawned entity and hosts it instead of the generated
    // label/icon.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut buttons = Vec::new();
    for variant in Md3ButtonVariant::ALL {
        let custom = custom_child(&mut app);
        let button = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("Accessible")
                .variant(variant)
                .child(custom)
                .spawn(&mut commands, parent, &theme)
        };
        buttons.push((button, custom));
    }
    app.update();

    for (button, custom) in buttons {
        assert_eq!(
            children_of(&app, painted_of(&app, button)),
            vec![custom],
            "the custom child replaces the generated label and icon on the painted surface"
        );
        assert!(
            app.world().get::<Md3ButtonIcon>(custom).is_none(),
            "no generated icon is spawned next to a custom child"
        );
    }
}

#[test]
fn action_colour_overrides_replace_the_semantic_roles() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let container = Color::srgb(0.11, 0.22, 0.33);
    let content = Color::srgb(0.77, 0.66, 0.55);

    let common = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Custom")
            .container_color(container)
            .content_color(content)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .color(content)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .background_color(container)
            .foreground_color(content)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for entity in [common, fab] {
        assert_eq!(background_color(&app, entity), container);
        assert!(
            app.world()
                .get::<ThemeBackgroundColor>(painted_of(&app, entity))
                .is_none(),
            "an explicit container colour is not mirrored into the theme role"
        );
    }
    for entity in [common, icon, fab] {
        assert_eq!(resolved_text_color(&app, entity), content);
        assert!(
            app.world().get::<ThemeTextColor>(entity).is_none(),
            "an explicit content colour is not mirrored into the theme role"
        );
    }

    let icon_child = children_of(&app, painted_of(&app, icon))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child");
    assert_eq!(resolved_text_color(&app, icon_child), content);
}

#[test]
fn autofocus_requests_initial_focus_for_action_widgets() {
    // Flutter's `autofocus` focuses the widget when it mounts; the crate uses
    // Bevy's `AutoFocus` component, which performs the same request.
    {
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let button = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("Auto")
                .autofocus(true)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
    }
    {
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let icon = {
            let mut commands = app.world_mut().commands();
            Md3IconButton::new(Md3IconId::Favorite)
                .autofocus(true)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(icon));
    }
    {
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let fab = {
            let mut commands = app.world_mut().commands();
            Md3Fab::new(Md3IconId::Add)
                .autofocus(true)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(fab));
    }
    {
        // A disabled control never takes focus, even with `autofocus`.
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        {
            let mut commands = app.world_mut().commands();
            let _ = Md3CommonButton::new("Disabled")
                .autofocus(true)
                .disabled(true)
                .spawn(&mut commands, parent, &theme);
        }
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
    }
}

#[test]
fn reduced_motion_snaps_palette_and_radii_tweens() {
    // Reduced Motion collapses the new 200 ms tweens to the same frame:
    // a toggle lands directly on the target palette and radii.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .size(Md3ButtonSize::Medium)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;

    click_pointer(&mut app, icon);
    assert_eq!(
        background_color(&app, icon),
        scheme.color(SemanticToken::Primary),
        "reduced motion lands the palette at once"
    );
    assert_eq!(
        top_left_radius(&app, icon),
        Val::Px(28.0),
        "icon buttons keep the resting circle radii (no selected morph)"
    );
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(icon)
            .is_none(),
        "no palette transition survives the snap"
    );
    let morph = app
        .world()
        .entity(icon)
        .get::<Md3ShapeMorphState>()
        .expect("shape morph state");
    assert!(!morph.radii_is_active());
    // No radii morph is seeded for icon buttons: the painted node radius
    // (asserted above) is the resting circle throughout.
}

/// WP-3: the Flutter baseline padding table per variant and icon presence.
#[test]
fn baseline_buttons_use_flutter_padding_table() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let spawn = |app: &mut App, build: Md3CommonButton| {
        let mut commands = app.world_mut().commands();
        build.spawn(&mut commands, parent, &theme)
    };
    let text = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Text")
            .variant(Md3ButtonVariant::Text)
            .spawn(&mut commands, parent, &theme)
    };
    let text_icon = spawn(
        &mut app,
        Md3CommonButton::new("Text")
            .variant(Md3ButtonVariant::Text)
            .icon(Md3IconId::Add),
    );
    let filled_icon = spawn(
        &mut app,
        Md3CommonButton::new("Filled").icon(Md3IconId::Add),
    );
    let filled = spawn(&mut app, Md3CommonButton::new("Filled"));
    app.update();

    let padding_of = |app: &App, entity: Entity| node(app, entity).padding;
    // TextButton: 12 horizontal, 8 vertical (`text_button.dart:441-448`).
    let text_padding = padding_of(&app, text);
    assert_eq!(text_padding.left, Val::Px(12.0));
    assert_eq!(text_padding.top, Val::Px(8.0));
    assert_eq!(text_padding.right, Val::Px(12.0));
    assert_eq!(text_padding.bottom, Val::Px(8.0));
    // TextButton.icon: 12/8/16/8 (`text_button.dart:413-420`).
    let text_icon_padding = padding_of(&app, text_icon);
    assert_eq!(text_icon_padding.left, Val::Px(12.0));
    assert_eq!(text_icon_padding.right, Val::Px(16.0));
    // FilledButton.icon: 16/0/24/0 (`filled_button.dart:447-452`).
    let filled_icon_padding = padding_of(&app, filled_icon);
    assert_eq!(filled_icon_padding.left, Val::Px(16.0));
    assert_eq!(filled_icon_padding.top, Val::Px(0.0));
    assert_eq!(filled_icon_padding.right, Val::Px(24.0));
    // FilledButton plain: 24 horizontal.
    let filled_padding = padding_of(&app, filled);
    assert_eq!(filled_padding.left, Val::Px(24.0));
    assert_eq!(filled_padding.right, Val::Px(24.0));
}

/// WP-3: shrink-wrap makes the footprint equal the painted size.
#[test]
fn shrink_wrap_button_has_no_tap_target_margin() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .tap_target_size(Md3TapTargetSize::ShrinkWrap)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let node = app
        .world()
        .get::<bevy::prelude::Node>(button)
        .expect("node");
    assert_eq!(node.margin.top, Val::Px(0.0));
    assert_eq!(node.margin.bottom, Val::Px(0.0));
    assert_eq!(node.margin.left, Val::Px(0.0));
    assert_eq!(node.min_height, Val::Px(40.0));
    assert_eq!(node.min_width, Val::Px(64.0));
}

/// WP-3: fixed/max/min constraint fields map onto the node.
#[test]
fn button_constraint_fields_map_to_node() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fixed = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Fixed")
            .fixed_size_dp(80.0, 80.0)
            .spawn(&mut commands, parent, &theme)
    };
    let clamped = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Clamped")
            .minimum_width_dp(120.0)
            .maximum_width_dp(200.0)
            .maximum_height_dp(44.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let fixed_node = node(&app, fixed);
    assert_eq!(fixed_node.width, Val::Px(80.0));
    assert_eq!(fixed_node.height, Val::Px(80.0));
    let clamped_node = node(&app, clamped);
    assert_eq!(clamped_node.min_width, Val::Px(120.0));
    assert_eq!(clamped_node.max_width, Val::Px(200.0));
    assert_eq!(clamped_node.max_height, Val::Px(44.0));
}

/// WP-3: a standard icon button's ripple paints the 40 dp surface
/// (radius 20), not the 48 dp hit box.
#[test]
fn standard_icon_button_ripple_radius_is_20() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let state = app
        .world()
        .get::<bevy_ui_material::effects::ripple::Md3RippleState>(button)
        .expect("ripple");
    assert_eq!(state.corner_radii_array(), [20.0; 4]);
}

/// WP-3: common buttons carry tooltips anchored at the root.
#[test]
fn common_button_tooltip_attaches() {
    use bevy_ui_material::components::communication::Md3TooltipState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .tooltip("Save file")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(app.world().get::<Md3TooltipState>(button).is_some());
}

/// Issue #9: a glyph registered in `Md3IconRegistry` is what the icon text
/// node renders (registry first, static table as fallback), including a
/// registration that happens after the widget spawned.
#[test]
fn registered_icon_glyph_replaces_the_static_fallback() {
    use bevy_ui_material::core::assets::Md3IconRegistry;

    fn icon_text(app: &App, root: Entity, icon: &Md3IconId) -> Option<Entity> {
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            if let Some(marker) = app.world().get::<Md3ButtonIcon>(entity)
                && &marker.icon == icon
                && app.world().get::<Text>(entity).is_some()
            {
                return Some(entity);
            }
            if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                pending.extend(children.iter());
            }
        }
        None
    }

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let icon = Md3IconId::custom("my_app_icon");
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Vehicles")
            .icon(icon.clone())
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let text = icon_text(&app, button, &icon).expect("icon text node");
    assert_ne!(
        app.world().get::<Text>(text).expect("icon text").0,
        "\u{EA79}",
        "an unregistered custom icon must not render a glyph nobody registered"
    );

    // Register after spawn: the sync repaints the existing node.
    app.world_mut()
        .resource_mut::<Md3IconRegistry>()
        .insert_glyph(icon.clone(), '\u{EA79}');
    app.update();
    assert_eq!(
        app.world().get::<Text>(text).expect("icon text").0,
        "\u{EA79}",
        "the registered glyph drives the rendered icon text"
    );

    // An empty icon slot is a state, not a missing codepoint: the sync must
    // not fill it with the registered glyph.
    let empty = app
        .world_mut()
        .spawn((Md3ButtonIcon { icon }, Text::new("")))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Text>(empty).expect("empty text").0,
        "",
        "the sync leaves an intentionally empty glyph slot empty"
    );
}

/// WP-4: at text scale 2 the baseline padding follows Flutter's
/// `scaledPadding` stages (24 → 12, text 12/8 → 8/0) and the icon gap
/// lerps 8 → 4, while heights stay Auto floored at the tier minimum.
#[test]
fn text_scale_two_shrinks_baseline_padding_and_gap() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.set_text_scale(2.0);

    let filled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save").spawn(&mut commands, parent, &theme)
    };
    let text_button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Text")
            .variant(Md3ButtonVariant::Text)
            .spawn(&mut commands, parent, &theme)
    };
    let filled_icon = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .icon(Md3IconId::Add)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let node_of = |entity: Entity| node(&app, entity);
    // FilledButton 2x stage: horizontal 12 (`elevated_button.dart:459-469`).
    assert_eq!(node_of(filled).padding.left, Val::Px(12.0));
    assert_eq!(node_of(filled).min_height, Val::Px(40.0));
    assert_eq!(node_of(filled).height, Val::Auto);
    // TextButton 2x stage: (8, 0) (`text_button.dart:441-448`).
    let text_padding = node_of(text_button).padding;
    assert_eq!(text_padding.left, Val::Px(8.0));
    assert_eq!(text_padding.top, Val::Px(0.0));
    // Icon gap lerps to 4 dp at scale 2 (`elevated_button.dart:488-498`).
    assert_eq!(node_of(filled_icon).column_gap, Val::Px(4.0));
}

/// WP-4: compact density lowers the theme-density widgets' minimum
/// sizes, vertical padding, and padded tap target (common buttons down
/// to a 32 dp painted height in a 40 dp footprint), while icon buttons
/// and FABs keep their tier painted size in the 48 dp footprint because
/// their Flutter defaults pin `VisualDensity.standard`
/// (`icon_button.dart:1152`, `button.dart:70`).
#[test]
fn compact_density_lowers_sizes_padding_and_tap_target() {
    use bevy_ui_material::Md3VisualDensity;

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.visual_density = Md3VisualDensity::COMPACT;

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .variant(Md3ButtonVariant::Text)
            .spawn(&mut commands, parent, &theme)
    };
    let icon_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(bevy_ui_material::components::actions::Md3FabSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Painted geometry (md-buttons WP-2 + md-theme-foundations WP-3):
    // the painted surface carries the compact minima/padding (compact dy = -8
    // reduces vertical padding 8 -> 0); the outer footprint root floors at the
    // compact 40 dp tap target and centres the painted surface in it.
    let button_node = node(&app, button);
    assert_eq!(button_node.min_width, Val::Px(56.0));
    assert_eq!(button_node.min_height, Val::Px(32.0));
    assert_eq!(button_node.padding.top, Val::Px(0.0));
    assert_eq!(button_node.margin.top, Val::Px(0.0));
    let root_node = app
        .world()
        .get::<bevy::prelude::Node>(button)
        .expect("root node");
    assert_eq!(root_node.min_height, Val::Px(40.0));
    assert_eq!(root_node.padding, bevy::ui::UiRect::ZERO);
    // Icon button: the M3 default pins `VisualDensity.standard`
    // (`icon_button.dart:1152`), so compact density does not shrink the
    // painted surface — 40 dp tier size in the 48 dp footprint.
    let icon_node = node(&app, icon_button);
    assert_eq!(icon_node.width, Val::Px(40.0));
    assert_eq!(icon_node.min_height, Val::Px(40.0));
    assert_eq!(icon_node.margin.top, Val::Px(0.0));
    let icon_root = app
        .world()
        .get::<bevy::prelude::Node>(icon_button)
        .expect("root node");
    assert_eq!(icon_root.min_height, Val::Px(48.0));
    assert_eq!(icon_root.padding, bevy::ui::UiRect::ZERO);
    // Small FAB: `RawMaterialButton` likewise defaults to standard
    // density (`button.dart:70`) — the 40 dp diameter sits in the 48 dp
    // padded footprint instead of filling a compact 40 dp one.
    let fab_node = node(&app, fab);
    assert_eq!(fab_node.width, Val::Px(40.0));
    assert_eq!(fab_node.margin.top, Val::Px(0.0));
    assert_eq!(fab_node.margin.left, Val::Px(0.0));
    let fab_root = app
        .world()
        .get::<bevy::prelude::Node>(fab)
        .expect("root node");
    assert_eq!(fab_root.min_height, Val::Px(48.0));
    assert_eq!(fab_root.min_width, Val::Px(48.0));
}

/// WP-5: in RTL a start-aligned icon sits at the right (label spawns
/// first) and the logical start padding moves to the right edge.
#[test]
fn rtl_common_button_mirrors_icon_and_padding() {
    use bevy_ui_material::LayoutDirection;

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.direction = LayoutDirection::Rtl;
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .icon(Md3IconId::Add)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let node = node(&app, button);
    // Filled icon form pads 16 on the (right, RTL-start) icon side.
    assert_eq!(node.padding.right, Val::Px(16.0));
    assert_eq!(node.padding.left, Val::Px(24.0));
    // Label spawns before the icon so the icon renders at the right edge.
    let first_child = children_of(&app, painted_of(&app, button))[0];
    assert!(
        app.world().get::<Text>(first_child).is_some(),
        "the label leads in RTL for a start-aligned icon"
    );
}

/// Bug 1 regression: a button spawned without `toggleable` and without a
/// tooltip must honour a runtime spec mutation. On the old code the
/// toggle observer and the tooltip bubble were only attached at spawn
/// when the flags were already set (`buttons/common.rs` spawn path), so
/// mutating `toggle_state`/`tooltip` afterwards promised a repaint the
/// activation path could never deliver.
#[test]
fn runtime_toggle_and_tooltip_mutation_take_effect() {
    use bevy_ui_material::components::actions::ToggleState;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Plain").spawn(&mut commands, parent, &theme)
    };
    let icon_button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let toggled = observe_toggled(&mut app, button);
    let icon_toggled = observe_toggled(&mut app, icon_button);

    // Runtime spec mutations (the `Changed` syncs promise these).
    app.world_mut()
        .get_mut::<CommonButton>(button)
        .expect("common spec")
        .toggle_state = ToggleState::Toggleable { selected: false };
    app.world_mut()
        .get_mut::<CommonButton>(button)
        .expect("common spec")
        .tooltip = Some("Later".to_owned());
    app.world_mut()
        .get_mut::<IconButton>(icon_button)
        .expect("icon spec")
        .toggle_state = ToggleState::Toggleable { selected: false };
    app.world_mut()
        .get_mut::<IconButton>(icon_button)
        .expect("icon spec")
        .tooltip = Some("Icon later".to_owned());
    app.update();

    assert!(
        super::common::has_text(&app, button, "Later"),
        "tooltip set after spawn attaches its bubble"
    );
    assert!(
        super::common::has_text(&app, icon_button, "Icon later"),
        "icon tooltip set after spawn attaches its bubble"
    );

    click_pointer(&mut app, button);
    assert_eq!(
        *toggled.lock().expect("toggle log"),
        vec![true],
        "activation toggles after a runtime toggleable mutation"
    );
    click_pointer(&mut app, icon_button);
    assert_eq!(
        *icon_toggled.lock().expect("toggle log"),
        vec![true],
        "icon activation toggles after a runtime toggleable mutation"
    );

    // Mutating the tooltip text repaints the stored bubble entity.
    app.world_mut()
        .get_mut::<CommonButton>(button)
        .expect("common spec")
        .tooltip = Some("Changed".to_owned());
    app.update();
    assert!(
        super::common::has_text(&app, button, "Changed"),
        "tooltip text mutation repaints the bubble"
    );
    assert!(
        !super::common::has_text(&app, button, "Later"),
        "the old bubble text is gone after mutation"
    );
}
