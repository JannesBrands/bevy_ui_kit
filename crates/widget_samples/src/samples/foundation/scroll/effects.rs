//! Overscroll, collapse-link, and restoration samples FND-S21..FND-S23:
//! OverscrollIndicator, CollapseLink, and Scroll Restoration.

use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::schedule::Schedules;
use bevy::prelude::*;
use bevy::ui::{AlignItems, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    CollapseFraction, CollapseLink, GestureActivated, ScrollPhysics, ScrollTo,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

// ---------------------------------------------------------------------------
// FND-S21: OverscrollIndicator
// ---------------------------------------------------------------------------

/// Spawns the `OverscrollIndicator` sample: one bouncing list with the Glow indicator and one
/// with Stretch.
pub(super) fn overscrollindicator(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "OverscrollIndicator",
        "Drag or fling past the edge under bouncing physics to see the edge Glow and the content Stretch indicators.",
    );
    let columns = flow_row(cx, page);

    let glow = panel(cx, columns, 410.0, 380.0);
    heading(cx, glow, "Glow");
    caption(
        cx,
        glow,
        "OverscrollIndicator::new(Glow) · custom glow color.",
    );
    let glow_spec = OverscrollIndicator::new(OverscrollIndicatorMode::Glow).with_color(ACCENT);
    ScrollView::vertical()
        .fluid_w(382.0)
        .h_px(220.0)
        .show_scrollbar(true)
        .physics(ScrollPhysics::Bouncing)
        .overscroll_indicator(glow_spec.mode)
        .overscroll_glow_color(glow_spec.color)
        .extents(Vec2::new(382.0, 220.0), Vec2::new(382.0, 12.0 * 34.0))
        .children(numbered_rows(12, 34.0, "Glow row"))
        .spawn_into(cx.commands, Some(glow));
    caption(cx, glow, "Pull past an edge to light the band.");

    let stretch = panel(cx, columns, 410.0, 380.0);
    heading(cx, stretch, "Stretch");
    caption(
        cx,
        stretch,
        "OverscrollIndicator::new(Stretch) · scales the wrapper.",
    );
    let stretch_spec = OverscrollIndicator::new(OverscrollIndicatorMode::Stretch);
    ScrollView::vertical()
        .fluid_w(382.0)
        .h_px(220.0)
        .show_scrollbar(true)
        .physics(ScrollPhysics::Bouncing)
        .overscroll_indicator(stretch_spec.mode)
        .extents(Vec2::new(382.0, 220.0), Vec2::new(382.0, 12.0 * 34.0))
        .children(numbered_rows(12, 34.0, "Stretch row"))
        .spawn_into(cx.commands, Some(stretch));
    caption(cx, stretch, "Rubber-band drag stretches the content.");
}

// ---------------------------------------------------------------------------
// FND-S22: CollapseLink
// ---------------------------------------------------------------------------

/// Marks the header whose height is driven by its `CollapseFraction`.
#[derive(Component)]
struct CollapseHeaderDemo;

/// Marks the text entity that reports the current collapse fraction.
#[derive(Component)]
struct CollapseReadout;

/// Shrinks the collapse header as its fraction rises and mirrors the result in the readout.
fn collapse_header_demo_system(
    mut headers: Query<(&CollapseFraction, &mut Node), With<CollapseHeaderDemo>>,
    mut labels: Query<&mut Text, With<CollapseReadout>>,
) {
    let mut latest = 0.0_f32;
    for (fraction, mut node) in &mut headers {
        let height = (112.0 - fraction.0 * 56.0).clamp(24.0, 168.0);
        if node.height != Val::Px(height) {
            node.height = Val::Px(height);
        }
        latest = fraction.0;
    }
    for mut text in &mut labels {
        let height = (112.0 - latest * 56.0).clamp(24.0, 168.0);
        let next = format!("CollapseFraction {latest:.2} · header height {height:.0} px");
        if text.0 != next {
            text.0 = next;
        }
    }
}

/// Spawns the `CollapseLink` sample: a pinned, stretching header follows the list's scroll
/// position between 112 and 56 px.
pub(super) fn collapselink(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "CollapseLink",
        "Scroll or jump the list: the CollapseLink header shrinks from 112 to 56 px as its fraction follows the ScrollPosition.",
    );
    let card = panel(cx, page, 840.0, 430.0);
    caption(
        cx,
        card,
        "CollapseLink::new(view, 112.0, 56.0).pinned(true).stretch(true) · CollapseFraction drives header height",
    );
    let header = Container::new()
        .w_full()
        .h_px(112.0)
        .rounded(10.0)
        .bg(ACCENT)
        .padding_xy(16.0, 0.0)
        .align_items(AlignItems::Center)
        .child(
            UiText::new("CollapseLink header · 112 → 56 px")
                .size(14.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(card));

    let view = ScrollView::vertical()
        .w_full()
        .h_px(190.0)
        .show_scrollbar(true)
        .physics(ScrollPhysics::Bouncing)
        .overscroll_indicator(OverscrollIndicatorMode::Stretch)
        .extents(Vec2::new(816.0, 190.0), Vec2::new(816.0, 18.0 * 34.0))
        .children(numbered_rows(18, 34.0, "List row"))
        .spawn_into(cx.commands, Some(card));
    cx.commands.entity(header).insert((
        CollapseLink::new(view, 112.0, 56.0)
            .pinned(true)
            .stretch(true),
        CollapseFraction::new(0.0),
        CollapseHeaderDemo,
    ));

    let readout = UiText::new("CollapseFraction 0.00 · header height 112 px")
        .size(12.0)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(card));
    cx.commands.entity(readout).insert(CollapseReadout);

    let controls = flow_row(cx, card);
    let down = button(cx, controls, "Jump list to 240 px");
    cx.commands.entity(down).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::new(0.0, 240.0)));
        },
    );
    let top = button(cx, controls, "Back to top");
    cx.commands.entity(top).observe(
        move |_: On<GestureActivated>, mut writer: MessageWriter<ScrollTo>| {
            writer.write(ScrollTo::jump(view, Vec2::ZERO));
        },
    );

    cx.commands.queue(|world: &mut World| {
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, collapse_header_demo_system);
        }
    });
}

// ---------------------------------------------------------------------------
// FND-S23: Scroll Restoration
// ---------------------------------------------------------------------------

/// Tracks whether the two restoration views are currently mounted.
#[derive(Component)]
struct RestorationDemoState {
    mounted: bool,
}

/// Spawns one list under the shared restoration id, optionally keeping its saved offset when it
/// is remounted.
fn spawn_restoration_view(commands: &mut Commands, parent: Entity, keep_scroll_offset: bool) {
    ScrollView::vertical()
        .fluid_w(396.0)
        .h_px(180.0)
        .show_scrollbar(true)
        .extents(Vec2::new(396.0, 180.0), Vec2::new(396.0, 16.0 * 32.0))
        .restoration_id("widget-samples-restoration-demo")
        .restoration_bucket("tab-a")
        .keep_scroll_offset(keep_scroll_offset)
        .children(numbered_rows(16, 32.0, "Row"))
        .spawn_into(commands, Some(parent));
}

/// Spawns the scroll restoration sample: two lists share an id, but only the left one keeps its
/// offset across a despawn and remount.
pub(super) fn scroll_restoration(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Scroll Restoration",
        "Scroll both lists, then despawn and remount them: the left view restores its saved offset while the right one resets.",
    );
    let card = panel(cx, page, 840.0, 410.0);
    cx.commands
        .entity(card)
        .insert(RestorationDemoState { mounted: true });
    caption(
        cx,
        card,
        "Scroll each list and let it come to rest, then press the button once to despawn both views and again to respawn them.",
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
        "restoration_bucket(\"tab-a\") · keep_scroll_offset(true)",
    );
    let left_slot = Container::new()
        .fluid_w(396.0)
        .h_px(180.0)
        .spawn_into(cx.commands, Some(left_col));
    spawn_restoration_view(cx.commands, left_slot, true);

    let right_col = Column::new()
        .fluid_w(396.0)
        .gap(6.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(columns));
    caption(cx, right_col, "same id · keep_scroll_offset(false)");
    let right_slot = Container::new()
        .fluid_w(396.0)
        .h_px(180.0)
        .spawn_into(cx.commands, Some(right_col));
    spawn_restoration_view(cx.commands, right_slot, false);

    let controls = flow_row(cx, card);
    let remount = button(cx, controls, "Despawn / remount both");
    cx.commands.entity(remount).observe(
        move |_: On<GestureActivated>,
              mut commands: Commands,
              mut states: Query<&mut RestorationDemoState>| {
            let Ok(mut state) = states.get_mut(card) else {
                return;
            };
            state.mounted = !state.mounted;
            commands.entity(left_slot).despawn_children();
            commands.entity(right_slot).despawn_children();
            if state.mounted {
                spawn_restoration_view(&mut commands, left_slot, true);
                spawn_restoration_view(&mut commands, right_slot, false);
            }
        },
    );
    caption(
        cx,
        card,
        "Left restores from ScrollRestorationStore on the first sync pass after respawn; right always starts at 0.",
    );
}
