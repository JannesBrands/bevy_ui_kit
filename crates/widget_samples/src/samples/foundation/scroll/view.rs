//! Core ScrollView samples FND-S01..FND-S06: ScrollView, ScrollConfig/physics,
//! ScrollbarVisibility, ScrollController/PrimaryScrollController,
//! ScrollNotification metrics, and EnsureVisible.

use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::ecs::observer::On;
use bevy::ecs::schedule::Schedules;
use bevy::ecs::system::ParamSet;
use bevy::prelude::*;
use bevy::ui::AlignItems;
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    EnsureVisible, GestureActivated, ScrollConfig, ScrollNotification, ScrollPhysics,
    ScrollPlatform, ScrollTo, ScrollToTop, ScrollViewState,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

// ---------------------------------------------------------------------------
// FND-S01: ScrollView
// ---------------------------------------------------------------------------

/// FND-S01: a scrollable viewport driven by input and by `ScrollTo` buttons.
///
/// The list has 24 rows in a pinned 816 × 220 viewport, and the buttons jump
/// to the top, animate to the middle, or jump to the bottom.
pub(super) fn scrollview(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ScrollView",
        "Scroll a clipped viewport with the mouse wheel, drag, keyboard, or the built-in scrollbar.",
    );
    let card = panel(cx, page, 840.0, 400.0);
    caption(
        cx,
        card,
        "ScrollView::vertical() · pinned 816 × 220 viewport · 24 rows · buttons send ScrollTo",
    );
    let view = ScrollView::vertical()
        .w_full()
        .h_px(220.0)
        .show_scrollbar(true)
        .extents(Vec2::new(816.0, 220.0), Vec2::new(816.0, 24.0 * 34.0))
        .children(numbered_rows(24, 34.0, "Scroll row"))
        .spawn_into(cx.commands, Some(card));
    let controls = flow_row(cx, card);

    let top = button(cx, controls, "Jump to top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );

    let middle = button(cx, controls, "Animate to middle");
    cx.commands.entity(middle).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 408.0),
                0.35,
                EasingCurve::EaseInOut,
            ));
        },
    );

    let bottom = button(cx, controls, "Jump to bottom");
    cx.commands.entity(bottom).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::new(0.0, 24.0 * 34.0 - 220.0)));
        },
    );
}

// ---------------------------------------------------------------------------
// FND-S02: ScrollConfig, Physics & ScrollBehavior
// ---------------------------------------------------------------------------

/// FND-S02: compares an explicit platform `ScrollConfig` and physics with a
/// `ScrollBehaviorComponent` inherited from an ancestor.
pub(super) fn scrollconfig_physics_scrollbehavior(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ScrollConfig, Physics & ScrollBehavior",
        "Compare an explicit platform ScrollConfig and physics toggle with platform behavior inherited from an ancestor.",
    );
    let columns = flow_row(cx, page);

    let left = panel(cx, columns, 410.0, 392.0);
    heading(cx, left, "Explicit ScrollConfig + physics");
    caption(
        cx,
        left,
        "ScrollConfig::platform(Android); cycle physics live.",
    );
    let view = ScrollView::vertical()
        .fluid_w(386.0)
        .h_px(190.0)
        .show_scrollbar(true)
        .extents(Vec2::new(386.0, 190.0), Vec2::new(386.0, 14.0 * 34.0))
        .scroll_config(ScrollConfig::platform(ScrollPlatform::Android))
        .physics(ScrollPhysics::Clamping)
        .children(numbered_rows(14, 34.0, "Physics row"))
        .spawn_into(cx.commands, Some(left));
    let status = UiText::new("Physics: Clamping")
        .size(12.0)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(left));
    let toggle = button(cx, left, "Cycle physics");
    cx.commands.entity(toggle).observe(
        move |_: On<GestureActivated>,
              mut states: Query<&mut ScrollViewState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut state) = states.get_mut(view) else {
                return;
            };
            let (next, name) = match state.physics {
                ScrollPhysics::Clamping => (ScrollPhysics::Bouncing, "Bouncing"),
                ScrollPhysics::Bouncing => (ScrollPhysics::NeverScrollable, "NeverScrollable"),
                _ => (ScrollPhysics::Clamping, "Clamping"),
            };
            state.physics = next;
            if let Ok(mut text) = texts.get_mut(status) {
                text.0 = format!("Physics: {name}");
            }
        },
    );

    let right = panel(cx, columns, 410.0, 392.0);
    heading(cx, right, "Inherited ScrollBehaviorComponent");
    caption(
        cx,
        right,
        "ScrollBehaviorComponent::platform(Ios) on the panel ancestor.",
    );
    let _inherited = ScrollView::vertical()
        .fluid_w(386.0)
        .h_px(190.0)
        .show_scrollbar(true)
        .extents(Vec2::new(386.0, 190.0), Vec2::new(386.0, 14.0 * 34.0))
        .children(numbered_rows(14, 34.0, "Inherited row"))
        .spawn_into(cx.commands, Some(right));
    cx.commands
        .entity(right)
        .insert(ScrollBehaviorComponent::platform(ScrollPlatform::Ios));
    UiText::new("Bouncing physics · normal deceleration")
        .size(12.0)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(right));
}

// ---------------------------------------------------------------------------
// FND-S03: ScrollbarVisibility
// ---------------------------------------------------------------------------

/// FND-S03: compares the `Auto`, `ThumbOnly`, and `ThumbAndTrack` scrollbar styles.
pub(super) fn scrollbarvisibility(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ScrollbarVisibility",
        "Compare Auto fading, pinned ThumbOnly, and ThumbAndTrack scrollbars on live scroll views.",
    );
    let columns = flow_row(cx, page);
    let extents = (Vec2::new(262.0, 190.0), Vec2::new(262.0, 14.0 * 34.0));

    let auto = panel(cx, columns, 286.0, 300.0);
    heading(cx, auto, "Auto (default)");
    ScrollView::vertical()
        .fluid_w(262.0)
        .h_px(190.0)
        .show_scrollbar(true)
        .extents(extents.0, extents.1)
        .children(numbered_rows(14, 34.0, "Auto row"))
        .spawn_into(cx.commands, Some(auto));
    caption(cx, auto, "Thumb fades in on scroll or hover.");

    let thumb = panel(cx, columns, 286.0, 300.0);
    heading(cx, thumb, "ThumbOnly");
    ScrollView::vertical()
        .fluid_w(262.0)
        .h_px(190.0)
        .thumb_visibility(true)
        .scrollbar_colors(ACCENT, Color::NONE)
        .extents(extents.0, extents.1)
        .children(numbered_rows(14, 34.0, "Thumb row"))
        .spawn_into(cx.commands, Some(thumb));
    caption(cx, thumb, "Thumb stays visible at rest.");

    let track = panel(cx, columns, 286.0, 300.0);
    heading(cx, track, "ThumbAndTrack");
    ScrollView::vertical()
        .fluid_w(262.0)
        .h_px(190.0)
        .track_visibility(true)
        .scrollbar_thickness(8.0, 12.0)
        .scrollbar_colors(ACCENT2, Color::srgba(1.0, 1.0, 1.0, 0.18))
        .scrollbar_corner_radius(4.0)
        .extents(extents.0, extents.1)
        .children(numbered_rows(14, 34.0, "Track row"))
        .spawn_into(cx.commands, Some(track));
    caption(cx, track, "Pinned thumb over a painted track.");
}

// ---------------------------------------------------------------------------
// FND-S04: ScrollController & PrimaryScrollController
// ---------------------------------------------------------------------------

/// FND-S04: drives two views from one controller and marks one as primary for `ScrollToTop`.
pub(super) fn scrollcontroller_primaryscrollcontroller(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ScrollController & PrimaryScrollController",
        "One controller id drives two views together, while PrimaryScrollController marks the view that ScrollToTop animates.",
    );
    let card = panel(cx, page, 840.0, 420.0);
    caption(
        cx,
        card,
        "Both views attach to controller(\"demo-scroll\") · the left view is primary(true).",
    );
    let columns = flow_row(cx, card);

    let left_col = Column::new()
        .fluid_w(396.0)
        .gap(6.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(columns));
    caption(
        cx,
        left_col,
        "Left · controller(\"demo-scroll\") + primary(true)",
    );
    let _left = ScrollView::vertical()
        .fluid_w(396.0)
        .h_px(200.0)
        .show_scrollbar(true)
        .extents(Vec2::new(396.0, 200.0), Vec2::new(396.0, 18.0 * 30.0))
        .controller("demo-scroll")
        .primary(true)
        .children(numbered_rows(18, 30.0, "Shared row"))
        .spawn_into(cx.commands, Some(left_col));

    let right_col = Column::new()
        .fluid_w(396.0)
        .gap(6.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(columns));
    caption(cx, right_col, "Right · controller(\"demo-scroll\")");
    let _right = ScrollView::vertical()
        .fluid_w(396.0)
        .h_px(200.0)
        .show_scrollbar(true)
        .extents(Vec2::new(396.0, 200.0), Vec2::new(396.0, 18.0 * 30.0))
        .controller("demo-scroll")
        .children(numbered_rows(18, 30.0, "Shared row"))
        .spawn_into(cx.commands, Some(right_col));

    cx.commands
        .entity(card)
        .insert(PrimaryScrollControllerComponent::controller("demo-scroll"));

    let controls = flow_row(cx, card);
    let jump = button(cx, controls, "Controller jump to 280");
    cx.commands.entity(jump).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollToController>| {
            ScrollControllerHandle::new("demo-scroll").jump_to(&mut writer, Vec2::new(0.0, 280.0));
        },
    );
    let animate = button(cx, controls, "Controller animate to top");
    cx.commands.entity(animate).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollToController>| {
            ScrollControllerHandle::new("demo-scroll").animate_to(
                &mut writer,
                Vec2::ZERO,
                0.3,
                EasingCurve::EaseInOut,
            );
        },
    );
    let primary_top = button(cx, controls, "ScrollToTop (primary)");
    cx.commands.entity(primary_top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollToTop>| {
            writer.write(ScrollToTop::all());
        },
    );
    caption(
        cx,
        card,
        "PrimaryScrollControllerComponent::controller(\"demo-scroll\") is attached to this panel; ScrollToTop animates only the primary view.",
    );
}

// ---------------------------------------------------------------------------
// FND-S05: ScrollNotification & Metrics
// ---------------------------------------------------------------------------

/// Marks the scroll view whose [`ScrollViewState`] feeds the metrics readout.
#[derive(Component)]
struct NotificationSource;

/// Marks the text entity that shows the last scroll notification and its counts.
#[derive(Component)]
struct NotificationEventLabel;

/// Marks the text entity that shows the live scroll metrics snapshot.
#[derive(Component)]
struct NotificationMetricsLabel;

/// Running counts of each [`ScrollNotification`] kind plus the last event summary.
#[derive(Default)]
struct NotificationTally {
    started: u32,
    updated: u32,
    ended: u32,
    overscroll: u32,
    user_scroll: u32,
    metrics: u32,
    last: String,
}

/// Consumes [`ScrollNotification`] messages and refreshes the event and metrics labels.
fn notification_readout_system(
    mut reader: MessageReader<ScrollNotification>,
    mut tally: Local<NotificationTally>,
    // Both label queries mutate `Text`; the `With` markers alone do not
    // prove disjointness to Bevy, so the queries share a `ParamSet`.
    mut labels: ParamSet<(
        Query<&mut Text, With<NotificationEventLabel>>,
        Query<&mut Text, With<NotificationMetricsLabel>>,
    )>,
    states: Query<&ScrollViewState, With<NotificationSource>>,
) {
    for notification in reader.read() {
        let kind = match *notification {
            ScrollNotification::Started { .. } => {
                tally.started += 1;
                "Started"
            }
            ScrollNotification::Updated { .. } => {
                tally.updated += 1;
                "Updated"
            }
            ScrollNotification::Ended { .. } => {
                tally.ended += 1;
                "Ended"
            }
            ScrollNotification::Overscroll { .. } => {
                tally.overscroll += 1;
                "Overscroll"
            }
            ScrollNotification::UserScroll { .. } => {
                tally.user_scroll += 1;
                "UserScroll"
            }
            ScrollNotification::Metrics { .. } => {
                tally.metrics += 1;
                "Metrics"
            }
        };
        let snapshot = notification.metrics();
        tally.last = format!(
            "{kind} · px {:.0} · max {:.0} · user {} · depth {}",
            snapshot.pixels.y,
            snapshot.max_extent.y,
            notification.user_initiated(),
            notification.depth()
        );
    }
    for mut text in labels.p0() {
        let last = if tally.last.is_empty() {
            "none"
        } else {
            tally.last.as_str()
        };
        text.0 = format!(
            "Last: {last} · counts Started {} Updated {} Ended {} Overscroll {} UserScroll {} Metrics {}",
            tally.started,
            tally.updated,
            tally.ended,
            tally.overscroll,
            tally.user_scroll,
            tally.metrics
        );
    }
    for state in &states {
        let max = state.finite_max_offset().y;
        for mut text in labels.p1() {
            text.0 = format!(
                "Metrics: pixels {:.0} px · range 0..={:.0} px · viewport {:.0} × {:.0} px · axis {:?}",
                state.offset.y,
                max,
                state.viewport_extent.x,
                state.viewport_extent.y,
                state.axis_direction
            );
        }
    }
}

/// FND-S05: displays the live [`ScrollNotification`] lifecycle and metrics snapshot.
pub(super) fn scrollnotification_metrics(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ScrollNotification & Metrics",
        "Scroll a list and watch the live ScrollNotification lifecycle and ScrollMetricsSnapshot readout.",
    );
    let card = panel(cx, page, 840.0, 420.0);
    caption(
        cx,
        card,
        "Scroll with the wheel/drag or use the buttons; the system consumes MessageReader<ScrollNotification>.",
    );
    let view = ScrollView::vertical()
        .w_full()
        .h_px(200.0)
        .show_scrollbar(true)
        .extents(Vec2::new(816.0, 200.0), Vec2::new(816.0, 20.0 * 34.0))
        .children(numbered_rows(20, 34.0, "Notify row"))
        .spawn_into(cx.commands, Some(card));
    cx.commands.entity(view).insert(NotificationSource);

    let events = UiText::new("Waiting for a scroll notification…")
        .size(12.0)
        .color(ACCENT3)
        .w_full()
        .spawn_into(cx.commands, Some(card));
    cx.commands.entity(events).insert(NotificationEventLabel);
    let metrics = UiText::new("Metrics: waiting for the first measured layout…")
        .size(12.0)
        .color(TEXT)
        .w_full()
        .spawn_into(cx.commands, Some(card));
    cx.commands.entity(metrics).insert(NotificationMetricsLabel);

    let controls = flow_row(cx, card);
    let jump = button(cx, controls, "Jump to 300 px");
    cx.commands.entity(jump).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::new(0.0, 300.0)));
        },
    );
    let animate = button(cx, controls, "Animate to end");
    cx.commands.entity(animate).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::animate(
                view,
                Vec2::new(0.0, 20.0 * 34.0 - 200.0),
                0.3,
                EasingCurve::EaseInOut,
            ));
        },
    );

    cx.commands.queue(|world: &mut World| {
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, notification_readout_system);
        }
    });
}

// ---------------------------------------------------------------------------
// FND-S06: EnsureVisible
// ---------------------------------------------------------------------------

/// FND-S06: requests `EnsureVisible` on an off-screen row with different policies.
pub(super) fn ensurevisible(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "EnsureVisible",
        "Request EnsureVisible on an off-screen row and watch the scroll view animate it into view.",
    );
    let card = panel(cx, page, 840.0, 420.0);
    caption(
        cx,
        card,
        "Target row is 12 rows down; buttons insert EnsureVisible requests with different policies.",
    );
    let view = ScrollView::vertical()
        .w_full()
        .h_px(220.0)
        .show_scrollbar(true)
        .extents(Vec2::new(816.0, 220.0), Vec2::new(816.0, 16.0 * 36.0))
        .spawn_into(cx.commands, Some(card));

    let mut first: Option<Entity> = None;
    let mut target: Option<Entity> = None;
    for index in 0..16_usize {
        let entity = if index == 12 {
            Container::new()
                .w_full()
                .h_px(36.0)
                .padding_xy(12.0, 0.0)
                .bg(ACCENT2)
                .align_items(AlignItems::Center)
                .child(
                    UiText::new("Target row 13 · EnsureVisible")
                        .size(12.0)
                        .color(Color::WHITE),
                )
                .spawn_into(cx.commands, Some(view))
        } else {
            row_element(index, 36.0, format!("Row {:02}", index + 1))
                .spawn_into(cx.commands, Some(view))
        };
        if index == 0 {
            first = Some(entity);
        }
        if index == 12 {
            target = Some(entity);
        }
    }
    let target = target.expect("target row spawned");
    let first = first.expect("first row spawned");

    let controls = flow_row(cx, card);
    let minimal = button(cx, controls, "Reveal target · minimal");
    cx.commands
        .entity(minimal)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands
                .entity(target)
                .insert(EnsureVisible::minimal().duration_secs(0.25));
        });
    let centered = button(cx, controls, "Reveal target · centered");
    cx.commands
        .entity(centered)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.entity(target).insert(
                EnsureVisible::centered()
                    .curve(EasingCurve::EaseInOut)
                    .duration_secs(0.3),
            );
        });
    let start = button(cx, controls, "Reveal target · start");
    cx.commands
        .entity(start)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands
                .entity(target)
                .insert(EnsureVisible::new(0.0, 0.0).duration_secs(0.25));
        });
    let back = button(cx, controls, "Reveal first row");
    cx.commands
        .entity(back)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands
                .entity(first)
                .insert(EnsureVisible::centered().duration_secs(0.25));
        });
}
