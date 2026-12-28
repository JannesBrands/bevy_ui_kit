//! Slider parity regressions: the 24 dp track inset, the 2023 active
//! track height (+2 dp), the round-thumb shadow elevation and the
//! overlay release latch (split from `sliders.rs` for the line limit).

use super::common::{children_of, current_theme, root, test_app, tick};
use super::descendants;

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::selection::{Md3Slider, Md3SliderOrientation, Md3SliderState};

/// Flutter insets the slider track by the overlay radius (24 dp) at
/// both ends (`BaseSliderTrackShape.getPreferredRect`,
/// `slider_parts.dart:222-259`): on a 240 dp box at value 0.25 the
/// thumb centre sits at `24 + 0.25 * (240 - 48) = 72` dp from the box
/// edge, not at the full-width quarter point (60 dp). Real Taffy layout
/// (`test_app_with_ui`) reads the painted centre.
#[test]
fn slider_track_inset_by_overlay_radius_at_both_ends() {
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    let mut app = super::common::test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    for _ in 0..5 {
        app.update();
    }

    let centre_of = |app: &App, entity: Entity| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(entity).expect("laid out");
        let scale = computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(entity)
            .expect("global transform")
            .to_scale_angle_translation()
            .2
            * scale;
        (centre, computed.size() * scale)
    };
    let (slider_centre, slider_size) = centre_of(&app, slider);
    assert!((slider_size.x - 240.0).abs() < 0.01, "240 dp box");
    let slider_left = slider_centre.x - slider_size.x / 2.0;

    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("slider thumb");
    let (thumb_centre, _) = centre_of(&app, thumb);
    let offset = thumb_centre.x - slider_left;
    assert!(
        (offset - 72.0).abs() < 0.75,
        "thumb centre sits 24 + 0.25 * 192 = 72 dp from the box edge, got {offset} dp"
    );

    // The active track starts at the inset edge, not the box edge:
    // left = 24/240 = 10 %, spanning 24..72 dp (centre 48 dp).
    let active = descendants(&app, slider)
        .into_iter()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                node.height == Val::Px(6.0)
                    && node.left == Val::Percent(10.0)
                    && node.width == Val::Percent(20.0)
            })
        })
        .expect("active track segment at the inset start");
    let (active_centre, active_size) = centre_of(&app, active);
    assert!(
        (active_centre.x - slider_left - 48.0).abs() < 0.75,
        "active track spans 24..72 dp (centre 48), got {}",
        active_centre.x - slider_left
    );
    assert!(
        (active_size.x - 48.0).abs() < 0.75,
        "active track spans to the thumb centre (0.25 * 192 = 48 dp), got {}",
        active_size.x
    );
}

/// The native `bevy_ui_widgets` slider derives its tap/drag track from
/// the first `SliderThumb` descendant's measured size; the invisible
/// measure thumb is 48 dp wide (twice the 24 dp inset), so the native
/// mapping insets by the overlay radius at both ends exactly like
/// Flutter's track-rect mapping.
#[test]
fn slider_measure_thumb_is_twice_the_track_inset() {
    use bevy::ui::ComputedNode;
    use bevy::ui_widgets::SliderThumb;

    let mut app = super::common::test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    for _ in 0..5 {
        app.update();
    }

    let measure = descendants(&app, slider)
        .into_iter()
        .find(|child| app.world().get::<SliderThumb>(*child).is_some())
        .expect("measure thumb descendant");
    let computed = app.world().get::<ComputedNode>(measure).expect("laid out");
    let size = computed.size() * computed.inverse_scale_factor();
    assert!(
        (size.x - 48.0).abs() < 0.01,
        "measure thumb is 48 dp wide (2 x the 24 dp inset), got {size:?}"
    );
}

/// Flutter's 2023 track shapes paint the active segment
/// `additionalActiveTrackHeight` (2 dp) taller than the inactive rail,
/// centred on the track (`slider_parts.dart:478,516-518`,
/// `range_slider_parts.dart:683-685`): at the default 4 dp track the
/// active segment is 6 dp high, disabled included. The 2024 gapped
/// track paints both segments at the 16 dp track height.
#[test]
fn slider_active_track_is_two_dp_taller_in_2023() {
    use bevy_ui_material::components::selection::Md3SliderGeneration;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let spawn = |app: &mut App, builder: Md3Slider| {
        let mut commands = app.world_mut().commands();
        builder.spawn(&mut commands, parent, &theme)
    };
    let standard = spawn(
        &mut app,
        Md3Slider::new().bounds(0.0, 1.0).value(0.25).length(240.0),
    );
    let range = spawn(
        &mut app,
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0),
    );
    let discrete = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .steps(Some(4))
            .length(240.0),
    );
    let disabled = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .disabled(),
    );
    let vertical = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .orientation(Md3SliderOrientation::Vertical),
    );
    let gen2024 = spawn(
        &mut app,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .generation(Md3SliderGeneration::M2024),
    );
    app.update();

    // Spawn order: inactive rail first, active segment second (the
    // trailing range segment and decorations follow).
    let track_nodes = |app: &App, slider: Entity| {
        let vertical = matches!(
            app.world()
                .get::<Md3SliderState>(slider)
                .expect("state")
                .orientation,
            Md3SliderOrientation::Vertical
        );
        let cross = |app: &App, child: Entity| {
            let node = app.world().get::<Node>(child).expect("track node");
            if vertical { node.width } else { node.height }
        };
        let kids = children_of(app, slider);
        (Some(cross(app, kids[1])), Some(cross(app, kids[0])))
    };

    for (label, slider) in [
        ("standard", standard),
        ("range", range),
        ("discrete", discrete),
        ("disabled", disabled),
    ] {
        let (active, inactive) = track_nodes(&app, slider);
        assert_eq!(
            active,
            Some(Val::Px(6.0)),
            "{label}: active segment is trackHeight + 2"
        );
        assert_eq!(
            inactive,
            Some(Val::Px(4.0)),
            "{label}: inactive rail is the 4 dp track height"
        );
    }
    let (active, inactive) = track_nodes(&app, vertical);
    assert_eq!(active, Some(Val::Px(6.0)), "vertical active width");
    assert_eq!(inactive, Some(Val::Px(4.0)), "vertical inactive width");

    let (active, inactive) = track_nodes(&app, gen2024);
    assert_eq!(
        active,
        Some(Val::Px(16.0)),
        "2024: both segments at the 16 dp track height"
    );
    assert_eq!(inactive, Some(Val::Px(16.0)), "2024 inactive height");
}

/// The 2023 round thumb casts a shadow (`RoundSliderThumbShape`
/// elevation 1, pressed elevation 6, `slider_parts.dart:693-694,780`):
/// the binding rests at 1 dp and tweens to 6 dp with the overlay
/// reaction. The 2024 handle casts none.
#[test]
fn slider_round_thumb_shadow_tweens_with_activation() {
    use bevy::ui::BoxShadow;
    use bevy_ui_material::components::selection::Md3SliderGeneration;
    use bevy_ui_material::core::interaction::Md3InteractionState;
    use bevy_ui_material::foundations::elevation::ThemeElevation;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .spawn(&mut commands, parent, &theme)
    };
    let gen2024 = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let thumb_of = |app: &App, slider: Entity, width: f32| {
        children_of(app, slider)
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<Node>(*child)
                    .is_some_and(|node| node.width == Val::Px(width))
            })
            .expect("thumb handle")
    };
    let elevation_of = |app: &App, thumb: Entity| {
        app.world()
            .get::<ThemeElevation>(thumb)
            .copied()
            .map(ThemeElevation::dp)
    };

    let thumb = thumb_of(&app, slider, 20.0);
    assert_eq!(elevation_of(&app, thumb), Some(1.0), "resting elevation 1");
    assert!(
        app.world().get::<BoxShadow>(thumb).is_some(),
        "the resting shadow paints"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("slider interaction")
        .pressed = true;
    tick(&mut app, Duration::from_millis(150));
    let pressed_dp = elevation_of(&app, thumb).expect("pressed elevation");
    assert!(
        (pressed_dp - 6.0).abs() < 0.01,
        "pressed elevation tweens to 6, got {pressed_dp}"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("slider interaction")
        .pressed = false;
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        elevation_of(&app, thumb),
        Some(1.0),
        "release settles back to elevation 1"
    );

    let handle2024 = children_of(&app, gen2024)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(4.0) && node.height == Val::Px(44.0))
        })
        .expect("2024 handle");
    assert_eq!(
        elevation_of(&app, handle2024),
        None,
        "the 2024 handle casts no shadow"
    );
}

/// Flutter reverses the overlay unconditionally at interaction end
/// (`_endInteraction`, `slider.dart:1696-1710`) even when the pointer
/// still hovers the slider and the slider keeps focus; only a fresh
/// hover entry or focus gain forwards it again (`_updateForHover`/
/// `_updateForFocus`, `slider.dart:1509-1533`). The thumb elevation
/// (1 ↔ 6 through the same animation) follows that latch.
#[test]
fn slider_overlay_latch_reverses_on_release_despite_hover_and_focus() {
    use bevy_ui_material::core::interaction::Md3InteractionState;
    use bevy_ui_material::foundations::elevation::ThemeElevation;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("thumb handle");
    let elevation = |app: &App| {
        app.world()
            .get::<ThemeElevation>(thumb)
            .copied()
            .map(ThemeElevation::dp)
    };
    let set_flags = |app: &mut App, hovered: bool, pressed: bool, focused: bool| {
        let mut state = app
            .world_mut()
            .get_mut::<Md3InteractionState>(slider)
            .expect("slider interaction");
        state.hovered = hovered;
        state.pressed = pressed;
        state.focused = focused;
    };

    // Hover entry forwards the overlay: elevation tweens to 6.
    set_flags(&mut app, true, false, false);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(elevation(&app), Some(6.0), "hover entry raises elevation");

    // Press, then release while still hovered and focused: the overlay
    // reverses (Flutter `_endInteraction`) despite both staying set.
    set_flags(&mut app, true, true, true);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(elevation(&app), Some(6.0), "pressed elevation");
    set_flags(&mut app, true, false, true);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        elevation(&app),
        Some(1.0),
        "release reverses despite hover and focus"
    );

    // Pointer leaves (re-arms) and re-enters: forwards again.
    set_flags(&mut app, false, false, true);
    tick(&mut app, Duration::from_millis(150));
    set_flags(&mut app, true, false, true);
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(elevation(&app), Some(6.0), "hover re-entry forwards again");
}
