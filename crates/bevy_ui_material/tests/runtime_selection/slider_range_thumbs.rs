//! Range-slider thumb selection and per-thumb highlighting
//! regressions through the real picking pipeline (split from
//! `slider_parity` for the line limit): track-tap routing to the
//! selected thumb and per-thumb overlay disc/shadow/focus/bubble
//! painting.

use super::common::{children_of, current_theme, tick};
use super::descendants;
use super::slider_parity::{
    laid_out_centre, move_mouse, set_mouse_button, settle_centre, slider_picking_app, thumb_handles,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::selection::{Md3Slider, Md3SliderState};

/// Overlay discs of one slider, sorted by laid-out centre x.
fn overlay_discs(app: &App, slider: Entity) -> Vec<Entity> {
    use bevy_ui_material::components::selection::sliders_menus::Md3SliderOverlay;

    let mut discs: Vec<Entity> = descendants(app, slider)
        .into_iter()
        .filter(|child| app.world().get::<Md3SliderOverlay>(*child).is_some())
        .collect();
    discs.sort_by(|a, b| {
        laid_out_centre(app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    discs
}

/// Painted alpha of one overlay disc.
fn disc_alpha(app: &App, disc: Entity) -> f32 {
    use bevy::color::Alpha as _;

    app.world()
        .get::<bevy::ui::BackgroundColor>(disc)
        .map_or(0.0, |color| color.0.alpha())
}

/// Elevation (dp) bound on one thumb handle, if any.
fn thumb_elevation(app: &App, thumb: Entity) -> Option<f32> {
    use bevy_ui_material::foundations::elevation::ThemeElevation;

    app.world()
        .get::<ThemeElevation>(thumb)
        .map(|elevation| elevation.dp())
}

/// Sorted (by x) 20x20 handle centres of a horizontal range slider.
fn sorted_handle_centres(app: &mut App, slider: Entity) -> Vec<bevy::math::Vec2> {
    let mut handles = thumb_handles(app, slider);
    handles.sort_by(|a, b| {
        laid_out_centre(app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    handles.iter().map(|h| settle_centre(app, *h)).collect()
}

/// Track press near the upper end must move `range_end`, not the lower
/// value (Flutter `_defaultRangeThumbSelector`,
/// `range_slider.dart:782-819`: a tap past the handles' midpoint picks
/// `Thumb.end`). The native snap payload is queued by the global
/// native observer before the kit's entity press observer records the
/// gesture gate, so the routing must not depend on the gate being
/// visible to that first payload.
#[test]
fn range_track_press_near_upper_end_moves_range_end_not_lower() {
    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (centre, size) = laid_out_centre(&app, slider);
    let left = centre.x - size.x / 2.0;
    let values = |app: &App| {
        let s = app.world().get::<Md3SliderState>(slider).expect("state");
        (s.value, s.range_end)
    };
    // Track tap at logical 90 (inset mapping): past the 20/80 midpoint.
    let tap = bevy::math::Vec2::new(left + 24.0 + 0.90 * (size.x - 48.0), centre.y);
    move_mouse(&mut app, window, tap);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(50));
    let (value, end) = values(&app);
    assert!(
        (value - 20.0).abs() < 0.01,
        "upper-side track tap leaves the lower value, got {value}"
    );
    assert!(
        (end - 90.0).abs() < 0.6,
        "upper-side track tap snaps range_end to the tap, got {end}"
    );
    // Dragging on from the tap keeps moving only the upper handle
    // (-24 dp = -12.5 units on the 192 dp inset track, inside the
    // native mirror's unclamped travel from the lower value).
    for frac in [0.25_f32, 0.5, 0.75, 1.0] {
        let p = tap.lerp(tap + bevy::math::Vec2::new(-24.0, 0.0), frac);
        move_mouse(&mut app, window, p);
    }
    tick(&mut app, Duration::from_millis(50));
    let (value, end) = values(&app);
    assert_eq!(value, 20.0, "upper drag leaves the lower value");
    assert!(
        (end - 77.5).abs() < 1.5,
        "upper drag follows the pointer to ~77.5, got {end}"
    );
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(50));
    assert_eq!(values(&app), (20.0, end), "release keeps both ends");

    // A second track tap near the lower end in the same app (stale
    // selection must not leak across gestures).
    let tap_low = bevy::math::Vec2::new(left + 24.0 + 0.10 * (size.x - 48.0), centre.y);
    move_mouse(&mut app, window, tap_low);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(50));
    let (value, end_after) = values(&app);
    assert!(
        (value - 10.0).abs() < 0.6,
        "lower-side track tap snaps the lower value, got {value}"
    );
    assert!(
        (end_after - end).abs() < 0.01,
        "lower-side track tap leaves range_end, got {end_after} vs {end}"
    );
    set_mouse_button(&mut app, window, false);
}

/// Hovering the upper thumb paints the overlay disc (and, once the
/// end thumb is the selected one, its raised shadow) at the *upper*
/// thumb only; hovering the lower thumb does the mirror image
/// (Flutter paint: disc at `hoveringStartThumb`/`hoveringEndThumb`
/// resp. the selected thumb, `range_slider.dart:1859-1929`; elevation
/// only on the `isPressed` (selected) thumb,
/// `range_slider_parts.dart:858-860`).
#[test]
fn range_hover_disc_and_shadow_follow_the_hovered_thumb() {
    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let handles = thumb_handles(&app, slider);
    let mut sorted = handles;
    sorted.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let (lower, upper) = (sorted[0], sorted[1]);
    let discs = overlay_discs(&app, slider);
    assert_eq!(
        discs.len(),
        2,
        "one overlay disc per range thumb, got {}",
        discs.len()
    );
    // Discs sorted by x in LTR: [start, end].
    let (start_disc, end_disc) = (discs[0], discs[1]);
    let centres = sorted_handle_centres(&mut app, slider);

    // Hover the upper thumb: only the end disc shows; with no prior
    // selection neither thumb is `isPressed`, so both shadows rest.
    move_mouse(&mut app, window, centres[1]);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "hover over the upper thumb shows the end disc, alpha {}",
        disc_alpha(&app, end_disc)
    );
    assert!(
        disc_alpha(&app, start_disc) < 0.01,
        "hover over the upper thumb leaves the start disc hidden, alpha {}",
        disc_alpha(&app, start_disc)
    );
    assert_eq!(
        thumb_elevation(&app, upper),
        Some(1.0),
        "hover alone raises no shadow (no selected thumb yet)"
    );
    assert_eq!(thumb_elevation(&app, lower), Some(1.0));

    // Press-drag the upper thumb: the end thumb becomes the selected
    // one — disc at the end, elevation 6 there, resting at the start.
    set_mouse_button(&mut app, window, true);
    for frac in [0.5_f32, 1.0] {
        let p = centres[1].lerp(centres[1] + bevy::math::Vec2::new(30.0, 0.0), frac);
        move_mouse(&mut app, window, p);
    }
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "dragging the upper thumb keeps the end disc"
    );
    assert!(
        disc_alpha(&app, start_disc) < 0.01,
        "dragging the upper thumb keeps the start disc hidden"
    );
    assert_eq!(
        thumb_elevation(&app, upper),
        Some(6.0),
        "the selected (dragged) end thumb raises its shadow"
    );
    assert_eq!(
        thumb_elevation(&app, lower),
        Some(1.0),
        "the unselected start thumb keeps its resting shadow"
    );

    // Release while still hovering the end thumb: Flutter reverses
    // the overlay reaction (`_endInteraction`) so the pressed
    // elevation settles, but the end thumb keeps keyboard focus
    // (requested at interaction start) and its full focus disc
    // remains (`range_slider.dart:1863-1895`).
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        thumb_elevation(&app, upper),
        Some(1.0),
        "shadow settles back"
    );
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "the focused end thumb keeps its focus disc after release, alpha {}",
        disc_alpha(&app, end_disc)
    );

    // Hover the lower thumb now: the start disc shows via hover
    // while the end focus disc remains.
    let centres = sorted_handle_centres(&mut app, slider);
    move_mouse(&mut app, window, centres[0]);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, start_disc) > 0.05,
        "hover over the lower thumb shows the start disc, alpha {}",
        disc_alpha(&app, start_disc)
    );
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "the end focus disc remains while the start thumb is hovered"
    );
}

/// Vertical range sliders hover-highlight per thumb along the
/// vertical axis (the end thumb paints at the top).
#[test]
fn range_vertical_hover_disc_follows_the_hovered_thumb() {
    use bevy_ui_material::components::selection::Md3SliderOrientation;

    let (mut app, window) = slider_picking_app();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(480.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .orientation(Md3SliderOrientation::Vertical)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let mut handles = thumb_handles(&app, slider);
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *b)
            .0
            .y
            .partial_cmp(&laid_out_centre(&app, *a).0.y)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // Largest y is the lower (start) thumb at the bottom.
    let lower_centre = settle_centre(&mut app, handles[0]);
    let upper_centre = settle_centre(&mut app, handles[1]);
    let mut discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (vertical)");
    discs.sort_by(|a, b| {
        laid_out_centre(&app, *b)
            .0
            .y
            .partial_cmp(&laid_out_centre(&app, *a).0.y)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let (start_disc, end_disc) = (discs[0], discs[1]);

    move_mouse(&mut app, window, upper_centre);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "hover over the top (end) thumb shows the end disc vertically"
    );
    assert!(
        disc_alpha(&app, start_disc) < 0.01,
        "start disc stays hidden on end hover (vertical)"
    );
    move_mouse(&mut app, window, lower_centre);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, start_disc) > 0.05,
        "hover over the bottom (start) thumb shows the start disc vertically"
    );
    assert!(
        disc_alpha(&app, end_disc) < 0.01,
        "end disc stays hidden on start hover (vertical)"
    );
}

/// RTL range sliders: the end thumb paints at the left; hovering it
/// highlights it there, and a track tap near the physical left edge
/// (logical 90) routes to `range_end`.
#[test]
fn range_rtl_hover_and_track_tap_follow_the_end_thumb() {
    use bevy_ui_material::foundations::theme::LayoutDirection;

    let (mut app, window) = slider_picking_app();
    let mut theme = current_theme(&app);
    theme.set_direction(LayoutDirection::Rtl);
    app.world_mut().insert_resource(theme.clone());
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let centres = sorted_handle_centres(&mut app, slider);
    // RTL: leftmost handle is the end thumb, rightmost the start.
    let (end_centre, start_centre) = (centres[0], centres[1]);
    let discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (RTL)");
    let (end_disc, start_disc) = (discs[0], discs[1]);

    move_mouse(&mut app, window, end_centre);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "RTL hover over the left (end) thumb shows the end disc"
    );
    assert!(
        disc_alpha(&app, start_disc) < 0.01,
        "RTL start disc stays hidden on end hover"
    );
    move_mouse(&mut app, window, start_centre);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, start_disc) > 0.05,
        "RTL hover over the right (start) thumb shows the start disc"
    );
    assert!(disc_alpha(&app, end_disc) < 0.01, "RTL end disc hidden");

    // Track tap at visual 10% from the left is logical 90 under RTL
    // and must route to the end thumb.
    let (centre, size) = laid_out_centre(&app, slider);
    let left = centre.x - size.x / 2.0;
    let tap = bevy::math::Vec2::new(left + 24.0 + 0.10 * (size.x - 48.0), centre.y);
    move_mouse(&mut app, window, tap);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(50));
    let state = app.world().get::<Md3SliderState>(slider).expect("state");
    assert_eq!(state.value, 20.0, "RTL upper-side tap leaves the start");
    assert!(
        (state.range_end - 90.0).abs() < 0.6,
        "RTL upper-side tap snaps range_end to logical 90, got {}",
        state.range_end
    );
    set_mouse_button(&mut app, window, false);
}

/// 2024 range slider: hover highlights only the hovered thumb's
/// disc, and while a drag is active both handles narrow (Flutter
/// resolves the pressed thumb size for the whole active slider,
/// `range_slider.dart:1838-1844`), restoring afterwards.
#[test]
fn range_2024_hover_disc_and_active_narrowing() {
    use bevy_ui_material::components::selection::Md3SliderGeneration;

    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .generation(Md3SliderGeneration::M2024)
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let handles44 = |app: &App| {
        children_of(app, slider)
            .into_iter()
            .filter(|child| {
                app.world()
                    .get::<Node>(*child)
                    .is_some_and(|node| node.height == Val::Px(44.0))
            })
            .collect::<Vec<_>>()
    };
    let width_of = |app: &App, handle: Entity| app.world().get::<Node>(handle).expect("node").width;
    let mut handles = handles44(&app);
    assert_eq!(handles.len(), 2, "two 2024 handles");
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let centres: Vec<bevy::math::Vec2> = handles
        .iter()
        .map(|handle| settle_centre(&mut app, *handle))
        .collect();
    let discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (2024)");

    move_mouse(&mut app, window, centres[1]);
    tick(&mut app, Duration::from_millis(200));
    assert!(
        disc_alpha(&app, discs[1]) > 0.05,
        "2024 hover over the end thumb shows the end disc"
    );
    assert!(
        disc_alpha(&app, discs[0]) < 0.01,
        "2024 start disc hidden on end hover"
    );
    assert_eq!(
        width_of(&app, handles[1]),
        Val::Px(4.0),
        "hover alone does not narrow"
    );
    assert_eq!(width_of(&app, handles[0]), Val::Px(4.0));

    set_mouse_button(&mut app, window, true);
    move_mouse(
        &mut app,
        window,
        centres[1] + bevy::math::Vec2::new(24.0, 0.0),
    );
    tick(&mut app, Duration::from_millis(50));
    assert_eq!(
        width_of(&app, handles[1]),
        Val::Px(2.0),
        "the dragged end handle narrows while active"
    );
    assert_eq!(
        width_of(&app, handles[0]),
        Val::Px(2.0),
        "Flutter narrows both handles while the slider is active"
    );
    set_mouse_button(&mut app, window, false);
}

/// Keyboard focus paints a full disc at the focused thumb only
/// (Flutter `startThumbShowFocusHighlight`/`endThumbShowFocusHighlight`,
/// `range_slider.dart:1863-1895`).
#[test]
fn range_keyboard_focus_paints_disc_at_focused_thumb_only() {
    use bevy::input_focus::{FocusCause, InputFocus};

    let (mut app, _window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let mut handles = thumb_handles(&app, slider);
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (focus)");
    let (start_disc, end_disc) = (discs[0], discs[1]);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(handles[1], FocusCause::Navigated);
    for _ in 0..3 {
        app.update();
    }
    tick(&mut app, Duration::from_millis(50));
    assert!(
        disc_alpha(&app, end_disc) > 0.05,
        "keyboard focus on the end thumb paints its disc, alpha {}",
        disc_alpha(&app, end_disc)
    );
    assert!(
        disc_alpha(&app, start_disc) < 0.01,
        "start disc stays hidden while the end thumb is focused"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(slider, FocusCause::Navigated);
    for _ in 0..3 {
        app.update();
    }
    tick(&mut app, Duration::from_millis(50));
    assert!(
        disc_alpha(&app, start_disc) > 0.05,
        "keyboard focus on the root (start thumb) paints its disc"
    );
    assert!(
        disc_alpha(&app, end_disc) < 0.01,
        "end disc hides once focus returns to the start thumb"
    );
}

/// Both value indicators exist for a range slider and track their
/// own thumbs (Flutter paints both,
/// `range_slider.dart:1979-2092,2322-2325`).
#[test]
fn range_value_bubbles_track_both_thumbs() {
    use bevy_ui_material::components::selection::{Md3ShowValueIndicator, Md3SliderValueBubble};

    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .value_label()
            .show_value_indicator(Md3ShowValueIndicator::AlwaysVisible)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let bubbles: Vec<Entity> = descendants(&app, slider)
        .into_iter()
        .filter(|child| app.world().get::<Md3SliderValueBubble>(*child).is_some())
        .collect();
    assert_eq!(
        bubbles.len(),
        2,
        "one value bubble per range thumb, got {}",
        bubbles.len()
    );
    let bubble_text = |app: &App, bubble: Entity| {
        let text_entity = children_of(app, bubble)[0];
        app.world()
            .get::<bevy::prelude::Text>(text_entity)
            .expect("bubble text")
            .0
            .clone()
    };
    let mut texts: Vec<String> = bubbles.iter().map(|b| bubble_text(&app, *b)).collect();
    texts.sort();
    assert_eq!(texts, vec!["20".to_owned(), "80".to_owned()]);

    // Dragging the lower thumb updates only its bubble's value.
    let centres = sorted_handle_centres(&mut app, slider);
    move_mouse(&mut app, window, centres[0]);
    set_mouse_button(&mut app, window, true);
    move_mouse(
        &mut app,
        window,
        centres[0] + bevy::math::Vec2::new(19.2, 0.0),
    );
    tick(&mut app, Duration::from_millis(50));
    let mut texts: Vec<String> = bubbles.iter().map(|b| bubble_text(&app, *b)).collect();
    texts.sort();
    assert_eq!(
        texts,
        vec!["30".to_owned(), "80".to_owned()],
        "lower drag moves only the start bubble's label"
    );
    set_mouse_button(&mut app, window, false);
}

/// The upper-side track tap routing holds at wide widths and under
/// a 2x UI scale (pointer positions are window-logical there).
#[test]
fn range_track_press_upper_at_wide_width_and_ui_scale() {
    let (mut app, window) = slider_picking_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(1400.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .length(1200.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let (centre, size) = laid_out_centre(&app, slider);
    assert!(
        (size.x - 1200.0).abs() < 1.0,
        "wide slider laid out at 1200 dp, got {size:?}"
    );
    let left = centre.x - size.x / 2.0;
    // Window-logical pointer coordinates under UiScale 2.
    let tap_dp = bevy::math::Vec2::new(left + 24.0 + 0.90 * (size.x - 48.0), centre.y);
    move_mouse(&mut app, window, tap_dp * 2.0);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(50));
    let state = app.world().get::<Md3SliderState>(slider).expect("state");
    assert_eq!(state.value, 20.0, "wide/UiScale tap leaves the lower value");
    assert!(
        (state.range_end - 90.0).abs() < 0.6,
        "wide/UiScale tap snaps range_end to 90, got {}",
        state.range_end
    );
    set_mouse_button(&mut app, window, false);
}

/// The overlay disc colour is sRGB-matched: Bevy blends in linear
/// space, so the nominal alpha must be re-solved against the scheme
/// surface for the painted bytes to equal Flutter's sRGB blend
/// (`foundations/state_layer.rs`). Covers the single range disc
/// (hover, nominal 0.12), the stacked focus+overlay discs (press,
/// nominal stack), and the single slider's hover nominal (0.08).
#[test]
fn slider_overlay_disc_colour_is_srgb_matched() {
    use bevy::color::Alpha as _;
    use bevy_ui_material::foundations::color::SemanticToken;
    use bevy_ui_material::foundations::state_layer::{
        srgb_blended_color, srgb_matched_color, srgb_matched_color_to,
    };

    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    let single = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let scheme = current_theme(&app).color_scheme();
    let fg = scheme.color(SemanticToken::Primary);
    let disc_colour = |app: &App, disc: Entity| {
        app.world()
            .get::<bevy::ui::BackgroundColor>(disc)
            .expect("disc background")
            .0
    };
    let discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (srgb)");
    let centres = sorted_handle_centres(&mut app, slider);

    // Range hover on the end thumb: single disc at nominal 0.12.
    move_mouse(&mut app, window, centres[1]);
    tick(&mut app, Duration::from_millis(200));
    let hover_colour = disc_colour(&app, discs[1]);
    assert_eq!(
        hover_colour,
        srgb_matched_color(fg, scheme.surface, 0.12),
        "range hover disc is sRGB-matched at nominal 0.12"
    );
    assert!(
        hover_colour.alpha() > 0.12,
        "solved alpha overshoots the nominal in linear space, got {}",
        hover_colour.alpha()
    );

    // Press on the end thumb: focus disc (0.12) stacks under the
    // overlay disc (0.12 at settled progress); the single node must
    // land on the double sRGB blend.
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(200));
    let inner = srgb_blended_color(fg, scheme.surface, 0.12);
    let target = srgb_blended_color(fg, inner, 0.12);
    let stacked_nominal = 1.0 - (1.0 - 0.12) * (1.0 - 0.12);
    assert_eq!(
        disc_colour(&app, discs[1]),
        srgb_matched_color_to(fg, scheme.surface, target, stacked_nominal),
        "stacked focus+overlay disc matches the double sRGB blend"
    );
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(50));

    // Single slider hover: nominal 0.08 by state.
    let single_discs = overlay_discs(&app, single);
    assert_eq!(single_discs.len(), 1, "single slider has one disc");
    let single_centre = settle_centre(&mut app, single);
    // The single thumb at 0.25 sits 72 dp from the slider's left edge.
    let (_, single_size) = laid_out_centre(&app, single);
    let thumb_at = bevy::math::Vec2::new(
        single_centre.x - single_size.x / 2.0 + 72.0,
        single_centre.y,
    );
    move_mouse(&mut app, window, thumb_at);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        disc_colour(&app, single_discs[0]),
        srgb_matched_color(fg, scheme.surface, 0.08),
        "single-slider hover disc is sRGB-matched at the hovered nominal 0.08"
    );
}

/// A runtime theme switch re-solves the disc alpha for the new
/// scheme (pattern from `tests/disabled_theme_switch.rs`) without
/// repainting on idle frames afterwards.
#[test]
fn slider_overlay_disc_resolves_on_theme_switch_without_idle_writes() {
    use bevy::ecs::change_detection::DetectChanges as _;
    use bevy_ui_material::foundations::color::SemanticToken;
    use bevy_ui_material::foundations::state_layer::srgb_matched_color;
    use bevy_ui_material::foundations::theme::ThemeMode;

    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (theme switch)");
    let end_disc = discs[1];
    let centres = sorted_handle_centres(&mut app, slider);
    move_mouse(&mut app, window, centres[1]);
    tick(&mut app, Duration::from_millis(200));
    let light = disc_colour_of(&app, end_disc);
    let light_scheme = current_theme(&app).color_scheme();
    assert_eq!(
        light,
        srgb_matched_color(
            light_scheme.color(SemanticToken::Primary),
            light_scheme.surface,
            0.12
        ),
        "light-theme disc is solved for the light scheme"
    );

    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .mode = ThemeMode::Dark;
    tick(&mut app, Duration::from_millis(50));
    app.update();
    let dark_scheme = current_theme(&app).color_scheme();
    let dark = disc_colour_of(&app, end_disc);
    assert_eq!(
        dark,
        srgb_matched_color(
            dark_scheme.color(SemanticToken::Primary),
            dark_scheme.surface,
            0.12
        ),
        "switching to the dark theme re-solves the disc colour"
    );
    assert_ne!(
        dark, light,
        "the re-solved colour differs from the light solve"
    );

    // Idle frames after the switch write nothing.
    let changed_tick = |app: &App| {
        app.world()
            .entity(end_disc)
            .get_ref::<bevy::ui::BackgroundColor>()
            .expect("disc background")
            .last_changed()
    };
    let settled = changed_tick(&app);
    app.update();
    app.update();
    assert_eq!(
        changed_tick(&app),
        settled,
        "settled disc colour is not rewritten per frame"
    );
}

/// Spawns the sample-shaped range slider (bounds 0..=100, 20/80)
/// in the real-picking harness.
fn sample_range_app() -> (App, Entity, Entity, Vec<Entity>) {
    let (mut app, window) = slider_picking_app();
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
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let discs = overlay_discs(&app, slider);
    assert_eq!(discs.len(), 2, "one disc per thumb (sequence)");
    (app, window, slider, discs)
}

fn visible_discs(app: &App, discs: &[Entity]) -> Vec<bool> {
    discs.iter().map(|d| disc_alpha(app, *d) > 0.01).collect()
}

/// The reported gesture sequence (hover lower, hover upper, drag
/// upper left, release, drag lower right, release, pointer away,
/// track click right of the upper thumb, pointer away) must leave
/// at most one disc painted at every step: Flutter paints the
/// hovered/selected thumb's disc plus the focused thumb's disc,
/// and selection and focus are the same thumb after a click
/// (`range_slider.dart:1601-1607,1859-1895`).
#[test]
fn range_gesture_sequence_keeps_at_most_one_disc() {
    let (mut app, window, slider, discs) = sample_range_app();
    let away = bevy::math::Vec2::new(400.0, 100.0);
    let drag_thumb = |app: &mut App, which: usize, dx: f32, expected: [bool; 2], label: &str| {
        let centres = sorted_handle_centres(app, slider);
        let from = centres[which];
        move_mouse(app, window, from);
        set_mouse_button(app, window, true);
        for frac in [0.25_f32, 0.5, 0.75, 1.0] {
            let p = from.lerp(from + bevy::math::Vec2::new(dx, 0.0), frac);
            move_mouse(app, window, p);
        }
        tick(app, Duration::from_millis(200));
        assert_eq!(
            visible_discs(app, &discs),
            expected.to_vec(),
            "{label} while dragging"
        );
        set_mouse_button(app, window, false);
        tick(app, Duration::from_millis(200));
        assert_eq!(
            visible_discs(app, &discs),
            expected.to_vec(),
            "{label} after release (focus disc)"
        );
    };

    let centres = sorted_handle_centres(&mut app, slider);
    move_mouse(&mut app, window, centres[0]);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![true, false],
        "hover lower shows the start disc only"
    );
    let centres = sorted_handle_centres(&mut app, slider);
    move_mouse(&mut app, window, centres[1]);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![false, true],
        "hover upper shows the end disc only"
    );
    drag_thumb(&mut app, 1, -40.0, [false, true], "drag upper left");
    drag_thumb(&mut app, 0, 40.0, [true, false], "drag lower right");
    move_mouse(&mut app, window, away);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![true, false],
        "pointer away keeps only the focused start disc"
    );

    // Track click right of the upper thumb: selects and focuses the
    // end thumb; after release and pointer-away only its disc stays.
    let (centre, size) = laid_out_centre(&app, slider);
    let left = centre.x - size.x / 2.0;
    let tap = bevy::math::Vec2::new(left + 24.0 + 0.95 * (size.x - 48.0), centre.y);
    move_mouse(&mut app, window, tap);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![false, true],
        "track click pressed shows the end disc only"
    );
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(200));
    move_mouse(&mut app, window, away);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![false, true],
        "after the track click and pointer-away only the end disc remains"
    );
    let focused = app
        .world()
        .get_resource::<bevy::input_focus::InputFocus>()
        .and_then(bevy::input_focus::InputFocus::get);
    let mut handles = thumb_handles(&app, slider);
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    assert_eq!(
        focused,
        Some(handles[1]),
        "the track click focuses the selected (end) thumb, not the root"
    );
}

/// Even if a press-focus resolution afterwards puts focus back on
/// the root (the track press target), range focus alone must not
/// keep the selected thumb's overlay disc alive: Flutter forwards
/// the overlay only on hover/press for range sliders, so after
/// release only the focused thumb's disc remains.
#[test]
fn range_root_focus_after_track_click_keeps_at_most_one_disc() {
    let (mut app, window, slider, discs) = sample_range_app();
    let (centre, size) = laid_out_centre(&app, slider);
    let left = centre.x - size.x / 2.0;
    let tap = bevy::math::Vec2::new(left + 24.0 + 0.95 * (size.x - 48.0), centre.y);
    move_mouse(&mut app, window, tap);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(200));
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(200));

    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(slider, bevy::input_focus::FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(200));
    move_mouse(&mut app, window, bevy::math::Vec2::new(400.0, 100.0));
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![true, false],
        "root focus keeps only the start focus disc (no selected-overlay revival)"
    );
}

/// Tabbing between the thumbs and blurring (click outside) each
/// leave at most the focused thumb's disc.
#[test]
fn range_tab_and_blur_keep_at_most_one_disc() {
    use bevy::input_focus::{FocusCause, InputFocus};

    let (mut app, window, slider, discs) = sample_range_app();
    let mut handles = thumb_handles(&app, slider);
    handles.sort_by(|a, b| {
        laid_out_centre(&app, *a)
            .0
            .x
            .partial_cmp(&laid_out_centre(&app, *b).0.x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let away = bevy::math::Vec2::new(400.0, 100.0);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(handles[1], FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(50));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![false, true],
        "tab focus on the end thumb shows its disc only"
    );
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(slider, FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(50));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![true, false],
        "tab focus back on the root shows the start disc only"
    );

    // Blur with the pointer away: no disc remains.
    app.world_mut().resource_mut::<InputFocus>().clear();
    move_mouse(&mut app, window, away);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        visible_discs(&app, &discs),
        vec![false, false],
        "blur with the pointer away hides both discs"
    );

    // Click outside the slider: at most the focused disc may remain.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(handles[1], FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(50));
    move_mouse(&mut app, window, away);
    set_mouse_button(&mut app, window, true);
    tick(&mut app, Duration::from_millis(50));
    set_mouse_button(&mut app, window, false);
    tick(&mut app, Duration::from_millis(200));
    let visible = visible_discs(&app, &discs);
    assert!(
        visible.iter().filter(|v| **v).count() <= 1,
        "click outside leaves at most one disc, got {visible:?}"
    );
}

/// Painted colour of one overlay disc.
fn disc_colour_of(app: &App, disc: Entity) -> bevy::color::Color {
    app.world()
        .get::<bevy::ui::BackgroundColor>(disc)
        .expect("disc background")
        .0
}
