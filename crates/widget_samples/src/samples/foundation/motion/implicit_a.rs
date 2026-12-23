//! Implicit animation samples FND-M01 through FND-M07.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy::ui::{AlignItems, JustifyContent, UiRect, Val};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedDefaultTextStyleState, AnimatedFractionallySizedBoxState,
    AnimatedOpacityState, AnimatedPaddingState, AnimatedPhysicalModelState,
    AnimatedPositionedState, GestureActivated, MotionDriver, PhysicalModelStyle,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Retargets size, corner radius and fill on an `AnimatedBox`.
///
/// A second button switches between a timed curve and a spring driver.
pub(super) fn animated_box(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedBox",
        "Retarget size, corner radius and fill; switch between a timed curve and a spring driver.",
    );
    let card = panel(cx, page, 720.0);
    heading(cx, card, "AnimatedContainer-style implicit animation");
    let preview = stage(cx, card, 520.0, 190.0);
    let widget = AnimatedBox::new(0.45)
        .curve(EasingCurve::EaseOutBack)
        .size_px(140.0, 76.0)
        .rounded(16.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("AnimatedBox").size(14.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Timed · collapsed · 140×76");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Transition complete");

    let toggle_btn = button(cx, controls, "Toggle target");
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedBoxState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let expanded = toggle.0;
            let mut driver = "Timed";
            if let Ok(mut state) = states.get_mut(widget) {
                driver = if state.driver.is_spring() {
                    "Spring"
                } else {
                    "Timed"
                };
                if expanded {
                    state.set_target_size(250.0, 124.0);
                    state.set_target_radius(40.0);
                    state.set_target_bg(ACCENT2);
                } else {
                    state.set_target_size(140.0, 76.0);
                    state.set_target_radius(16.0);
                    state.set_target_bg(ACCENT);
                }
            }
            let pose = if expanded {
                "expanded · 250×124"
            } else {
                "collapsed · 140×76"
            };
            set_text(&mut texts, label, format!("{driver} → {pose}"));
        },
    );

    let driver_btn = button(cx, controls, "Switch timed / spring");
    cx.commands.entity(driver_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(widget) else {
                return;
            };
            let use_spring = !state.driver.is_spring();
            if use_spring {
                // Pin the springs to the rendered pose first (batch 11,
                // FND-M01): `set_driver` alone leaves the springs on
                // their stale spawn values, so the next spring retarget
                // would snap instead of springing from here. The colour
                // channels are pinned by hand because
                // `clear_duration_curve` does not cover them.
                let bg = state.bg_value();
                state.clear_duration_curve();
                if let Some(bg) = bg {
                    let channels = bg.to_srgba();
                    let mut pin = |spring: &mut Option<SpringScalar>, value: f32| {
                        if let Some(spring) = spring.as_mut() {
                            spring.value = value;
                            spring.target = value;
                            spring.velocity = 0.0;
                        }
                    };
                    pin(&mut state.bg_r, channels.red);
                    pin(&mut state.bg_g, channels.green);
                    pin(&mut state.bg_b, channels.blue);
                    pin(&mut state.bg_a, channels.alpha);
                }
                state.set_driver(MotionDriver::spring(SpringDescription::new(
                    1.0, 320.0, 20.0,
                )));
                set_text(
                    &mut texts,
                    label,
                    "Driver: spring (m=1, k=320, c=20) · settles asymptotically, no completion event",
                );
            } else {
                state.set_driver(MotionDriver::timed(0.45, EasingCurve::EaseOutBack));
                set_text(&mut texts, label, "Driver: timed 0.45 s · EaseOutBack");
            }
        },
    );
    caption(
        cx,
        card,
        "Duration + curve or SpringDescription both retarget the same AnimatedBoxState.",
    );
}

/// Toggles target opacity so the content fades in or out.
///
/// The faded content keeps its layout slot while `UiOpacity` animates.
pub(super) fn animated_opacity(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedOpacity",
        "Toggle target opacity; the faded content keeps its layout slot while UiOpacity animates.",
    );
    let card = panel(cx, page, 640.0);
    heading(cx, card, "Opacity transition");
    let preview = stage(cx, card, 460.0, 190.0);
    let widget = AnimatedOpacity::new(1.0, 0.5)
        .curve(EasingCurve::EaseInOut)
        .size_px(260.0, 120.0)
        .rounded(18.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Fade me").size(18.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Opacity 1.00 (fully visible)");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Opacity transition complete");

    let fade_btn = button(cx, controls, "Fade / restore");
    cx.commands.entity(fade_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedOpacityState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let target = if toggle.0 { 0.25 } else { 1.0 };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target(target);
            }
            set_text(
                &mut texts,
                label,
                format!("Fading to opacity {target:.2} · 0.5 s EaseInOut"),
            );
        },
    );
    caption(
        cx,
        card,
        "AnimatedOpacity owns UiOpacity; it does not collapse or reflow the node.",
    );
}

/// Animates all four padding edges between compact and roomy insets.
///
/// The child reflows as each edge moves.
pub(super) fn animated_padding(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedPadding",
        "Animate all four padding edges between compact and roomy insets.",
    );
    let card = panel(cx, page, 640.0);
    heading(cx, card, "Padding tween");
    let preview = stage(cx, card, 460.0, 240.0);
    let widget = AnimatedPadding::new(0.5)
        .curve(EasingCurve::EaseOutCubic)
        .padding(12.0)
        .fluid_w(340.0)
        // Tall enough for the 84 px child at 48 px insets (84 + 96).
        .h_px(200.0)
        .rounded(14.0)
        .bg(PANEL_LIGHT)
        .border(1.0, BORDER)
        // Anchored at the start corner (batch 11, FND-M03): a centred
        // fixed-size child stays centred under symmetric padding, so
        // the tween would be invisible.
        .align_items(AlignItems::Start)
        .justify_content(JustifyContent::Start)
        .child(
            Container::new()
                .size_px(160.0, 84.0)
                .rounded(12.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Content").size(14.0).color(ON_ACCENT)),
        )
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Padding 12 px on all edges");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Padding transition complete");

    let padding_btn = button(cx, controls, "Animate padding");
    cx.commands.entity(padding_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedPaddingState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let inset = if toggle.0 { 48.0 } else { 12.0 };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_padding(UiRect::all(Val::Px(inset)));
            }
            set_text(
                &mut texts,
                label,
                format!("Padding → {inset:.0} px · 0.5 s EaseOutCubic"),
            );
        },
    );
    caption(
        cx,
        card,
        "AnimatedPaddingState tweens pixel insets; the child reflows as each edge animates.",
    );
}

/// Animates absolute left/top insets inside a positioned containing block.
pub(super) fn animated_positioned(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedPositioned",
        "Animate absolute insets inside a Stack-like containing block.",
    );
    let card = panel(cx, page, 660.0);
    heading(cx, card, "Absolute inset transition");
    let preview = stage(cx, card, 420.0, 230.0);
    let widget = AnimatedPositioned::new(0.55)
        .curve(EasingCurve::EaseInOutCubic)
        .left(Val::Px(24.0))
        .top(Val::Px(28.0))
        .size_px(110.0, 64.0)
        .rounded(14.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Slide").size(14.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "left 24 px · top 28 px");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Inset transition complete");

    let move_btn = button(cx, controls, "Move corner / return");
    cx.commands.entity(move_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedPositionedState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let (left, top) = if toggle.0 {
                (252.0, 140.0)
            } else {
                (24.0, 28.0)
            };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_left(Some(left));
                state.set_target_top(Some(top));
            }
            set_text(
                &mut texts,
                label,
                format!("Moving to left {left:.0} px · top {top:.0} px"),
            );
        },
    );
    caption(
        cx,
        card,
        "AnimatedPositioned drives left/top insets relative to its positioned parent.",
    );
}

/// Tweens elevation, fill colour, shadow colour and corner radius together.
pub(super) fn animated_physical_model(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedPhysicalModel",
        "Tween elevation, fill colour, shadow colour and corner radius together.",
    );
    let card = panel(cx, page, 640.0);
    heading(cx, card, "Physical model elevation");
    let preview = stage(cx, card, 460.0, 210.0);
    let low = PhysicalModelStyle::new(4.0, ACCENT, Color::srgba(0.0, 0.0, 0.0, 0.45), 18.0);
    let widget = AnimatedPhysicalModel::new(low, 0.5)
        .curve(EasingCurve::EaseOutCubic)
        .size_px(190.0, 112.0)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Physical model").size(14.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "Elevation 4 · radius 18 · blue fill");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Physical model transition complete");

    let elevate_btn = button(cx, controls, "Elevate / flatten");
    cx.commands.entity(elevate_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedPhysicalModelState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let (style, summary) = if toggle.0 {
                let style =
                    PhysicalModelStyle::new(22.0, ACCENT2, Color::srgba(0.0, 0.0, 0.0, 0.55), 44.0);
                (style, "Elevation 22 · radius 44 · orange fill")
            } else {
                (
                    PhysicalModelStyle::new(4.0, ACCENT, Color::srgba(0.0, 0.0, 0.0, 0.45), 18.0),
                    "Elevation 4 · radius 18 · blue fill",
                )
            };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target(style);
            }
            set_text(&mut texts, label, summary);
        },
    );
    caption(
        cx,
        card,
        "Elevation maps to BoxShadow; PhysicalModelShape::Circle is also available at spawn.",
    );
}

/// Animates width and height factors as percentages of a definite parent.
pub(super) fn animated_fractionally_sized_box(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedFractionallySizedBox",
        "Animate width and height factors as percentages of a definite parent.",
    );
    let card = panel(cx, page, 600.0);
    heading(cx, card, "Fractional size tween");
    let preview = stage(cx, card, 460.0, 250.0);
    let widget = AnimatedFractionallySizedBox::new(0.5)
        .curve(EasingCurve::EaseInOutCubic)
        .width_factor(0.4)
        .height_factor(0.4)
        .fluid_w(360.0)
        .h_px(190.0)
        .rounded(14.0)
        .bg(Color::srgb(0.10, 0.12, 0.17))
        .border(1.0, BORDER)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .rounded(12.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Factor box").size(14.0).color(ON_ACCENT)),
        )
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "widthFactor 0.40 · heightFactor 0.40");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Fractional size transition complete");

    let resize_btn = button(cx, controls, "Expand / shrink factors");
    cx.commands.entity(resize_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedFractionallySizedBoxState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let factor = if toggle.0 { 0.85 } else { 0.40 };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_factors(Some(factor), Some(factor));
            }
            set_text(
                &mut texts,
                label,
                format!("widthFactor {factor:.2} · heightFactor {factor:.2}"),
            );
        },
    );
    caption(
        cx,
        card,
        "The outer box is 360×190; the inner layer resizes to the animated percentages.",
    );
}

/// Tweens descendant text style through size, colour, weight, spacing and line height.
pub(super) fn animated_default_text_style(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedDefaultTextStyle + AnimatedTextStyle",
        "Tween descendant text style through size, colour, weight, letter spacing and line height.",
    );
    let card = panel(cx, page, 720.0);
    heading(cx, card, "Animated text style host");
    let preview = stage(cx, card, 560.0, 180.0);
    let small = AnimatedTextStyle::new(20.0, ACCENT, FontWeight::NORMAL)
        .letter_spacing(0.0)
        .line_height(1.2);
    let widget = AnimatedDefaultTextStyle::new(small, 0.5)
        .curve(EasingCurve::EaseInOut)
        // Two lines so the line-height tween (1.2 <-> 1.4) is visible
        // (batch 11, FND-M07). The host overwrites descendant font
        // size/colour while it drives, so no redundant child style
        // is authored here.
        .child(UiText::new("AnimatedDefaultTextStyle\nline height shows here"))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(cx, card, "20 px · normal weight · blue · spacing 0");
    cx.commands.entity(card).insert(Toggle(false));
    on_complete(cx, widget, label, "Text style transition complete");

    let restyle_btn = button(cx, controls, "Restyle text");
    cx.commands.entity(restyle_btn).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut AnimatedDefaultTextStyleState>,
              mut toggles: Query<&mut Toggle>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let (style, summary) = if toggle.0 {
                (
                    AnimatedTextStyle::new(34.0, ACCENT2, FontWeight::BOLD)
                        .letter_spacing(2.5)
                        .line_height(1.4),
                    "34 px · bold · orange · spacing 2.5 · line height 1.4",
                )
            } else {
                (
                    AnimatedTextStyle::new(20.0, ACCENT, FontWeight::NORMAL)
                        .letter_spacing(0.0)
                        .line_height(1.2),
                    "20 px · normal weight · blue · spacing 0",
                )
            };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_style(style);
            }
            set_text(&mut texts, label, summary);
        },
    );
    caption(
        cx,
        card,
        "AnimatedTextStyle interpolates numeric fields and colours; weight flips at the midpoint.",
    );
}
