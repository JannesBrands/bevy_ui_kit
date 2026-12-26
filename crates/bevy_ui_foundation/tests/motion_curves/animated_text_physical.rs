//! Animated text physical tests, split from `motion_curves`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::assert_is_empty,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::unreadable_literal,
    clippy::explicit_iter_loop,
    clippy::float_cmp
)]

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::text::{FontSize, FontWeight, TextColor, TextFont};
use bevy::ui::{BorderRadius, BoxShadow, Node, Val};
use bevy_ui_foundation::TextScaler;
use bevy_ui_foundation::flutter_draw_shadow;
use bevy_ui_foundation::motion::{
    AnimatedDefaultTextStyleState, AnimatedPhysicalModelState, AnimatedTextStyle,
    PhysicalModelShape, PhysicalModelStyle,
};
use bevy_ui_foundation::prelude::*;

use super::{CompletionLog, motion_test_app};

#[test]
fn animated_default_text_style_tweens_descendant_text() {
    let mut app = motion_test_app();
    let (entity, text) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            0.3,
        )
        .curve(EasingCurve::Linear)
        .child(
            UiText::new("hello")
                .size(10.0)
                .color(Color::BLACK)
                .weight(FontWeight::BOLD),
        )
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let text = app.world().entity(entity).get::<Children>().unwrap()[0];
        (entity, text)
    };
    let font_px = |app: &App, text: Entity| -> f32 {
        match app
            .world()
            .entity(text)
            .get::<TextFont>()
            .unwrap()
            .font_size
        {
            FontSize::Px(px) => px,
            other => panic!("expected FontSize::Px, got {other:?}"),
        }
    };

    app.update(); // baseline applies the target style; nothing completes
    assert!((font_px(&app, text) - 20.0).abs() < 1e-3);
    assert_eq!(
        app.world().entity(text).get::<TextFont>().unwrap().weight,
        FontWeight::NORMAL
    );
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedDefaultTextStyleState>()
        .unwrap()
        .set_target_style(AnimatedTextStyle::new(30.0, Color::BLACK, FontWeight::BOLD));

    app.update(); // 100 ms of 300 ms: size ~23.3, weight not yet flipped
    assert!((font_px(&app, text) - 23.333).abs() < 1e-3);
    assert_eq!(
        app.world().entity(text).get::<TextFont>().unwrap().weight,
        FontWeight::NORMAL
    );

    app.update(); // 200 ms: size ~26.7, past the midpoint -> weight flips
    assert!((font_px(&app, text) - 26.666).abs() < 1e-3);
    assert_eq!(
        app.world().entity(text).get::<TextFont>().unwrap().weight,
        FontWeight::BOLD
    );

    app.update(); // 300 ms: complete
    assert!((font_px(&app, text) - 30.0).abs() < 1e-3);
    let color = app
        .world()
        .entity(text)
        .get::<TextColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!(color.red.abs() < 1e-3, "color {color:?}");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_default_text_style_size_is_the_pre_scaler_base() {
    // The animated size is the descendant's pre-scaler base: under a
    // `Linear(2.0)` ancestor the scaler sync scales the interpolated
    // base (Flutter resolves `DefaultTextStyle` first, then the
    // ambient `TextScaler`, `widgets/text.dart:755-760`), instead of
    // the sync re-deriving the stale authored `UiText` size (10 px)
    // over the animation on the same frame.
    let mut app = motion_test_app();
    let parent = app.world_mut().spawn(TextScaler::linear(2.0)).id();
    let (entity, text) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            0.3,
        )
        .curve(EasingCurve::Linear)
        .child(UiText::new("hello").size(10.0))
        .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        let text = app.world().entity(entity).get::<Children>().unwrap()[0];
        (entity, text)
    };
    let font_px = |app: &App, text: Entity| -> f32 {
        match app
            .world()
            .entity(text)
            .get::<TextFont>()
            .unwrap()
            .font_size
        {
            FontSize::Px(px) => px,
            other => panic!("expected FontSize::Px, got {other:?}"),
        }
    };

    app.update(); // baseline: animated base 20 px, scaled 2x
    assert!((font_px(&app, text) - 40.0).abs() < 1e-3);

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedDefaultTextStyleState>()
        .unwrap()
        .set_target_style(AnimatedTextStyle::new(
            30.0,
            Color::WHITE,
            FontWeight::NORMAL,
        ));

    app.update(); // 100 ms of 300 ms: base ~23.3 px, scaled 2x
    assert!((font_px(&app, text) - 46.666).abs() < 1e-3);
}

#[test]
fn animated_default_text_style_skips_nested_host_subtrees() {
    let mut app = motion_test_app();
    let (outer_text, nested_text) = {
        let mut commands = app.world_mut().commands();
        let nested = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(12.0, Color::BLACK, FontWeight::NORMAL),
            0.3,
        )
        .child(UiText::new("nested").size(99.0).color(Color::WHITE));
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            0.3,
        )
        .child(UiText::new("outer").size(99.0).color(Color::BLACK))
        .child(nested)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let children = app.world().entity(entity).get::<Children>().unwrap();
        let outer_text = children[0];
        let nested_host = children[1];
        let nested_text = app.world().entity(nested_host).get::<Children>().unwrap()[0];
        (outer_text, nested_text)
    };

    app.update();

    let px_of = |app: &App, entity: Entity| -> f32 {
        match app
            .world()
            .entity(entity)
            .get::<TextFont>()
            .unwrap()
            .font_size
        {
            FontSize::Px(px) => px,
            other => panic!("expected FontSize::Px, got {other:?}"),
        }
    };
    assert!((px_of(&app, outer_text) - 20.0).abs() < 1e-3);
    // The nested host's own style wins inside its subtree.
    assert!((px_of(&app, nested_text) - 12.0).abs() < 1e-3);
}

#[test]
fn animated_default_text_style_snaps_under_reduced_motion() {
    let mut app = motion_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;
    let (entity, text) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            0.3,
        )
        .curve(EasingCurve::Linear)
        .child(UiText::new("hello").size(10.0).color(Color::BLACK))
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let text = app.world().entity(entity).get::<Children>().unwrap()[0];
        (entity, text)
    };
    app.update();

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedDefaultTextStyleState>()
        .unwrap()
        .set_target_style(AnimatedTextStyle::new(30.0, Color::BLACK, FontWeight::BOLD));

    app.update(); // reduced motion: snaps in a single frame
    let font = app.world().entity(text).get::<TextFont>().unwrap();
    assert_eq!(font.font_size, FontSize::Px(30.0));
    assert_eq!(font.weight, FontWeight::BOLD);
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_default_text_style_settled_skips_descendant_rework() {
    // Once a text style has completed and been applied, later frames
    // must not re-walk (and re-override) descendants: a host edit to the
    // descendant's font after settle survives, and completion still
    // fires exactly once.
    fn completion_count(app: &App, entity: Entity) -> usize {
        app.world()
            .resource::<CompletionLog>()
            .events
            .iter()
            .filter(|event_entity| **event_entity == entity)
            .count()
    }

    let mut app = motion_test_app();
    let (entity, text) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            0.2,
        )
        .curve(EasingCurve::Linear)
        .child(UiText::new("hello").size(10.0))
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let text = app.world().entity(entity).get::<Children>().unwrap()[0];
        (entity, text)
    };

    app.update(); // baseline: settled style applied to the descendant
    assert_eq!(
        app.world()
            .entity(text)
            .get::<TextFont>()
            .unwrap()
            .font_size,
        FontSize::Px(20.0)
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedDefaultTextStyleState>()
        .unwrap()
        .set_target_style(AnimatedTextStyle::new(
            30.0,
            Color::WHITE,
            FontWeight::NORMAL,
        ));
    app.update();
    app.update(); // 200 ms: transition completes and applies 30 px
    assert_eq!(
        app.world()
            .entity(text)
            .get::<TextFont>()
            .unwrap()
            .font_size,
        FontSize::Px(30.0)
    );
    assert_eq!(
        completion_count(&app, entity),
        1,
        "completion fires exactly once"
    );

    // Host edit after settle: subsequent frames must leave it alone
    // (no descendant re-walk) instead of forcing the settled style back.
    app.world_mut()
        .entity_mut(text)
        .get_mut::<TextFont>()
        .unwrap()
        .font_size = FontSize::Px(99.0);
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .entity(text)
            .get::<TextFont>()
            .unwrap()
            .font_size,
        FontSize::Px(99.0),
        "a settled text style must not rework descendants on later frames"
    );
    assert_eq!(
        completion_count(&app, entity),
        1,
        "no duplicate completion after settle"
    );
}

#[test]
fn animated_default_text_style_lerps_extended_fields() {
    // WP-4/M05 + TXT-07: letter spacing and line height lerp like the
    // size, font width flips at the eased midpoint like the weight,
    // and a driven background colour is inserted on descendants
    // (Flutter `TextStyle.lerp`, `painting/text_style.dart:1287-1332`).
    use bevy::text::{FontWidth, LetterSpacing, LineHeight, TextBackgroundColor};

    let mut app = motion_test_app();
    let (entity, text) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL)
                .letter_spacing(0.0)
                .line_height(1.2)
                .font_width(FontWidth::NORMAL)
                .background_color(Color::BLACK),
            0.3,
        )
        .curve(EasingCurve::Linear)
        .child(UiText::new("hello"))
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let text = app.world().entity(entity).get::<Children>().unwrap()[0];
        (entity, text)
    };

    app.update(); // baseline applies the driven fields
    assert_eq!(
        app.world().entity(text).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(0.0))
    );
    assert_eq!(
        app.world().entity(text).get::<TextBackgroundColor>(),
        Some(&TextBackgroundColor(Color::BLACK)),
        "driven background is inserted on the descendant"
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedDefaultTextStyleState>()
        .unwrap()
        .set_target_style(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL)
                .letter_spacing(3.0)
                .line_height(2.7)
                .font_width(FontWidth::EXPANDED)
                .background_color(Color::WHITE),
        );

    app.update(); // 100 ms of 300 ms: numeric fields interpolate
    let spacing_px = match app.world().entity(text).get::<LetterSpacing>() {
        Some(LetterSpacing::Px(px)) => *px,
        other => panic!("expected LetterSpacing::Px, got {other:?}"),
    };
    assert!(
        (spacing_px - 1.0).abs() < 1e-3,
        "letter spacing lerps: {spacing_px}"
    );
    assert_eq!(
        app.world().entity(text).get::<TextFont>().unwrap().width,
        FontWidth::NORMAL,
        "width has not flipped before the midpoint"
    );

    app.update(); // 200 ms: past the midpoint -> width flips
    assert_eq!(
        app.world().entity(text).get::<TextFont>().unwrap().width,
        FontWidth::EXPANDED,
        "width flips at the eased midpoint"
    );
    let height = app.world().entity(text).get::<LineHeight>().unwrap();
    assert!(
        matches!(height, LineHeight::RelativeToFont(f) if (f - 2.2).abs() < 1e-3),
        "line height lerps: {height:?}"
    );
}

#[test]
fn animated_default_text_style_respects_the_ignore_opt_out() {
    // WP-4/M05: `IgnoreAnimatedTextStyle` (via the `UiText` builder)
    // keeps the authored style inside an animated host, while an
    // unmarked sibling is still overridden.
    let mut app = motion_test_app();
    let (plain, marked) = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedDefaultTextStyle::new(
            AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::NORMAL),
            0.3,
        )
        .curve(EasingCurve::Linear)
        .child(UiText::new("plain"))
        .child(
            UiText::new("marked")
                .size(10.0)
                .color(Color::BLACK)
                .ignore_animated_text_style(true),
        )
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let children = app.world().entity(entity).get::<Children>().unwrap();
        (children[0], children[1])
    };
    app.update();
    let px = |app: &App, text: Entity| match app
        .world()
        .entity(text)
        .get::<TextFont>()
        .unwrap()
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("expected FontSize::Px, got {other:?}"),
    };
    assert!(
        (px(&app, plain) - 20.0).abs() < 1e-3,
        "host drives the sibling"
    );
    assert!(
        (px(&app, marked) - 10.0).abs() < 1e-3,
        "opt-out keeps authored size"
    );
    let marked_color = app
        .world()
        .entity(marked)
        .get::<TextColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!(
        marked_color.red.abs() < 1e-3,
        "opt-out keeps authored colour"
    );
}

#[test]
fn animated_physical_model_tweens_elevation_color_and_radius() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedPhysicalModel::new(
            PhysicalModelStyle::new(2.0, Color::WHITE, Color::BLACK, 8.0),
            0.2,
        )
        .curve(EasingCurve::Linear)
        .child(Container::new().size_px(40.0, 40.0))
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // Initial style equals the target (no-op at spawn).
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.border_radius.top_left, Val::Px(8.0).into());
    let shadow = app.world().entity(entity).get::<BoxShadow>().unwrap();
    // Flutter's PhysicalModel shadow is the drawShadow pair
    // (ambient + spot), not a single generic layer.
    assert_eq!(*shadow, flutter_draw_shadow(2.0, Color::BLACK));
    assert_eq!(shadow.0.len(), 2);
    assert_eq!(shadow.0[0].y_offset, Val::Px(0.0), "ambient is centred");

    app.update(); // baseline: settled, no completion yet
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedPhysicalModelState>()
        .unwrap()
        .set_target(PhysicalModelStyle::new(
            6.0,
            Color::BLACK,
            Color::WHITE,
            16.0,
        ));

    app.update(); // 100 ms of 200 ms: halfway
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.border_radius.top_left, Val::Px(12.0).into());
    let shadow = app.world().entity(entity).get::<BoxShadow>().unwrap();
    // Halfway (elevation 4) the spot layer reads the drawShadow model
    // at 4 dp: blur σ≈3.89, offset y≈5.19 (the shadow colour is also
    // mid-tween, so geometry is what pins the elevation here).
    assert_eq!(shadow.0.len(), 2);
    let Val::Px(spot_blur) = shadow.0[1].blur_radius else {
        panic!("shadow blur is not in pixels");
    };
    let Val::Px(spot_y) = shadow.0[1].y_offset else {
        panic!("shadow offset is not in pixels");
    };
    assert!(
        (spot_blur - 3.8861).abs() < 1e-3,
        "mid-tween spot blur: {spot_blur}"
    );
    assert!(
        (spot_y - 5.1944).abs() < 1e-3,
        "mid-tween spot offset: {spot_y}"
    );
    let bg = app
        .world()
        .entity(entity)
        .get::<bevy::ui::BackgroundColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!((bg.red - 0.5).abs() < 1e-3, "bg {bg:?}");

    app.update(); // complete
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.border_radius.top_left, Val::Px(16.0).into());
    let shadow = app.world().entity(entity).get::<BoxShadow>().unwrap();
    assert_eq!(*shadow, flutter_draw_shadow(6.0, Color::WHITE));
    let bg = app
        .world()
        .entity(entity)
        .get::<bevy::ui::BackgroundColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!(bg.red.abs() < 1e-3, "bg {bg:?}");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn animated_physical_model_snaps_color_when_disabled_and_circle_shape() {
    let mut app = motion_test_app();
    let (rect, circle) = {
        let mut commands = app.world_mut().commands();
        let rect = AnimatedPhysicalModel::new(
            PhysicalModelStyle::new(2.0, Color::WHITE, Color::BLACK, 8.0),
            0.2,
        )
        .curve(EasingCurve::Linear)
        .animate_color(false)
        .spawn_into(&mut commands, None);
        let circle = AnimatedPhysicalModel::new(
            PhysicalModelStyle::new(4.0, Color::WHITE, Color::BLACK, 24.0),
            0.2,
        )
        .shape(PhysicalModelShape::Circle)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (rect, circle)
    };

    let node = app.world().entity(circle).get::<Node>().unwrap();
    assert_eq!(node.border_radius, BorderRadius::MAX);

    app.update();

    app.world_mut()
        .entity_mut(rect)
        .get_mut::<AnimatedPhysicalModelState>()
        .unwrap()
        .set_target(PhysicalModelStyle::new(
            6.0,
            Color::BLACK,
            Color::WHITE,
            16.0,
        ));

    app.update(); // halfway: colour already snapped, radius still tweening
    let bg = app
        .world()
        .entity(rect)
        .get::<bevy::ui::BackgroundColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!(bg.red.abs() < 1e-3, "bg {bg:?}");
    let node = app.world().entity(rect).get::<Node>().unwrap();
    assert_eq!(node.border_radius.top_left, Val::Px(12.0).into());
}

#[test]
fn animated_physical_model_snaps_under_reduced_motion() {
    let mut app = motion_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedPhysicalModel::new(
            PhysicalModelStyle::new(2.0, Color::WHITE, Color::BLACK, 8.0),
            0.2,
        )
        .curve(EasingCurve::Linear)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedPhysicalModelState>()
        .unwrap()
        .set_target_elevation(6.0);

    app.update(); // reduced motion: snaps in a single frame
    let shadow = app.world().entity(entity).get::<BoxShadow>().unwrap();
    assert_eq!(*shadow, flutter_draw_shadow(6.0, Color::BLACK));
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}
