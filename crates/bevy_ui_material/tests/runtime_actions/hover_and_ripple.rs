use super::common::{
    assert_close, current_theme, hit_data, interaction, painted_of, pointer_at, ripple, root,
    test_app, tick,
};

use super::{
    click_pointer, filled_button, hover, move_pointer, observe_activate, observe_toggled,
    press_pointer, release_pointer, shadow_y,
};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use std::time::Duration;

use bevy::picking::events::PointerPress;

use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;

use bevy::ui::{BoxShadow, Pressed};

use bevy::ui_widgets::{ControlOrientation, Scrollbar};
use bevy::window::{CursorIcon, SystemCursorIcon, Window};
use bevy_ui_material::components::Md3TextFieldState;
use bevy_ui_material::components::actions::{
    CommonButton, Md3ButtonVariant, Md3CommonButton, Md3Fab, Md3IconButton,
};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::effects::{
    HOVER_ELEVATION_TRANSITION_SECS, HOVER_STATE_ALPHA, HOVER_STATE_FADE_SECS, Md3RipplePhase,
    PRESSED_STATE_ALPHA, PRESSED_STATE_FADE_SECS, RIPPLE_FADE_OUT_CANCEL_SECS,
    RIPPLE_FADE_OUT_CONFIRM_SECS, RIPPLE_HELD_PROGRESS,
};

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::state_layer::{HOVER_OPACITY, PRESSED_OPACITY};

use bevy_ui_material::{Md3RippleState, SemanticToken};
#[test]
fn hover_fades_the_state_layer_and_raises_elevation_without_activating() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // One widget per rendering family: elevated button (shadow), icon button,
    // FAB, and a toggle button (selection must stay untouched by hover).
    let elevated = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Edit")
            .variant(Md3ButtonVariant::Elevated)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Pin")
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let elevated_activations = observe_activate(&mut app, elevated);
    let icon_activations = observe_activate(&mut app, icon);
    let fab_activations = observe_activate(&mut app, fab);
    let toggles = observe_toggled(&mut app, toggle);

    // Material Design 3 shows an 8 % hover state layer and nothing else:
    // https://m3.material.io/foundations/interaction/states/state-layers.
    // Flutter fades that layer in over 50 ms
    // (`ink_well.dart` › `getFadeDurationForType`); the crate mirrors both the
    // target opacity (`src/foundations/state_layer.rs:12`) and the fade
    // (`Md3StateLayerFade`).
    for entity in [elevated, icon, fab, toggle] {
        hover(&mut app, entity, true);

        let state = interaction(&app, entity);
        assert!(state.hovered, "hover must reach the interaction state");
        assert!(!state.pressed, "hover alone must not press the widget");
        assert_close(
            state.state_layer_alpha(),
            HOVER_OPACITY,
            1.0e-5,
            "hover state-layer alpha",
        );
        // The rendered overlay starts at the previous opacity and fades in.
        assert_close(
            ripple(&app, entity).state_alpha,
            0.0,
            1.0e-5,
            "hover fade starts at rest",
        );
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_STATE_FADE_SECS / 2.0),
        );
        assert_close(
            ripple(&app, entity).state_alpha,
            HOVER_STATE_ALPHA * 0.5,
            1.0e-5,
            "hover fade midpoint",
        );
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_STATE_FADE_SECS / 2.0),
        );
        assert_close(
            ripple(&app, entity).state_alpha,
            HOVER_STATE_ALPHA,
            1.0e-5,
            "hover fade end",
        );
        // Hovering must not start the radial ripple: it is a finished, static
        // overlay (`Md3RippleState::advance` returns early at 1.0,
        // `src/effects/ripple.rs`), so idle frames stay animation-free.
        assert_close(
            ripple(&app, entity).ripple_progress,
            1.0,
            1.0e-5,
            "hover must not replay the ripple",
        );
        assert!(
            app.world().entity(entity).get::<Pressed>().is_none(),
            "hover must not insert the Pressed marker"
        );
    }

    // Hover is feedback, not activation: no `Activate`, no toggle, and the
    // toggle button keeps its unselected state.
    assert_eq!(elevated_activations.load(Ordering::SeqCst), 0);
    assert_eq!(icon_activations.load(Ordering::SeqCst), 0);
    assert_eq!(fab_activations.load(Ordering::SeqCst), 0);
    assert!(toggles.lock().expect("toggle log").is_empty());
    assert!(app.world().entity(toggle).get::<Md3Selected>().is_none());
    assert!(
        !app.world()
            .entity(toggle)
            .get::<CommonButton>()
            .expect("toggle spec")
            .is_selected()
    );

    // Hover raises the elevation binding: ElevatedButton 1 -> 3 dp
    // (`elevated_button.dart` › `_ElevatedButtonDefaultsM3.elevation`), FAB
    // 6 -> 8 dp (`floating_action_button.dart` › `hoverElevation`). Flat
    // surfaces (level 0) never gain a shadow. The shadow itself interpolates
    // over 200 ms, so let the transitions settle before sampling them.
    tick(
        &mut app,
        Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
    );
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, elevated))
            .get::<ThemeElevation>()
            .expect("elevation binding"),
        ThemeElevation::new(ElevationLevel::Level2),
        "elevated button hovers from level 1 to level 2 (3 dp)"
    );
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, fab))
            .get::<ThemeElevation>()
            .expect("fab elevation"),
        ThemeElevation::new(ElevationLevel::Level4),
        "FAB hovers from level 3 (6 dp) to level 4 (8 dp)"
    );
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, icon))
            .get::<ThemeElevation>()
            .expect("icon elevation"),
        ThemeElevation::new(ElevationLevel::Level0),
        "icon buttons stay flat on hover"
    );
    // Flutter `drawShadow` spot offsets: 3 dp projects to y≈3.90,
    // 8 dp to y≈10.39 (ambient layer stays centred at y=0).
    assert_close(
        shadow_y(&app, elevated),
        3.8958,
        1.0e-5,
        "hovered elevated shadow",
    );
    assert_close(shadow_y(&app, fab), 10.3888, 1.0e-5, "hovered FAB shadow");
    assert!(
        app.world()
            .entity(painted_of(&app, icon))
            .get::<BoxShadow>()
            .is_none(),
        "flat surfaces have no shadow"
    );

    // Leaving the widget fades the overlay out over 50 ms and restores the
    // resting elevation.
    for entity in [elevated, icon, fab, toggle] {
        hover(&mut app, entity, false);
        let state = interaction(&app, entity);
        assert!(!state.hovered, "leaving must clear hovered");
        assert_close(
            state.state_layer_alpha(),
            0.0,
            1.0e-5,
            "hover exit state-layer alpha",
        );
        assert_close(
            ripple(&app, entity).state_alpha,
            HOVER_STATE_ALPHA,
            1.0e-5,
            "hover exit fade starts at hover",
        );
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_STATE_FADE_SECS / 2.0),
        );
        assert_close(
            ripple(&app, entity).state_alpha,
            HOVER_STATE_ALPHA * 0.5,
            1.0e-5,
            "hover exit fade midpoint",
        );
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_STATE_FADE_SECS / 2.0),
        );
        assert_close(
            ripple(&app, entity).state_alpha,
            0.0,
            1.0e-5,
            "hover exit alpha",
        );
    }
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, elevated))
            .get::<ThemeElevation>()
            .expect("elevation binding"),
        ThemeElevation::new(ElevationLevel::Level1)
    );
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, fab))
            .get::<ThemeElevation>()
            .expect("fab elevation"),
        ThemeElevation::new(ElevationLevel::Level3)
    );
    tick(
        &mut app,
        Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
    );
    // Resting spot offsets: 1 dp sits at y≈1.30, 6 dp at y≈7.79.
    assert_close(
        shadow_y(&app, elevated),
        1.2986,
        1.0e-5,
        "resting elevated shadow",
    );
    assert_close(shadow_y(&app, fab), 7.7916, 1.0e-5, "resting FAB shadow");

    assert_eq!(elevated_activations.load(Ordering::SeqCst), 0);
    assert!(toggles.lock().expect("toggle log").is_empty());
}

#[test]
fn ripple_origin_follows_the_pointer_press_position() {
    // Flutter's `InkRipple` expands from the tap point
    // (`ink_ripple.dart`), not the widget centre. The press observer seeds
    // the centre origin; the ripple runtime corrects it from the gesture's
    // begin position against the measured rect on the first frame.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Edit")
            .variant(Md3ButtonVariant::Elevated)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Measured rect: centre (200, 200), size 100x40 (top-left 150,180).
    // The ripple paints on the action's painted inner surface
    // (md-buttons WP-2), so the measured rect belongs there.
    let painted = painted_of(&app, button);
    app.world_mut()
        .entity_mut(painted)
        .insert(bevy::ui::UiGlobalTransform::from_translation(Vec2::new(
            200.0, 200.0,
        )));
    app.world_mut()
        .entity_mut(painted)
        .get_mut::<bevy::ui::ComputedNode>()
        .expect("button layout node")
        .size = Vec2::new(100.0, 40.0);

    app.world_mut()
        .entity_mut(button)
        .insert(PickingInteraction::Pressed);
    app.world_mut().trigger(PointerPress {
        entity: button,
        pointer: pointer_at(Vec2::new(175.0, 190.0)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();

    // (175, 190) inside the rect is (0.25, 0.25) normalized.
    let origin = ripple(&app, button).ripple_origin;
    assert!(
        (origin.x - 0.25).abs() < 0.01 && (origin.y - 0.25).abs() < 0.01,
        "ripple expands from the press point, got {origin:?}"
    );
    // On the press frame the eased radius progress is still ~0, so
    // Flutter's justified centre (`ink_ripple.dart:240-244`) coincides
    // with the press point; it migrates toward the box centre only as
    // the disc grows (pinned numerically in
    // `ripple_centre_and_fade_out_radius_match_flutter_at_every_hold`).
    let justified = ripple(&app, button).justified_ripple_origin();
    assert!(
        (justified.x - origin.x).abs() < 0.01 && (justified.y - origin.y).abs() < 0.01,
        "fresh press starts at the press point, got {justified:?}"
    );
}

#[test]
fn ripple_centre_and_fade_out_radius_match_flutter_at_every_hold() {
    // Flutter (`material/ink_ripple.dart`): the splash centre lerps from
    // the press point to the box centre by `Curves.ease(controller)`
    // (`:240-244`, the same eased fraction as the radius tween `:157-158`),
    // and the radius tween ends at `target + 5` — `confirm()` only
    // accelerates the controller over the remaining `225 ms` fraction
    // (`:199-201`), there is no fade-out radius sweep. Modelled on a
    // `100x40` button pressed at `(0.25, 0.25)`, the previous Bevy
    // behaviour (fixed press origin + radius sweeping to `1.0` over the
    // fade) read: centre stuck at `(0.25, 0.25)` even at `1 s` held
    // (Flutter: `(0.5, 0.5)`), and shader progress `0.83..0.97` at
    // release+300 ms depending on hold (Flutter: the `0.5` park).
    let mut state = Md3RippleState::new(SemanticToken::Primary);
    state.press(Vec2::new(0.25, 0.25));

    state.advance(0.1);
    let centre = state.justified_ripple_origin();
    assert!(
        (0.27..0.28).contains(&centre.x),
        "justified centre at held 100 ms: {centre:?} (ease(0.1) ≈ 0.095)"
    );

    state.advance(0.9);
    assert_eq!(state.phase, Md3RipplePhase::Held);
    assert_eq!(
        state.justified_ripple_origin(),
        Vec2::splat(0.5),
        "the held splash centres on the box at 1 s"
    );
    assert_close(
        state.ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "held splash parks at the final radius",
    );

    state.release();
    state.advance(0.3);
    assert_close(
        state.ripple_alpha(),
        0.5,
        1.0e-5,
        "alpha half drained at release+300 ms (Interval drain)",
    );
    assert_close(
        state.ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "radius rests at the park through the fade-out (old sweep read 0.9)",
    );

    // Quick tap: hold 100 ms, release, +100 ms — controller
    // `0.1 + 100/225 ≈ 0.544` (`ease ≈ 0.84`): shader progress ≈0.45,
    // centre ≈84 % of the way to the box centre, alpha still full;
    // +300 ms the radius rests at the park (old sweep read ≈0.93).
    let mut tap = Md3RippleState::new(SemanticToken::Primary);
    tap.press(Vec2::new(0.25, 0.25));
    tap.advance(0.1);
    tap.release();
    tap.advance(0.1);
    assert!(
        (0.43..0.46).contains(&tap.ripple_progress),
        "tap radius at release+100 ms: {}",
        tap.ripple_progress
    );
    let centre = tap.justified_ripple_origin();
    assert!(
        (0.45..0.47).contains(&centre.x),
        "tap centre at release+100 ms: {centre:?}"
    );
    assert_close(tap.ripple_alpha(), 1.0, 1.0e-5, "fade-out interval plateau");
    tap.advance(0.2);
    assert_close(
        tap.ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "tap radius rests at the park at release+300 ms",
    );
    assert_close(
        tap.ripple_alpha(),
        0.5,
        1.0e-5,
        "tap alpha at release+300 ms",
    );
}

#[test]
fn hover_drives_the_window_cursor_icon() {
    // `sync_bevy_ui_interaction_system` tracks the hovered entity and writes
    // `CursorIcon` onto window entities: pointer for buttons (Flutter
    // `SystemMouseCursors.click`), text for text fields, resize along the
    // track axis for scrollbars, default elsewhere.
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Edit");
    let window = app.world_mut().spawn(Window::default()).id();
    let text_field = app
        .world_mut()
        .spawn((Md3TextFieldState::default(), PickingInteraction::default()))
        .id();
    let scrollbar = app
        .world_mut()
        .spawn((
            Scrollbar::new(button, ControlOrientation::Horizontal, 48.0),
            PickingInteraction::default(),
        ))
        .id();
    app.update();

    let cursor_of = |app: &App| {
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor icon")
            .clone()
    };

    hover(&mut app, button, true);
    let expected_button_cursor = if cfg!(target_arch = "wasm32") {
        SystemCursorIcon::Pointer
    } else {
        SystemCursorIcon::default()
    };
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(expected_button_cursor),
        "buttons hover with the adaptive clickable cursor (web click, native basic)"
    );

    hover(&mut app, text_field, true);
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::Text),
        "text fields hover with the text cursor"
    );
    hover(&mut app, text_field, false);
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default()),
        "leaving returns to the default cursor"
    );

    hover(&mut app, scrollbar, true);
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default()),
        "scrollbars hover with the basic arrow (Flutter RawScrollbar mouseCursor)"
    );
    hover(&mut app, scrollbar, false);
    assert_eq!(
        cursor_of(&app),
        CursorIcon::System(SystemCursorIcon::default()),
        "leaving the scrollbar returns to the default cursor"
    );
}

/// WP-27-1/F-27: with Bevy's picking `CursorIconPlugin` registered
/// (the canonical owner, probe on), the Md3 interaction sync stamps
/// `EntityCursor` on the hovered button instead of writing the
/// window cursor itself, and removes the stamp on unhover. The
/// plugin's own window write needs picking hover state this headless
/// harness does not produce, so the window assertion is only that
/// the legacy Md3 writer stayed silent (no Pointer hand from it).
#[test]
fn cursor_icon_plugin_gates_the_md3_window_writer() {
    use bevy::picking::cursor::{CursorIconPlugin, EntityCursor};

    let mut app = test_app();
    app.add_plugins(CursorIconPlugin);
    bevy_ui_foundation::refresh_native_cursor_icon_active(&mut app);
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Edit");
    let window = app.world_mut().spawn(Window::default()).id();
    app.update();
    app.world_mut()
        .entity_mut(button)
        .insert(bevy_ui_material::core::interaction::Md3MouseCursor::clickable());

    hover(&mut app, button, true);
    assert_eq!(
        app.world().get::<EntityCursor>(button),
        Some(&EntityCursor::System(SystemCursorIcon::Pointer)),
        "buttons publish their cursor as an EntityCursor stamp (F-27)"
    );
    assert_ne!(
        app.world().get::<CursorIcon>(window),
        Some(&CursorIcon::System(SystemCursorIcon::Pointer)),
        "the Md3 writer must not write the window while CursorIconPlugin owns it"
    );

    hover(&mut app, button, false);
    assert!(
        app.world().get::<EntityCursor>(button).is_none(),
        "unhover removes the Md3 stamp"
    );
}

/// Shared setup for the press/ripple phase tests below: a button in an app
/// with its activation observer attached, plus cheap tick sequences that
/// rebuild the exact pre-state each later phase used to inherit from the
/// preceding phase (`tick` clamps a single delta to 250 ms, so long holds
/// are stepped in the same increments as the original test).
struct RippleRig {
    app: App,
    button: bevy::ecs::entity::Entity,
    activations: Arc<AtomicUsize>,
}

impl RippleRig {
    fn spawn() -> Self {
        let mut app = test_app();
        let parent = root(&mut app);
        let button = filled_button(&mut app, parent, "Ripple");
        app.update();
        let activations = observe_activate(&mut app, button);
        Self {
            app,
            button,
            activations,
        }
    }

    /// Pressed and held to 200 ms (37 ms + 63 ms + the 100 ms half of the
    /// pressed fade), with no assertions along the way.
    fn hold_to_200ms(&mut self) {
        press_pointer(&mut self.app, self.button);
        tick(&mut self.app, Duration::from_millis(37));
        tick(&mut self.app, Duration::from_millis(63));
        tick(
            &mut self.app,
            Duration::from_secs_f32(PRESSED_STATE_FADE_SECS / 2.0),
        );
    }

    /// Held past the 1 s crawl: parked at the held ripple progress.
    fn hold_to_parked(&mut self) {
        self.hold_to_200ms();
        tick(&mut self.app, Duration::from_millis(200));
        tick(&mut self.app, Duration::from_millis(250));
        tick(&mut self.app, Duration::from_millis(250));
        tick(&mut self.app, Duration::from_millis(250));
    }
}

#[test]
fn press_starts_the_ripple_and_pressed_layer_fades_in() {
    let RippleRig {
        mut app,
        button,
        activations,
    } = RippleRig::spawn();
    // `PointerPress` inserts `Pressed` (`bevy_ui_widgets-0.20.1/src/button.rs:78-100`)
    // and the ripple observer raises the 10 % pressed state layer
    // (`src/effects/ripple.rs:207-211`, `PRESSED_OPACITY` at
    // `src/foundations/state_layer.rs:16`).
    press_pointer(&mut app, button);

    assert!(
        app.world().entity(button).get::<Pressed>().is_some(),
        "holding the primary button inserts Pressed"
    );
    let state = interaction(&app, button);
    assert!(state.pressed, "the picking state is mirrored into pressed");
    assert!(
        state.hovered,
        "the bridge unions hover into pressed: a pressed pointer still hovers"
    );
    assert_close(
        state.state_layer_alpha(),
        PRESSED_OPACITY,
        1.0e-5,
        "pressed state-layer alpha",
    );
    // Flutter fades the pressed layer in over 200 ms
    // (`ink_well.dart` › `getFadeDurationForType`, pressed case); the fade
    // starts at the resting opacity recorded by the press observer.
    assert_close(
        ripple(&app, button).state_alpha,
        0.0,
        1.0e-5,
        "pressed fade starts at rest",
    );
    assert_close(
        ripple(&app, button).ripple_progress,
        0.0,
        1.0e-5,
        "a press restarts the ripple",
    );
    assert_eq!(
        activations.load(Ordering::SeqCst),
        0,
        "pressing alone must not activate (activation happens on PointerClick)"
    );

    // Flutter `InkRipple` (`material/ink_ripple.dart`): the fade-in runs
    // 75 ms while the unconfirmed radius eases out over the 1 s crawl
    // (`Curves.ease`, `ink_ripple.dart:19,152`), and a still-held ripple
    // then persists at the held shader progress instead of draining to
    // completion. The state-layer fade
    // reaches half its target after 100 ms of the 200 ms pressed fade.
    // Half-way through the 75 ms fade-in the ripple is about half visible.
    tick(&mut app, Duration::from_millis(37));
    let fade_in = ripple(&app, button).fade_in_alpha();
    assert!(
        (0.4..0.6).contains(&fade_in),
        "fade-in midpoint at 37 ms: {fade_in}"
    );
    assert!(
        ripple(&app, button).ripple_alpha() > 0.0,
        "the ripple is already visible during fade-in"
    );

    tick(&mut app, Duration::from_millis(63));
    // Stacked highlights (re-audit A02): the settled hover layer (0.08)
    // stays painted under the pressed highlight, whose 200 ms fade is
    // halfway (component 0.05) — composed 1-(1-0.08)*(1-0.05) = 0.126,
    // not the single-layer 0.05.
    assert_close(
        ripple(&app, button).state_alpha,
        0.126,
        1.0e-5,
        "pressed fade midpoint under the hover layer",
    );
    let at_100ms = ripple(&app, button);
    assert_eq!(at_100ms.phase, Md3RipplePhase::Expanding);
    // On Flutter's unconfirmed clock the radius controller reads
    // 100 ms / 1 s at this point, so `Curves.ease` has only reached
    // ≈0.095 (the old 225 ms clock read ≈0.74 here).
    assert!(
        at_100ms.radius_progress() > 0.08 && at_100ms.radius_progress() < 0.11,
        "radius ease at 100 ms: {}",
        at_100ms.radius_progress()
    );
    assert!(
        at_100ms.ripple_progress < RIPPLE_HELD_PROGRESS,
        "shader progress still growing at 100 ms: {}",
        at_100ms.ripple_progress
    );
    assert_eq!(at_100ms.fade_in_alpha(), 1.0, "75 ms fade-in has completed");
    assert!(at_100ms.ripple_alpha() > 0.0);

    tick(
        &mut app,
        Duration::from_secs_f32(PRESSED_STATE_FADE_SECS / 2.0),
    );
    assert_close(
        ripple(&app, button).state_alpha,
        (1.0 - HOVER_STATE_ALPHA).mul_add(-(1.0 - PRESSED_STATE_ALPHA), 1.0),
        1.0e-5,
        "pressed fade end stacks hover 0.08 under pressed 0.10 (0.172)",
    );
    let at_200ms = ripple(&app, button);
    assert!(
        at_200ms.ripple_progress > at_100ms.ripple_progress
            && at_200ms.ripple_progress <= RIPPLE_HELD_PROGRESS,
        "ripple after 200 ms: {}",
        at_200ms.ripple_progress
    );
    // Frozen clocks must not advance the animation at all.
    tick(&mut app, Duration::ZERO);
    assert_close(
        ripple(&app, button).ripple_progress,
        at_200ms.ripple_progress,
        1.0e-5,
        "zero-length frame",
    );
}

#[test]
fn held_ripple_crawls_and_parks_at_the_held_progress() {
    let mut rig = RippleRig::spawn();
    rig.hold_to_200ms();
    let RippleRig {
        mut app, button, ..
    } = rig;
    // Holding past 400 ms is still inside Flutter's 1 s unconfirmed crawl
    // (`ease(0.4) ≈ 0.68`, shader progress ≈0.39 of the 0.5 park); the
    // Flutter-model alpha stays at 1.0 for as long as the press lasts.
    tick(&mut app, Duration::from_millis(200));
    let crawling = ripple(&app, button);
    assert_eq!(crawling.phase, Md3RipplePhase::Expanding);
    assert!(
        (0.38..0.40).contains(&crawling.ripple_progress),
        "shader progress at 400 ms: {}",
        crawling.ripple_progress
    );
    assert_close(
        crawling.ripple_alpha(),
        1.0,
        1.0e-5,
        "held ripple stays visible",
    );
    assert!(crawling.is_visible());

    // Past the 1 s crawl the ripple parks at the held progress. (Stepped
    // in 250 ms ticks: `tick` clamps a single delta to the 250 ms
    // `Time<Virtual>` max, so one 1 s tick would only advance 250 ms.)
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    let held = ripple(&app, button);
    assert_eq!(held.phase, Md3RipplePhase::Held);
    assert_close(
        held.ripple_alpha(),
        1.0,
        1.0e-5,
        "held ripple stays visible",
    );
    assert_close(
        ripple(&app, button).ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "held ripple does not drain while pressed",
    );
    assert_close(
        ripple(&app, button).state_alpha,
        (1.0 - HOVER_STATE_ALPHA).mul_add(-(1.0 - PRESSED_STATE_ALPHA), 1.0),
        1.0e-5,
        "hover under pressed (0.172) stays for as long as the pointer is down",
    );
}

#[test]
fn release_settles_pressed_layer_and_fades_the_ripple_out() {
    let mut rig = RippleRig::spawn();
    rig.hold_to_parked();
    let RippleRig {
        mut app,
        button,
        activations,
    } = rig;
    // Releasing while still hovering fades the deactivating pressed highlight
    // out over 200 ms and settles on the hover alpha (`resting_alpha`,
    // `src/effects/ripple.rs`), removing `Pressed`
    // (`bevy_ui_widgets-0.20.1/src/button.rs:102-113`).
    release_pointer(&mut app, button);
    assert!(
        app.world().entity(button).get::<Pressed>().is_none(),
        "release clears the Pressed marker"
    );
    let released = interaction(&app, button);
    assert!(released.hovered);
    assert!(!released.pressed);
    assert_close(
        released.state_layer_alpha(),
        HOVER_OPACITY,
        1.0e-5,
        "release falls back to hover",
    );
    assert_close(
        ripple(&app, button).state_alpha,
        (1.0 - HOVER_STATE_ALPHA).mul_add(-(1.0 - PRESSED_STATE_ALPHA), 1.0),
        1.0e-5,
        "release starts the fade from the stacked hover+pressed overlay (0.172)",
    );
    tick(
        &mut app,
        Duration::from_secs_f32(PRESSED_STATE_FADE_SECS / 2.0),
    );
    // Halfway through the pressed fade-out the pressed component is at
    // half progress (0.05) over the settled hover layer: composed 0.126
    // (the two highlight controllers crossfade independently).
    assert_close(
        ripple(&app, button).state_alpha,
        0.126,
        1.0e-5,
        "release fade midpoint",
    );
    tick(
        &mut app,
        Duration::from_secs_f32(PRESSED_STATE_FADE_SECS / 2.0),
    );
    assert_close(
        ripple(&app, button).state_alpha,
        HOVER_STATE_ALPHA,
        1.0e-5,
        "release settles on the hover overlay",
    );

    // The confirmed ripple fade-out takes 375 ms (`ink_ripple.dart`): at
    // 200 ms after release it is still visibly on screen, and only the full
    // 375 ms drains it to the finished progress. The radius itself rests
    // at the held park for the whole fade-out (Flutter's tween ends at
    // `target + 5`, `ink_ripple.dart:158`) — previously this pin only
    // asserted `< 1.0` while the old sweep read ≈0.77 here — and the
    // splash centre sits on the box centre after the >1 s hold
    // (justification, `ink_ripple.dart:240-244`).
    let fading = ripple(&app, button);
    assert_eq!(fading.phase, Md3RipplePhase::FadingOutConfirmed);
    assert!(fading.confirmed);
    assert!(
        fading.ripple_alpha() > 0.0 && fading.ripple_progress < 1.0,
        "ripple still fading at 200 ms after release: alpha {} progress {}",
        fading.ripple_alpha(),
        fading.ripple_progress
    );
    assert_close(
        fading.ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "radius rests at the final radius through the fade-out",
    );
    let justified = fading.justified_ripple_origin();
    assert_close(
        justified.x,
        0.5,
        1.0e-5,
        "centre justified to the box centre during the long hold (x)",
    );
    assert_close(
        justified.y,
        0.5,
        1.0e-5,
        "centre justified to the box centre during the long hold (y)",
    );
    tick(
        &mut app,
        Duration::from_secs_f32(RIPPLE_FADE_OUT_CONFIRM_SECS - 0.2),
    );
    let done = ripple(&app, button);
    assert_eq!(done.phase, Md3RipplePhase::Idle);
    assert_close(
        done.ripple_progress,
        1.0,
        1.0e-5,
        "confirmed fade-out completes",
    );
    assert_eq!(done.ripple_alpha(), 0.0);

    // The ripple stays finished; there is no idle loop.
    tick(&mut app, Duration::from_secs(5));
    assert_close(
        ripple(&app, button).ripple_progress,
        1.0,
        1.0e-5,
        "idle ripple",
    );

    // A full press/click/release activates exactly once.
    click_pointer(&mut app, button);
    assert_eq!(activations.load(Ordering::SeqCst), 1);
}

#[test]
fn ripple_cancel_fades_out_over_75ms_when_the_press_leaves_the_widget() {
    // Flutter `ink_ripple.dart`: cancelling an unconfirmed splash (pointer
    // leaves the widget or the tap is cancelled past the slop) fades it out
    // over 75 ms instead of the confirmed 375 ms — through the same
    // `Interval(0.6, 1.0)` tween, preset to `1 - fadeIn.value`
    // (`ink_ripple.dart:193-195,208-218`), so after a completed fade-in
    // the alpha stays full for 45 ms and only drains over the last 30 ms.
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Cancel");
    app.update();

    press_pointer(&mut app, button);
    tick(&mut app, Duration::from_millis(250));
    // 250 ms into the 1 s unconfirmed crawl the ripple is still expanding.
    assert_eq!(ripple(&app, button).phase, Md3RipplePhase::Expanding);
    assert!(ripple(&app, button).is_visible());

    // Moving the held pointer out of the widget (`PickingInteraction::None`
    // while the `Pressed` marker is still down) cancels the splash.
    app.world_mut()
        .entity_mut(button)
        .insert(PickingInteraction::None);
    app.update();
    let cancelling = ripple(&app, button);
    assert_eq!(cancelling.phase, Md3RipplePhase::FadingOutCancelled);
    assert!(cancelling.cancelled);
    assert!(!cancelling.confirmed);

    // The fade-in completed during the 250 ms hold, so the cancel presets
    // the fade-out controller to 0 and the interval drain only starts at
    // 45 ms: at 37 ms the alpha is still full (previously pinned against a
    // plain linear drain, which read ≈0.5 here).
    tick(&mut app, Duration::from_millis(37));
    assert_close(
        ripple(&app, button).ripple_alpha(),
        1.0,
        1.0e-5,
        "cancel fade-out still in its interval at 37 ms",
    );
    tick(&mut app, Duration::from_millis(23));
    let mid = ripple(&app, button).ripple_alpha();
    assert!(
        (0.4..0.6).contains(&mid),
        "cancel fade-out midpoint at 60 ms: {mid}"
    );
    tick(
        &mut app,
        Duration::from_secs_f32(RIPPLE_FADE_OUT_CANCEL_SECS - 0.060),
    );
    let done = ripple(&app, button);
    assert_eq!(done.phase, Md3RipplePhase::Idle);
    assert_close(done.ripple_progress, 1.0, 1.0e-5, "cancelled ripple drains");
    assert_eq!(done.ripple_alpha(), 0.0);
    release_pointer(&mut app, button);

    // Dragging past the 8 dp tap slop cancels the same way.
    press_pointer(&mut app, button);
    tick(&mut app, Duration::from_millis(100));
    assert_ne!(ripple(&app, button).phase, Md3RipplePhase::Idle);
    move_pointer(&mut app, button, Vec2::new(48.0, 8.0));
    assert_eq!(
        ripple(&app, button).phase,
        Md3RipplePhase::FadingOutCancelled,
        "moving past the tap slop cancels the held ripple"
    );
    tick(
        &mut app,
        Duration::from_secs_f32(RIPPLE_FADE_OUT_CANCEL_SECS),
    );
    assert_eq!(ripple(&app, button).phase, Md3RipplePhase::Idle);
    release_pointer(&mut app, button);
}
