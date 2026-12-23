//! GestureDetector, InkWell, MouseRegion, Dismissible, and FeedbackRequested samples.

use bevy::ecs::observer::On;
use bevy::picking::events::{PointerOut, PointerOver, PointerPress, PointerRelease};
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    DismissibleDismissed, FeedbackRequested, GestureActivated, GestureDoubleTapped,
    GestureHorizontalDragUpdated, GestureLongPressed, InkWellInteraction, MouseRegionEntered,
    MouseRegionExited, MouseRegionHovered,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Resource counting each gesture reported by the detector pad.
#[derive(Resource, Default)]
struct GestureDemo {
    taps: u32,
    double_taps: u32,
    long_presses: u32,
    drag_total: f32,
}

/// Writes the current gesture counts and drag total to the status label.
fn report_gesture(texts: &mut Query<&mut Text>, status: Entity, demo: &GestureDemo) {
    set_text(
        texts,
        status,
        format!(
            "Tap x{} · double-tap x{} · long-press x{} · drag {:+.0}px",
            demo.taps, demo.double_taps, demo.long_presses, demo.drag_total
        ),
    );
}

/// Renders the `GestureDetector` sample with observers for tap, double-tap,
/// long-press, and horizontal drag.
pub(super) fn sample_gesturedetector(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "GestureDetector",
        "Tap, double-tap, long-press, or drag horizontally across the pad; observers report each gesture.",
    );
    cx.commands.insert_resource(GestureDemo::default());
    let holder = panel(cx, page, 360.0, 220.0);
    let status_label = status(cx, holder, "Tap, double-tap, long-press, or drag the pad.");
    let pad = GestureDetector::new()
        .fluid_w(320.0)
        .h_px(120.0)
        .rounded(12.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .on_double_tap(|_| {})
        .on_long_press(|_| {})
        .on_horizontal_drag_update(|_, _| {})
        .child(UiText::new("Gesture area").size(15.0).color(WHITE))
        .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(pad).observe(
        move |_: On<GestureActivated>,
              mut demo: ResMut<GestureDemo>,
              mut texts: Query<&mut Text>| {
            demo.taps += 1;
            report_gesture(&mut texts, status_label, &demo);
        },
    );
    cx.commands.entity(pad).observe(
        move |_: On<GestureDoubleTapped>,
              mut demo: ResMut<GestureDemo>,
              mut texts: Query<&mut Text>| {
            demo.double_taps += 1;
            report_gesture(&mut texts, status_label, &demo);
        },
    );
    cx.commands.entity(pad).observe(
        move |_: On<GestureLongPressed>,
              mut demo: ResMut<GestureDemo>,
              mut texts: Query<&mut Text>| {
            demo.long_presses += 1;
            report_gesture(&mut texts, status_label, &demo);
        },
    );
    cx.commands.entity(pad).observe(
        move |event: On<GestureHorizontalDragUpdated>,
              mut demo: ResMut<GestureDemo>,
              mut texts: Query<&mut Text>| {
            demo.drag_total += event.delta.x;
            report_gesture(&mut texts, status_label, &demo);
        },
    );
}

/// Resource counting activations of the ink well.
#[derive(Resource, Default)]
struct InkDemo {
    taps: u32,
}

/// Writes the ink well's hover, press, and state-layer values to its label.
fn report_ink_state(
    interactions: &Query<&InkWellInteraction>,
    texts: &mut Query<&mut Text>,
    ink: Entity,
    state_label: Entity,
) {
    if let Ok(interaction) = interactions.get(ink) {
        set_text(
            texts,
            state_label,
            format!(
                "Hovered: {} · Pressed: {} · state layer {:.2}",
                interaction.hovered,
                interaction.pressed,
                interaction.state_layer_opacity()
            ),
        );
    }
}

/// Renders the `InkWell` sample with hover, press, and activation reporting.
pub(super) fn sample_inkwell(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "InkWell",
        "Hover and press the ink surface; InkWellInteraction tracks hover/pressed and clicks activate.",
    );
    cx.commands.insert_resource(InkDemo::default());
    let holder = panel(cx, page, 360.0, 220.0);
    let status_label = status(cx, holder, "Hover, press, or click the ink well.");
    let state_label = status(
        cx,
        holder,
        "Hovered: false · Pressed: false · state layer 0.00",
    );
    let ink = InkWell::new()
        .padding_xy(22.0, 14.0)
        .rounded(10.0)
        .bg(ACCENT)
        .child(UiText::new("InkWell · click me").size(14.0).color(WHITE))
        .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(ink).observe(
        move |_: On<GestureActivated>, mut demo: ResMut<InkDemo>, mut texts: Query<&mut Text>| {
            demo.taps += 1;
            set_text(
                &mut texts,
                status_label,
                format!("Activated {} time(s).", demo.taps),
            );
        },
    );
    cx.commands.entity(ink).observe(
        move |_: On<PointerOver>,
              interactions: Query<&InkWellInteraction>,
              mut texts: Query<&mut Text>| {
            report_ink_state(&interactions, &mut texts, ink, state_label);
        },
    );
    cx.commands.entity(ink).observe(
        move |_: On<PointerOut>,
              interactions: Query<&InkWellInteraction>,
              mut texts: Query<&mut Text>| {
            report_ink_state(&interactions, &mut texts, ink, state_label);
        },
    );
    cx.commands.entity(ink).observe(
        move |_: On<PointerPress>,
              interactions: Query<&InkWellInteraction>,
              mut texts: Query<&mut Text>| {
            report_ink_state(&interactions, &mut texts, ink, state_label);
        },
    );
    cx.commands.entity(ink).observe(
        move |_: On<PointerRelease>,
              interactions: Query<&InkWellInteraction>,
              mut texts: Query<&mut Text>| {
            report_ink_state(&interactions, &mut texts, ink, state_label);
        },
    );
}

/// Renders the `MouseRegion` sample tracking pointer entry, exit, and hover
/// position.
pub(super) fn sample_mouseregion(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "MouseRegion",
        "Hover the region to enter it, see its requested cursor, and track pointer movement.",
    );
    let holder = panel(cx, page, 360.0, 220.0);
    let status_label = status(cx, holder, "Move the pointer into the region.");
    let region = MouseRegion::new()
        .cursor(MouseCursor::click())
        .fluid_w(320.0)
        .h_px(120.0)
        .rounded(12.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Hover me — pointer cursor")
                .size(14.0)
                .color(WHITE),
        )
        .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(region).observe(
        move |_: On<MouseRegionEntered>,
              mut colors: Query<&mut BackgroundColor>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut color) = colors.get_mut(region) {
                color.0 = ACCENT2;
            }
            set_text(
                &mut texts,
                status_label,
                "Entered region — cursor request: pointing hand.",
            );
        },
    );
    cx.commands.entity(region).observe(
        move |_: On<MouseRegionExited>,
              mut colors: Query<&mut BackgroundColor>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut color) = colors.get_mut(region) {
                color.0 = ACCENT;
            }
            set_text(
                &mut texts,
                status_label,
                "Exited region — default cursor restored.",
            );
        },
    );
    cx.commands.entity(region).observe(
        move |event: On<MouseRegionHovered>, mut texts: Query<&mut Text>| {
            set_text(
                &mut texts,
                status_label,
                format!(
                    "Hovering at ({:.0}, {:.0}) — cursor request: pointing hand.",
                    event.position.x, event.position.y
                ),
            );
        },
    );
}

/// Renders the `Dismissible` sample where a left swipe past the threshold
/// removes the row.
pub(super) fn sample_dismissible(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Dismissible",
        "Swipe the row left past its threshold; DismissibleDismissed lets the host remove it.",
    );
    let holder = panel(cx, page, 360.0, 220.0);
    caption(cx, holder, "Swipe-to-dismiss row (drag left)");
    let status_label = status(cx, holder, "Drag the row to the left to dismiss it.");
    // EndToStart drags expose the secondary background; the primary
    // background is still required by the API.
    let leave_behind = || {
        Container::new()
            .w_full()
            .h_full()
            .rounded(10.0)
            .bg(Color::srgb(0.68, 0.24, 0.24))
            .padding_xy(14.0, 0.0)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::End)
            .child(UiText::new("Dismiss").size(12.0).color(WHITE))
    };
    let row = Dismissible::new()
        .direction(DismissDirection::EndToStart)
        .dismiss_threshold(0.35)
        .fluid_w(320.0)
        .h_px(56.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .padding_xy(14.0, 0.0)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Start)
        .background(leave_behind())
        .secondary_background(leave_behind())
        .child(UiText::new("Swipe left to dismiss").size(14.0).color(WHITE))
        .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(row).observe(
        move |_: On<DismissibleDismissed>, mut commands: Commands, mut texts: Query<&mut Text>| {
            set_text(
                &mut texts,
                status_label,
                "Dismissed! The host removed the row after DismissibleDismissed.",
            );
            commands.entity(row).despawn();
        },
    );
    caption(
        cx,
        holder,
        "The runtime settles the slide animation, then emits DismissibleDismissed.",
    );
}

/// Resource tracking whether feedback requests are enabled and how many were
/// made.
#[derive(Resource)]
struct FeedbackDemo {
    enabled: bool,
    count: u32,
}

/// Renders the `FeedbackRequested` sample: activation triggers the event only
/// while feedback is enabled.
pub(super) fn sample_feedbackrequested(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FeedbackRequested",
        "Activate the surface to trigger FeedbackRequested; the host observer records each haptic/sound request.",
    );
    cx.commands.insert_resource(FeedbackDemo {
        enabled: true,
        count: 0,
    });
    let holder = panel(cx, page, 360.0, 230.0);
    let status_label = status(
        cx,
        holder,
        "Feedback enabled — activate to request platform feedback.",
    );
    let surface = InkWell::new()
        .padding_xy(22.0, 14.0)
        .rounded(10.0)
        .bg(ACCENT)
        .child(
            UiText::new("Activate (requests feedback)")
                .size(14.0)
                .color(WHITE),
        )
        .spawn_into(cx.commands, Some(holder));
    let toggle = button(cx, holder, "Toggle feedback on / off");

    cx.commands.entity(surface).observe(
        move |_: On<GestureActivated>,
              demo: Res<FeedbackDemo>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            if demo.enabled {
                commands.trigger(FeedbackRequested { entity: surface });
            } else {
                set_text(
                    &mut texts,
                    status_label,
                    "Activated, but feedback is disabled — no FeedbackRequested triggered.",
                );
            }
        },
    );
    cx.commands.entity(surface).observe(
        move |event: On<FeedbackRequested>,
              mut demo: ResMut<FeedbackDemo>,
              mut texts: Query<&mut Text>| {
            demo.count += 1;
            set_text(
                &mut texts,
                status_label,
                format!(
                    "FeedbackRequested #{} for {:?} — host would play haptic/sound.",
                    demo.count, event.entity
                ),
            );
        },
    );
    cx.commands.entity(toggle).observe(
        move |_: On<GestureActivated>,
              mut demo: ResMut<FeedbackDemo>,
              mut texts: Query<&mut Text>| {
            demo.enabled = !demo.enabled;
            set_text(
                &mut texts,
                status_label,
                format!(
                    "{} · count = {}.",
                    if demo.enabled {
                        "Feedback enabled — activations trigger FeedbackRequested."
                    } else {
                        "Feedback disabled — activations stay silent."
                    },
                    demo.count
                ),
            );
        },
    );
}
