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
use bevy::text::{FontSize, TextFont};

use bevy::ui::{JustifyContent, PositionType};

use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_material::components::communication::{
    MAX_BADGE_LABEL_CHARS, Md3Badge, Md3BadgeState, Md3CircleAvatar, Md3CircleAvatarState,
};

use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent, TextScaler};
use bevy_ui_material::{
    Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeTextColor, ThemeTextScaleClamp,
};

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

/// Returns the initials text entity spawned as the avatar's first child.
fn initials_of(app: &App, avatar: Entity) -> Entity {
    app.world()
        .get::<Children>(avatar)
        .and_then(|children| children.iter().next().copied())
        .expect("avatar initials")
}

/// Returns the painted pixel size of the initials text.
fn initials_font_size(app: &App, initials: Entity) -> f32 {
    match app
        .world()
        .entity(initials)
        .get::<TextFont>()
        .expect("initials font")
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("initials font size is not in px: {other:?}"),
    }
}

/// Rewrites the avatar diameters the way a runtime style change does.
fn set_avatar_diameters(
    app: &mut App,
    avatar: Entity,
    min_diameter_dp: f32,
    max_diameter_dp: Option<f32>,
) {
    let mut entity = app.world_mut().entity_mut(avatar);
    let state = entity
        .get_mut::<Md3CircleAvatarState>()
        .expect("avatar state")
        .into_inner();
    state.min_diameter_dp = min_diameter_dp;
    state.max_diameter_dp = max_diameter_dp;
}

/// Returns a clone of the avatar node.
fn avatar_node(app: &App, avatar: Entity) -> Node {
    app.world()
        .entity(avatar)
        .get::<Node>()
        .expect("avatar node")
        .clone()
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

#[test]
fn circle_avatar_initials_ignore_theme_text_scale() {
    // Flutter wraps the avatar child in
    // `MediaQuery.withNoTextScaling` (`circle_avatar.dart:258`) so the
    // initials cannot escape the circle at large text scales. Issue #26:
    // the typography sync used to multiply the initials by the theme
    // scale on the next frame, painting 32 px initials in a 40 dp avatar.
    let mut app = test_app_with_raised_clamp();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.set_text_scale(2.0);
    }
    let avatar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AB")
            .spawn(commands, parent, theme)
    });
    let initials = initials_of(&app, avatar);
    pump(&mut app, 0.0);
    assert_close(
        initials_font_size(&app, initials),
        16.0,
        EPS,
        "titleMedium initials stay at 16 px at a 2x text scale",
    );
    assert_eq!(
        app.world().entity(initials).get::<ThemeTextScaleClamp>(),
        Some(&ThemeTextScaleClamp::no_scaling()),
        "the initials carry the no-scaling clamp"
    );

    // A runtime scale change must not regrow them either.
    for scale in [3.0_f32, 0.5, 1.0] {
        {
            let mut theme = app.world_mut().resource_mut::<Md3Theme>();
            theme.set_text_scale(scale);
        }
        pump(&mut app, 0.0);
        assert_close(
            initials_font_size(&app, initials),
            16.0,
            EPS,
            &format!("initials stay at 16 px after the text scale changes to {scale}"),
        );
    }
}

#[test]
fn circle_avatar_initials_ignore_foundation_scalers() {
    // The no-scaling clamp wraps the foundation scaler and the media
    // query (`compose_text_scale`): neither a `TextScaler` ancestor,
    // the `MediaQueryData` resource, nor a hosted
    // `MediaQueryDataComponent` may scale the initials.
    let mut app = test_app_with_raised_clamp();
    let parent = app
        .world_mut()
        .spawn((Node::default(), TextScaler::linear(3.0)))
        .id();
    let theme = current_theme(&app);
    let avatar = {
        let mut commands = app.world_mut().commands();
        Md3CircleAvatar::new()
            .with_initials("AB")
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let initials = initials_of(&app, avatar);

    pump(&mut app, 0.0);
    assert_close(
        initials_font_size(&app, initials),
        16.0,
        EPS,
        "a linear 3x TextScaler ancestor does not scale the initials",
    );

    app.insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)));
    pump(&mut app, 0.0);
    assert_close(
        initials_font_size(&app, initials),
        16.0,
        EPS,
        "the MediaQueryData resource scaler does not scale the initials",
    );

    app.world_mut()
        .entity_mut(parent)
        .insert(MediaQueryDataComponent(
            MediaQueryData::default().with_text_scaler(TextScaler::linear(2.5)),
        ));
    pump(&mut app, 0.0);
    assert_close(
        initials_font_size(&app, initials),
        16.0,
        EPS,
        "a hosted MediaQueryDataComponent scaler does not scale the initials",
    );
}

#[test]
fn circle_avatar_max_diameter_animates_with_diameter() {
    // Flutter's `CircleAvatar` is an `AnimatedContainer` whose
    // `BoxConstraints` (min and max diameters) all lerp through
    // `BoxConstraints.lerp` (`circle_avatar.dart:224-231`,
    // `rendering/box.dart:487-528`). Issue #27: the maximum was
    // written only at spawn, so raising both diameters left the
    // avatar clamped to the old maximum while its width grew.
    let mut app = test_app_with_raised_clamp();
    let avatar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AB")
            .spawn(commands, parent, theme)
    });
    assert_eq!(avatar_node(&app, avatar).max_width, Val::Px(40.0));

    // Grow the fixed avatar from 40 to 64 dp: min, width and max
    // travel together through the lerp midpoint.
    set_avatar_diameters(&mut app, avatar, 64.0, Some(64.0));
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(px(node.width), 52.0, 0.01, "width at the grow midpoint");
    assert_close(
        px(node.max_width),
        52.0,
        0.01,
        "max width at the grow midpoint",
    );
    assert_close(
        px(node.max_height),
        52.0,
        0.01,
        "max height at the grow midpoint",
    );
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(px(node.width), 64.0, EPS, "width settles at 64 dp");
    assert_eq!(node.max_width, Val::Px(64.0), "max width settles at 64 dp");
    assert_eq!(
        node.max_height,
        Val::Px(64.0),
        "max height settles at 64 dp"
    );

    // Shrink back to 40 dp, again through the midpoint.
    set_avatar_diameters(&mut app, avatar, 40.0, Some(40.0));
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(px(node.width), 52.0, 0.01, "width at the shrink midpoint");
    assert_close(
        px(node.max_width),
        52.0,
        0.01,
        "max width at the shrink midpoint",
    );
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(px(node.width), 40.0, EPS, "width settles back at 40 dp");
    assert_eq!(
        node.max_width,
        Val::Px(40.0),
        "max width settles back at 40 dp"
    );

    // A settled avatar writes no Node on idle frames.
    let settled_tick = app
        .world()
        .entity(avatar)
        .get_change_ticks::<Node>()
        .expect("avatar node ticks")
        .changed;
    for _ in 0..3 {
        pump(&mut app, 0.0);
    }
    assert_eq!(
        app.world()
            .entity(avatar)
            .get_change_ticks::<Node>()
            .expect("avatar node ticks")
            .changed,
        settled_tick,
        "idle frames must not mark the settled avatar node changed"
    );

    // Reduced Motion snaps the maximum together with the diameter.
    let mut reduced_app = test_app_with_raised_clamp();
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = true;
    let reduced_avatar = spawn_widget(&mut reduced_app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AB")
            .spawn(commands, parent, theme)
    });
    set_avatar_diameters(&mut reduced_app, reduced_avatar, 64.0, Some(64.0));
    pump(&mut reduced_app, 0.001);
    let node = avatar_node(&reduced_app, reduced_avatar);
    assert_close(px(node.width), 64.0, EPS, "Reduced Motion snaps width");
    assert_eq!(
        node.max_width,
        Val::Px(64.0),
        "Reduced Motion snaps max width"
    );
}

#[test]
fn circle_avatar_max_diameter_none_transitions_apply_directly() {
    // `BoxConstraints.lerp` cannot interpolate between a finite and an
    // unbounded maximum (it asserts both-finite or both-infinite), so
    // `None <-> Some` applies the new maximum directly while the
    // diameter/background lerp runs unaffected. Finite-to-finite
    // maximum-only changes still animate.
    let mut app = test_app_with_raised_clamp();
    let avatar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3CircleAvatar::new()
            .with_initials("AB")
            .spawn(commands, parent, theme)
    });

    // Some -> None: the bound drops in the first frame, not after a lerp.
    set_avatar_diameters(&mut app, avatar, 40.0, None);
    pump(&mut app, 0.0);
    let node = avatar_node(&app, avatar);
    assert_eq!(
        node.max_width,
        Val::Auto,
        "unbounded max width applies directly"
    );
    assert_eq!(
        node.max_height,
        Val::Auto,
        "unbounded max height applies directly"
    );
    assert_close(px(node.width), 40.0, EPS, "width unchanged by unbounding");

    // None -> Some: the new bound applies in the first frame.
    set_avatar_diameters(&mut app, avatar, 40.0, Some(80.0));
    pump(&mut app, 0.0);
    let node = avatar_node(&app, avatar);
    assert_eq!(
        node.max_width,
        Val::Px(80.0),
        "bounded max width applies directly"
    );
    assert_close(px(node.width), 40.0, EPS, "width unchanged by bounding");

    // Finite -> finite maximum-only change animates over 200 ms.
    set_avatar_diameters(&mut app, avatar, 40.0, Some(120.0));
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(
        px(node.max_width),
        100.0,
        0.01,
        "max width at the maximum-only midpoint",
    );
    assert_close(
        px(node.width),
        40.0,
        EPS,
        "width unchanged while max animates",
    );
    pump(&mut app, 0.1);
    assert_eq!(
        avatar_node(&app, avatar).max_width,
        Val::Px(120.0),
        "max width settles at 120 dp"
    );

    // Some -> None again, then grow the diameter while unbounded: the
    // lerp runs with no maximum, exactly as at spawn.
    set_avatar_diameters(&mut app, avatar, 40.0, None);
    pump(&mut app, 0.2);
    assert_eq!(avatar_node(&app, avatar).max_width, Val::Auto);
    set_avatar_diameters(&mut app, avatar, 64.0, None);
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(px(node.width), 52.0, 0.01, "unbounded grow midpoint width");
    assert_eq!(
        node.max_width,
        Val::Auto,
        "max stays unbounded during the grow"
    );
    pump(&mut app, 0.1);
    let node = avatar_node(&app, avatar);
    assert_close(px(node.width), 64.0, EPS, "unbounded grow settles at 64 dp");
    assert_eq!(
        node.max_width,
        Val::Auto,
        "max stays unbounded after the grow"
    );
}
