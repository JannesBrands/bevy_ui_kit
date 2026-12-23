//! Hero, image fade, and tween-builder samples FND-M15 through FND-M18.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent, Val};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, FadeInImageState, FadeInImageTransition, GestureActivated, TimedCurve,
    TweenAnimationState, TweenColorAnimationBuilder, TweenColorAnimationState,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Pairs two tagged heroes in a `HeroRegistry`.
///
/// A shuttle then flies across the overlay between the laid-out rects, forward
/// on push and back on pop.
pub(super) fn hero(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Hero",
        "Pair two tagged heroes in a HeroRegistry and fly a shuttle across the overlay between them.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Hero push and pop flights");
    let preview = stage(cx, card, 660.0, 240.0);
    let flight_row = Row::new()
        .w_full()
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .padding_xy(48.0, 0.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    // Size/colour/radius live on the coloured child container
    // (batch 12, FND-M15): the default shuttle flies the arrival
    // hero's children, so the visible fill must be a child, not the
    // hero entity itself.
    let source = Hero::new("avatar")
        .curve(EasingCurve::FastOutSlowIn)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            Container::new()
                .size_px(96.0, 96.0)
                .rounded(22.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Source").size(13.0).color(ON_ACCENT)),
        )
        .spawn_into(cx.commands, Some(flight_row));
    let dest = Hero::new("avatar")
        .curve(EasingCurve::FastOutSlowIn)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            Container::new()
                .size_px(156.0, 128.0)
                .rounded(28.0)
                .bg(ACCENT2)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Destination").size(14.0).color(ON_ACCENT)),
        )
        .spawn_into(cx.commands, Some(flight_row));
    let host = OverlayHost::spawn(cx.commands, Some(cx.parent));
    let mut registry = HeroRegistry::new();
    registry.register("avatar", source);
    registry.register("avatar", dest);
    cx.commands.entity(host).insert(registry);

    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Ready · source 96×96 → destination 156×128");
    on_complete(cx, source, label, "Hero flight landed");
    on_complete(cx, dest, label, "Hero flight landed");

    let fly_btn = button(cx, controls, "Fly to destination");
    cx.commands.entity(fly_btn).observe(
        move |_: On<GestureActivated>,
              mut registries: Query<&mut HeroRegistry>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut registry) = registries.get_mut(host) {
                let _ = registry.start_flight("avatar", 0.6, EasingCurve::FastOutSlowIn, None);
                set_text(&mut texts, label, "Push flight · 0.6 s FastOutSlowIn");
            }
        },
    );
    let back_btn = button(cx, controls, "Fly back (reverse)");
    cx.commands.entity(back_btn).observe(
        move |_: On<GestureActivated>,
              mut registries: Query<&mut HeroRegistry>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut registry) = registries.get_mut(host) {
                let _ =
                    registry.start_reverse_flight("avatar", 0.6, EasingCurve::FastOutSlowIn, None);
                set_text(&mut texts, label, "Pop flight · 0.6 s FastOutSlowIn");
            }
        },
    );
    caption(
        cx,
        card,
        "The registry resolves both laid-out rects and mounts the flight shuttle on an OverlayHost.",
    );
}

/// Fades a tinted placeholder out and a target image in.
///
/// The replay can run in sequential or fade-in-over mode.
pub(super) fn fade_in_image(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FadeInImage",
        "Fade a tinted placeholder out and a target image in; replay in sequential or fade-in-over mode.",
    );
    let card = panel(cx, page, 680.0);
    heading(cx, card, "Placeholder → target image");
    let preview = stage(cx, card, 500.0, 250.0);
    let widget = FadeInImage::new(Handle::default(), Handle::default())
        .duration(0.8)
        .fade_out_duration(0.35)
        .curve(EasingCurve::EaseIn)
        .fade_out_curve(EasingCurve::EaseOut)
        .transition(FadeInImageTransition::Sequential)
        .fit(UiImageFit::Fill)
        .size_px(190.0, 190.0)
        .rounded(18.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(preview));
    cx.commands.queue(move |world: &mut World| {
        let Some(state) = world.get::<FadeInImageState>(widget) else {
            return;
        };
        let placeholder = state.placeholder_entity;
        let image = state.image_entity;
        let handle = world
            .get_resource::<AssetServer>()
            .map(|server| server.load::<Image>("sprites/dot.png"));
        if let Some(handle) = handle {
            if let Some(mut node) = world.get_mut::<ImageNode>(image) {
                node.image = handle.clone();
            }
            if let Some(mut node) = world.get_mut::<ImageNode>(placeholder) {
                node.image = handle;
                node.color = Color::srgb(0.34, 0.42, 0.58);
            }
        }
        if let Some(mut node) = world.get_mut::<Node>(placeholder) {
            node.width = Val::Percent(100.0);
            node.height = Val::Percent(100.0);
            node.flex_shrink = 0.0;
        }
    });
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Placeholder visible · target opacity 0");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Fade complete");

    let reveal_btn = button(cx, controls, "Reveal / replay");
    cx.commands.entity(reveal_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut FadeInImageState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(widget) else {
                return;
            };
            state.fade = TimedCurve::settled_at(0.0);
            state.placeholder_fade = TimedCurve::settled_at(1.0);
            state.reveal_from(0.0);
            let summary = match state.transition {
                FadeInImageTransition::Sequential => {
                    "Sequential · placeholder 0.35 s → target 0.8 s"
                }
                FadeInImageTransition::FadeInOver => "FadeInOver · placeholder stays, target 0.8 s",
                _ => "Fade transition active",
            };
            set_text(&mut texts, label, summary);
        },
    );
    let mode_btn = button(cx, controls, "Toggle transition mode");
    cx.commands.entity(mode_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut FadeInImageState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let transition = if toggle.0 {
                FadeInImageTransition::FadeInOver
            } else {
                FadeInImageTransition::Sequential
            };
            let message = if toggle.0 {
                "FadeInOver selected · press Reveal to replay"
            } else {
                "Sequential selected · press Reveal to replay"
            };
            if let Ok(mut state) = states.get_mut(widget) {
                state.transition = transition;
            }
            set_text(&mut texts, label, message);
        },
    );
    caption(
        cx,
        card,
        "The host calls FadeInImageState::reveal when the target image handle resolves.",
    );
}

/// Retargets a scalar tween between 0 and 1 and observes its completion.
///
/// A paired `AnimatedBox` visualises the same progress.
pub(super) fn tween_animation_builder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "TweenAnimationBuilder",
        "Retarget a scalar tween between 0 and 1 and observe completion; a paired AnimatedBox visualizes progress.",
    );
    let card = panel(cx, page, 740.0);
    heading(cx, card, "Scalar tween builder + visible proxy");
    let preview = stage(cx, card, 540.0, 210.0);
    let holder = Column::new()
        .main_axis_size(MainAxisSize::Min)
        .spacing(12.0)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .spawn_into(cx.commands, Some(preview));
    let tween_entity = TweenAnimationBuilder::new(0.0, 0.0, 0.8, EasingCurve::EaseOutCubic)
        .fluid_w(340.0)
        .h_px(74.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("TweenAnimationState.value: 0.0 ↔ 1.0")
                .size(13.0)
                .color(TEXT),
        )
        .spawn_into(cx.commands, Some(holder));
    let proxy = AnimatedBox::new(0.8)
        .curve(EasingCurve::EaseOutCubic)
        .size_px(120.0, 34.0)
        .rounded(10.0)
        .bg(ACCENT)
        .spawn_into(cx.commands, Some(holder));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "target 0.0 · settled");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, tween_entity, label, "Tween completed (target reached)");

    let toggle_btn = button(cx, controls, "Toggle tween target");
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut tweens: Query<&mut TweenAnimationState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let big = toggle.0;
            if let Ok(mut state) = tweens.get_mut(tween_entity) {
                state.set_end(if big { 1.0 } else { 0.0 });
            }
            if let Ok(mut state) = boxes.get_mut(proxy) {
                state.set_target_size(if big { 320.0 } else { 120.0 }, 34.0);
            }
            let message = if big {
                "target 1.0 · tweening 0.8 s EaseOutCubic"
            } else {
                "target 0.0 · tweening 0.8 s EaseOutCubic"
            };
            set_text(&mut texts, label, message);
        },
    );
    caption(
        cx,
        card,
        "TweenAnimationState.value is host-readable; the paired AnimatedBox visualizes the same target here.",
    );
}

/// Retargets a colour tween between blue and orange and observes completion.
///
/// A paired `AnimatedBox` shows the current fill as a swatch.
pub(super) fn tween_color_animation_builder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "TweenColorAnimationBuilder",
        "Retarget a ColorTween between blue and orange; completion and a paired AnimatedBox fill visualize the tween.",
    );
    let card = panel(cx, page, 720.0);
    heading(cx, card, "Colour tween builder + visible swatch");
    let preview = stage(cx, card, 520.0, 210.0);
    let holder = Column::new()
        .main_axis_size(MainAxisSize::Min)
        .spacing(12.0)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .spawn_into(cx.commands, Some(preview));
    let blue = Color::srgb(0.36, 0.56, 0.96);
    let orange = Color::srgb(0.92, 0.55, 0.30);
    let tween_entity = TweenColorAnimationBuilder::new(blue, blue, 0.7, EasingCurve::EaseInOut)
        .fluid_w(340.0)
        .h_px(72.0)
        .rounded(12.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("TweenColorAnimationState.value")
                .size(13.0)
                .color(TEXT),
        )
        .spawn_into(cx.commands, Some(holder));
    let swatch = AnimatedBox::new(0.7)
        .curve(EasingCurve::EaseInOut)
        .size_px(260.0, 54.0)
        .rounded(14.0)
        .bg(blue)
        .spawn_into(cx.commands, Some(holder));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "target blue · settled");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(
        cx,
        tween_entity,
        label,
        "Colour tween completed (target reached)",
    );

    let toggle_btn = button(cx, controls, "Toggle tween colour");
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut tweens: Query<&mut TweenColorAnimationState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let (target, name) = if toggle.0 {
                (orange, "orange")
            } else {
                (blue, "blue")
            };
            if let Ok(mut state) = tweens.get_mut(tween_entity) {
                state.set_end(target);
            }
            if let Ok(mut state) = boxes.get_mut(swatch) {
                state.set_target_bg(target);
            }
            set_text(
                &mut texts,
                label,
                format!("target {name} · tweening 0.7 s EaseInOut"),
            );
        },
    );
    caption(
        cx,
        card,
        "TweenColorAnimationState.value is host-readable; the paired AnimatedBox visualizes the colour fill here.",
    );
}
