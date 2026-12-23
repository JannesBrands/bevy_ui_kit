//! Implicit animation samples FND-M08 through FND-M14.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent, Val};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedCrossFadeState, AnimatedSwitcherState, AnimatedTransformState, AnimatedVisibilityState,
    GestureActivated,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Rotates a node in quarter turns using a timed duration and curve.
///
/// Turns accumulate past 1.0 so the rotation always continues clockwise.
pub(super) fn animated_rotation(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedRotation",
        "Animate clockwise rotation in quarter turns using a timed Duration + Curve transition.",
    );
    let card = panel(cx, page, 620.0);
    heading(cx, card, "Rotation in turns");
    let preview = stage(cx, card, 420.0, 200.0);
    let widget = AnimatedRotation::new(0.0, 0.6)
        .curve(EasingCurve::EaseInOutCubic)
        .size_px(120.0, 120.0)
        .rounded(22.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Rotate").size(14.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "turns = 0.00 (0°)");
    cx.commands.entity(card).insert(Step(0));
    on_complete(cx, widget, label, "Rotation transition complete");

    let rotate_btn = button(cx, controls, "Rotate +90°");
    cx.commands.entity(rotate_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut states: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            // Turns keep accumulating past 1.0 (batch 11, FND-M08):
            // wrapping 0.75 -> 0.00 would tween backwards 270 deg
            // instead of continuing clockwise to the next quarter.
            step.0 += 1;
            let turns = step.0 as f32 * 0.25;
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_turns(turns);
            }
            set_text(
                &mut texts,
                label,
                format!("turns = {turns:.2} ({:.0}°)", (turns * 360.0) % 360.0),
            );
        },
    );
    caption(
        cx,
        card,
        "1.0 turn = 360°; turns accumulate past 1.0 so rotation always continues clockwise. AnimatedRotation rotates around the node centre.",
    );
}

/// Retargets a uniform scale with an `EaseOutBack` curve that briefly overshoots.
pub(super) fn animated_scale(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedScale",
        "Retarget uniform scale with an easeOutBack curve that briefly overshoots.",
    );
    let card = panel(cx, page, 620.0);
    heading(cx, card, "Scale tween");
    let preview = stage(cx, card, 420.0, 210.0);
    let widget = AnimatedScale::new(1.0, 0.5)
        .curve(EasingCurve::EaseOutBack)
        .size_px(140.0, 96.0)
        .rounded(18.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Scale").size(15.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "scale = 1.00");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Scale transition complete");

    let scale_btn = button(cx, controls, "Scale up / down");
    cx.commands.entity(scale_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut states: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let scale = if toggle.0 { 1.35 } else { 1.0 };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_scale(scale);
            }
            set_text(
                &mut texts,
                label,
                format!("scale = {scale:.2} · 0.5 s EaseOutBack"),
            );
        },
    );
    caption(
        cx,
        card,
        "AnimatedScale starts from the authored scale and retargets without jumping.",
    );
}

/// Translates a node by a fraction of its own size.
///
/// The layout space is unchanged; offsets are percentages of width and height.
pub(super) fn animated_slide(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedSlide",
        "Translate by a fraction of the node's own size; layout space is unchanged.",
    );
    let card = panel(cx, page, 640.0);
    heading(cx, card, "Fractional offset tween");
    let preview = stage(cx, card, 460.0, 190.0);
    let widget = AnimatedSlide::new(Vec2::new(-0.55, 0.0), 0.5)
        .curve(EasingCurve::EaseInOutCubic)
        .size_px(140.0, 80.0)
        .rounded(16.0)
        .bg(ACCENT2)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Slide").size(15.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "offset = (-0.55, 0.00)");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Slide transition complete");

    let slide_btn = button(cx, controls, "Slide left / right");
    cx.commands.entity(slide_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut states: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let offset = if toggle.0 {
                Vec2::new(0.60, 0.0)
            } else {
                Vec2::new(-0.55, 0.0)
            };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_offset(offset);
            }
            set_text(
                &mut texts,
                label,
                format!("offset = ({:+.2}, {:+.2})", offset.x, offset.y),
            );
        },
    );
    caption(
        cx,
        card,
        "Offsets are expressed as percentages of the node's own width and height.",
    );
}

/// Animates a container's own size to match its measured child as the child resizes.
///
/// A separate reverse duration applies when the child shrinks.
pub(super) fn animated_size(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedSize",
        "The container measures its child and animates its own size when the child resizes.",
    );
    let card = panel(cx, page, 640.0);
    heading(cx, card, "Child-measured container size");
    let preview = stage(cx, card, 480.0, 240.0);
    let widget = AnimatedSize::new(0.45)
        .curve(EasingCurve::EaseInOutCubic)
        .reverse_duration(0.30)
        .alignment(Alignment::Center)
        .rounded(14.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(preview));
    let child = Container::new()
        .size_px(150.0, 84.0)
        .rounded(12.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Measured child").size(13.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(widget));
    // The measured child must not flex-shrink into a transiently
    // pinned container (batch 12, FND-M11): with the default shrink
    // factor a first 0px measurement would squeeze it to its
    // min-content width and the container would track that instead.
    cx.commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(child) {
            node.flex_shrink = 0.0;
        }
    });
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Child 150×84 · container tracks measured size");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Size transition complete");

    let resize_btn = button(cx, controls, "Resize child");
    cx.commands.entity(resize_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let (width, height) = if toggle.0 {
                (290.0, 158.0)
            } else {
                (150.0, 84.0)
            };
            if let Ok(mut node) = nodes.get_mut(child) {
                node.width = Val::Px(width);
                node.height = Val::Px(height);
            }
            set_text(
                &mut texts,
                label,
                format!("Child {width:.0}×{height:.0} · container resizing…"),
            );
        },
    );
    caption(
        cx,
        card,
        "The reverse duration applies when the measured child shrinks.",
    );
}

/// Cross-fades between two children while the container size interpolates between them.
pub(super) fn animated_cross_fade(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedCrossFade",
        "Cross-fade between two children while the container size interpolates between them.",
    );
    let card = panel(cx, page, 660.0);
    heading(cx, card, "Two-child cross-fade");
    let preview = stage(cx, card, 460.0, 240.0);
    let first = Container::new()
        .size_px(230.0, 110.0)
        .rounded(14.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("First child · 230×110")
                .size(13.0)
                .color(ON_ACCENT),
        );
    let second = Container::new()
        .fluid_w(320.0)
        .h_px(170.0)
        .rounded(14.0)
        .bg(ACCENT2)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Second child · 320×170")
                .size(13.0)
                .color(ON_ACCENT),
        );
    let widget = AnimatedCrossFade::new(true, 0.45)
        .curve(EasingCurve::EaseInOut)
        .reverse_duration(0.30)
        .size_curve(EasingCurve::EaseInOutCubic)
        .alignment(Alignment::Center)
        .first(first)
        .second(second)
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Showing first child");
    on_complete(cx, widget, label, "Cross-fade complete");

    let switch_btn = button(cx, controls, "Switch first / second");
    cx.commands.entity(switch_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedCrossFadeState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(widget) else {
                return;
            };
            state.toggle();
            let showing = if state.show_first {
                "first child · 230×110"
            } else {
                "second child · 320×170"
            };
            set_text(&mut texts, label, format!("Switching to {showing}"));
        },
    );
    caption(
        cx,
        card,
        "Both layers share a grid cell; only the opacity/progress tween runs.",
    );
}

/// Builds the indexed, colour-coded child used by the switcher sample.
fn switcher_child(index: usize) -> Container {
    let colors = [ACCENT, ACCENT2, ACCENT3, ACCENT4];
    Container::new()
        .size_px(230.0, 112.0)
        .rounded(14.0)
        .bg(colors[index % colors.len()])
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new(format!("Child {}", index + 1))
                .size(16.0)
                .color(ON_ACCENT),
        )
}

/// Switches between keyed children so the outgoing layer fades out.
///
/// The incoming layer fades in at the same time.
pub(super) fn animated_switcher(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedSwitcher",
        "Switch between keyed children; the outgoing layer fades out while the incoming one fades in.",
    );
    let card = panel(cx, page, 660.0);
    heading(cx, card, "Keyed child switcher");
    let preview = stage(cx, card, 460.0, 220.0);
    let widget = AnimatedSwitcher::new(0.4)
        .reverse_duration(0.25)
        .switch_in_curve(EasingCurve::EaseOutCubic)
        .switch_out_curve(EasingCurve::EaseIn)
        .key("0")
        .child(switcher_child(0))
        .fluid_w(360.0)
        .h_px(180.0)
        .rounded(14.0)
        .bg(Color::srgb(0.10, 0.12, 0.17))
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Showing child 1");
    cx.commands.entity(card).insert(Step(0));
    on_complete(cx, widget, label, "Switch animation complete");

    let next_btn = button(cx, controls, "Next child");
    cx.commands.entity(next_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut states: Query<&mut AnimatedSwitcherState>,
              mut texts: Query<&mut Text>,
              mut commands: Commands| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            step.0 = (step.0 + 1) % 4;
            let next = step.0;
            if let Ok(mut state) = states.get_mut(widget) {
                let key = next.to_string();
                let _ = state.switch_to_keyed(&mut commands, key, switcher_child(next));
            }
            set_text(
                &mut texts,
                label,
                format!("Switching to child {} · 0.4 s in / 0.25 s out", next + 1),
            );
        },
    );
    caption(
        cx,
        card,
        "switch_to_keyed is a no-op when the requested key already matches the current child.",
    );
}

/// Fades content out before collapsing it to `Display::None`, then back in on show.
pub(super) fn animated_visibility(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedVisibility",
        "Fade content out before collapsing it to Display::None, and fade it back in on show.",
    );
    let card = panel(cx, page, 640.0);
    heading(cx, card, "Timed visibility toggle");
    let preview = stage(cx, card, 460.0, 220.0);
    let widget = AnimatedVisibility::new(true, 0.45)
        .curve(EasingCurve::EaseInOutCubic)
        .reverse_duration(0.30)
        .switch_out_curve(EasingCurve::EaseIn)
        .fluid_w(280.0)
        .h_px(110.0)
        .rounded(14.0)
        .bg(ACCENT4)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Visible content").size(15.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Visible · content takes layout space");
    on_complete(cx, widget, label, "Visibility transition complete");

    let toggle_btn = button(cx, controls, "Toggle visibility");
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedVisibilityState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(widget) else {
                return;
            };
            let visible = !state.visible;
            state.set_visible(visible);
            let message = if visible {
                "Showing · fade in 0.45 s"
            } else {
                "Hiding · fade out 0.30 s, then Display::None"
            };
            set_text(&mut texts, label, message);
        },
    );
    caption(
        cx,
        card,
        "While shown it participates in layout; hidden content collapses only after the fade.",
    );
}
