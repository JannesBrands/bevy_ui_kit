use super::common::{
    activate, children_of, current_theme, find_text, hit_data, pointer, scrim_for, spawn_ui,
    spawn_ui_frame, test_app, test_app_with_step, text_token,
};

use super::{
    advance_until_hidden, background_alpha, dismiss_log, display_of, observe_dismissed,
    press_pointer, settle_frames, ui_opacity, visibility_of,
};

use bevy::camera::visibility::{InheritedVisibility, Visibility};
use bevy::color::Alpha;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};

use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::text::TextColor;

use bevy::ui::{AlignItems, BoxShadow, Display, JustifyContent, PositionType, UiRect, Val, ZIndex};

use bevy_ui_foundation::{AnimatedPaddingState, EasingCurve};

use bevy_ui_material::components::containment::surfaces::Md3DialogInsetPadding;
use bevy_ui_material::components::containment::{
    DIALOG_BARRIER_ALPHA, DIALOG_BASIC_MAX_WIDTH_DP, DIALOG_BASIC_MIN_WIDTH_DP,
    DIALOG_INSET_PADDING, Md3Dialog, Md3DialogAlignment, Md3DialogState, dismiss,
};
use bevy_ui_material::foundations::breakpoints::SafeAreaInsets;

use bevy_ui_material::core::a11y::Md3FocusRing;
use bevy_ui_material::core::events::{Activate, DismissReason, RequestClose};

use bevy_ui_material::core::layout::{Md3EdgeInsets, Md3ZLayer};

use bevy_ui_material::{
    Dialog, ElevationLevel, Md3CommonButton, Md3InteractionState, Md3Theme, Md3ViewportContext,
    ModalDialog, ModalDialogBarrier, SemanticToken, ThemeElevation, ThemeShadowColor,
};

#[test]
fn dialog_opens_closes_and_emits_programmatic_dismissal() {
    // M3 dialogs are modal and start open when the app presents them. The
    // builder state is the runtime gate (`surfaces.rs:669-723`), and the
    // surface node mirrors it with `Display::Flex`/`Display::None`
    // (`surfaces.rs:934-952`).
    let mut app = test_app_with_step(Duration::from_millis(16));

    let hidden = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new().open(false).spawn(parent, theme)
    });
    let hidden_scrim = scrim_for(&mut app, hidden);
    let hidden_state = *app
        .world()
        .get::<Md3DialogState>(hidden)
        .expect("hidden dialog state");
    assert!(!hidden_state.open);
    assert_eq!(display_of(&app, hidden), Display::None);
    assert_eq!(visibility_of(&app, hidden), Visibility::Hidden);
    assert_eq!(display_of(&app, hidden_scrim), Display::None);
    app.update();
    // WP-29-1/F-12: the layout bridge no longer rewrites `Node::display`
    // to `Display::Flex` for a changed `Md3LayoutSpec`; the closed dialog
    // keeps `Display::None` together with its `Visibility::Hidden` guard
    // (`bevy_ui-0.20.1/src/picking_backend.rs:92`). A dialog spawned
    // closed no longer reappears without its scrim.
    assert_eq!(
        display_of(&app, hidden),
        Display::None,
        "a closed dialog stays Display::None after the layout bridge ran"
    );
    assert_eq!(
        visibility_of(&app, hidden),
        Visibility::Hidden,
        "a closed dialog stays hidden after the layout bridge ran"
    );
    assert_eq!(display_of(&app, hidden_scrim), Display::None);
    app.update();
    assert_eq!(display_of(&app, hidden), Display::None);
    assert_eq!(visibility_of(&app, hidden), Visibility::Hidden);
    assert_eq!(display_of(&app, hidden_scrim), Display::None);

    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Delete this task?")
            .supporting_text("This cannot be undone.")
            .spawn(parent, theme)
    });
    // Let the 150 ms entry fade settle before sampling settled alphas.
    settle_frames(&mut app, 14);
    let scrim = scrim_for(&mut app, dialog);

    let state = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert!(state.open);
    assert!(state.dismissible(), "dialogs are dismissible by default");
    assert_eq!(display_of(&app, dialog), Display::Flex);
    assert_eq!(visibility_of(&app, dialog), Visibility::Visible);
    assert_eq!(display_of(&app, scrim), Display::Flex);
    let scrim_alpha_before = background_alpha(&app, scrim);
    // Settled barrier alpha is the sRGB-matched solve of the M3
    // nominal (scrim at 32 %, `dialog.dart:1733-1739`) over the scheme
    // surface, not the nominal itself.
    let scheme = current_theme(&app).color_scheme();
    let expected_scrim_alpha = bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
        scheme.color(SemanticToken::Scrim),
        scheme.surface,
        DIALOG_BARRIER_ALPHA,
    );
    assert!((scrim_alpha_before - expected_scrim_alpha).abs() < f32::EPSILON);

    // Closing through the state machine: `Md3DialogState::dismiss` sets
    // `open = false` and emits `Md3Dismissed`. The shared dismissal observer
    // then fades the surface and scrim out together, so programmatic
    // dismissal no longer leaves a blocking overlay behind.
    let dismissals = observe_dismissed(&mut app, dialog);
    let mut closed = state;
    {
        let mut commands = app.world_mut().commands();
        closed.dismiss(&mut commands, dialog, DismissReason::Programmatic);
    }
    app.world_mut().entity_mut(dialog).insert(closed);
    app.update();

    let state = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert!(!state.open);
    assert!(!state.is_open());
    // The surface exit fade (150 ms `Curves.easeOut`) is still running in
    // the dismissal frame: Flutter's `DialogRoute` animates out before the
    // route leaves the tree, so the dialog must not collapse instantly.
    assert_eq!(
        display_of(&app, dialog),
        Display::Flex,
        "the dialog animates out before hiding"
    );
    let dialog_opacity = ui_opacity(&app, dialog);
    assert!(
        dialog_opacity > 0.0 && dialog_opacity < 1.0,
        "mid-fade surface opacity is strictly between endpoints, got {dialog_opacity}"
    );
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Programmatic]);

    // Surface and scrim run the fade-out together before removal. Sampling
    // the scrim alpha proves the transition happened instead of an instant cut.
    let mut saw_fade = false;
    for _ in 0..40 {
        app.update();
        let alpha = background_alpha(&app, scrim);
        if alpha > 0.0 && alpha < scrim_alpha_before - f32::EPSILON {
            saw_fade = true;
        }
        if display_of(&app, scrim) == Display::None {
            break;
        }
    }
    assert!(advance_until_hidden(&mut app, dialog, 40));
    assert_eq!(display_of(&app, dialog), Display::None);
    assert_eq!(visibility_of(&app, dialog), Visibility::Hidden);
    assert!(saw_fade, "the scrim fades out instead of disappearing");
    assert_eq!(
        display_of(&app, scrim),
        Display::None,
        "the scrim is removed once the exit fade settles"
    );
}

#[test]
fn dialog_scrim_activate_dismisses_with_outside_click_reason() {
    // The scrim owns the dismiss observer; `Activate` is the semantic path the
    // crate documents for programmatic dismissal (`surfaces.rs:1021-1044`).
    // M3: tapping the scrim closes a dismissible dialog.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Dialog").spawn(parent, theme)
    });
    let locked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().dismissible(false).spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    let locked_scrim = scrim_for(&mut app, locked);
    let dismissals = observe_dismissed(&mut app, dialog);
    let locked_dismissals = observe_dismissed(&mut app, locked);
    // Settle the 150 ms entry fade so the exit fade runs from opacity 1.
    settle_frames(&mut app, 14);

    app.world_mut().trigger(Activate { entity: scrim });
    app.update();

    let state = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert!(!state.open);
    // The 150 ms exit fade runs before the surface hides.
    assert_eq!(display_of(&app, dialog), Display::Flex);
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::OutsideClick]);
    assert!(
        advance_until_hidden(&mut app, dialog, 40),
        "the dialog surface hides once its exit fade settles"
    );
    assert_eq!(visibility_of(&app, dialog), Visibility::Hidden);
    assert!(
        advance_until_hidden(&mut app, scrim, 40),
        "the scrim is removed after its exit fade"
    );

    // Re-activating a dismissed scrim is a no-op: the observer returns early
    // for `!state.open` (`surfaces.rs:1005-1007`).
    activate(&mut app, scrim);
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::OutsideClick]);

    // A non-dismissible dialog ignores the scrim entirely, matching the M3
    // rule that blocking decision surfaces only close through their actions.
    activate(&mut app, locked_scrim);
    let state = *app
        .world()
        .get::<Md3DialogState>(locked)
        .expect("locked dialog state");
    assert!(state.open);
    assert_eq!(display_of(&app, locked), Display::Flex);
    assert_eq!(display_of(&app, locked_scrim), Display::Flex);
    assert!(dismiss_log(&locked_dismissals).is_empty());
}

#[test]
fn dialog_pointer_click_dismisses_only_when_targeting_the_scrim() {
    // `on_md3_dialog_scrim_clicked` requires the click to target the scrim
    // itself; clicks inside the dialog bubble to the scrim but are contained
    // (`surfaces.rs:1046-1072`, `surfaces.rs:1113-1127`). This mirrors Flutter:
    // `barrierDismissible` only reacts to barrier taps
    // (`dialog.dart:1528`, `dialog.dart:1624`).
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Content").spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    let dismissals = observe_dismissed(&mut app, dialog);
    let title = children_of(&app, dialog)
        .into_iter()
        .next()
        .expect("dialog title child");

    // A press/click on dialog content must not be an outside click.
    app.world_mut().trigger(PointerPress {
        entity: title,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.world_mut().trigger(PointerClick {
        entity: title,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open
    );
    assert_eq!(display_of(&app, dialog), Display::Flex);
    assert!(dismiss_log(&dismissals).is_empty());

    // A direct click on the scrim closes the dialog.
    app.world_mut().trigger(PointerClick {
        entity: scrim,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open
    );
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::OutsideClick]);
}

#[test]
fn dialog_barrier_press_and_request_close_map_to_outside_click_and_escape() {
    // The stock `ModalDialogBarrier` turns a scrim press into `RequestClose`
    // (`bevy_ui_widgets-0.20.1/src/modal.rs:49-65`). The crate records the
    // press first (`surfaces.rs:1169-1177`) and maps a queued barrier press to
    // `OutsideClick`, every other request to `Escape` (`surfaces.rs:1074-1111`).
    let mut app = test_app();
    let pressed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Press").spawn(parent, theme)
    });
    let escaped = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Escape").spawn(parent, theme)
    });
    let locked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().dismissible(false).spawn(parent, theme)
    });
    let pressed_scrim = scrim_for(&mut app, pressed);
    let escaped_scrim = scrim_for(&mut app, escaped);
    let locked_scrim = scrim_for(&mut app, locked);
    let pressed_dismissals = observe_dismissed(&mut app, pressed);
    let escaped_dismissals = observe_dismissed(&mut app, escaped);
    let locked_dismissals = observe_dismissed(&mut app, locked);

    // Real pointer path: `PointerPress` on the barrier → `RequestClose`.
    press_pointer(&mut app, pressed_scrim);
    assert!(
        !app.world()
            .get::<Md3DialogState>(pressed)
            .expect("dialog state")
            .open
    );
    assert_eq!(
        dismiss_log(&pressed_dismissals),
        vec![DismissReason::OutsideClick]
    );

    // Keyboard path: `Escape` on the focused barrier only raises
    // `RequestClose` with the same source entity
    // (`bevy_ui_widgets-0.20.1/src/modal.rs:67-81`).
    app.world_mut().trigger(RequestClose {
        source: escaped_scrim,
    });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(escaped)
            .expect("dialog state")
            .open
    );
    assert_eq!(
        dismiss_log(&escaped_dismissals),
        vec![DismissReason::Escape]
    );

    // Non-dismissible dialogs ignore the request.
    app.world_mut().trigger(RequestClose {
        source: locked_scrim,
    });
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(locked)
            .expect("dialog state")
            .open
    );
    assert!(dismiss_log(&locked_dismissals).is_empty());
}

#[test]
fn dialog_is_modal_and_moves_focus_into_the_surface_after_the_spawn_delay() {
    // `Md3Dialog` wires the stock modal dialog: the surface carries `Dialog` +
    // `ModalDialog` + a modal `TabGroup`, the scrim carries
    // `ModalDialogBarrier` (`surfaces.rs:895-908`, `surfaces.rs:820-846`).
    // `bevy_ui_widgets` then moves focus to the last focusable descendant
    // 0.1 s after the surface is added
    // (`bevy_ui_widgets-0.20.1/src/modal.rs:83-129`).
    let mut app = test_app_with_step(Duration::from_millis(250));
    let theme = current_theme(&app);
    let mut dialog = Entity::PLACEHOLDER;
    let action;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|children| {
            dialog = Md3Dialog::new()
                .title("End session")
                .spawn(children, &theme);
        });
        action = Md3CommonButton::new("End").spawn(&mut commands, dialog, &theme);
    }
    app.world_mut().flush();

    assert!(app.world().get::<Dialog>(dialog).is_some());
    assert!(app.world().get::<ModalDialog>(dialog).is_some());
    let group = app
        .world()
        .get::<TabGroup>(dialog)
        .expect("dialog tab group");
    assert!(group.modal, "focus is trapped inside the dialog");
    assert!(
        app.world().get::<TabIndex>(action).is_some(),
        "the dialog action is a focusable descendant"
    );

    // M3 modal dialogs block the content below. In this headless app there is
    // no picking backend, so the occlusion is asserted structurally: the scrim
    // covers the viewport, is pickable, blocks lower entities, is hoverable,
    // and sits on the modal layer (`surfaces.rs:826-846`,
    // `src/core/layout.rs:111-133`).
    let scrim = scrim_for(&mut app, dialog);
    assert!(app.world().get::<ModalDialogBarrier>(scrim).is_some());
    let pickable = app
        .world()
        .get::<Pickable>(scrim)
        .expect("scrim is pickable");
    assert!(pickable.should_block_lower);
    assert!(pickable.is_hoverable);
    let scrim_node = app.world().get::<Node>(scrim).expect("scrim node");
    assert_eq!(scrim_node.position_type, PositionType::Absolute);
    assert_eq!(scrim_node.width, Val::Percent(100.0));
    assert_eq!(scrim_node.height, Val::Percent(100.0));
    assert_eq!(
        app.world().get::<ZIndex>(scrim),
        Some(&ZIndex(Md3ZLayer::ModalScrim.z_index()))
    );

    // Headless harness note: `TabNavigation::gather_focusable` skips subtrees
    // whose `InheritedVisibility` is false
    // (`bevy_input_focus-0.20.1/src/tab_navigation.rs:336-356`). Without a
    // `VisibilityPlugin` nothing propagates visibility, so the freshly spawned
    // button stays at `InheritedVisibility(false)` and the focus trap would
    // silently find no focusable entity. Set the propagated flag the real
    // `UiPlugin` would produce before advancing the clock.
    app.world_mut()
        .entity_mut(action)
        .insert(InheritedVisibility::VISIBLE);

    // First frame: the clock is still at 0, the 0.1 s delayed focus command
    // has not run yet.
    app.update();
    assert!(
        app.world().resource::<InputFocus>().get().is_none(),
        "focus must not jump before the modal spawn delay elapsed"
    );

    // Second frame (250 ms): focus lands on the dialog action, the a11y
    // systems mirror it into `Md3InteractionState` and the focus ring
    // (`src/core/a11y.rs:609-667`).
    app.update();
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(action),
        "focus enters the modal dialog"
    );
    assert!(
        app.world()
            .get::<Md3InteractionState>(action)
            .expect("action interaction state")
            .focused
    );
    assert!(
        app.world()
            .get::<Md3FocusRing>(action)
            .expect("action focus ring")
            .is_visible()
    );
}

#[test]
fn dialog_applies_flutter_inset_padding_and_min_width() {
    // Flutter `Dialog` pads its route with
    // `EdgeInsets.symmetric(horizontal: 40, vertical: 24)` and constrains the
    // surface to `minWidth: 280` (`dialog.dart`). The crate capped the width at
    // 92 % but had neither the inset nor the lower bound.
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().width(100.0).spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    assert_eq!(
        app.world().get::<Node>(scrim).expect("scrim node").padding,
        UiRect::new(
            Val::Px(DIALOG_INSET_PADDING.left),
            Val::Px(DIALOG_INSET_PADDING.right),
            Val::Px(DIALOG_INSET_PADDING.top),
            Val::Px(DIALOG_INSET_PADDING.bottom),
        )
    );
    // An explicit `.width(dp)` request stays tight; default dialogs are
    // loose (`Auto`, min 280 dp, no maximum — Flutter `dialog.dart:275`
    // only ever sets `minWidth`). The M3-recommended 560 dp cap is opt-in
    // via `.max_width(...)` and then bounds the surface on `Node` and spec.
    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.width, Val::Px(100.0));
    assert_eq!(node.min_width, Val::Px(DIALOG_BASIC_MIN_WIDTH_DP));
    assert_eq!(node.max_width, Val::Auto);

    let capped = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .width(700.0)
            .max_width(DIALOG_BASIC_MAX_WIDTH_DP)
            .spawn(parent, theme)
    });
    let capped_node = app.world().get::<Node>(capped).expect("capped node");
    assert_eq!(capped_node.width, Val::Px(700.0));
    assert_eq!(
        capped_node.max_width,
        Val::Px(DIALOG_BASIC_MAX_WIDTH_DP),
        "the opt-in cap applies when `.max_width(...)` is set"
    );

    // The inset is configurable per dialog.
    let custom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .inset_padding(Md3EdgeInsets::all(8.0))
            .spawn(parent, theme)
    });
    let custom_scrim = scrim_for(&mut app, custom);
    assert_eq!(
        app.world()
            .get::<Node>(custom_scrim)
            .expect("scrim node")
            .padding,
        UiRect::all(Val::Px(8.0))
    );

    // Full-screen dialogs ignore the inset and the basic minimum width.
    let full = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().full_screen().spawn(parent, theme)
    });
    let full_scrim = scrim_for(&mut app, full);
    assert_eq!(
        app.world()
            .get::<Node>(full_scrim)
            .expect("scrim node")
            .padding,
        UiRect::ZERO
    );
    assert_eq!(
        app.world()
            .get::<Node>(full)
            .expect("dialog node")
            .min_width,
        Val::Auto
    );
}

#[test]
fn dialog_mid_fade_inset_animation_and_reduced_motion_snap() {
    // Flutter `DialogRoute`: 150 ms both ways — `Curves.easeOut` for the
    // surface (`dialog.dart:1946-1947`), `Curves.ease` for the barrier
    // (`widgets/routes.dart:1869`) — plus `AnimatedPadding` over
    // 100 ms with `Curves.decelerate` for inset changes (`dialog.dart:306`).
    let mut app = test_app_with_step(Duration::from_millis(25));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Animated").spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    // F06: an initially open dialog plays Flutter's `DialogRoute` entry
    // fade from progress 0 (150 ms `easeOut`), so after the first 25 ms
    // frame the opacity is strictly inside (0, 1), not settled.
    let entry_opacity = ui_opacity(&app, dialog);
    assert!(
        (0.0..1.0).contains(&entry_opacity),
        "spawn plays the entry fade, got {entry_opacity}"
    );
    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset padding state");
    assert_eq!(inset.target, DIALOG_INSET_PADDING);
    assert_eq!(inset.current, DIALOG_INSET_PADDING);

    // Let the entry fade advance (the priming frame has dt 0) so the exit
    // fade below starts from a mid-entry value instead of exactly 0.
    settle_frames(&mut app, 2);
    app.world_mut().trigger(Activate { entity: scrim });
    app.update();
    settle_frames(&mut app, 2);
    let mid_opacity = ui_opacity(&app, dialog);
    assert!(
        (0.0..1.0).contains(&mid_opacity),
        "mid-fade (75 ms) surface opacity is strictly inside (0, 1), got {mid_opacity}"
    );
    // The barrier fades through its background alpha (the scrim is the
    // surface's ancestor, so node opacity would double-fade the
    // surface): mid-exit it sits strictly below the settled solve.
    let settled_scrim_alpha = bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
        bevy::color::Color::BLACK,
        current_theme(&app).color_scheme().surface,
        DIALOG_BARRIER_ALPHA,
    );
    let mid_scrim = background_alpha(&app, scrim);
    assert!(
        mid_scrim > 0.0 && mid_scrim < settled_scrim_alpha,
        "the barrier fades on the same clock, got {mid_scrim} against settled {settled_scrim_alpha}"
    );
    assert_eq!(display_of(&app, dialog), Display::Flex);
    assert!(advance_until_hidden(&mut app, dialog, 20));
    assert_eq!(visibility_of(&app, dialog), Visibility::Hidden);
    assert!(advance_until_hidden(&mut app, scrim, 20));

    // Reopen plays the entry fade on the same clock.
    {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::components::containment::surfaces::open_dialog(&mut commands, dialog);
    }
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(dialog)
            .expect("state")
            .open
    );
    assert_eq!(display_of(&app, dialog), Display::Flex);
    settle_frames(&mut app, 2);
    let entry_opacity = ui_opacity(&app, dialog);
    assert!(
        (0.0..1.0).contains(&entry_opacity),
        "mid-entry opacity is strictly inside (0, 1), got {entry_opacity}"
    );
    settle_frames(&mut app, 10);
    assert_eq!(ui_opacity(&app, dialog), 1.0);

    // Inset change: the scrim padding animates 40/24 -> 20/10 over 100 ms.
    app.world_mut()
        .entity_mut(dialog)
        .insert(Md3DialogInsetPadding::with_target(Md3EdgeInsets::axes(
            10.0, 20.0,
        )));
    app.update();
    settle_frames(&mut app, 1);
    let mid_padding = app.world().get::<Node>(scrim).expect("scrim node").padding;
    match mid_padding.left {
        Val::Px(left) => assert!(
            left > 20.0 && left < 40.0,
            "inset padding animates instead of jumping, got left={left}"
        ),
        other => panic!("expected pixel padding edge, got {other:?}"),
    }
    settle_frames(&mut app, 8);
    assert_eq!(
        app.world().get::<Node>(scrim).expect("scrim node").padding,
        UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(10.0), Val::Px(10.0)),
        "the inset animation settles on the requested padding"
    );

    // Reduced Motion snaps the exit in the dismissal frame.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.update();
    {
        let mut commands = app.world_mut().commands();
        dismiss(&mut commands, dialog, DismissReason::Programmatic);
    }
    app.update();
    assert_eq!(
        display_of(&app, dialog),
        Display::None,
        "reduced motion hides the dialog immediately"
    );
    app.update();
    assert_eq!(ui_opacity(&app, dialog), 0.0);
}

#[test]
fn dialog_barrier_and_escape_gates_are_independent() {
    // F11: Flutter's `barrierDismissible=false` blocks only the barrier tap
    // (`routes.dart:1717-1722`); Escape stays available, and vice versa.
    let mut app = test_app();
    let no_barrier = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .barrier_dismissible(false)
            .spawn(parent, theme)
    });
    let no_escape = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .escape_dismissible(false)
            .spawn(parent, theme)
    });
    let no_barrier_dismissals = observe_dismissed(&mut app, no_barrier);
    let no_escape_dismissals = observe_dismissed(&mut app, no_escape);

    // Barrier tap on `no_barrier` is ignored; Escape still closes it.
    let scrim = scrim_for(&mut app, no_barrier);
    app.world_mut().trigger(Activate { entity: scrim });
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(no_barrier)
            .expect("state")
            .open,
        "barrier_dismissible=false blocks the scrim tap"
    );
    assert!(dismiss_log(&no_barrier_dismissals).is_empty());
    app.world_mut().trigger(RequestClose { source: scrim });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(no_barrier)
            .expect("state")
            .open,
        "Escape still closes a barrier-locked dialog"
    );
    assert_eq!(
        dismiss_log(&no_barrier_dismissals),
        vec![DismissReason::Escape]
    );

    // Escape on `no_escape` is ignored; the barrier tap still closes it.
    let scrim = scrim_for(&mut app, no_escape);
    app.world_mut().trigger(RequestClose { source: scrim });
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(no_escape)
            .expect("state")
            .open,
        "escape_dismissible=false blocks Escape"
    );
    assert!(dismiss_log(&no_escape_dismissals).is_empty());
    app.world_mut().trigger(Activate { entity: scrim });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(no_escape)
            .expect("state")
            .open,
        "the barrier tap still closes an escape-locked dialog"
    );
    assert_eq!(
        dismiss_log(&no_escape_dismissals),
        vec![DismissReason::OutsideClick]
    );
}

#[test]
fn dialog_fullscreen_inset_animation_duration_is_zero() {
    // F12: Flutter full-screen dialogs use `insetAnimationDuration:
    // Duration.zero`; basic dialogs animate over 100 ms (`dialog.dart:91-107`).
    let mut app = test_app();
    let basic = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().spawn(parent, theme)
    });
    let full = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().full_screen().spawn(parent, theme)
    });
    let basic_inset = app
        .world()
        .get::<Md3DialogInsetPadding>(basic)
        .expect("basic inset");
    assert_eq!(basic_inset.duration_secs, 0.1);
    let full_inset = app
        .world()
        .get::<Md3DialogInsetPadding>(full)
        .expect("fullscreen inset");
    assert_eq!(full_inset.duration_secs, 0.0);
}

#[test]
fn dialog_viewport_sync_adds_keyboard_and_safe_area_without_accumulating() {
    // Flutter: effective padding = `MediaQuery.viewInsetsOf(context) +
    // insetPadding` (`dialog.dart:268`) inside the route's `SafeArea`
    // (`dialog.dart:1844-1846`, `useSafeArea` default `true`,
    // `dialog.dart:1827`). A 300 dp keyboard above the authored 24 dp
    // bottom inset must land the target at 324 dp, retarget the scrim's
    // animated padding on the 100 ms decelerate clock, and stay there
    // across further frames (the derivation restarts from the authored
    // base, never from the previous target).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Keyboard").spawn(parent, theme)
    });
    let no_safe_area = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Keyboard")
            .use_safe_area(false)
            .spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    // Settle the entry fade so later padding reads are steady-state.
    settle_frames(&mut app, 12);

    {
        let mut viewport = app.world_mut().resource_mut::<Md3ViewportContext>();
        *viewport = viewport
            .clone()
            .with_safe_area(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
    }
    app.update();

    // Default gate on: top 24+47. At the bottom the derived
    // `MediaQuery.padding` (`safe_area` field) is already shrunk by the
    // keyboard — `max(0, viewPadding 34 - viewInsets 300) = 0` — so the
    // composite is 24+300+0, exactly Flutter's SafeArea+AnimatedPadding
    // stack (`dialog.dart:268,1844-1846`).
    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset state");
    assert_eq!(inset.target, Md3EdgeInsets::new(71.0, 40.0, 324.0, 40.0));
    assert_eq!(inset.duration_secs, 0.1, "basic-dialog clock preserved");
    assert_eq!(
        inset.curve,
        EasingCurve::Cubic([0.0, 0.0, 0.2, 1.0]),
        "Curves.decelerate default preserved"
    );
    // The insert hook retargeted the scrim's animated padding.
    let padding = app
        .world()
        .get::<AnimatedPaddingState>(scrim)
        .expect("scrim animated padding");
    let bottom = padding.bottom_timed.expect("timed bottom inset");
    assert_eq!(bottom.to, 324.0);
    assert_eq!(bottom.full_duration_secs, 0.1);
    assert_eq!(bottom.curve, EasingCurve::Cubic([0.0, 0.0, 0.2, 1.0]));

    // Gate off: no safe-area top term either; the keyboard bottom
    // lands on the same 324 by construction.
    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(no_safe_area)
        .expect("no-safe-area inset state");
    assert_eq!(inset.target, Md3EdgeInsets::new(24.0, 40.0, 324.0, 40.0));

    // Steady frames rewrite nothing: no accumulation, no drift.
    settle_frames(&mut app, 16);
    let settled = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset state");
    assert_eq!(settled.target, Md3EdgeInsets::new(71.0, 40.0, 324.0, 40.0));
    assert_eq!(
        app.world().get::<Node>(scrim).expect("scrim node").padding,
        UiRect::new(Val::Px(40.0), Val::Px(40.0), Val::Px(71.0), Val::Px(324.0)),
        "left/right keep the authored 40 dp (safe-area sides are 0)"
    );

    // Keyboard closes: targets fall back to base + safe area only.
    {
        let mut viewport = app.world_mut().resource_mut::<Md3ViewportContext>();
        *viewport = viewport
            .clone()
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0));
    }
    app.update();
    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset state");
    assert_eq!(inset.target, Md3EdgeInsets::new(71.0, 40.0, 58.0, 40.0));
}

#[test]
fn dialog_viewport_sync_fullscreen_snaps_from_a_zero_base() {
    // `Dialog.fullscreen` pins `insetPadding = EdgeInsets.zero` and
    // `insetAnimationDuration = Duration.zero` (`dialog.dart:95-105`):
    // a keyboard inset lands on the target immediately, with no
    // animation leg, and the scrim padding follows in the same breath.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().full_screen().spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    settle_frames(&mut app, 4);

    {
        let mut viewport = app.world_mut().resource_mut::<Md3ViewportContext>();
        *viewport = viewport
            .clone()
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
    }
    app.update();
    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("fullscreen inset state");
    assert_eq!(inset.target, Md3EdgeInsets::new(0.0, 0.0, 300.0, 0.0));
    assert_eq!(inset.duration_secs, 0.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(scrim)
            .expect("scrim node")
            .padding
            .bottom,
        Val::Px(300.0),
        "zero-duration inset animation snaps instead of animating"
    );
}

#[test]
fn dialog_alignment_and_inset_clock_setters_reach_the_scrim() {
    // Flutter `Dialog.alignment` (`dialog.dart:82`, default
    // `Alignment.center` `dialog.dart:1964`),
    // `insetAnimationDuration` (`dialog.dart:77`) and
    // `insetAnimationCurve` (`dialog.dart:78`, default
    // `Curves.decelerate`): the builder values must land on the scrim
    // flex axes and on the inset state's clock, and a later viewport
    // retarget must keep that clock.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Placed")
            .alignment(Md3DialogAlignment::BottomRight)
            .inset_animation_duration_secs(0.25)
            .inset_animation_curve(EasingCurve::EaseOut)
            .spawn(parent, theme)
    });
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Plain").spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    let plain_scrim = scrim_for(&mut app, plain);

    let node = app.world().get::<Node>(scrim).expect("scrim node");
    assert_eq!(node.justify_content, JustifyContent::FlexEnd);
    assert_eq!(node.align_items, AlignItems::FlexEnd);
    let plain_node = app
        .world()
        .get::<Node>(plain_scrim)
        .expect("plain scrim node");
    assert_eq!(plain_node.justify_content, JustifyContent::Center);
    assert_eq!(plain_node.align_items, AlignItems::Center);

    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset state");
    assert_eq!(inset.duration_secs, 0.25);
    assert_eq!(inset.curve, EasingCurve::EaseOut);
    let plain_inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(plain)
        .expect("plain inset state");
    assert_eq!(plain_inset.duration_secs, 0.1);
    assert_eq!(plain_inset.curve, EasingCurve::Cubic([0.0, 0.0, 0.2, 1.0]));

    // Retarget through the viewport: duration/curve survive the sync.
    settle_frames(&mut app, 12);
    {
        let mut viewport = app.world_mut().resource_mut::<Md3ViewportContext>();
        *viewport = viewport
            .clone()
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 120.0, 0.0));
    }
    app.update();
    let padding = app
        .world()
        .get::<AnimatedPaddingState>(scrim)
        .expect("scrim animated padding");
    let bottom = padding.bottom_timed.expect("retargeted bottom inset");
    assert_eq!(bottom.to, 144.0, "base 24 + keyboard 120");
    assert_eq!(bottom.full_duration_secs, 0.25);
    assert_eq!(bottom.curve, EasingCurve::EaseOut);
}

#[test]
fn dialog_reduced_motion_snaps_viewport_inset_changes() {
    // Reduced Motion collapses the inset animation through
    // `UiMotionConfig` (the same wiring the dismissal snap uses), so a
    // keyboard retarget lands on its target within a frame or two
    // instead of playing the 100 ms leg.
    let mut app = test_app_with_step(Duration::from_millis(16));
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Calm").spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, dialog);
    settle_frames(&mut app, 4);

    {
        let mut viewport = app.world_mut().resource_mut::<Md3ViewportContext>();
        *viewport = viewport
            .clone()
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 200.0, 0.0));
    }
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(scrim)
            .expect("scrim node")
            .padding
            .bottom,
        Val::Px(224.0),
        "reduced motion snaps the inset retarget (24 + 200)"
    );
    let inset = *app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset state");
    assert_eq!(inset.target.bottom, 224.0);
}

#[test]
fn dialog_m3_shadow_default_is_transparent_and_fullscreen_elevation_zero() {
    // Flutter M3 dialog defaults: elevation 6.0 with
    // `shadowColor: Colors.transparent` (`dialog.dart:1965,1981`), so
    // the surface keeps `ElevationLevel::Level3` but paints no drop
    // shadow; `Dialog.fullscreen` pins elevation 0 (`dialog.dart:99`).
    let mut app = test_app_with_step(Duration::from_millis(200));
    let basic = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Basic").spawn(parent, theme)
    });
    let full = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().full_screen().spawn(parent, theme)
    });
    let shadowed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Shadowed")
            .shadow_color(bevy::color::Color::BLACK)
            .spawn(parent, theme)
    });
    app.update();

    assert_eq!(
        app.world().get::<ThemeElevation>(basic),
        Some(&ThemeElevation::new(ElevationLevel::Level3))
    );
    assert!(
        app.world().get::<BoxShadow>(basic).is_none(),
        "transparent M3 shadow paints nothing"
    );
    let basic_shadow = app
        .world()
        .get::<ThemeShadowColor>(basic)
        .expect("basic shadow binding");
    assert!(basic_shadow.is_transparent());

    assert_eq!(
        app.world().get::<ThemeElevation>(full),
        Some(&ThemeElevation::new(ElevationLevel::Level0)),
        "fullscreen elevation is pinned to 0"
    );
    assert!(app.world().get::<BoxShadow>(full).is_none());

    // Settle the 150 ms entry fade: the foundation opacity system dims
    // the resolved shadow by the surface opacity, which is 0 on the
    // spawn frame, so the authored alphas only read back once settled.
    settle_frames(&mut app, 3);
    // An explicit opaque shadow colour restores the painted shadow at
    // the 6 dp elevation (drawShadow ambient + spot; the spot layer's
    // stored alpha is the linear-space conversion of sRGB 0.25).
    let shadow = app
        .world()
        .get::<BoxShadow>(shadowed)
        .expect("explicit shadow colour paints a BoxShadow");
    assert_eq!(shadow.0.len(), 2);
    let expected_spot_alpha = 1.0 - (1.0_f32 - 0.25).powf(2.2);
    assert!(
        (shadow.0[1].color.alpha() - expected_spot_alpha).abs() < 1e-6,
        "spot alpha should be {expected_spot_alpha}, got {} (layers: {:?})",
        shadow.0[1].color.alpha(),
        shadow.0.iter().map(|l| l.color.alpha()).collect::<Vec<_>>()
    );
}

/// Bug 2 regression: the aggregate dismissal gate is derived from the
/// barrier/Escape gates, never a stale stored field. On the old code a
/// stored `dismissible` field could read `true` while both gates were
/// `false` (and writing the field alone changed nothing, because
/// `can_dismiss_for` ignored it): `dismissible(false)` must block both
/// paths, and a one-sided gate blocks only its own path.
#[test]
fn dialog_dismissible_aggregate_derives_from_both_gates() {
    let mut app = test_app();
    let locked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().dismissible(false).spawn(parent, theme)
    });
    let no_barrier = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .barrier_dismissible(false)
            .spawn(parent, theme)
    });

    let locked_state = *app
        .world()
        .get::<Md3DialogState>(locked)
        .expect("locked state");
    assert!(
        !locked_state.dismissible(),
        "both gates closed: aggregate false"
    );
    assert!(!locked_state.can_dismiss_for(DismissReason::OutsideClick));
    assert!(!locked_state.can_dismiss_for(DismissReason::Escape));

    let barrier_state = *app
        .world()
        .get::<Md3DialogState>(no_barrier)
        .expect("no-barrier state");
    assert!(
        !barrier_state.dismissible(),
        "one closed gate makes the aggregate false"
    );
    assert!(!barrier_state.can_dismiss_for(DismissReason::OutsideClick));
    assert!(
        barrier_state.can_dismiss_for(DismissReason::Escape),
        "the open gate still dismisses"
    );

    // Runtime gate mutation is honoured immediately (no stale field):
    // closing both gates on the barrier-locked dialog blocks Escape too.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DialogState>(no_barrier)
            .expect("no-barrier state");
        state.escape_dismissible = false;
    }
    let mutated = *app
        .world()
        .get::<Md3DialogState>(no_barrier)
        .expect("no-barrier state");
    assert!(!mutated.dismissible());
    assert!(!mutated.can_dismiss_for(DismissReason::Escape));

    // Behavioural end of the contract: the fully locked dialog ignores a
    // scrim activation entirely.
    let locked_dismissals = observe_dismissed(&mut app, locked);
    let scrim = scrim_for(&mut app, locked);
    activate(&mut app, scrim);
    assert!(
        app.world()
            .get::<Md3DialogState>(locked)
            .expect("locked state")
            .open,
        "dismissible(false) blocks the barrier path"
    );
    assert!(dismiss_log(&locked_dismissals).is_empty());
}

/// Point 7 characterization: the dialog surface deliberately carries
/// BOTH the spring visibility primitive and the timed-curve primitive
/// today. Until the owning decision removes one, pin the current
/// course: both start together, the timed value is strictly inside
/// (0, 1) mid-entry, and the spring targets visible.
#[test]
fn dialog_surface_pins_spring_and_timed_entry_course() {
    use bevy_ui_foundation::{AnimatedVisibilityState, AnimatedVisibilityTimed};

    let mut app = test_app_with_step(Duration::from_millis(25));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Pinned").spawn(parent, theme)
    });
    let spring = app
        .world()
        .get::<AnimatedVisibilityState>(dialog)
        .expect("spring visibility primitive is installed");
    assert!(spring.visible);
    assert_eq!(spring.progress.target, 1.0);
    let timed = app
        .world()
        .get::<AnimatedVisibilityTimed>(dialog)
        .expect("timed visibility primitive is installed alongside the spring");
    let value = timed.value().expect("timed entry curve value");
    assert!(
        (0.0..1.0).contains(&value),
        "the timed entry is mid-flight after the spawn frame, got {value}"
    );
}

#[test]
fn dialog_supporting_text_paints_on_surface_like_flutter_content_style() {
    // Flutter's M3 `contentTextStyle` is `textTheme.bodyMedium` with no
    // colour change (`dialog_defaults_m3.g.dart:42`); the light
    // typography applies `onSurface` as the body colour
    // (`typography.dart:231-238`). The supporting section must paint
    // `onSurface`, not `onSurfaceVariant`.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Delete this file?")
            .supporting_text("This action cannot be undone.")
            .spawn(parent, theme)
    });
    // Let the 150 ms entry fade settle so text alpha is back at 1.
    settle_frames(&mut app, 14);
    let supporting =
        find_text(&app, dialog, "This action cannot be undone.").expect("supporting text entity");
    assert_eq!(
        text_token(&app, supporting),
        Some(SemanticToken::OnSurface),
        "supporting section binds the onSurface token"
    );
    let expected = current_theme(&app)
        .color_scheme()
        .color(SemanticToken::OnSurface);
    assert_eq!(
        app.world()
            .get::<TextColor>(supporting)
            .map(|color| color.0),
        Some(expected),
        "supporting text paints the onSurface colour"
    );
}
