use super::common::shared::find_component;
use super::common::{children_of, close_enough, scrim_for, spawn_tree, test_app};

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::picking::Pickable;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, BoxShadow, JustifyContent, Node, PositionType,
    UiRect, Val, ZIndex,
};

use bevy_ui_foundation::{EasingCurve, UiOpacity};

use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_BARRIER_ALPHA, DIALOG_BARRIER_ALPHA, DIALOG_BASIC_MAX_WIDTH_DP,
    DIALOG_BASIC_MIN_WIDTH_DP, DIALOG_CORNER_RADIUS_DP, MODAL_SCRIM_ALPHA, Md3Dialog,
    Md3DialogAlignment, Md3DialogInsetPadding, Md3DialogKind, Md3DialogState, Md3ModalScrim,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::events::{Activate, Md3Dismissed};

use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3ZLayer};

use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeContext, ThemeElevation, ThemeShape};

/// Number of nested-list scroll events recorded by the dismissal observer.
#[derive(Resource, Default)]
struct DismissCount(u32);

/// Ports `Material3 - Dialog Defaults` from `test/dialog_test.dart`.
#[test]
fn dialog_basic_defaults_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new().title("Title").spawn(parent, &theme);
    });

    let state = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert_eq!(state.kind, Md3DialogKind::Basic);
    assert!(state.open);
    assert!(state.dismissible());
    assert!(state.barrier_dismissible);
    assert!(state.escape_dismissible);

    // Flutter defaults to loose constraints: `minWidth: 280`, no tight
    // width and no maximum (`dialog.dart:255-275`); the M3 560 dp figure is
    // only a recommendation (`dialog.dart:49-57`), so it is an opt-in via
    // `.max_width(...)`, never a spawned default cap.
    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.min_width, Val::Px(DIALOG_BASIC_MIN_WIDTH_DP));
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.max_width, Val::Auto);
    assert_eq!(
        app.world()
            .get::<Md3LayoutSpec>(dialog)
            .expect("dialog layout spec")
            .max_width,
        None,
        "no default max-width cap on the layout spec either"
    );
    // WP-3/M03: the surface itself is unpadded and gapless; Flutter pads
    // each section instead (`dialog.dart:798-895`). A title-only dialog
    // carries L/R/T 24 dp and B 20 dp on the title wrapper.
    assert_eq!(node.padding, UiRect::ZERO);
    assert_eq!(node.row_gap, Val::Px(0.0));
    let title_wrapper = children_of(&app, dialog)
        .into_iter()
        .next()
        .expect("title section wrapper");
    assert_eq!(
        app.world()
            .get::<Node>(title_wrapper)
            .expect("title wrapper node")
            .padding,
        UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(24.0), Val::Px(20.0)),
        "title-only bottom padding is 20 dp, not the old uniform 24 dp"
    );
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(DIALOG_CORNER_RADIUS_DP))
    );
    assert_eq!(
        app.world().get::<ThemeContext>(dialog),
        Some(&ThemeContext::Dialog)
    );

    let a11y = app.world().get::<Md3A11yMeta>(dialog).expect("dialog a11y");
    assert_eq!(a11y.role, Md3A11yRole::Dialog);
    assert_eq!(a11y.label.as_deref(), Some("Title"));
}

/// Ports Flutter's `showDialog` M3 barrier default: `ColorScheme.scrim`
/// at 32 % nominal (`dialog.dart:1733-1739`,
/// `generated/dialog_defaults_m3.g.dart:36`). Bevy blends linearly, so
/// the painted alpha is the sRGB-matched solve over the scheme surface
/// (about 0.58 over the light default surface), not the nominal.
#[test]
fn dialog_scrim_blocks_input_at_scrim_default() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new().spawn(parent, &theme);
    });

    // Complete the 150 ms entry fade first: at spawn the fade drives the
    // scrim's painted alpha towards 0 (Flutter `DialogRoute` entry).
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )));
    app.update();
    app.update();

    let scrim = find_component::<Md3ModalScrim>(&mut app);
    assert_eq!(
        app.world()
            .get::<Md3ModalScrim>(scrim)
            .expect("scrim")
            .target,
        dialog
    );

    let color = app
        .world()
        .get::<BackgroundColor>(scrim)
        .expect("scrim color");
    let scheme = theme.color_scheme();
    let expected_alpha = srgb_matched_alpha(
        scheme.color(SemanticToken::Scrim),
        scheme.surface,
        DIALOG_BARRIER_ALPHA,
    );
    assert_eq!(
        color.0,
        scheme
            .color(SemanticToken::Scrim)
            .with_alpha(expected_alpha)
    );
    assert!(close_enough(DIALOG_BARRIER_ALPHA, 0.32, 1e-3));
    assert!(
        close_enough(MODAL_SCRIM_ALPHA, 0.32, 1e-3),
        "the M3 scrim token stays at 32 % (side-sheet/rail token, NAV-02)"
    );
    assert!(
        close_enough(BOTTOM_SHEET_BARRIER_ALPHA, 0.32, 1e-3),
        "the bottom-sheet M3 barrier defaults to scrim at 32 % (bottom_sheet.dart:1371-1376, generated/bottom_sheet_defaults_m3.g.dart:34)"
    );

    let pickable = app.world().get::<Pickable>(scrim).expect("scrim pickable");
    assert!(pickable.should_block_lower);
    assert!(pickable.is_hoverable);

    let node = app.world().get::<Node>(scrim).expect("scrim node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(
        app.world().get::<ZIndex>(scrim),
        Some(&ZIndex(Md3ZLayer::ModalScrim.z_index()))
    );
}

/// An explicit `.barrier_color(...)` always wins over the M3 default
/// and keeps its authored alpha verbatim (`dialog.dart:1733-1739`).
#[test]
fn dialog_barrier_color_override_wins_over_default() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let override_color = Color::srgb(0.2, 0.4, 0.6).with_alpha(0.25);
    let mut plain = Entity::PLACEHOLDER;
    let mut overridden = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        plain = Md3Dialog::new().spawn(parent, &theme);
        overridden = Md3Dialog::new()
            .barrier_color(override_color)
            .spawn(parent, &theme);
    });
    // Complete the 150 ms entry fade first: the painted scrim colour is
    // driven through the fade (at spawn it still reads fully transparent).
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )));
    app.update();
    app.update();

    let plain_scrim = scrim_for(&mut app, plain);
    let scheme = theme.color_scheme();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(plain_scrim)
            .expect("plain scrim color")
            .0,
        scheme
            .color(SemanticToken::Scrim)
            .with_alpha(srgb_matched_alpha(
                scheme.color(SemanticToken::Scrim),
                scheme.surface,
                DIALOG_BARRIER_ALPHA,
            ))
    );
    let overridden_scrim = scrim_for(&mut app, overridden);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(overridden_scrim)
            .expect("overridden scrim color")
            .0,
        override_color,
        "the explicit barrier colour replaces the M3 default verbatim"
    );
}

/// At 50 ms into the 150 ms entry the surface sits at
/// `Curves.easeOut(1/3)` and the barrier at its solved alpha for
/// `Curves.ease(1/3)` of the nominal — Flutter's two independent
/// clocks (`dialog.dart:1946-1947`, `widgets/routes.dart:1869`).
/// The scrim must not fade through ancestor node opacity: that would
/// square the surface factor (`0.49² ≈ 0.24` here).
#[test]
fn dialog_entry_fade_at_50ms_matches_flutter_clocks() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new().spawn(parent, &theme);
    });
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        10,
    )));
    for _ in 0..5 {
        app.update();
    }

    let surface_opacity = app
        .world()
        .get::<UiOpacity>(dialog)
        .expect("surface opacity")
        .0;
    let expected_surface = EasingCurve::EaseOut.ease(50.0 / 150.0);
    assert!(
        (surface_opacity - expected_surface).abs() < 0.03,
        "surface opacity at 50 ms is easeOut(1/3)={expected_surface}, got {surface_opacity}"
    );

    let scrim = scrim_for(&mut app, dialog);
    let scheme = theme.color_scheme();
    let expected_barrier = srgb_matched_alpha(
        scheme.color(SemanticToken::Scrim),
        scheme.surface,
        DIALOG_BARRIER_ALPHA * EasingCurve::Ease.ease(50.0 / 150.0),
    );
    let barrier_alpha = app
        .world()
        .get::<BackgroundColor>(scrim)
        .expect("scrim colour")
        .0
        .alpha();
    assert!(
        (barrier_alpha - expected_barrier).abs() < 0.03,
        "barrier alpha at 50 ms solves ease(1/3) of the nominal ({expected_barrier}), got {barrier_alpha}"
    );
    assert!(
        app.world().get::<UiOpacity>(scrim).is_none(),
        "the dialog scrim carries no fading node opacity (it is the surface's ancestor)"
    );
}

/// Flutter's constraint is only `minWidth: 280` (`dialog.dart:275`): an
/// explicit tight width above the recommended 560 dp stays uncapped, the
/// 560 dp cap applies only via `.max_width(...)`, and full-screen dialogs
/// never take a cap (they fill the viewport).
#[test]
fn dialog_max_width_is_an_opt_in_cap() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut capped = Entity::PLACEHOLDER;
    let mut wide = Entity::PLACEHOLDER;
    let mut wide_capped = Entity::PLACEHOLDER;
    let mut full_capped = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        capped = Md3Dialog::new()
            .max_width(DIALOG_BASIC_MAX_WIDTH_DP)
            .spawn(parent, &theme);
        wide = Md3Dialog::new().width(700.0).spawn(parent, &theme);
        wide_capped = Md3Dialog::new()
            .width(700.0)
            .max_width(DIALOG_BASIC_MAX_WIDTH_DP)
            .spawn(parent, &theme);
        full_capped = Md3Dialog::new()
            .full_screen()
            .max_width(DIALOG_BASIC_MAX_WIDTH_DP)
            .spawn(parent, &theme);
    });

    let capped_node = app.world().get::<Node>(capped).expect("capped node");
    assert_eq!(capped_node.width, Val::Auto);
    assert_eq!(capped_node.max_width, Val::Px(DIALOG_BASIC_MAX_WIDTH_DP));
    assert_eq!(
        app.world()
            .get::<Md3LayoutSpec>(capped)
            .expect("capped spec")
            .max_width,
        Some(DIALOG_BASIC_MAX_WIDTH_DP)
    );

    let wide_node = app.world().get::<Node>(wide).expect("wide node");
    assert_eq!(wide_node.width, Val::Px(700.0));
    assert_eq!(
        wide_node.max_width,
        Val::Auto,
        "an explicit width is not silently clamped at the recommended 560 dp"
    );
    assert_eq!(
        app.world()
            .get::<Md3LayoutSpec>(wide)
            .expect("wide spec")
            .max_width,
        None
    );

    let wide_capped_node = app
        .world()
        .get::<Node>(wide_capped)
        .expect("wide capped node");
    assert_eq!(wide_capped_node.width, Val::Px(700.0));
    assert_eq!(
        wide_capped_node.max_width,
        Val::Px(DIALOG_BASIC_MAX_WIDTH_DP),
        "the opt-in cap bounds the tight width when both are set"
    );

    let full_node = app.world().get::<Node>(full_capped).expect("full node");
    assert_eq!(full_node.width, Val::Percent(100.0));
    assert_eq!(full_node.max_width, Val::Auto, "full-screen stays uncapped");
    assert_eq!(
        app.world()
            .get::<Md3LayoutSpec>(full_capped)
            .expect("full spec")
            .max_width,
        None
    );
}

/// Ports `Barrier dismissible` from `test/dialog_test.dart`.
#[test]
fn dialog_barrier_respects_dismissible() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut locked = Entity::PLACEHOLDER;
    let mut open = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        locked = Md3Dialog::new().dismissible(false).spawn(parent, &theme);
        open = Md3Dialog::new().spawn(parent, &theme);
    });
    app.init_resource::<DismissCount>();
    app.world_mut()
        .entity_mut(open)
        .observe(|_: On<Md3Dismissed>, mut count: ResMut<DismissCount>| count.0 += 1);

    let locked_scrim = scrim_for(&mut app, locked);
    app.world_mut().trigger(Activate {
        entity: locked_scrim,
    });
    app.update();
    assert!(
        app.world()
            .get::<Md3DialogState>(locked)
            .expect("locked state")
            .open
    );

    let open_scrim = scrim_for(&mut app, open);
    app.world_mut().trigger(Activate { entity: open_scrim });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(open)
            .expect("open state")
            .open
    );
    assert_eq!(app.world().resource::<DismissCount>().0, 1);
}

/// Ports `Material3 - Dialog.fullscreen Defaults` from
/// `test/dialog_test.dart`.
#[test]
fn dialog_fullscreen_fills_the_viewport() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new()
            .full_screen()
            .title("Fullscreen")
            .spawn(parent, &theme);
    });

    let state = *app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert_eq!(state.kind, Md3DialogKind::FullScreen);

    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(node.max_width, Val::Auto);
    assert_eq!(node.border_radius, BorderRadius::px(0.0, 0.0, 0.0, 0.0));

    let shape = app.world().get::<ThemeShape>(dialog).expect("dialog shape");
    assert!(close_enough(shape.0.top_left, 0.0, 1e-3));
    assert!(close_enough(shape.0.bottom_right, 0.0, 1e-3));

    // WP-21-1/D1: the full-screen fill is Flutter's exact `surface`
    // (`_DialogFullscreenDefaultsM3.backgroundColor`, `dialog.dart:1947`),
    // bound non-escalating — `ThemeContext::Dialog` must not raise it to
    // `surfaceContainerHighest`. Complete the entry fade first so the
    // settled surface colour is painted (as in the basic-dialog test).
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )));
    app.update();
    app.update();
    let scheme = theme.color_scheme();
    assert_eq!(
        app.world().get::<BackgroundColor>(dialog),
        Some(&BackgroundColor(scheme.color(SemanticToken::Surface)))
    );
    assert!(
        app.world()
            .get::<bevy_ui_material::ThemeColorExact>(dialog)
            .is_some(),
        "full-screen dialog fill opts out of surface-tier escalation"
    );
}

/// Ports `Material3 - Dialog Defaults` from `test/dialog_test.dart`, where the
/// surface is `surfaceContainerHigh` at 6 dp elevation.
#[test]
fn dialog_flutter_surface_container_high_at_6dp() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new().spawn(parent, &theme);
    });
    // Complete the entry fade so the settled surface colour is painted.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )));
    app.update();
    app.update();

    assert_eq!(
        app.world().get::<BackgroundColor>(dialog),
        Some(&BackgroundColor(
            scheme.color(SemanticToken::SurfaceContainerHigh)
        ))
    );
    // Flutter M3 dialog defaults: `elevation: 6.0` (`_DialogDefaultsM3`,
    // `dialog.dart:1961-1967`) maps to `ElevationLevel::Level3` on the
    // surface (the elevation sync system materialises the shadow).
    assert_eq!(
        app.world().get::<ThemeElevation>(dialog),
        Some(&ThemeElevation::new(
            bevy_ui_material::ElevationLevel::Level3
        ))
    );
}

/// WP-21-1/D3: a non-scrollable basic dialog is height-capped at the
/// scrim content box with the content as the flexible child (Flutter
/// `Flexible(child: contentWidget)`, `dialog.dart:920-931`): the surface
/// carries `max_height: 100 %`, the supporting wrapper shrinks
/// (`min_height: 0`), and title/actions stay intrinsic so they can never
/// be pushed off-screen on a small window.
#[test]
fn dialog_non_scrollable_height_cap_and_shrinkable_content() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new()
            .title("Title")
            .supporting_text("Body copy.")
            .actions([bevy_ui_material::components::containment::Md3DialogAction::new("OK")])
            .spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(
        node.max_height,
        Val::Percent(100.0),
        "basic dialog caps height at the scrim content box even when not scrollable"
    );
    assert_eq!(node.min_height, Val::Px(0.0));

    let sections = children_of(&app, dialog);
    assert_eq!(sections.len(), 3, "title, content, actions");
    let title = app.world().get::<Node>(sections[0]).expect("title node");
    assert!(
        (title.flex_shrink - 0.0).abs() < 1e-6,
        "title stays intrinsic, got flex_shrink {}",
        title.flex_shrink
    );
    let content = app.world().get::<Node>(sections[1]).expect("content node");
    assert_eq!(content.min_height, Val::Px(0.0));
    assert!(
        (content.flex_shrink - 1.0).abs() < 1e-6,
        "content is the flexible child, got flex_shrink {}",
        content.flex_shrink
    );
    let actions = app.world().get::<Node>(sections[2]).expect("actions node");
    assert!(
        (actions.flex_shrink - 0.0).abs() < 1e-6,
        "actions stay intrinsic, got flex_shrink {}",
        actions.flex_shrink
    );
}

/// Ports Flutter's alert-dialog label fallback: without a title the surface
/// carries the localised `alertDialogLabel` ("Alert") instead of no label,
/// and an icon/actions-shaped dialog takes the `AlertDialog` a11y role
/// (`dialog.dart:933-948`, `semanticsRole: SemanticsRole.alertDialog`).
#[test]
fn dialog_without_title_falls_back_to_alert_label() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut plain = Entity::PLACEHOLDER;
    let mut shaped = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        plain = Md3Dialog::new().spawn(parent, &theme);
        shaped = Md3Dialog::new()
            .icon(bevy_ui_material::Md3IconId::Info)
            .actions([bevy_ui_material::components::containment::Md3DialogAction::new("OK")])
            .spawn(parent, &theme);
    });

    let plain_a11y = app.world().get::<Md3A11yMeta>(plain).expect("plain a11y");
    assert_eq!(plain_a11y.role, Md3A11yRole::Dialog);
    assert_eq!(plain_a11y.label.as_deref(), Some("Alert"));

    let shaped_a11y = app.world().get::<Md3A11yMeta>(shaped).expect("shaped a11y");
    assert_eq!(shaped_a11y.role, Md3A11yRole::AlertDialog);
    assert_eq!(shaped_a11y.label.as_deref(), Some("Alert"));
}

/// Ports Flutter's dialog placement/animation defaults: `alignment:
/// Alignment.center` (`dialog.dart:1964`), `insetAnimationDuration`
/// 100 ms (`dialog.dart:77`) with `Curves.decelerate`
/// (`Cubic(0.0, 0.0, 0.2, 1.0)`, `dialog.dart:78`); the full-screen
/// constructor pins the duration to zero (`dialog.dart:95`).
#[test]
fn dialog_alignment_and_inset_clock_defaults_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut basic = Entity::PLACEHOLDER;
    let mut placed = Entity::PLACEHOLDER;
    let mut full = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        basic = Md3Dialog::new().spawn(parent, &theme);
        placed = Md3Dialog::new()
            .alignment(Md3DialogAlignment::TopLeft)
            .spawn(parent, &theme);
        full = Md3Dialog::new().full_screen().spawn(parent, &theme);
    });

    let basic_scrim = scrim_for(&mut app, basic);
    let basic_node = app
        .world()
        .get::<Node>(basic_scrim)
        .expect("basic scrim node");
    assert_eq!(basic_node.justify_content, JustifyContent::Center);
    assert_eq!(basic_node.align_items, AlignItems::Center);
    let basic_inset = app
        .world()
        .get::<Md3DialogInsetPadding>(basic)
        .expect("basic inset state");
    assert_eq!(basic_inset.duration_secs, 0.1);
    assert_eq!(basic_inset.curve, EasingCurve::Cubic([0.0, 0.0, 0.2, 1.0]));

    let placed_scrim = scrim_for(&mut app, placed);
    let placed_node = app
        .world()
        .get::<Node>(placed_scrim)
        .expect("placed scrim node");
    assert_eq!(placed_node.justify_content, JustifyContent::FlexStart);
    assert_eq!(placed_node.align_items, AlignItems::FlexStart);
    assert_eq!(Md3DialogAlignment::default(), Md3DialogAlignment::Center);

    let full_inset = app
        .world()
        .get::<Md3DialogInsetPadding>(full)
        .expect("fullscreen inset state");
    assert_eq!(full_inset.duration_secs, 0.0);
    assert_eq!(full_inset.curve, EasingCurve::Cubic([0.0, 0.0, 0.2, 1.0]));
}

/// Ports Flutter's M3 shadow defaults: basic dialogs keep elevation
/// 6.0 (`dialog.dart:1965`) with a transparent shadow colour
/// (`dialog.dart:1981`), so no shadow is painted; full-screen dialogs
/// pin elevation 0 (`dialog.dart:99`).
#[test]
fn dialog_shadow_and_fullscreen_elevation_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut basic = Entity::PLACEHOLDER;
    let mut full = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        basic = Md3Dialog::new().spawn(parent, &theme);
        full = Md3Dialog::new().full_screen().spawn(parent, &theme);
    });
    app.update();

    assert_eq!(
        app.world().get::<ThemeElevation>(basic),
        Some(&ThemeElevation::new(
            bevy_ui_material::ElevationLevel::Level3
        ))
    );
    assert!(
        app.world().get::<BoxShadow>(basic).is_none(),
        "the transparent M3 shadow colour paints no BoxShadow"
    );
    assert_eq!(
        app.world().get::<ThemeElevation>(full),
        Some(&ThemeElevation::new(
            bevy_ui_material::ElevationLevel::Level0
        ))
    );
    assert!(app.world().get::<BoxShadow>(full).is_none());
}

/// WP-3/M03: with every section present, the paddings land on the
/// section wrappers (icon bottom 16, title flush both sides, content
/// top 16/bottom 24, actions L/R/B 24 — `dialog.dart:798-864,1993`)
/// instead of a uniform surface padding plus a 16 dp gap. The
/// content-to-actions distance is therefore the content's 24 dp bottom
/// padding, matching Flutter (was 16 dp).
#[test]
fn dialog_all_section_paddings_match_flutter_table() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new()
            .icon(bevy_ui_material::Md3IconId::Info)
            .title("Heads up")
            .supporting_text("Body copy.")
            .actions([bevy_ui_material::components::containment::Md3DialogAction::new("OK")])
            .spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.padding, UiRect::ZERO, "surface is unpadded");
    assert_eq!(node.row_gap, Val::Px(0.0), "no surface row gap");

    let sections = children_of(&app, dialog);
    assert_eq!(sections.len(), 4, "icon, title, content, actions");
    let paddings: Vec<UiRect> = sections
        .iter()
        .map(|section| {
            app.world()
                .get::<Node>(*section)
                .expect("section node")
                .padding
        })
        .collect();
    assert_eq!(
        paddings,
        vec![
            // Icon: L/R/T 24, B 16 above a title (`dialog.dart:798-807`).
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(24.0), Val::Px(16.0)),
            // Title: under an icon, top and bottom edges are 0
            // (`dialog.dart:825-832`).
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(0.0), Val::Px(0.0)),
            // Content: M3 top 16, bottom 24 (`dialog.dart:847-864`).
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(16.0), Val::Px(24.0)),
            // Actions: M3 L/R/B 24, top 0 (`dialog.dart:1993`).
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(0.0), Val::Px(24.0)),
        ]
    );
}

/// WP-3/M03: a content-only dialog carries the M3 content padding
/// (top 16 scaled at the stack top, bottom 24) on its single wrapper
/// (`dialog.dart:847-864`).
#[test]
fn dialog_content_only_padding_matches_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new()
            .supporting_text("Just body.")
            .spawn(parent, &theme);
    });

    let sections = children_of(&app, dialog);
    assert_eq!(sections.len(), 1, "only the content wrapper");
    assert_eq!(
        app.world()
            .get::<Node>(sections[0])
            .expect("content node")
            .padding,
        UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(16.0), Val::Px(24.0))
    );
}

/// WP-3/M03: this builder's full-screen variant still hosts
/// AlertDialog-style sections, so it keeps the same section table on an
/// otherwise unpadded surface (a Flutter `Dialog.fullscreen` child page
/// goes through `spawn_with_content` and receives no section padding).
#[test]
fn dialog_fullscreen_sections_keep_the_table_on_a_bare_surface() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        dialog = Md3Dialog::new()
            .full_screen()
            .title("Full")
            .supporting_text("Body.")
            .actions([bevy_ui_material::components::containment::Md3DialogAction::new("OK")])
            .spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.padding, UiRect::ZERO);
    assert_eq!(node.row_gap, Val::Px(0.0));

    let sections = children_of(&app, dialog);
    assert_eq!(sections.len(), 3, "title, content, actions");
    let paddings: Vec<UiRect> = sections
        .iter()
        .map(|section| {
            app.world()
                .get::<Node>(*section)
                .expect("section node")
                .padding
        })
        .collect();
    assert_eq!(
        paddings,
        vec![
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(24.0), Val::Px(0.0)),
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(16.0), Val::Px(24.0)),
            UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(0.0), Val::Px(24.0)),
        ]
    );
}
