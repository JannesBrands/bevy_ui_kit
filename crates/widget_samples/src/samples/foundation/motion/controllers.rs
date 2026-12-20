//! Controller, explicit handle, and transition samples FND-M19 through FND-M23.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedOpacityState, AnimatedTransformState, AnimationControllerState,
    AnimationStatus, AnimationStatusChanged, AnimationValue, FadeTransition, GestureActivated,
    ScaleTransition, SlideTransition, UiOpacity,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) fn animation_controller(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimationController",
        "Drive a 1.2 s controller forward, reverse, repeat and fling; status events update the label.",
    );
    let card = panel(cx, page, 720.0);
    heading(cx, card, "Controller lifecycle + visible progress proxy");
    let preview = stage(cx, card, 540.0, 180.0);
    let controller = cx.commands.spawn(AnimationControllerState::new(1.2)).id();
    let proxy = AnimatedBox::new(1.2)
        .curve(EasingCurve::EaseInOutCubic)
        .size_px(42.0, 28.0)
        .rounded(10.0)
        .bg(ACCENT)
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(
        cx,
        card,
        "Controller: Dismissed · value 0.00 · duration 1.2 s",
    );
    cx.commands.entity(controller).observe(
        move |event: On<AnimationStatusChanged>, mut texts: Query<&mut Text>| {
            set_text(
                &mut texts,
                label,
                format!(
                    "Controller status: {:?} → {:?}",
                    event.previous_status, event.status
                ),
            );
        },
    );
    on_complete(cx, controller, label, "Controller completed / settled");

    let forward_btn = button(cx, controls, "Forward");
    cx.commands.entity(forward_btn).observe(
        move |_: On<GestureActivated>,
              mut controllers: Query<&mut AnimationControllerState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = controllers.get_mut(controller) {
                state.forward();
            }
            if let Ok(mut state) = boxes.get_mut(proxy) {
                state.set_timed_size(320.0, 28.0, 1.2, EasingCurve::EaseInOutCubic);
            }
            set_text(&mut texts, label, "Forward · 1.2 s");
        },
    );
    let reverse_btn = button(cx, controls, "Reverse");
    cx.commands.entity(reverse_btn).observe(
        move |_: On<GestureActivated>,
              mut controllers: Query<&mut AnimationControllerState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = controllers.get_mut(controller) {
                state.reverse();
            }
            if let Ok(mut state) = boxes.get_mut(proxy) {
                state.set_timed_size(42.0, 28.0, 1.2, EasingCurve::EaseInOutCubic);
            }
            set_text(&mut texts, label, "Reverse · 1.2 s");
        },
    );
    let repeat_btn = button(cx, controls, "Repeat ×2");
    cx.commands.entity(repeat_btn).observe(
        move |_: On<GestureActivated>,
              mut controllers: Query<&mut AnimationControllerState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = controllers.get_mut(controller) {
                state.repeat(0.6, Some(2), true);
            }
            if let Ok(mut state) = boxes.get_mut(proxy) {
                state.set_timed_size(320.0, 28.0, 1.2, EasingCurve::EaseInOutCubic);
            }
            set_text(
                &mut texts,
                label,
                "Repeat · period 0.6 s · count 2 · reverse alternates",
            );
        },
    );
    let fling_btn = button(cx, controls, "Fling");
    cx.commands.entity(fling_btn).observe(
        move |_: On<GestureActivated>,
              mut controllers: Query<&mut AnimationControllerState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = controllers.get_mut(controller) {
                state.fling(2.5);
            }
            if let Ok(mut state) = boxes.get_mut(proxy) {
                state.set_timed_size(320.0, 28.0, 0.5, EasingCurve::EaseOutCubic);
            }
            set_text(
                &mut texts,
                label,
                "Fling · velocity 2.5 on the default fling spring",
            );
        },
    );
    caption(
        cx,
        card,
        "The controller entity is stepped by UiFoundationPlugin; the bar is a visible progress proxy.",
    );
}

pub(super) fn animation_value_explicit_handles(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimationValue (explicit handles)",
        "Use a manual AnimationValue<f32> handle to drive FadeTransition, and keep a controller-bound handle beside it.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Manual handle · controller-bound handle");
    let preview = stage(cx, card, 500.0, 190.0);
    let row = Row::new()
        .spacing(24.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    let controller = cx.commands.spawn(AnimationControllerState::new(1.0)).id();
    let _bound_handle = cx
        .commands
        .spawn(AnimationValue::new(0.0_f32, 1.0_f32, controller))
        .id();
    let manual_handle = cx.commands.spawn(AnimationValue::manual(1.0_f32)).id();
    let fade_node = Container::new()
        .size_px(180.0, 90.0)
        .rounded(14.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("FadeTransition").size(13.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(row));
    cx.commands
        .entity(fade_node)
        .insert((FadeTransition::new(manual_handle), UiOpacity(1.0)));
    let proxy = AnimatedOpacity::new(1.0, 0.4)
        .curve(EasingCurve::EaseInOut)
        .size_px(180.0, 90.0)
        .rounded(14.0)
        .bg(ACCENT4)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("AnimatedOpacity proxy")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(row));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Manual handle 1.00 · FadeTransition opacity 1.00");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, proxy, label, "Proxy opacity transition complete");

    let handle_btn = button(cx, controls, "Write manual handle 0.35 / 1.0");
    cx.commands.entity(handle_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut handles: Query<&mut AnimationValue<f32>>,
              mut proxies: Query<&mut AnimatedOpacityState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let value = if toggle.0 { 0.35 } else { 1.0 };
            if let Ok(mut handle) = handles.get_mut(manual_handle) {
                handle.set_value(value);
                handle.set_status(if value >= 1.0 {
                    AnimationStatus::Completed
                } else {
                    AnimationStatus::Dismissed
                });
            }
            if let Ok(mut state) = proxies.get_mut(proxy) {
                state.set_target(value);
            }
            set_text(
                &mut texts,
                label,
                format!("Manual handle {value:.2} · FadeTransition bound · proxy easing"),
            );
        },
    );
    let controller_btn = button(cx, controls, "Run controller-bound handle");
    cx.commands.entity(controller_btn).observe(
        move |_: On<GestureActivated>,
              mut controllers: Query<&mut AnimationControllerState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = controllers.get_mut(controller) {
                state.forward();
                set_text(
                    &mut texts,
                    label,
                    "Controller forwarded · bind a host stepper to sync the bound handle",
                );
            }
        },
    );
    caption(
        cx,
        card,
        "AnimationValue::manual writes values directly; bound handles need a host register_animation_value_system::<f32>.",
    );
}

pub(super) fn fade_transition(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FadeTransition",
        "Bind an AnimationValue<f32> handle to a node's UiOpacity and drive it from manual handle writes.",
    );
    let card = panel(cx, page, 700.0);
    heading(cx, card, "Explicit fade binding");
    let preview = stage(cx, card, 520.0, 200.0);
    let row = Row::new()
        .spacing(24.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    let handle = cx.commands.spawn(AnimationValue::manual(1.0_f32)).id();
    let fade_node = Container::new()
        .size_px(180.0, 92.0)
        .rounded(14.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("FadeTransition").size(13.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(row));
    cx.commands
        .entity(fade_node)
        .insert((FadeTransition::new(handle), UiOpacity(1.0)));
    let proxy = AnimatedOpacity::new(1.0, 0.4)
        .curve(EasingCurve::EaseInOut)
        .size_px(180.0, 92.0)
        .rounded(14.0)
        .bg(ACCENT4)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("AnimatedOpacity proxy")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(row));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "handle 1.00 · FadeTransition opacity 1.00");
    on_complete(cx, proxy, label, "Proxy fade transition complete");

    let out_btn = button(cx, controls, "Fade out (handle 0.15)");
    cx.commands.entity(out_btn).observe(
        move |_: On<GestureActivated>,
              mut handles: Query<&mut AnimationValue<f32>>,
              mut proxies: Query<&mut AnimatedOpacityState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = handles.get_mut(handle) {
                state.set_value(0.15);
            }
            if let Ok(mut state) = proxies.get_mut(proxy) {
                state.set_target(0.15);
            }
            set_text(
                &mut texts,
                label,
                "handle 0.15 → FadeTransition opacity 0.15 (proxy easing)",
            );
        },
    );
    let in_btn = button(cx, controls, "Fade in (handle 1.0)");
    cx.commands.entity(in_btn).observe(
        move |_: On<GestureActivated>,
              mut handles: Query<&mut AnimationValue<f32>>,
              mut proxies: Query<&mut AnimatedOpacityState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = handles.get_mut(handle) {
                state.set_value(1.0);
            }
            if let Ok(mut state) = proxies.get_mut(proxy) {
                state.set_target(1.0);
            }
            set_text(
                &mut texts,
                label,
                "handle 1.00 → FadeTransition opacity 1.00",
            );
        },
    );
    caption(
        cx,
        card,
        "FadeTransition reads AnimationValue<f32>.value for UiOpacity; drive the handle each frame for smooth motion.",
    );
}

pub(super) fn slide_transition(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SlideTransition",
        "Bind an AnimationValue<Vec2> handle as a fractional translation of the node's own size.",
    );
    let card = panel(cx, page, 720.0);
    heading(cx, card, "Explicit slide binding");
    let preview = stage(cx, card, 580.0, 200.0);
    let row = Row::new()
        .spacing(36.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    let handle = cx
        .commands
        .spawn(AnimationValue::<Vec2>::manual(Vec2::new(-0.35, 0.0)))
        .id();
    let slide_node = Container::new()
        .size_px(140.0, 86.0)
        .rounded(14.0)
        .bg(ACCENT2)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("SlideTransition")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(row));
    cx.commands
        .entity(slide_node)
        .insert((SlideTransition::new(handle), UiTransform::default()));
    let proxy = AnimatedSlide::new(Vec2::new(-0.35, 0.0), 0.5)
        .curve(EasingCurve::EaseInOutCubic)
        .size_px(140.0, 86.0)
        .rounded(14.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("AnimatedSlide proxy")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(row));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "handle offset (-0.35, 0.00)");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, proxy, label, "Proxy slide transition complete");

    let slide_btn = button(cx, controls, "Slide left / right");
    cx.commands.entity(slide_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut handles: Query<&mut AnimationValue<Vec2>>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let offset = if toggle.0 {
                Vec2::new(0.35, 0.0)
            } else {
                Vec2::new(-0.35, 0.0)
            };
            if let Ok(mut state) = handles.get_mut(handle) {
                state.set_value(offset);
            }
            if let Ok(mut state) = transforms.get_mut(proxy) {
                state.set_target_offset(offset);
            }
            set_text(
                &mut texts,
                label,
                format!("handle offset ({:+.2}, {:+.2})", offset.x, offset.y),
            );
        },
    );
    caption(
        cx,
        card,
        "SlideTransition writes the fractional offset as a percentage translation; both axes are supported.",
    );
}

pub(super) fn scale_transition(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ScaleTransition",
        "Bind an AnimationValue<f32> handle to a uniform UiTransform scale.",
    );
    let card = panel(cx, page, 700.0);
    heading(cx, card, "Explicit scale binding");
    let preview = stage(cx, card, 560.0, 210.0);
    let row = Row::new()
        .spacing(40.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    let handle = cx.commands.spawn(AnimationValue::manual(1.0_f32)).id();
    let scale_node = Container::new()
        .size_px(136.0, 84.0)
        .rounded(14.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("ScaleTransition")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(row));
    cx.commands
        .entity(scale_node)
        .insert((ScaleTransition::new(handle), UiTransform::default()));
    let proxy = AnimatedScale::new(1.0, 0.5)
        .curve(EasingCurve::EaseOutBack)
        .size_px(136.0, 84.0)
        .rounded(14.0)
        .bg(ACCENT4)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("AnimatedScale proxy")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(row));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "handle scale 1.00");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, proxy, label, "Proxy scale transition complete");

    let scale_btn = button(cx, controls, "Scale up / down");
    cx.commands.entity(scale_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut handles: Query<&mut AnimationValue<f32>>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let scale = if toggle.0 { 1.25 } else { 1.0 };
            if let Ok(mut state) = handles.get_mut(handle) {
                state.set_value(scale);
            }
            if let Ok(mut state) = transforms.get_mut(proxy) {
                state.set_target_scale(scale);
            }
            set_text(&mut texts, label, format!("handle scale {scale:.2}"));
        },
    );
    caption(
        cx,
        card,
        "ScaleTransition writes a uniform scale from AnimationValue<f32>.value into UiTransform.",
    );
}
