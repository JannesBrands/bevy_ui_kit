use super::common::{
    a11y_meta, assert_px, background_token, children_of, current_theme, node, spawn_widget_frame,
    test_app_with_communication, text_token,
};

use super::elevation_level;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::prelude::{Text, Val};
use bevy::text::LineHeight;

use bevy::ui::BorderRadius;

use bevy_ui_material::components::actions::Md3ButtonIcon;
use bevy_ui_material::components::communication::{
    DEFAULT_SNACKBAR_DURATION_SECS, DismissReason, Md3Banner, Md3Dismissed, Md3LoadingIndicator,
    Md3ProgressIndicator, Md3RefreshIndicator, Md3Snackbar, Md3SnackbarEntry, Md3SnackbarQueue,
    Md3SnackbarTrailingRow, SNACKBAR_CLOSE_GLYPH,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3LiveRegion};
use bevy_ui_material::foundations::elevation::ElevationLevel;

use bevy_ui_material::SemanticToken;
use bevy_ui_material::{Md3CircularArcPaint, Md3FilledPolygonPaint};

/// Counts dismissed snackbars for the system test.
#[derive(Resource, Default)]
struct DismissCount(usize);

/// Ports `test/snack_bar_test.dart` › `SnackBar default display duration test`
/// (4000 ms) and the Material 3 inverse-surface roles.
#[test]
fn snackbar_defaults_match_flutter() {
    let snack = Md3Snackbar::new("Saved").build();
    assert_eq!(snack.message, "Saved");
    assert!(snack.action().is_none());
    assert!(snack.is_dismissible());
    assert!(!snack.is_persistent());
    let duration = snack.duration_secs.expect("default duration");
    assert!((duration - DEFAULT_SNACKBAR_DURATION_SECS).abs() < 1e-3);
    assert!((snack.remaining_secs().expect("remaining") - 4.0).abs() < 1e-3);

    assert_eq!(
        Md3SnackbarEntry::container_token(),
        SemanticToken::InverseSurface
    );
    assert_eq!(
        Md3SnackbarEntry::text_token(),
        SemanticToken::InverseOnSurface
    );
    assert_eq!(
        Md3SnackbarEntry::action_token(),
        SemanticToken::InversePrimary
    );

    let app = test_app_with_communication();
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        Md3SnackbarEntry::container_color(&scheme),
        scheme.inverse_surface
    );
    assert_eq!(
        Md3SnackbarEntry::text_color(&scheme),
        scheme.inverse_on_surface
    );
    assert_eq!(
        Md3SnackbarEntry::action_color(&scheme),
        scheme.inverse_primary
    );
}

/// WP-14: the foreground override (Flutter `SnackBarAction.textColor`,
/// `material/snack_bar.dart:93,107-118`) is stored on the built entry and
/// defaults to `None`; the action entity only exists after spawn, so a
/// built-but-not-spawned entry carries `None` there too.
#[test]
fn snackbar_foreground_override_and_action_entity_defaults() {
    let plain = Md3Snackbar::new("Saved").with_action("Undo").build();
    assert_eq!(plain.foreground_color, None);
    assert_eq!(plain.action_entity, None);
    assert_eq!(plain.background_color, None);

    let foreground = Color::srgb(0.2, 0.4, 0.9);
    let overridden = Md3Snackbar::new("Saved")
        .with_action("Undo")
        .with_foreground_color(foreground)
        .build();
    assert_eq!(overridden.foreground_color, Some(foreground));
    assert_eq!(overridden.action(), Some("Undo"));
}

/// Ports `test/snack_bar_test.dart` › `Material3 - Light theme SnackBar has dark
/// background` and `contributes dismiss semantics`.
#[test]
fn snackbar_spawns_inverse_surface_live_region() {
    let mut app = test_app_with_communication();
    let snack = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, snack);
    // Fixed bars are square in Flutter (`snack_bar.dart:797-798`, F22).
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(0.0)));
    // The 48 dp minimum height and the horizontal padding live on the
    // clip-content row inside the surface (the surface is the animated
    // height-clip container and carries no padding of its own).
    let content = children_of(&app, snack)[0];
    let content_layout = node(&app, content);
    assert_px(content_layout.min_height, 48.0);
    // `snack_bar.dart:708-715`: a fixed snackbar starts at 24 dp (16 dp only
    // for the floating behaviour) and ends at 0 because it carries an action.
    assert_px(content_layout.padding.left, 24.0);
    assert_px(content_layout.padding.right, 0.0);
    // The bar's own vertical padding is 0 (`snack_bar.dart:688-694`): the
    // 14 dp `_singleLineVerticalPadding` sits on the message content, so
    // the 40 dp action below stays inside the 48 dp bar instead of being
    // stacked under a second 28 dp to paint a 68 dp bar.
    assert_px(layout.padding.top, 0.0);
    assert_px(layout.padding.bottom, 0.0);
    assert_eq!(
        background_token(&app, snack),
        Some(SemanticToken::InverseSurface)
    );
    assert_eq!(elevation_level(&app, snack), ElevationLevel::Level3);

    let access = a11y_meta(&app, snack);
    assert_eq!(access.role, Md3A11yRole::Status);
    assert_eq!(access.label.as_deref(), Some("Saved"));
    assert_eq!(access.live, Some(Md3LiveRegion::Polite));

    let message = children_of(&app, content)
        .into_iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("message text");
    assert_eq!(
        text_token(&app, message),
        Some(SemanticToken::InverseOnSurface)
    );
    // `_singleLineVerticalPadding` on the content (`snack_bar.dart:771-774`):
    // one text line (20 dp) plus 2 × 14 dp is the bar's 48 dp height.
    let message_layout = node(&app, message);
    assert_px(message_layout.padding.top, 14.0);
    assert_px(message_layout.padding.bottom, 14.0);

    // The action sits in the trailing-controls row under the content
    // (`maybeActionAndIcon`, `snack_bar.dart:745-759`).
    let trailing = children_of(&app, content)
        .into_iter()
        .find(|child| app.world().get::<Md3SnackbarTrailingRow>(*child).is_some())
        .expect("trailing row");
    let action = children_of(&app, trailing)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Md3A11yMeta>(*child)
                .is_some_and(|entry| entry.role == Md3A11yRole::Button)
        })
        .expect("action button");
    // The pickable footprint root floors at the padded 48 dp tap target
    // (exactly the bar height) with only the horizontal margin outside it;
    // the painted 40 dp surface is its centred child — never 40 + 28 dp of
    // bar padding, and never a vertical margin (outside the pick rect).
    let action_layout = node(&app, action);
    assert_px(action_layout.min_height, 48.0);
    assert_px(action_layout.margin.top, 0.0);
    assert_px(action_layout.margin.bottom, 0.0);
    let action_painted = children_of(&app, action)
        .into_iter()
        .next()
        .expect("painted surface");
    assert_px(node(&app, action_painted).min_height, 40.0);
    let undo_label = children_of(&app, action_painted)
        .into_iter()
        .next()
        .expect("action label");
    assert_eq!(
        text_token(&app, undo_label),
        Some(SemanticToken::InversePrimary)
    );
}

/// Ports `test/snack_bar_test.dart` › `SnackBar twice test` (the messenger shows
/// one snackbar at a time in FIFO order).
#[test]
fn snackbar_queue_is_fifo_like_scaffold_messenger() {
    let mut queue = Md3SnackbarQueue::default();
    let first = queue.push(Md3Snackbar::new("one").with_duration(2.0));
    let second = queue.push(Md3Snackbar::new("two").persistent());

    assert_eq!(queue.len(), 2);
    assert!(queue.contains(first));
    assert_eq!(queue.current().expect("first current").id, first);
    assert!(queue.advance_timer(1.0).is_none());
    let expired = queue.advance_timer(1.0).expect("first expired");
    assert_eq!(expired.id, first);
    assert_eq!(queue.current().expect("second current").id, second);
    assert!(queue.advance_timer(10.0).is_none());
    assert!(queue.dismiss(second).is_some());
    assert!(queue.is_empty());
    assert_eq!(queue.next_id(), 2);

    let third = queue.push(Md3Snackbar::new("three"));
    assert!(queue.dismiss_current().is_some());
    assert!(!queue.contains(third));
}

/// Ports `test/snack_bar_test.dart` › `SnackBarClosedReason` (the timeout
/// branch removes the snackbar and reports a dismissal).
#[test]
fn snackbar_timeout_emits_dismissed_event() {
    let mut app = test_app_with_communication();
    app.init_resource::<DismissCount>();
    app.add_observer(|event: On<Md3Dismissed>, mut count: ResMut<DismissCount>| {
        assert_eq!(event.reason, DismissReason::Programmatic);
        count.0 += 1;
    });

    let entity = app.world_mut().spawn_empty().id();
    let id = app.world_mut().resource_mut::<Md3SnackbarQueue>().push(
        Md3Snackbar::new("Bye")
            .with_duration(0.0)
            .for_entity(entity),
    );
    assert_eq!(id, 0);

    app.update();
    assert_eq!(app.world().resource::<DismissCount>().0, 1);
    assert!(app.world().resource::<Md3SnackbarQueue>().is_empty());
}

/// Ports `test/snack_bar_test.dart` › `SnackBarClosedReason`, where a snackbar
/// with an action does not time out.
#[test]
fn snackbar_with_action_persists_by_default() {
    let snack = Md3Snackbar::new("Saved").with_action("Undo").build();
    assert!(snack.is_persistent());
    // Flutter's default duration is 4000 ms (`snack_bar.dart:29,290`),
    // retained but inert while persistent.
    assert_eq!(snack.duration_secs, Some(4.0));

    // `persist` and `duration` are independent parameters
    // (`snack_bar.dart:290-303`): setting the duration before the action
    // neither loses the duration nor clears the persist default —
    // builder call order never matters.
    let mut timed = Md3Snackbar::new("Saved")
        .with_duration(2.0)
        .with_action("Undo")
        .build();
    assert!(timed.is_persistent());
    assert_eq!(timed.duration_secs, Some(2.0));
    assert_eq!(timed.remaining_secs(), None);
    assert!(!timed.advance(10.0), "persistent timers never expire");

    // An explicit `persist(false)` opts back into the timeout.
    let mut expiring = Md3Snackbar::new("Saved")
        .with_action("Undo")
        .persist(false)
        .with_duration(2.0)
        .build();
    assert!(!expiring.is_persistent());
    assert_eq!(expiring.remaining_secs(), Some(2.0));
    assert!(expiring.advance(2.0));
}

/// Ports `test/snack_bar_test.dart` › `Snackbar padding can be customized`
/// (Material 3 single-line content uses 14 dp vertical padding).
///
/// The vertical inset lives on the message content
/// (`snack_bar.dart:771-774`), not on the bar: the bar's own vertical
/// padding stays 0 with the default horizontal-only padding
/// (`snack_bar.dart:688-694`).
#[test]
fn snackbar_uses_14_dp_vertical_padding() {
    let mut app = test_app_with_communication();
    let snack = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Snackbar::new("Saved").spawn(commands, parent, active_theme)
    });
    assert_px(node(&app, snack).padding.top, 0.0);
    assert_px(node(&app, snack).padding.bottom, 0.0);
    let content = children_of(&app, snack)[0];
    let message = children_of(&app, content)
        .into_iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("message text");
    assert_px(node(&app, message).padding.top, 14.0);
    assert_px(node(&app, message).padding.bottom, 14.0);
}

/// Returns the first descendant whose [`Text`] equals `needle`.
fn find_text_node(app: &App, root: Entity, needle: &str) -> Option<Entity> {
    let mut stack = children_of(app, root);
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .get::<Text>(entity)
            .is_some_and(|text| text.0 == needle)
        {
            return Some(entity);
        }
        stack.extend(children_of(app, entity));
    }
    None
}

/// Arcs that `bevy_ui` cannot curve are drawn as tick arcs (the circular
/// progress recipe: exact windows instead of border-ring corner bleed); icon
/// slots must use the Material Symbols font, and the banner message keeps
/// the SDK `bodyMedium` token line box.
///
/// Sources: the loading indicator paint, `SnackBar.showCloseIcon`
/// (`snack_bar.dart`), `MaterialBanner`'s
/// SDK `contentTextStyle` default `bodyMedium` (14 sp / 20 sp,
/// `banner.dart:518` — not the gallery's `height: 1.25` override), and the
/// determinate `_CircularProgressIndicatorPainter` stroke.
#[test]
fn communication_arcs_icons_and_banner_line_box_match_flutter() {
    let mut app = test_app_with_communication();

    let loading = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::contained().spawn(commands, parent, theme)
    });
    // One filled-polygon paint node filling the 48 dp container, in the
    // contained content role; no tick children.
    let paint_node = children_of(&app, loading)
        .first()
        .copied()
        .expect("loading paint node");
    assert_px(node(&app, paint_node).width, 48.0);
    assert_px(node(&app, paint_node).height, 48.0);
    assert!(children_of(&app, paint_node).is_empty());
    let fill = app
        .world()
        .get::<Md3FilledPolygonPaint>(paint_node)
        .expect("filled polygon paint");
    assert_eq!(fill.fill_token, Some(SemanticToken::OnPrimaryContainer));
    assert!(fill.bound_radius_dp > 14.0);

    let refresh = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3RefreshIndicator::new().spawn(commands, parent, theme)
    });
    // `spawn` returns the painted surface itself; the single arc node is
    // its child (28 dp box, paint values in a component, no tick children).
    let ring = children_of(&app, refresh).first().copied().expect("ring");
    assert_px(node(&app, ring).width, 28.0);
    assert_px(node(&app, ring).height, 28.0);
    assert!(children_of(&app, ring).is_empty());
    let paint = app
        .world()
        .get::<Md3CircularArcPaint>(ring)
        .expect("arc paint");
    assert_eq!(paint.radius_dp, 8.5);
    assert_eq!(paint.stroke_dp, 2.5);

    let progress = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .spawn(commands, parent, theme)
    });
    // One continuous arc layer (no segments to bead or crack at joints):
    // centreline radius 18 dp, stroke 4 dp, butt caps at the 2023 default.
    let paints = super::arc_paints(&app, progress);
    assert_eq!(paints.len(), 1, "one continuous arc layer");
    let paint = &paints[0];
    assert!(
        (paint.radius_dp - 18.0).abs() < 1e-3,
        "radius {}",
        paint.radius_dp
    );
    assert!(
        (paint.stroke_dp - 4.0).abs() < 1e-3,
        "stroke {}",
        paint.stroke_dp
    );
    assert_eq!(paint.cap_mode, bevy_ui_material::Md3ArcCapMode::Butt);
    assert!(
        (paint.sweep_radians - std::f32::consts::PI).abs() < 1e-3,
        "50 % sweep, got {} rad",
        paint.sweep_radians
    );

    let snackbar = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Draft saved")
            .with_close_icon()
            .spawn(commands, parent, theme)
    });
    let close = find_text_node(&app, snackbar, SNACKBAR_CLOSE_GLYPH).expect("close glyph");
    assert!(app.world().get::<Md3ButtonIcon>(close).is_some());

    let banner = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3Banner::new("Banner")
            .with_leading("\u{e88e}")
            .with_action("Retry")
            .spawn(commands, parent, theme)
    });
    let leading = find_text_node(&app, banner, "\u{e88e}").expect("leading glyph");
    assert!(app.world().get::<Md3ButtonIcon>(leading).is_some());
    let message = find_text_node(&app, banner, "Banner").expect("message");
    // `bodyMedium` token height 20 dp at scale 1.0 (`banner.dart:518`),
    // not the gallery's 17.5 dp (`14 * 1.25`) line box.
    match app.world().get::<LineHeight>(message) {
        Some(LineHeight::Px(px)) => assert!((*px - 20.0).abs() < 1e-3),
        other => panic!("banner line height is {other:?}"),
    }
}
