//! Button size defaults, focus halo/API, autofocus, mouse cursor,
//! and focus-change tests (CUP-03/CUP-04).

use std::sync::{Arc, Mutex};

use bevy::ecs::observer::On;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusPlugin, InputFocusVisible};
use bevy::picking::cursor::EntityCursor;
use bevy::ui::{BorderRadius, Outline, Val};
use bevy::window::SystemCursorIcon;

use bevy_ui_cupertino::CUPERTINO_FOCUS_HALO_WIDTH_DP;
use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MIN_SIZE_DP, CupertinoButton,
    CupertinoButtonFocusChanged, CupertinoButtonSize,
};
use bevy_ui_cupertino::foundation::MouseCursor;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoFocusHaloColor, CupertinoFocusHaloExactColor, cupertino_focus_halo_color,
};

use super::common::{actions_test_app, node, root, theme};

/// Spawns a button under `parent`.
fn spawn_button(
    app: &mut bevy::app::App,
    parent: bevy::ecs::entity::Entity,
    button: CupertinoButton,
) -> bevy::ecs::entity::Entity {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    button.spawn(&mut commands, parent, &theme)
}

/// Moves keyboard focus to `entity` and marks focus visible.
fn focus_button(app: &mut bevy::app::App, entity: bevy::ecs::entity::Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
}

#[test]
fn tinted_button_defaults_to_large_flutter_metrics() {
    // Flutter `button.dart:113` + `constants.dart:62-88`: every style
    // defaults to `sizeStyle = large` (padding 20x16, radius 12,
    // min 44); `medium` (15x10, radius 40, min 32) is explicit opt-in.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let tinted = spawn_button(&mut app, parent, CupertinoButton::tinted("Tinted"));
    let medium = spawn_button(
        &mut app,
        parent,
        CupertinoButton::tinted("Medium").size(CupertinoButtonSize::Medium),
    );
    app.update();

    let tinted_node = node(&app, tinted);
    assert_eq!(tinted_node.min_width, Val::Px(CUPERTINO_BUTTON_MIN_SIZE_DP));
    assert_eq!(
        tinted_node.min_height,
        Val::Px(CUPERTINO_BUTTON_MIN_SIZE_DP)
    );
    assert_eq!(
        tinted_node.border_radius,
        BorderRadius::all(Val::Px(CUPERTINO_BUTTON_BORDER_RADIUS_DP))
    );
    assert_eq!(
        tinted_node.padding,
        bevy::ui::UiRect::axes(
            Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP),
            Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP),
        )
    );
    assert_eq!(
        app.world()
            .get::<CupertinoButton>(tinted)
            .expect("spec")
            .size,
        CupertinoButtonSize::Large
    );

    let medium_node = node(&app, medium);
    assert_eq!(
        medium_node.min_width,
        Val::Px(CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP)
    );
    assert_eq!(
        medium_node.min_height,
        Val::Px(CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP)
    );
    assert_eq!(
        medium_node.border_radius,
        BorderRadius::all(Val::Px(CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP))
    );
    assert_eq!(
        medium_node.padding,
        bevy::ui::UiRect::axes(
            Val::Px(CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP),
            Val::Px(CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP),
        )
    );
}

#[test]
fn button_focus_halo_derives_from_resolved_background() {
    // Flutter `button.dart:490-499`: without `focusColor`, the outline
    // colour is the HSL derivation (opacity .80 / lightness .69 /
    // saturation .835) of the resolved background — `activeBlue` for a
    // plain button (no background), the primary colour for a filled
    // button — at the 3.5 dp halo width.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let plain = spawn_button(&mut app, parent, CupertinoButton::new("Plain"));
    // A non-default primary separates the filled button's background
    // basis from the plain button's `activeBlue` fallback (the
    // default primary *is* `activeBlue`).
    app.world_mut()
        .resource_mut::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_GREEN;
    let filled = spawn_button(&mut app, parent, CupertinoButton::filled("Filled"));
    app.update();

    // Unfocused: halos stay collapsed.
    for entity in [plain, filled] {
        let outline = app.world().get::<Outline>(entity).expect("outline");
        assert_eq!(outline.width, Val::Px(0.0));
        assert_eq!(outline.color, bevy::color::Color::NONE);
    }

    focus_button(&mut app, plain);
    app.update();
    let theme = theme(&app);
    let expected_plain =
        cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::ACTIVE_BLUE));
    let outline = app.world().get::<Outline>(plain).expect("outline");
    assert_eq!(outline.width, Val::Px(CUPERTINO_FOCUS_HALO_WIDTH_DP));
    assert_eq!(outline.color, expected_plain);

    focus_button(&mut app, filled);
    app.update();
    let expected_filled = cupertino_focus_halo_color(theme.resolved_primary_color());
    assert_ne!(expected_filled, expected_plain);
    let outline = app.world().get::<Outline>(filled).expect("outline");
    assert_eq!(outline.width, Val::Px(CUPERTINO_FOCUS_HALO_WIDTH_DP));
    assert_eq!(outline.color, expected_filled);
    // The plain halo collapses again once focus moves away.
    let outline = app.world().get::<Outline>(plain).expect("outline");
    assert_eq!(outline.width, Val::Px(0.0));
    assert_eq!(outline.color, bevy::color::Color::NONE);
}

#[test]
fn button_explicit_focus_color_paints_verbatim() {
    // Flutter `button.dart:490-491`: an explicit `focusColor` is the
    // outline colour as-is; the HSL derivation applies only to the
    // default.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Custom").focus_color(CupertinoColors::SYSTEM_RED),
    );
    app.update();

    assert_eq!(
        app.world()
            .get::<CupertinoFocusHaloExactColor>(button)
            .expect("exact halo colour")
            .0,
        CupertinoColors::SYSTEM_RED
    );
    assert!(app.world().get::<CupertinoFocusHaloColor>(button).is_none());

    focus_button(&mut app, button);
    app.update();
    let verbatim = theme(&app).resolved_color(&CupertinoColors::SYSTEM_RED);
    assert_ne!(verbatim, cupertino_focus_halo_color(verbatim));
    let outline = app.world().get::<Outline>(button).expect("outline");
    assert_eq!(outline.width, Val::Px(CUPERTINO_FOCUS_HALO_WIDTH_DP));
    assert_eq!(outline.color, verbatim);
}

#[test]
fn button_autofocus_claims_input_focus_at_spawn() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let disabled = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Disabled")
            .disabled(true)
            .autofocus(true),
    );
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Auto").autofocus(true),
    );
    app.update();

    // The enabled autofocus button wins; the disabled one never
    // claims focus (no tab stop either).
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(button),
        "autofocus button holds focus, disabled={disabled:?} does not"
    );
}

#[test]
fn button_focus_changed_event_fires_on_gain_and_loss() {
    let mut app = actions_test_app();
    app.add_plugins(InputFocusPlugin);
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Focus"));
    app.update();

    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .add_observer(move |event: On<CupertinoButtonFocusChanged>| {
            sink.lock()
                .expect("focus log")
                .push((event.entity, event.focused));
        });

    focus_button(&mut app, button);
    app.update();
    assert_eq!(*log.lock().expect("focus log"), [(button, true)]);

    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(
        *log.lock().expect("focus log"),
        [(button, true), (button, false)]
    );
}

#[test]
fn button_mouse_cursor_stamps_entity_cursor() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let explicit = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Cursor").mouse_cursor(MouseCursor::click()),
    );
    let plain = spawn_button(&mut app, parent, CupertinoButton::new("Plain"));
    app.update();

    assert_eq!(
        app.world().get::<EntityCursor>(explicit).expect("cursor"),
        &EntityCursor::System(SystemCursorIcon::Pointer)
    );
    // Native default is `MouseCursor.defer` (click cursor only on
    // web), so a plain enabled button stamps nothing.
    #[cfg(not(target_family = "wasm"))]
    assert!(app.world().get::<EntityCursor>(plain).is_none());
}
