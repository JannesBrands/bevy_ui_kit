use super::common::{activate, current_theme, spawn_parent, test_app};
use super::{EventCounter, assert_painted_height_with_tap_target_footprint};

use bevy::prelude::Val;

use bevy::ui_widgets::Button;
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::actions::{
    CommonButton, Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3Fab,
    Md3FabSize, Md3IconButton, md_elevated_button, md_filled_button, md_outlined_button,
    md_text_button, md_tonal_button,
};

use bevy_ui_material::core::a11y::MIN_TOUCH_TARGET_DP;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::Md3PointerCursor;

use bevy_ui_material::core::states::Md3Selected;
use bevy_ui_material::foundations::theme::{ThemeBackgroundColor, ThemeBorderColor};
#[test]
fn common_button_helpers_cover_all_five_variants() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let (filled, tonal, outlined, elevated, text) = {
        let mut commands = app.world_mut().commands();
        (
            md_filled_button(&mut commands, parent, &theme, "Filled"),
            md_tonal_button(&mut commands, parent, &theme, "Tonal"),
            md_outlined_button(&mut commands, parent, &theme, "Outlined"),
            md_elevated_button(&mut commands, parent, &theme, "Elevated"),
            md_text_button(&mut commands, parent, &theme, "Text"),
        )
    };
    app.update();

    let expected = [
        (filled, Md3ButtonVariant::Filled),
        (tonal, Md3ButtonVariant::Tonal),
        (outlined, Md3ButtonVariant::Outlined),
        (elevated, Md3ButtonVariant::Elevated),
        (text, Md3ButtonVariant::Text),
    ];
    for (entity, variant) in expected {
        let spec = app
            .world()
            .entity(entity)
            .get::<CommonButton>()
            .expect("common button component");
        assert_eq!(spec.variant, variant);
        assert!(app.world().entity(entity).get::<Button>().is_some());
        // Default (baseline) buttons paint 40 dp tall; the 48 dp tap target
        // is reserved as margin, not painted (see the helper).
        assert_painted_height_with_tap_target_footprint(
            &app,
            entity,
            Md3ButtonSize::Baseline.height_dp(),
        );
    }

    // Container/border token bindings live on the painted inner surface
    // (md-buttons WP-2), not on the pickable footprint root.
    let filled_background = app
        .world()
        .entity(super::common::painted_of(&app, filled))
        .get::<ThemeBackgroundColor>()
        .expect("filled container");
    assert_eq!(filled_background.0, SemanticToken::Primary);

    let tonal_background = app
        .world()
        .entity(super::common::painted_of(&app, tonal))
        .get::<ThemeBackgroundColor>()
        .expect("tonal container");
    assert_eq!(tonal_background.0, SemanticToken::SecondaryContainer);

    let outlined_border = app
        .world()
        .entity(super::common::painted_of(&app, outlined))
        .get::<ThemeBorderColor>()
        .expect("outlined border");
    assert_eq!(outlined_border.0, SemanticToken::Outline);

    assert!(
        app.world()
            .entity(super::common::painted_of(&app, text))
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "text buttons stay transparent"
    );
}

#[test]
fn common_button_sizes_paint_the_tier_height_with_a_48dp_footprint() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let mut entities = Vec::new();
    for size in Md3ButtonSize::ALL {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("Label")
                .size(size)
                .shape(Md3ButtonShape::Square)
                .spawn(&mut commands, parent, &theme)
        };
        entities.push(entity);
    }
    app.update();

    for (entity, size) in entities.into_iter().zip(Md3ButtonSize::ALL) {
        // Painted height is the Flutter `minimumSize` height token for the
        // tier (32/40/40/56/96/136 dp); the 48 dp minimum applies to the
        // tap-target footprint around it, not to the painted surface.
        assert_painted_height_with_tap_target_footprint(&app, entity, size.height_dp());
        assert!(
            size.hit_target_dp() >= MIN_TOUCH_TARGET_DP,
            "{size:?} tap-target footprint must clamp to the minimum target"
        );
    }
}

#[test]
fn minimum_height_override_paints_at_the_given_height_with_stadium_radius() {
    // Flutter's `ButtonStyle.minimumSize` height (the gallery's
    // `_sizeButtonStyle` paints Baseline at the 48 dp hit height): the
    // painted surface follows the override and a round shape resolves its
    // stadium radius against the painted height (48 / 2 = 24), not the
    // tier height (40 / 2 = 20).
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Label")
            .minimum_height_dp(48.0)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Small)
            .diameter_dp(48.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_painted_height_with_tap_target_footprint(&app, button, 48.0);
    let shape = app
        .world()
        .entity(button)
        .get::<bevy_ui_material::components::actions::Md3ActionShape>()
        .expect("button action shape");
    assert_eq!(shape.resting, [24.0; 4]);

    let fab_node = super::common::node(&app, fab);
    assert_eq!(fab_node.width, Val::Px(48.0));
    assert_eq!(fab_node.height, Val::Px(48.0));
    assert_eq!(fab_node.min_width, Val::Px(48.0));
    assert_eq!(fab_node.min_height, Val::Px(48.0));
}

#[test]
fn common_button_activation_and_toggle_emit_events() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let plain = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Plain").spawn(&mut commands, parent, &theme)
    };
    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Toggle")
            .variant(Md3ButtonVariant::Tonal)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let activated = EventCounter::new();
    activated.observe_activated(&mut app, plain);
    activate(&mut app, plain);
    assert_eq!(activated.get(), 1, "plain button re-emits activation");

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, toggle);
    activate(&mut app, toggle);
    assert_eq!(toggled.get(), 1);

    let spec = app.world().entity(toggle).get::<CommonButton>().unwrap();
    assert!(spec.is_selected());
    assert!(app.world().entity(toggle).get::<Md3Selected>().is_some());

    activate(&mut app, toggle);
    assert_eq!(toggled.get(), 2);
    let spec = app.world().entity(toggle).get::<CommonButton>().unwrap();
    assert!(!spec.is_selected());
    assert!(app.world().entity(toggle).get::<Md3Selected>().is_none());
}

#[test]
fn disabled_common_button_ignores_activation() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Disabled")
            .toggle(false)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, button);
    activate(&mut app, button);

    assert_eq!(toggled.get(), 0);
    let spec = app.world().entity(button).get::<CommonButton>().unwrap();
    assert!(spec.disabled);
    assert!(!spec.is_selected());
}

/// Both action families spawn through `spawn_action_parts`, which stamps the
/// generic `Md3PointerCursor` marker on the root so the backend resolves the
/// pointer cursor for common and icon buttons alike.
#[test]
fn common_and_icon_buttons_carry_pointer_cursor_marker() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let common = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Edit").spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(
        app.world().get::<Md3PointerCursor>(common).is_some(),
        "common button roots carry the pointer cursor marker"
    );
    assert!(
        app.world().get::<Md3PointerCursor>(icon).is_some(),
        "icon button roots carry the pointer cursor marker"
    );
}
