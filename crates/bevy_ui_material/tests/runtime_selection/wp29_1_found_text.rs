//! Found-text WP-29-1 dropdown form-field announcement tests
//! (TXT-09 rest): `supports_announce` gating, first-error selection in
//! form/spawn order, and the one-second iOS delay, matching Flutter
//! `FormState._validate` (`widgets/form.dart:395-431`).

use super::common::{children_of, current_theme, root, test_app};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy_ui_foundation::{
    AnnounceOverride, AnnouncementPlatform, AutovalidateMode, MediaQueryData, PendingAnnouncements,
};
use bevy_ui_material::components::selection::{
    Md3DropdownButtonFormField, Md3DropdownMenuFormField, Md3DropdownMenuState,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;

fn always_invalid(value: &str) -> Option<String> {
    (value != "good").then(|| "Required".to_owned())
}

fn spawn_menu_form(app: &mut App, parent: Entity, label: &str) -> Entity {
    let theme = current_theme(app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenuFormField::new(label)
            .items([
                bevy_ui_material::components::selection::Md3MenuItem::new("bad", "Bad"),
                bevy_ui_material::components::selection::Md3MenuItem::new("good", "Good"),
            ])
            .validator(always_invalid)
            .autovalidate(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    dropdown
}

fn spawn_button_form(app: &mut App, parent: Entity) -> Entity {
    let theme = current_theme(app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButtonFormField::new()
            .items(["Bad", "Good"])
            .selected_index(0)
            .validator(always_invalid)
            .autovalidate(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    dropdown
}

fn menu_field(app: &App, dropdown: Entity) -> Entity {
    app.world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("menu state")
        .field
}

fn button_trigger(app: &App, dropdown: Entity) -> Entity {
    children_of(app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<TabIndex>(*child).is_some())
        .expect("trigger tab stop")
}

fn settle_form(app: &mut App) {
    app.update();
    app.update();
}

#[test]
fn dropdown_menu_form_announcements_gate_and_keep_the_first_error() {
    // supports_announce=false gates the announcement.
    let mut gated_app = test_app();
    gated_app.insert_resource(MediaQueryData::default().with_supports_announce(false));
    let gated_parent = root(&mut gated_app);
    let gated = spawn_menu_form(&mut gated_app, gated_parent, "Gated");
    settle_form(&mut gated_app);
    let gated_field = menu_field(&gated_app, gated);
    assert_eq!(
        gated_app
            .world()
            .get::<Md3TextFieldState>(gated_field)
            .expect("field state")
            .error_text,
        "Required"
    );
    assert!(
        gated_app
            .world()
            .get::<AnnounceOverride>(gated_field)
            .is_none(),
        "supports_announce=false gates the dropdown menu announcement"
    );

    // With the gate open, only the first field in form order is
    // announced across the whole form (not just changed entries).
    let mut app = test_app();
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let parent = root(&mut app);
    let first = spawn_menu_form(&mut app, parent, "First");
    let second = spawn_menu_form(&mut app, parent, "Second");
    settle_form(&mut app);
    let first_field = menu_field(&app, first);
    let second_field = menu_field(&app, second);
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(first_field)
            .expect("first field")
            .error_text,
        "Required"
    );
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(second_field)
            .expect("second field")
            .error_text,
        "Required"
    );
    let first_announced = app.world().get::<AnnounceOverride>(first_field).is_some();
    let second_announced = app.world().get::<AnnounceOverride>(second_field).is_some();
    assert!(
        first_announced && !second_announced,
        "only the first form field announces (first {first_announced}, second {second_announced})"
    );
    assert_eq!(
        app.world()
            .get::<AnnounceOverride>(first_field)
            .expect("announcement")
            .message,
        "Required"
    );

    // A later field that newly errors while the first field already
    // errors keeps the first field as the form's announcement target.
    let third = spawn_menu_form(&mut app, parent, "Third");
    settle_form(&mut app);
    let third_field = menu_field(&app, third);
    assert_eq!(
        app.world()
            .get::<Md3TextFieldState>(third_field)
            .expect("third field")
            .error_text,
        "Required"
    );
    assert!(
        app.world().get::<AnnounceOverride>(third_field).is_none(),
        "a later new error does not outrank the first existing error"
    );
}

#[test]
fn dropdown_button_form_announcements_gate_and_delay_on_ios() {
    // Gate closed: no announcement on the trigger.
    let mut gated_app = test_app();
    gated_app.insert_resource(MediaQueryData::default().with_supports_announce(false));
    let gated_parent = root(&mut gated_app);
    let gated = spawn_button_form(&mut gated_app, gated_parent);
    settle_form(&mut gated_app);
    let gated_trigger = button_trigger(&gated_app, gated);
    assert_eq!(
        gated_app
            .world()
            .get::<bevy_ui_material::core::a11y::Md3A11yMeta>(gated_trigger)
            .expect("trigger meta")
            .error_hint
            .as_deref(),
        Some("Required")
    );
    assert!(
        gated_app
            .world()
            .get::<AnnounceOverride>(gated_trigger)
            .is_none(),
        "supports_announce=false gates the dropdown button announcement"
    );

    // iOS queues the first form error for one second.
    let mut ios_app = test_app();
    ios_app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    ios_app.insert_resource(AnnouncementPlatform::Ios);
    ios_app
        .world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    ios_app.update();
    let parent = root(&mut ios_app);
    let dropdown = spawn_button_form(&mut ios_app, parent);
    settle_form(&mut ios_app);
    let trigger = button_trigger(&ios_app, dropdown);
    assert!(
        ios_app.world().get::<AnnounceOverride>(trigger).is_none(),
        "iOS queues the announcement"
    );
    assert_eq!(
        ios_app
            .world()
            .resource::<PendingAnnouncements>()
            .pending_count(),
        1
    );
    ios_app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )));
    ios_app.update();
    assert!(
        ios_app.world().get::<AnnounceOverride>(trigger).is_none(),
        "500 ms is not enough"
    );
    ios_app.update();
    assert_eq!(
        ios_app
            .world()
            .get::<AnnounceOverride>(trigger)
            .expect("one-second iOS delay elapsed")
            .message,
        "Required"
    );
}
