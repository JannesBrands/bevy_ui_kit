//! Display primitives tests, split from `motion_curves`.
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

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::ecs::hierarchy::Children;
use bevy::image::Image;
use bevy::text::{
    FontStyle, FontVariationTag, FontVariations, FontWeight, Justify, LetterSpacing, LineBreak,
    LineHeight, Strikethrough, TextColor, TextFont, TextLayout, Underline, UnderlineColor,
};
use bevy::ui::{
    BorderColor, BorderRadius, Node, Overflow, UiRect, UiTransform, Val,
    widget::{ImageNode, NodeImageMode},
};
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::display::{
    ClipRect, UiClipBehavior, UiImageFit, UiTextAlign, UiTextLimits, UiTextOverflow,
};
use bevy_ui_foundation::motion::{FadeInImage, FadeInImageState, FadeInImageTransition};
use bevy_ui_foundation::prelude::*;
use std::assert_matches;

use super::{CompletionLog, motion_test_app};

#[test]
fn text_primitive_applies_align_wrap_limits_and_spacing() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = UiText::new("Hello world")
            .align(UiTextAlign::Center)
            .no_wrap()
            .max_lines(2)
            .overflow(UiTextOverflow::Ellipsis)
            .line_height(1.5)
            .letter_spacing(0.5)
            .size(20.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let layout = app.world().entity(entity).get::<TextLayout>().unwrap();
    assert_eq!(layout.justify, Justify::Center);
    assert_eq!(layout.linebreak, LineBreak::NoWrap);

    let limits = app.world().entity(entity).get::<UiTextLimits>().unwrap();
    assert_eq!(limits.max_lines, Some(2));
    assert_eq!(limits.overflow, UiTextOverflow::Ellipsis);

    assert_eq!(
        app.world().entity(entity).get::<LineHeight>(),
        Some(&LineHeight::RelativeToFont(1.5))
    );
    assert_eq!(
        app.world().entity(entity).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(0.5))
    );
}

#[test]
fn divider_centers_hairline_with_space_indent_and_radius() {
    let mut app = motion_test_app();
    let (divider, vertical) = {
        let mut commands = app.world_mut().commands();
        let divider = Divider::m3(Color::WHITE)
            .indent(12.0)
            .end_indent(4.0)
            .radius(2.0)
            .spawn_into(&mut commands, None);
        let vertical = Divider::vertical(3.0, Color::BLACK)
            .space(24.0)
            .indent(5.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (divider, vertical)
    };

    let node = app.world().entity(divider).get::<Node>().unwrap();
    assert_eq!(node.height, Val::Px(16.0));
    assert_eq!(node.width, Val::Percent(100.0));

    let line = app.world().entity(divider).get::<Children>().unwrap()[0];
    let line_node = app.world().entity(line).get::<Node>().unwrap();
    assert_eq!(line_node.height, Val::Px(1.0));
    assert_eq!(line_node.margin.left, Val::Px(12.0));
    assert_eq!(line_node.margin.right, Val::Px(4.0));
    assert_eq!(line_node.border_radius.top_left, Val::Px(2.0).into());
    assert_eq!(
        app.world().entity(line).get::<bevy::ui::BackgroundColor>(),
        Some(&bevy::ui::BackgroundColor(Color::WHITE))
    );

    let node = app.world().entity(vertical).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(24.0));
    let line = app.world().entity(vertical).get::<Children>().unwrap()[0];
    let line_node = app.world().entity(line).get::<Node>().unwrap();
    assert_eq!(line_node.width, Val::Px(3.0));
    assert_eq!(line_node.margin.top, Val::Px(5.0));
    assert_eq!(line_node.margin.bottom, Val::Px(0.0));
}

#[test]
fn placeholder_draws_stroked_box_and_diagonals() {
    let mut app = motion_test_app();
    let (placeholder, expanded) = {
        let mut commands = app.world_mut().commands();
        let placeholder = Placeholder::new(120.0, 60.0, Color::WHITE)
            .stroke_width(2.0)
            .spawn_into(&mut commands, None);
        let expanded = Placeholder::default()
            .expand()
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (placeholder, expanded)
    };

    let node = app.world().entity(placeholder).get::<Node>().unwrap();
    assert_eq!(node.border, UiRect::all(Val::Px(2.0)));
    assert_eq!(
        app.world()
            .entity(placeholder)
            .get::<BorderColor>()
            .unwrap()
            .top,
        Color::WHITE
    );

    let children = app
        .world()
        .entity(placeholder)
        .get::<Children>()
        .expect("placeholder diagonals");
    assert_eq!(children.len(), 2);
    let expected_angle = 60.0_f32.atan2(120.0);
    let mut angles: Vec<f32> = children
        .iter()
        .map(|&child| {
            let transform = app.world().entity(child).get::<UiTransform>().unwrap();
            assert_eq!(transform.translation.x, Val::Percent(-50.0));
            transform.rotation.as_radians()
        })
        .collect();
    angles.sort_by(f32::total_cmp);
    assert!((angles[0] + expected_angle).abs() < 1e-5);
    assert!((angles[1] - expected_angle).abs() < 1e-5);
    for &child in children.iter() {
        let node = app.world().entity(child).get::<Node>().unwrap();
        assert_eq!(node.height, Val::Px(2.0));
    }

    let expanded_node = app.world().entity(expanded).get::<Node>().unwrap();
    assert_eq!(expanded_node.width, Val::Percent(100.0));
    assert_eq!(expanded_node.height, Val::Percent(100.0));
}

#[test]
fn image_primitive_maps_fit_tint_and_flips() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = UiImage::new(Handle::<Image>::default())
            .fit(UiImageFit::Fill)
            .tint(Color::srgb(1.0, 0.0, 0.0))
            .opacity(0.5)
            .flip_x(true)
            .size_px(64.0, 32.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let image = app.world().entity(entity).get::<ImageNode>().unwrap();
    assert_matches!(image.image_mode, NodeImageMode::Stretch);
    assert!(image.flip_x);
    assert!(!image.flip_y);
    let tint = image.color.to_srgba();
    assert!((tint.red - 1.0).abs() < 1e-6);
    assert!((tint.alpha - 0.5).abs() < 1e-6);
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(64.0));
    assert_eq!(node.height, Val::Px(32.0));
}

#[test]
fn fade_in_image_reveals_target_image_and_emits_completion() {
    let mut app = motion_test_app();
    let (entity, overlay) = {
        let mut commands = app.world_mut().commands();
        let entity = FadeInImage::new(Handle::<Image>::default(), Handle::<Image>::default())
            .duration(0.2)
            .fade_out_duration(0.0)
            .curve(EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let overlay = app
            .world()
            .entity(entity)
            .get::<FadeInImageState>()
            .expect("fade-in state")
            .image_entity;
        (entity, overlay)
    };

    // Consume the zero-delta baseline frame; the target image starts transparent.
    app.update();
    assert!(
        app.world()
            .entity(overlay)
            .get::<UiOpacity>()
            .unwrap()
            .0
            .abs()
            < 1e-6
    );

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<FadeInImageState>()
        .unwrap()
        .reveal();

    app.update();
    let opacity = app.world().entity(overlay).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 0.5).abs() < 1e-3, "opacity {opacity}");

    app.update();
    let opacity = app.world().entity(overlay).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 1.0).abs() < 1e-3, "opacity {opacity}");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn clip_containers_respect_clip_behavior_and_radius() {
    let mut app = motion_test_app();
    let (rounded, unclipped, oval, _rect) = {
        let mut commands = app.world_mut().commands();
        let rounded = ClipRRect::new(12.0).spawn_into(&mut commands, None);
        let unclipped = ClipRRect::new(8.0)
            .clip_behavior(UiClipBehavior::None)
            .spawn_into(&mut commands, None);
        let oval = ClipOval::new().spawn_into(&mut commands, None);
        let rect = ClipRect::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        (rounded, unclipped, oval, rect)
    };

    let node = app.world().entity(rounded).get::<Node>().unwrap();
    assert_eq!(node.overflow, Overflow::clip());
    assert_eq!(node.border_radius.top_left, Val::Px(12.0).into());

    assert_eq!(
        app.world()
            .entity(unclipped)
            .get::<Node>()
            .unwrap()
            .overflow,
        Overflow::DEFAULT
    );
    assert_eq!(
        app.world()
            .entity(oval)
            .get::<Node>()
            .unwrap()
            .border_radius,
        BorderRadius::MAX
    );
}

#[test]
fn icon_primitive_maps_variable_font_axes_and_opacity() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = UiIcon::new("terrain")
            .glyph("\u{E564}")
            .fill(1.0)
            .weight(500.0)
            .grade(25.0)
            .optical_size(48.0)
            .opacity(0.5)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let expected = FontVariations::builder()
        .set(FontVariationTag::new(b"FILL"), 1.0)
        .set(FontVariationTag::WEIGHT, 500.0)
        .set(FontVariationTag::new(b"GRAD"), 25.0)
        .set(FontVariationTag::OPTICAL_SIZE, 48.0)
        .build();
    let font = app.world().entity(entity).get::<TextFont>().unwrap();
    assert_eq!(font.font_variations, expected);
    assert!(
        (app.world()
            .entity(entity)
            .get::<TextColor>()
            .unwrap()
            .0
            .to_srgba()
            .alpha
            - 0.5)
            .abs()
            < 1e-6
    );
}

#[test]
fn text_primitive_maps_font_weight_style_and_decoration() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = UiText::new("styled")
            .weight(FontWeight::BOLD)
            .font_style(FontStyle::Italic)
            .underline(Some(Color::WHITE))
            .strikethrough(None)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let font = app.world().entity(entity).get::<TextFont>().unwrap();
    assert_eq!(font.weight, FontWeight::BOLD);
    assert_eq!(font.style, FontStyle::Italic);
    assert!(app.world().entity(entity).contains::<Underline>());
    assert!(app.world().entity(entity).contains::<Strikethrough>());
    assert_eq!(
        app.world().entity(entity).get::<UnderlineColor>(),
        Some(&UnderlineColor(Color::WHITE))
    );
}

#[test]
fn fade_in_image_sequential_transition_fades_placeholder_first() {
    let mut app = motion_test_app();
    let (entity, target, placeholder) = {
        let mut commands = app.world_mut().commands();
        let entity = FadeInImage::new(Handle::<Image>::default(), Handle::<Image>::default())
            .duration(0.2)
            .fade_out_duration(0.1)
            .curve(EasingCurve::Linear)
            .fade_out_curve(EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let state = app
            .world()
            .entity(entity)
            .get::<FadeInImageState>()
            .expect("fade-in state");
        (entity, state.image_entity, state.placeholder_entity)
    };

    // Consume the zero-delta baseline frame.
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<FadeInImageState>()
        .unwrap()
        .reveal();

    // 100 ms: the placeholder has faded out; the target has not started yet.
    app.update();
    let placeholder_opacity = app
        .world()
        .entity(placeholder)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    let target_opacity = app.world().entity(target).get::<UiOpacity>().unwrap().0;
    assert!(
        placeholder_opacity.abs() < 1e-3,
        "placeholder {placeholder_opacity}"
    );
    assert!(target_opacity.abs() < 1e-3, "target {target_opacity}");
    assert!(
        !app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );

    // 200 ms: halfway through the 200 ms fade-in.
    app.update();
    let target_opacity = app.world().entity(target).get::<UiOpacity>().unwrap().0;
    assert!(
        (target_opacity - 0.5).abs() < 1e-3,
        "target {target_opacity}"
    );

    // 300 ms: fully faded in and completed.
    app.update();
    let target_opacity = app.world().entity(target).get::<UiOpacity>().unwrap().0;
    assert!(
        (target_opacity - 1.0).abs() < 1e-3,
        "target {target_opacity}"
    );
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );
}

#[test]
fn fade_in_image_fade_in_over_keeps_placeholder_opaque() {
    let mut app = motion_test_app();
    let (entity, target, placeholder) = {
        let mut commands = app.world_mut().commands();
        let entity = FadeInImage::new(Handle::<Image>::default(), Handle::<Image>::default())
            .duration(0.2)
            .curve(EasingCurve::Linear)
            .transition(FadeInImageTransition::FadeInOver)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let state = app
            .world()
            .entity(entity)
            .get::<FadeInImageState>()
            .expect("fade-in state");
        (entity, state.image_entity, state.placeholder_entity)
    };

    app.update();
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<FadeInImageState>()
        .unwrap()
        .reveal();

    app.update();
    let placeholder_opacity = app
        .world()
        .entity(placeholder)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    let target_opacity = app.world().entity(target).get::<UiOpacity>().unwrap().0;
    assert!((placeholder_opacity - 1.0).abs() < 1e-6);
    assert!(
        (target_opacity - 0.5).abs() < 1e-3,
        "target {target_opacity}"
    );

    app.update();
    let placeholder_opacity = app
        .world()
        .entity(placeholder)
        .get::<UiOpacity>()
        .unwrap()
        .0;
    let target_opacity = app.world().entity(target).get::<UiOpacity>().unwrap().0;
    assert!((placeholder_opacity - 1.0).abs() < 1e-6);
    assert!((target_opacity - 1.0).abs() < 1e-3);
}

#[test]
fn fade_in_image_placeholder_fit_is_independent() {
    let mut app = motion_test_app();
    let (target, placeholder) = {
        let mut commands = app.world_mut().commands();
        let entity = FadeInImage::new(Handle::<Image>::default(), Handle::<Image>::default())
            .fit(UiImageFit::Contain)
            .placeholder_fit(UiImageFit::Fill)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        let state = app
            .world()
            .entity(entity)
            .get::<FadeInImageState>()
            .expect("fade-in state");
        (state.image_entity, state.placeholder_entity)
    };

    assert_matches!(
        app.world()
            .entity(placeholder)
            .get::<ImageNode>()
            .unwrap()
            .image_mode,
        NodeImageMode::Stretch
    );
    assert_matches!(
        app.world()
            .entity(target)
            .get::<ImageNode>()
            .unwrap()
            .image_mode,
        NodeImageMode::Auto
    );
}
