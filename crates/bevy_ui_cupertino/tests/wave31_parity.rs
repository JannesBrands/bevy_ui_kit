//! Wave-31 parity tests (CUP-06, CUP-07, CUPF-05):
//!
//! * CUP-06 — the nav-bar middle title insets resync from the
//!   measured leading/trailing slot widths after layout, keeping
//!   the spawn-time approximation until a measurement exists.
//! * CUP-07 — alert dialog / action sheet fixed-duration inset
//!   animation timing (builder → state → `advance`) and the
//!   scroll-view root hooks recorded on the state.
//! * CUPF-05 — the locale-keyed `CupertinoLocalizationOverrides`
//!   catalogue: exact/language nearest-locale resolution with
//!   English fallback, delegate loading, scope snapshots, and the
//!   modal-label sync precedence.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::prelude::{Color, MinimalPlugins, Node, Val};
use bevy::ui::ComputedNode;
use bevy_ui_foundation::date::Locale;
use bevy_ui_foundation::{EasingCurve, SemanticsProperties};

use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheet, CupertinoActionSheetAction, CupertinoActionSheetActionsScrollView,
    CupertinoActionSheetContentScrollView, CupertinoActionSheetState, CupertinoAlertDialog,
    CupertinoAlertDialogState, CupertinoDialogAction, CupertinoDialogActionsScrollView,
    CupertinoDialogContentScrollView,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoNavBarLeading, CupertinoNavBarMiddle, CupertinoNavBarRow, CupertinoNavBarTitle,
    CupertinoNavBarTrailing, CupertinoNavigationBar,
};
use bevy_ui_cupertino::foundations::localization::{
    CupertinoLocalizationLabel, CupertinoLocalizations, sync_cupertino_localization_labels_system,
};
use bevy_ui_cupertino::foundations::localization_scope::{
    CupertinoLocalizationOverrides, CupertinoLocalizationScope, CupertinoLocalizationsDelegate,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{containment_test_app, navigation_test_app, single, spawn_widget};

fn locale(tag: &str) -> Locale {
    Locale::parse(tag).expect("fixture locale tag parses")
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected}, got {actual}"
    );
}

// ── CUP-06: nav-bar middle insets ───────────────────────────────────────────

#[test]
fn nav_bar_middle_insets_sync_from_measured_slot_widths() {
    let mut app = navigation_test_app();
    let action = app.world_mut().spawn_empty().id();
    let _bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Details")
            .trailing(action)
            .spawn(commands, parent, theme)
    });
    let leading = single::<CupertinoNavBarLeading>(&mut app);
    let trailing = single::<CupertinoNavBarTrailing>(&mut app);
    let middle = single::<CupertinoNavBarMiddle>(&mut app);

    // Spawn-time approximation: back tap target 50 + 6 spacing on
    // the leading side, trailing inset 16 + icon box 32 + 6 on the
    // right; preserved while no measurement exists.
    app.update();
    let node = app.world().get::<Node>(middle).expect("middle node");
    assert_eq!(node.left, Val::Px(56.0));
    assert_eq!(node.right, Val::Px(54.0));

    // Real layout measures wider slots than the approximation
    // (e.g. a long previous-page title): the post-layout sync
    // re-derives the insets from the measured row, slot, and title
    // widths. Flutter's `NavigationToolbar` centres the title in
    // the full toolbar width, clamped 6 dp from each slot
    // (`widgets/navigation_toolbar.dart:143-157`): with a 312 dp
    // row, 80/64 dp slots and a 60 dp title, the centred start
    // (312-60)/2 = 126 dp clears both slots, so both insets are 126.
    let row = single::<CupertinoNavBarRow>(&mut app);
    let title = single::<CupertinoNavBarTitle>(&mut app);
    app.world_mut().entity_mut(row).insert(ComputedNode {
        size: Vec2::new(312.0, 44.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.world_mut().entity_mut(title).insert(ComputedNode {
        size: Vec2::new(60.0, 20.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.world_mut().entity_mut(leading).insert(ComputedNode {
        size: Vec2::new(80.0, 44.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.world_mut().entity_mut(trailing).insert(ComputedNode {
        size: Vec2::new(64.0, 44.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    let node = app.world().get::<Node>(middle).expect("middle node");
    assert_eq!(node.left, Val::Px(126.0), "centred in the full row width");
    assert_eq!(node.right, Val::Px(126.0), "centred in the full row width");

    // A trailing slot too wide for the centred title clamps it
    // 6 dp from the trailing slot (right-clamp wins over the
    // leading clamp): start = 312-200-6-60 = 46.
    app.world_mut().entity_mut(trailing).insert(ComputedNode {
        size: Vec2::new(200.0, 44.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    let node = app.world().get::<Node>(middle).expect("middle node");
    assert_eq!(
        node.left,
        Val::Px(46.0),
        "right-clamped by the trailing slot"
    );
    assert_eq!(node.right, Val::Px(206.0), "312 - 46 - 60");
}

// ── CUP-07: dialog / action-sheet animation timing ──────────────────────────

#[test]
fn alert_dialog_state_fixed_duration_legs_ease_and_settle() {
    let mut state =
        CupertinoAlertDialogState::new(Color::BLACK, bevy::ecs::entity::Entity::PLACEHOLDER);
    state.enter_duration = Some(Duration::from_millis(200));
    state.animation_curve = EasingCurve::Linear;
    assert!(state.advance(0.1, false), "mid-leg progress changes");
    assert_close(state.progress(), 0.5);
    assert!(state.advance(0.1, false));
    assert_close(state.progress(), 1.0);

    state.exit_duration = Some(Duration::from_millis(100));
    state.dismiss();
    assert!(state.advance(0.05, false));
    assert_close(state.progress(), 0.5);
    assert!(!state.is_settled_closed(), "half-way exit is not settled");
    assert!(state.advance(0.05, false));
    assert_close(state.progress(), 0.0);
    assert!(state.is_settled_closed(), "completed exit settles closed");

    // Reduced motion snaps the timed leg, like the spring.
    let mut snapped =
        CupertinoAlertDialogState::new(Color::BLACK, bevy::ecs::entity::Entity::PLACEHOLDER);
    snapped.enter_duration = Some(Duration::from_secs(5));
    assert!(snapped.advance(0.0, true));
    assert_close(snapped.progress(), 1.0);
}

#[test]
fn alert_dialog_state_default_spring_timing_unchanged() {
    let mut state =
        CupertinoAlertDialogState::new(Color::BLACK, bevy::ecs::entity::Entity::PLACEHOLDER);
    assert_eq!(state.enter_duration, None);
    assert_eq!(state.exit_duration, None);
    // The historical standard spring: a long step settles at 1.0.
    let _ = state.advance(10.0, false);
    assert_close(state.progress(), 1.0);
}

#[test]
fn alert_dialog_builder_timing_and_scroll_hooks_land_on_state() {
    let mut app = containment_test_app();
    app.insert_resource(CupertinoThemeData::default());
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let surface = CupertinoAlertDialog::new()
        .title("Title")
        .content("Message")
        .action(CupertinoDialogAction::new("OK"))
        .animation_duration(Duration::from_millis(300))
        .animation_curve(EasingCurve::EaseOut)
        .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let root = app
        .world()
        .get::<ChildOf>(surface)
        .expect("surface parented under the dialog root")
        .parent();

    let state = app
        .world()
        .get::<CupertinoAlertDialogState>(root)
        .expect("dialog state on the root");
    assert_eq!(state.enter_duration, Some(Duration::from_millis(300)));
    assert_eq!(state.exit_duration, Some(Duration::from_millis(300)));
    assert_eq!(state.animation_curve, EasingCurve::EaseOut);

    let content_scroll = state.content_scrollview.expect("content scroll hooked");
    assert!(
        app.world()
            .get::<CupertinoDialogContentScrollView>(content_scroll)
            .is_some(),
        "content hook entity carries the content scroll marker"
    );
    let actions_scroll = state.actions_scrollview.expect("actions scroll hooked");
    assert!(
        app.world()
            .get::<CupertinoDialogActionsScrollView>(actions_scroll)
            .is_some(),
        "actions hook entity carries the actions scroll marker"
    );

    // Builder getters round-trip the configured timing.
    let dialog = CupertinoAlertDialog::new()
        .enter_duration(Duration::from_millis(120))
        .exit_duration(Duration::from_millis(80))
        .animation_curve(EasingCurve::EaseInOut);
    assert_eq!(
        dialog.enter_duration_value(),
        Some(Duration::from_millis(120))
    );
    assert_eq!(
        dialog.exit_duration_value(),
        Some(Duration::from_millis(80))
    );
    assert_eq!(dialog.animation_curve_value(), EasingCurve::EaseInOut);
    let both = CupertinoAlertDialog::new().animation_duration(Duration::from_millis(50));
    assert_eq!(both.enter_duration_value(), Some(Duration::from_millis(50)));
    assert_eq!(both.exit_duration_value(), Some(Duration::from_millis(50)));
}

#[test]
fn action_sheet_state_fixed_duration_legs_ease_and_settle() {
    let placeholder = bevy::ecs::entity::Entity::PLACEHOLDER;
    let mut state = CupertinoActionSheetState::new(Color::BLACK, placeholder, placeholder);
    state.enter_duration = Some(Duration::from_millis(200));
    state.animation_curve = EasingCurve::Linear;
    assert!(state.advance(0.1, false));
    assert_close(state.progress(), 0.5);
    assert_close(state.translate_y_percent(), 50.0);
    assert!(state.advance(0.1, false));
    assert_close(state.progress(), 1.0);
    assert_close(state.translate_y_percent(), 0.0);

    state.exit_duration = Some(Duration::from_millis(100));
    state.dismiss();
    assert!(state.advance(0.05, false));
    assert_close(state.progress(), 0.5);
    assert!(!state.is_settled_closed());
    assert!(state.advance(0.05, false));
    assert!(state.is_settled_closed(), "completed exit settles closed");

    // Default spring timing is unchanged without durations.
    let mut spring = CupertinoActionSheetState::new(Color::BLACK, placeholder, placeholder);
    assert_eq!(spring.enter_duration, None);
    assert_eq!(spring.exit_duration, None);
    let _ = spring.advance(10.0, false);
    assert_close(spring.progress(), 1.0);
}

#[test]
fn action_sheet_builder_timing_and_scroll_hooks_land_on_state() {
    let mut app = containment_test_app();
    app.insert_resource(CupertinoThemeData::default());
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let root = CupertinoActionSheet::new()
        .title("Title")
        .message("Message")
        .action(CupertinoActionSheetAction::new("OK"))
        .cancel(CupertinoActionSheetAction::new("Cancel"))
        .enter_duration(Duration::from_millis(250))
        .exit_duration(Duration::from_millis(150))
        .animation_curve(EasingCurve::EaseInOut)
        .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();

    let state = app
        .world()
        .get::<CupertinoActionSheetState>(root)
        .expect("sheet state on the root");
    assert_eq!(state.enter_duration, Some(Duration::from_millis(250)));
    assert_eq!(state.exit_duration, Some(Duration::from_millis(150)));
    assert_eq!(state.animation_curve, EasingCurve::EaseInOut);

    let content_scroll = state.content_scrollview.expect("content scroll hooked");
    assert!(
        app.world()
            .get::<CupertinoActionSheetContentScrollView>(content_scroll)
            .is_some(),
        "content hook entity carries the content scroll marker"
    );
    let actions_scroll = state.actions_scrollview.expect("actions scroll hooked");
    assert!(
        app.world()
            .get::<CupertinoActionSheetActionsScrollView>(actions_scroll)
            .is_some(),
        "actions hook entity carries the actions scroll marker"
    );

    // A bare sheet records no scroll hooks.
    let mut commands = app.world_mut().commands();
    let bare_root = CupertinoActionSheet::new().spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let bare = app
        .world()
        .get::<CupertinoActionSheetState>(bare_root)
        .expect("bare sheet state");
    assert_eq!(bare.content_scrollview, None);
    assert_eq!(bare.actions_scrollview, None);
    assert_eq!(bare.enter_duration, None);
}

// ── CUPF-05: locale-keyed overrides ─────────────────────────────────────────

#[test]
fn localization_overrides_resolve_nearest_locale_then_english() {
    let catalogue = CupertinoLocalizationOverrides::new()
        .with_locale(
            locale("de-DE"),
            CupertinoLocalizations::default().with_clear_button_label("Loeschen (DE)"),
        )
        .with_locale(
            locale("de"),
            CupertinoLocalizations::default().with_clear_button_label("Entfernen"),
        )
        .with_locale(
            locale("fr"),
            CupertinoLocalizations::default().with_clear_button_label("Effacer"),
        );
    assert_eq!(catalogue.len(), 3);
    assert!(!catalogue.is_empty());

    // Exact tag wins.
    assert_eq!(
        catalogue
            .get(&locale("de-DE"))
            .expect("exact")
            .clear_button_label,
        "Loeschen (DE)"
    );
    // Language-only entry wins over a regional sibling.
    assert_eq!(
        catalogue
            .get(&locale("de-AT"))
            .expect("language")
            .clear_button_label,
        "Entfernen"
    );
    assert_eq!(
        catalogue.resolve(&locale("fr-CA")).clear_button_label,
        "Effacer"
    );
    // No match at all: the English defaults stand.
    assert_eq!(
        catalogue.resolve(&locale("es-ES")).clear_button_label,
        "Clear"
    );
    assert!(!catalogue.contains(&locale("es-ES")));
    assert!(catalogue.contains(&locale("de-CH")));

    assert_eq!(
        catalogue.supported_locales(),
        vec![locale("de"), locale("de-DE"), locale("fr")],
    );

    // Replacement returns the previous entry.
    let mut catalogue = catalogue;
    let replaced = catalogue.insert(
        locale("fr"),
        CupertinoLocalizations::default().with_clear_button_label("Effacer2"),
    );
    assert_eq!(
        replaced.expect("replaced entry").clear_button_label,
        "Effacer"
    );
    assert_eq!(
        catalogue.resolve(&locale("fr")).clear_button_label,
        "Effacer2"
    );
}

#[test]
fn localization_overrides_wire_into_delegate_scope_and_for_locale() {
    let catalogue = CupertinoLocalizationOverrides::new().with_locale(
        locale("de-DE"),
        CupertinoLocalizations::default().with_clear_button_label("Loeschen"),
    );

    // Delegate loading: catalogue first, then the default delegate.
    assert!(CupertinoLocalizationsDelegate::is_supported_with(
        &locale("de-AT"),
        Some(&catalogue)
    ));
    assert!(!CupertinoLocalizationsDelegate::is_supported_with(
        &locale("es-ES"),
        Some(&catalogue)
    ));
    assert_eq!(
        CupertinoLocalizationsDelegate::load_with(&locale("de-AT"), Some(&catalogue))
            .expect("catalogue load")
            .clear_button_label,
        "Loeschen"
    );
    assert_eq!(
        CupertinoLocalizationsDelegate::load_with(&locale("en-GB"), Some(&catalogue)),
        Some(CupertinoLocalizations::default())
    );
    assert_eq!(
        CupertinoLocalizationsDelegate::load_with(&locale("es-ES"), Some(&catalogue)),
        None
    );
    assert_eq!(
        CupertinoLocalizationsDelegate::supported_locales_with(Some(&catalogue)),
        vec![Locale::default(), locale("de-DE")]
    );

    // `for_locale_with` mirrors the delegate; plain `for_locale`
    // keeps its English-only behaviour.
    assert_eq!(
        CupertinoLocalizations::for_locale_with(&locale("de-DE"), Some(&catalogue))
            .expect("for_locale_with")
            .clear_button_label,
        "Loeschen"
    );
    assert_eq!(
        CupertinoLocalizations::for_locale_with(&locale("es-ES"), Some(&catalogue)),
        None
    );
    assert_eq!(
        CupertinoLocalizations::for_locale(&locale("en-US")),
        Some(CupertinoLocalizations::default())
    );
    assert_eq!(CupertinoLocalizations::for_locale(&locale("de-DE")), None);

    // Scope snapshot from the catalogue, with English fallback.
    let scope = CupertinoLocalizationScope::for_locale(&locale("de-AT"), &catalogue);
    assert_eq!(scope.0.clear_button_label, "Loeschen");
    let fallback = CupertinoLocalizationScope::for_locale(&locale("es-ES"), &catalogue);
    assert_eq!(fallback.0.clear_button_label, "Clear");
}

#[test]
fn localization_overrides_govern_modal_labels_between_scope_and_global() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_systems(bevy::app::Update, sync_cupertino_localization_labels_system);
    app.insert_resource(CupertinoThemeData::default().with_locale(locale("de-DE")));
    app.insert_resource(CupertinoLocalizations::default());
    app.insert_resource(CupertinoLocalizationOverrides::new().with_locale(
        locale("de-DE"),
        CupertinoLocalizations::default().with_modal_barrier_dismiss_label("Schliessen"),
    ));

    // No scope: the catalogue entry for the theme locale wins over
    // the global (English) resource.
    let plain = app
        .world_mut()
        .spawn(CupertinoLocalizationLabel::modal_barrier(true))
        .id();
    // Under a scope: the nearest scope snapshot still governs.
    let scoped_parent = app
        .world_mut()
        .spawn(CupertinoLocalizationScope::new(
            CupertinoLocalizations::default().with_modal_barrier_dismiss_label("ScopeDismiss"),
        ))
        .id();
    let scoped = app
        .world_mut()
        .spawn((
            CupertinoLocalizationLabel::modal_barrier(true),
            ChildOf(scoped_parent),
        ))
        .id();
    app.update();

    let label = |entity: bevy::ecs::entity::Entity| {
        app.world()
            .get::<SemanticsProperties>(entity)
            .and_then(|props| props.label.clone())
    };
    assert_eq!(label(plain).as_deref(), Some("Schliessen"));
    assert_eq!(label(scoped).as_deref(), Some("ScopeDismiss"));
}
