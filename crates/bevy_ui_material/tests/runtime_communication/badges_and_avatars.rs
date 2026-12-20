use super::common::{
    assert_close, badge_state, current_theme, percent, pump, px, spawn_widget,
    test_app_with_raised_clamp,
};

use super::{EPS, click_pointer, observe_activate, text_with_token};

use std::sync::atomic::Ordering;

use bevy::app::App;
use bevy::color::{Color, Mix};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::picking::Pickable;

use bevy::prelude::{BackgroundColor, Node, Text, TextColor, Val};

use bevy::ui::{JustifyContent, PositionType};

use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_material::components::communication::{
    MAX_BADGE_LABEL_CHARS, Md3Badge, Md3BadgeState, Md3CircleAvatar, Md3CircleAvatarState,
};

use bevy_ui_material::{Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeTextColor};

/// Returns the first child of `parent` that carries `token` as its text colour.
fn text_child(app: &mut App, parent: Entity, token: SemanticToken) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &ChildOf, &ThemeTextColor)>();
    query
        .iter(world)
        .find_map(|(entity, child_of, marker)| {
            (child_of.0 == parent && marker.0 == token).then_some(entity)
        })
        .expect("themed text child")
}

#[test]
fn badge_is_static_and_non_interactive() {
    let mut app = test_app_with_raised_clamp();
    let dot = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Badge::small().spawn(commands, parent, theme)
    });
    let count = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Badge::count(42).spawn(commands, parent, theme)
    });
    let overflow = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Badge::count(1_234).spawn(commands, parent, theme)
    });
    let label = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Badge::large("New").spawn(commands, parent, theme)
    });

    // M3 badges are informational: a small dot or a count/label; they never
    // handle input. Flutter's `Badge` has no gesture recognizer
    // (`badge.dart:150-160` documents 16 dp height, `(4, -4)` offset, and a
    // 1-4 character label).
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(badge_state(&app, dot), Md3BadgeState::Small);
    assert!(badge_state(&app, dot).is_dot());
    assert_eq!(badge_state(&app, count).label(), Some("42"));
    assert_eq!(badge_state(&app, count).char_count(), 2);
    assert_eq!(
        badge_state(&app, overflow).label(),
        Some("999+"),
        "counts above the default cap render as 999+"
    );
    assert_eq!(
        badge_state(&app, overflow).char_count(),
        MAX_BADGE_LABEL_CHARS
    );
    assert_eq!(badge_state(&app, label).label(), Some("New"));

    // Dot geometry: 6 dp circle at the top-end corner, offset by its diameter.
    let dot_node = app
        .world()
        .entity(dot)
        .get::<Node>()
        .expect("dot node")
        .clone();
    assert_eq!(dot_node.position_type, PositionType::Absolute);
    assert_close(percent(dot_node.left), 100.0, EPS, "dot anchored at 100 %");
    assert_close(px(dot_node.top), 0.0, EPS, "dot top offset");
    assert_close(px(dot_node.width), 6.0, EPS, "dot width");
    assert_close(px(dot_node.height), 6.0, EPS, "dot height");
    assert_eq!(dot_node.margin.left, Val::Px(-6.0));
    assert_eq!(dot_node.border_radius.top_left.x, Val::Px(3.0));

    // Large badge geometry: at least 16 dp tall, 4 dp padding, pill radius,
    // and a 4 dp lift at the top-end corner.
    let count_node = app
        .world()
        .entity(count)
        .get::<Node>()
        .expect("count node")
        .clone();
    assert_eq!(count_node.position_type, PositionType::Absolute);
    assert_close(
        percent(count_node.left),
        100.0,
        EPS,
        "badge anchored at 100 %",
    );
    assert_close(px(count_node.top), -4.0, EPS, "large badge lift");
    assert_close(px(count_node.min_width), 16.0, EPS, "minimum edge");
    assert_close(px(count_node.min_height), 16.0, EPS, "minimum height");
    assert_eq!(count_node.height, Val::Auto, "height grows with the label");
    assert_close(
        px(count_node.margin.left),
        -12.0,
        EPS,
        "negative corner offset",
    );
    assert_close(px(count_node.padding.left), 4.0, EPS, "horizontal padding");
    assert_close(px(count_node.padding.right), 4.0, EPS, "horizontal padding");
    assert_eq!(count_node.justify_content, JustifyContent::Center);
    assert_eq!(count_node.border_radius.top_left.x, Val::Px(8.0));

    // The fill is the error role and the label the on-error role.
    assert_eq!(
        app.world()
            .entity(count)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.error)
    );
    assert_eq!(
        app.world()
            .entity(count)
            .get::<ThemeBackgroundColor>()
            .map(|marker| marker.0),
        Some(SemanticToken::Error)
    );
    let text = text_child(&mut app, count, SemanticToken::OnError);
    assert_eq!(
        app.world()
            .entity(text)
            .get::<Text>()
            .map(|text| text.0.as_str()),
        Some("42")
    );
    // The dot carries no label text.
    let world = app.world_mut();
    let mut text_query = world.query::<(&ChildOf, &Text)>();
    assert!(
        text_query
            .iter(world)
            .all(|(child_of, _)| child_of.0 != dot),
        "a small badge has no label child"
    );

    // No input machinery is attached and the badge is excluded from picking.
    for entity in [dot, count] {
        assert!(
            app.world().entity(entity).get::<UiWidgetButton>().is_none(),
            "badges are not buttons"
        );
        assert!(
            app.world()
                .entity(entity)
                .get::<bevy::ui::InteractionDisabled>()
                .is_none()
        );
        let pickable = app
            .world()
            .entity(entity)
            .get::<Pickable>()
            .expect("badges are explicitly non-pickable");
        assert!(!pickable.is_hoverable);
        assert!(!pickable.should_block_lower);
    }

    // A pointer click cannot activate a badge.
    let activations = observe_activate(&mut app, count);
    click_pointer(&mut app, count);
    assert_eq!(activations.load(Ordering::SeqCst), 0);
    assert_eq!(badge_state(&app, count).label(), Some("42"));

    // Nothing about the badge animates or changes over time.
    pump(&mut app, 5.0);
    assert_eq!(badge_state(&app, count).label(), Some("42"));
    let after = app.world().entity(count).get::<Node>().expect("count node");
    assert_eq!(after.min_width, count_node.min_width);
    assert_eq!(after.height, count_node.height);
    assert_eq!(after.top, count_node.top);
}

// ---------------------------------------------------------------------------
// Snackbar: fixed/floating geometry, close affordance, and transition
// ---------------------------------------------------------------------------

#[test]
fn circle_avatar_geometry_and_roles() {
    let mut app = test_app_with_raised_clamp();
    let avatar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AH")
            .spawn(commands, parent, theme)
    });

    // Flutter's `CircleAvatar` defaults to `radius: 20` (a 40 dp circle) and
    // uses `primaryContainer`/`onPrimaryContainer` in Material 3.
    let state = app
        .world()
        .entity(avatar)
        .get::<Md3CircleAvatarState>()
        .expect("avatar state")
        .clone();
    assert_close(state.radius_dp(), 20.0, EPS, "default radius");
    assert!(state.is_fixed());

    let node = app
        .world()
        .entity(avatar)
        .get::<Node>()
        .expect("avatar node")
        .clone();
    assert_close(px(node.width), 40.0, EPS, "default diameter");
    assert_close(px(node.height), 40.0, EPS, "default diameter");
    assert_eq!(node.border_radius.top_left.x, Val::Px(20.0));

    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        app.world()
            .entity(avatar)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.primary_container)
    );
    let initials = text_with_token(&mut app, SemanticToken::OnPrimaryContainer);
    assert_eq!(
        app.world()
            .entity(initials)
            .get::<Text>()
            .map(|text| text.0.as_str()),
        Some("AH")
    );

    let small = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_radius(12.0)
            .with_initials("M")
            .spawn(commands, parent, theme)
    });
    let node = app
        .world()
        .entity(small)
        .get::<Node>()
        .expect("avatar node")
        .clone();
    assert_close(px(node.width), 24.0, EPS, "explicit radius");
    assert_eq!(node.border_radius.top_left.x, Val::Px(12.0));
}

#[test]
fn circle_avatar_lerps_diameter_and_background_on_style_change() {
    // Flutter's CircleAvatar is an AnimatedContainer over 200 ms
    // (`kThemeChangeDuration`): a runtime radius/colour change lerps instead
    // of jumping.
    let mut app = test_app_with_raised_clamp();
    let from_color = Color::srgb(0.2, 0.3, 0.4);
    let to_color = Color::srgb(0.8, 0.6, 0.4);
    let avatar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AH")
            .with_background_color(from_color)
            .spawn(commands, parent, theme)
    });
    assert_close(
        px(app
            .world()
            .entity(avatar)
            .get::<Node>()
            .expect("avatar node")
            .width),
        40.0,
        EPS,
        "spawned at the default diameter",
    );

    {
        let mut entity = app.world_mut().entity_mut(avatar);
        let state = entity
            .get_mut::<Md3CircleAvatarState>()
            .expect("avatar state")
            .into_inner();
        state.min_diameter_dp = 24.0;
        state.background_color = Some(to_color);
    }
    pump(&mut app, 0.1);
    // Midpoint of the 200 ms linear lerp: diameter 40 -> 24 gives 32 dp and
    // the background is the halfway mix.
    assert_close(
        px(app
            .world()
            .entity(avatar)
            .get::<Node>()
            .expect("avatar node")
            .width),
        32.0,
        0.01,
        "diameter at the lerp midpoint",
    );
    pump(&mut app, 0.0);
    let mid_background = app
        .world()
        .entity(avatar)
        .get::<BackgroundColor>()
        .expect("avatar background")
        .0;
    assert_eq!(
        mid_background,
        from_color.mix(&to_color, 0.5),
        "background at the lerp midpoint"
    );
    pump(&mut app, 0.1);
    assert_close(
        px(app
            .world()
            .entity(avatar)
            .get::<Node>()
            .expect("avatar node")
            .width),
        24.0,
        EPS,
        "diameter settles on the new radius",
    );
    assert_eq!(
        app.world()
            .entity(avatar)
            .get::<BackgroundColor>()
            .expect("avatar background")
            .0,
        to_color,
        "background settles on the new colour"
    );

    // Reduced Motion snaps the lerp in the frame it starts.
    let mut reduced_app = test_app_with_raised_clamp();
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = true;
    let reduced_avatar = spawn_widget(&mut reduced_app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AH")
            .spawn(commands, parent, theme)
    });
    reduced_app
        .world_mut()
        .entity_mut(reduced_avatar)
        .get_mut::<Md3CircleAvatarState>()
        .expect("avatar state")
        .min_diameter_dp = 24.0;
    pump(&mut reduced_app, 0.001);
    assert_close(
        px(reduced_app
            .world()
            .entity(reduced_avatar)
            .get::<Node>()
            .expect("avatar node")
            .width),
        24.0,
        EPS,
        "Reduced Motion snaps the avatar diameter",
    );
}

// ---------------------------------------------------------------------------
// Refresh indicator
// ---------------------------------------------------------------------------

#[test]
fn badge_color_overrides_replace_theme_bindings() {
    let mut app = test_app_with_raised_clamp();
    let background = Color::srgb(0.1, 0.2, 0.3);
    let foreground = Color::srgb(0.9, 0.8, 0.7);
    let badge = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Badge::large("9")
            .with_background_color(background)
            .with_text_color(foreground)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(badge)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(background)
    );
    assert!(
        app.world()
            .entity(badge)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit badge colour detaches the theme binding"
    );
    let label = app
        .world()
        .get::<Children>(badge)
        .and_then(|children| children.iter().next().copied())
        .expect("badge label");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<TextColor>()
            .map(|color| color.0),
        Some(foreground)
    );
    assert!(
        app.world().entity(label).get::<ThemeTextColor>().is_none(),
        "an explicit label colour detaches the theme binding"
    );
}

#[test]
fn circle_avatar_color_overrides_replace_theme_bindings() {
    let mut app = test_app_with_raised_clamp();
    let background = Color::srgb(0.2, 0.4, 0.6);
    let foreground = Color::srgb(0.8, 0.6, 0.4);
    let avatar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AB")
            .with_background_color(background)
            .with_foreground_color(foreground)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(avatar)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(background)
    );
    assert!(
        app.world()
            .entity(avatar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit avatar colour detaches the theme binding"
    );
    let initials = app
        .world()
        .get::<Children>(avatar)
        .and_then(|children| children.iter().next().copied())
        .expect("avatar initials");
    assert_eq!(
        app.world()
            .entity(initials)
            .get::<TextColor>()
            .map(|color| color.0),
        Some(foreground)
    );
    assert!(
        app.world()
            .entity(initials)
            .get::<ThemeTextColor>()
            .is_none(),
        "an explicit initials colour detaches the theme binding"
    );
}
