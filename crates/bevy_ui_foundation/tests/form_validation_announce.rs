//! Form-validation announcement policy tests (found-text-input
//! WP-28-1/TXT-09): `supports_announce` gating, first-error-only,
//! the one-second iOS delay, and announcements from the pure
//! `validate_*` paths.
//!
//! Flutter references: `FormState._validate`
//! (`widgets/form.dart:395-431`), `MediaQuery.supportsAnnounceOf`
//! (`widgets/media_query.dart:2167-2178`), and
//! `_kIOSAnnouncementDelayDuration` (`widgets/form.dart:30`).

// Integration tests assert on spawned ECS state: unwraps and
// assertion failures here are test failures, not production panics.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use bevy::app::App;
use bevy::time::TimeUpdateStrategy;
use bevy_ui_foundation::{
    AnnounceOverride, AnnouncementPlatform, FormFieldState, FormGroupState, MediaQueryData,
    PendingAnnouncements, SemanticsProperties,
};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

fn announce_app(supports_announce: bool) -> App {
    let mut app = common::test_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.insert_resource(MediaQueryData::default().with_supports_announce(supports_announce));
    app.update();
    app
}

fn required(field: &FormFieldState) -> Option<String> {
    field.value.is_empty().then(|| "Required".to_owned())
}

fn by_id(field: &FormFieldState) -> Option<String> {
    field.value.is_empty().then(|| match field.id.as_str() {
        "first" => "First required".to_owned(),
        "second" => "Second required".to_owned(),
        _ => "Required".to_owned(),
    })
}

#[test]
fn pure_field_validate_announces_only_when_supports_announce() {
    let mut app = announce_app(false);
    let entity = app
        .world_mut()
        .spawn((
            FormFieldState::new("name", ""),
            SemanticsProperties::text_field("Name"),
        ))
        .id();

    app.world_mut()
        .get_mut::<FormFieldState>(entity)
        .expect("field")
        .validate_with(required);
    app.update();
    assert!(
        app.world().get::<AnnounceOverride>(entity).is_none(),
        "supports_announce=false gates the announcement"
    );

    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    app.world_mut()
        .get_mut::<FormFieldState>(entity)
        .expect("field")
        .validate_with(required);
    app.update();
    let announcement = app
        .world()
        .get::<AnnounceOverride>(entity)
        .expect("pure validate_with announces through the sync");
    assert_eq!(announcement.message, "Required");
    assert_eq!(announcement.live, accesskit::Live::Assertive);
}

#[test]
fn group_validate_with_announces_only_the_first_error_on_the_form_root() {
    let mut app = announce_app(true);
    let group_entity = app
        .world_mut()
        .spawn((
            bevy::ui::Node::default(),
            FormGroupState::new(vec![
                FormFieldState::new("first", ""),
                FormFieldState::new("second", ""),
            ]),
        ))
        .id();
    app.world_mut()
        .get_mut::<FormGroupState>(group_entity)
        .expect("group")
        .validate_with(by_id);
    app.update();
    let announcement = app
        .world()
        .get::<AnnounceOverride>(group_entity)
        .expect("group validate_with announces");
    assert_eq!(announcement.message, "First required");
}

#[test]
fn resource_group_validate_granularly_announces_first_error_on_matching_field() {
    let mut app = announce_app(true);
    let first_entity = app.world_mut().spawn(FormFieldState::new("first", "")).id();
    let second_entity = app
        .world_mut()
        .spawn(FormFieldState::new("second", ""))
        .id();
    app.insert_resource(FormGroupState::new(vec![
        FormFieldState::new("first", ""),
        FormFieldState::new("second", ""),
    ]));
    let invalid = app
        .world_mut()
        .resource_mut::<FormGroupState>()
        .validate_granularly(by_id);
    assert_eq!(invalid, vec!["first".to_owned(), "second".to_owned()]);
    app.update();
    let first = app
        .world()
        .get::<AnnounceOverride>(first_entity)
        .expect("first invalid field entity announces");
    assert_eq!(first.message, "First required");
    assert!(
        app.world().get::<AnnounceOverride>(second_entity).is_none(),
        "only the first error of a pass is announced"
    );
}

#[test]
fn ios_platform_delays_form_announcements_by_one_second() {
    let mut app = announce_app(true);
    app.insert_resource(AnnouncementPlatform::Ios);
    let entity = app.world_mut().spawn(FormFieldState::new("name", "")).id();
    app.world_mut()
        .get_mut::<FormFieldState>(entity)
        .expect("field")
        .validate_with(required);
    // Zero-delta frame: the pending sync queues the iOS-delayed entry.
    app.update();
    assert!(
        app.world().get::<AnnounceOverride>(entity).is_none(),
        "iOS delays the announcement"
    );
    assert_eq!(
        app.world()
            .resource::<PendingAnnouncements>()
            .pending_count(),
        1
    );

    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )));
    app.update();
    assert!(
        app.world().get::<AnnounceOverride>(entity).is_none(),
        "500 ms is not enough for the one-second delay"
    );
    app.update();
    let announcement = app
        .world()
        .get::<AnnounceOverride>(entity)
        .expect("after one second the queued announcement fires");
    assert_eq!(announcement.message, "Required");
}

#[test]
fn supports_announce_false_does_not_queue_the_ios_delay() {
    let mut app = announce_app(false);
    app.insert_resource(AnnouncementPlatform::Ios);
    let entity = app.world_mut().spawn(FormFieldState::new("name", "")).id();
    app.world_mut()
        .get_mut::<FormFieldState>(entity)
        .expect("field")
        .validate_with(required);
    app.update();
    assert_eq!(
        app.world()
            .resource::<PendingAnnouncements>()
            .pending_count(),
        0,
        "the supports_announce gate runs before queueing"
    );
    assert!(app.world().get::<AnnounceOverride>(entity).is_none());
}
