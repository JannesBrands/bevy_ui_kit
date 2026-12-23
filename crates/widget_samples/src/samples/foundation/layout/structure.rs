//! Visibility, safe-area, directionality, views and ticker samples FND-L37..FND-L45.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, BackgroundColor, JustifyContent, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedOpacityState, DisplayFeatureSubScreenNode, GestureActivated, LayoutBuilder,
    SafeAreaMinimum, SafeAreaNode, TickerMode, TickerModeNode, UiRect, Visibility,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Spawns an `Offstage` tile preview, either hidden or visible.
fn spawn_offstage_preview(commands: &mut Commands, parent: Entity, hidden: bool) {
    let color = if hidden { ACCENT2 } else { ACCENT };
    let label = if hidden {
        "Offstage child (hidden)"
    } else {
        "Onstage child (visible)"
    };
    Offstage::new()
        .offstage(hidden)
        .child(tile_element(170.0, 40.0, label, color))
        .spawn_into(commands, Some(parent));
}

/// Demonstrates `Offstage` removing its child from layout while toggling it.
pub(super) fn sample_offstage(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Offstage",
        "Offstage removes its child from layout; click to rebuild it onstage or offstage.",
    );
    let holder = panel(cx, page, 320.0, 172.0);
    let slot = Container::new()
        .w_full()
        .h_px(60.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .padding_xy(8.0, 0.0)
        .spawn_into(cx.commands, Some(holder));
    spawn_offstage_preview(cx.commands, slot, false);
    let hidden = Arc::new(AtomicBool::new(false));
    let hidden_click = Arc::clone(&hidden);
    let button = button(cx, holder, "Toggle offstage");
    cx.commands
        .entity(button)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            let next = !hidden_click.load(Ordering::Relaxed);
            hidden_click.store(next, Ordering::Relaxed);
            commands.entity(slot).despawn_children();
            spawn_offstage_preview(&mut commands, slot, next);
        });
}

/// Spawns a `Visibility` preview for one of three modes: visible, hidden with maintained size, or
/// replaced by a substitute widget.
fn spawn_visibility_preview(commands: &mut Commands, parent: Entity, mode: usize) {
    let tile = tile_element(72.0, 40.0, "Tile", ACCENT);
    let (widget, label) = match mode {
        0 => (Visibility::new(true).child(tile), "Visible"),
        1 => (
            Visibility::new(false)
                .maintain_state(true)
                .maintain_animation(true)
                .maintain_size(true)
                .child(tile),
            "Hidden · maintain size",
        ),
        _ => (
            Visibility::new(false)
                .replacement(UiText::new("Replacement").size(12.0).color(MUTED))
                .child(tile_element(72.0, 40.0, "Tile", ACCENT2)),
            "Hidden · replaced",
        ),
    };
    Row::new()
        .spacing(10.0)
        .align_items(AlignItems::Center)
        .padding_xy(8.0, 0.0)
        .child(widget)
        .child(UiText::new(label).size(12.0).color(Color::WHITE))
        .spawn_into(commands, Some(parent));
}

/// Demonstrates `Visibility` toggling paint, layout slot and replacement, cycling modes.
pub(super) fn sample_visibility(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Visibility",
        "Visibility toggles paint, layout slot and replacement; click to cycle modes.",
    );
    let holder = panel(cx, page, 340.0, 180.0);
    let slot = Container::new()
        .w_full()
        .h_px(60.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .spawn_into(cx.commands, Some(holder));
    spawn_visibility_preview(cx.commands, slot, 0);
    let mode = Arc::new(AtomicUsize::new(0));
    let mode_click = Arc::clone(&mode);
    let button = button(cx, holder, "Cycle visibility mode");
    cx.commands
        .entity(button)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            let next = (mode_click.fetch_add(1, Ordering::Relaxed) + 1) % 3;
            commands.entity(slot).despawn_children();
            spawn_visibility_preview(&mut commands, slot, next);
        });
}

/// Demonstrates `SafeArea` adding safe-area padding on top of authored padding.
pub(super) fn sample_safearea(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "SafeArea",
        "SafeArea adds safe-area padding on top of authored padding; click to toggle insets.",
    );
    let holder = panel(cx, page, 340.0, 198.0);
    let safe = SafeArea::new()
        .padding(6.0)
        .minimum(SafeAreaInsets::new(18.0, 26.0, 18.0, 14.0))
        .fluid_w(280.0)
        .h_px(94.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .rounded(8.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Safe content").size(13.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Toggle safe-area insets");
    let edge_rect = |enabled: bool| UiRect::new(enabled, enabled, enabled, enabled);
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>,
              mut safe_areas: Query<(&mut SafeAreaNode, &mut SafeAreaMinimum)>| {
            if let Ok((mut node, mut minimum)) = safe_areas.get_mut(safe) {
                let expanded = minimum.0.top > 12.0;
                if expanded {
                    minimum.0 = SafeAreaInsets::all(4.0);
                    node.edges = edge_rect(false);
                } else {
                    minimum.0 = SafeAreaInsets::new(18.0, 26.0, 18.0, 14.0);
                    node.edges = edge_rect(true);
                }
            }
        },
    );
}

/// Demonstrates `DisplayFeatureSubScreen` avoiding a fold by switching the anchor sub-screen.
pub(super) fn sample_displayfeaturesubscreen(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "DisplayFeatureSubScreen",
        "DisplayFeatureSubScreen avoids a fold; click to switch the anchor sub-screen.",
    );
    let holder = panel(cx, page, 360.0, 238.0);
    let stage = Container::new()
        .w_full()
        .h_px(150.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let mut media = MediaQueryData::new(Vec2::new(336.0, 150.0), 1.0);
    media.display_features = vec![DisplayFeature::new(
        DisplayRect::new(166.0, 0.0, 170.0, 150.0),
        DisplayFeatureType::Fold,
        DisplayFeatureState::PostureFlat,
    )];
    cx.commands
        .entity(stage)
        .insert(MediaQueryDataComponent::new(media));
    // 8px author padding insets the pane from the stage edge
    // (the left sub-screen itself starts at the stage origin).
    let subscreen = DisplayFeatureSubScreen::new()
        .anchor_point(Vec2::new(24.0, 30.0))
        .w_full()
        .h_full()
        .padding(8.0)
        .child(
            Container::new()
                .w_px(112.0)
                .h_px(64.0)
                .rounded(8.0)
                .bg(ACCENT)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(UiText::new("Pane content").size(12.0).color(Color::WHITE)),
        )
        .spawn_into(cx.commands, Some(stage));
    // Draw the 4px fold strip (x=166..170 of the 336px stage) so the
    // split the sub-screen avoids is visible in the demo.
    Positioned::new()
        .left(Val::Px(166.0))
        .top(Val::Px(0.0))
        .bottom(Val::Px(0.0))
        .child(
            Container::new()
                .w_px(4.0)
                .h_full()
                .bg(Color::srgb(0.85, 0.86, 0.92)),
        )
        .spawn_into(cx.commands, Some(stage));
    let button = button(cx, holder, "Toggle anchor pane");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut screens: Query<&mut DisplayFeatureSubScreenNode>| {
            if let Ok(mut marker) = screens.get_mut(subscreen) {
                let left = marker.anchor_point.is_some_and(|point| point.x < 168.0);
                marker.anchor_point = Some(if left {
                    Vec2::new(310.0, 30.0)
                } else {
                    Vec2::new(24.0, 30.0)
                });
            }
        },
    );
}

/// Spawns a `Directionality` scope with a padded row, either LTR or RTL.
fn spawn_directionality_preview(commands: &mut Commands, parent: Entity, rtl: bool) {
    let scope = if rtl {
        Directionality::rtl()
    } else {
        Directionality::ltr()
    };
    let content = Padding::directional(22.0, 8.0, 4.0, 8.0)
        .w_full()
        .h_px(82.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .child(
            Row::new()
                .spacing(8.0)
                .main_axis_size(MainAxisSize::Min)
                .child(tile_element(62.0, 34.0, "A", ACCENT))
                .child(tile_element(62.0, 34.0, "B", ACCENT2))
                .child(tile_element(62.0, 34.0, "C", ACCENT3)),
        );
    scope.child(content).spawn_into(commands, Some(parent));
}

/// Demonstrates `Directionality` flipping start/end layout for its subtree.
pub(super) fn sample_directionality(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Directionality",
        "Directionality flips start/end layout for its subtree; click to rebuild as RTL.",
    );
    let holder = panel(cx, page, 340.0, 204.0);
    let slot = Container::new()
        .w_full()
        .h_px(96.0)
        .rounded(10.0)
        .bg(PANEL)
        .spawn_into(cx.commands, Some(holder));
    spawn_directionality_preview(cx.commands, slot, false);
    let rtl = Arc::new(AtomicBool::new(false));
    let rtl_click = Arc::clone(&rtl);
    let button = button(cx, holder, "Toggle LTR / RTL");
    cx.commands
        .entity(button)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            let next = !rtl_click.load(Ordering::Relaxed);
            rtl_click.store(next, Ordering::Relaxed);
            commands.entity(slot).despawn_children();
            spawn_directionality_preview(&mut commands, slot, next);
        });
}

/// Demonstrates `View` binding a subtree to a window's media query and focus scope.
pub(super) fn sample_view(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "View",
        "View binds a subtree to a window's media query and focus scope; click to resize it.",
    );
    let holder = panel(cx, page, 360.0, 212.0);
    let view = View::inheriting()
        .w_full()
        .h_px(110.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .padding(10.0)
        .gap(8.0)
        .child(
            UiText::new("View publishes window MediaQuery + focus scope")
                .size(12.0)
                .color(MUTED),
        )
        .child(
            LayoutBuilder::new(|constraints, root, commands| {
                let compact = constraints.max_width < 200.0;
                Container::new()
                    .w_full()
                    .h_full()
                    .rounded(8.0)
                    .bg(if compact { ACCENT2 } else { ACCENT })
                    .align_items(AlignItems::Center)
                    .justify_content(JustifyContent::Center)
                    .child(
                        UiText::new(format!(
                            "View content max width: {:.0}px",
                            constraints.max_width
                        ))
                        .size(12.0)
                        .color(Color::WHITE),
                    )
                    .spawn_into(commands, Some(root));
            })
            .w_full()
            .h_px(48.0),
        )
        .spawn_into(cx.commands, Some(holder));
    let button = button(cx, holder, "Toggle view width");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(view) {
                node.width = if node.width == Val::Percent(100.0) {
                    Val::Percent(55.0)
                } else {
                    Val::Percent(100.0)
                };
            }
        },
    );
}

/// Spawns a `ViewAnchor` with a side view and a `ViewCollection` of sibling views, optionally
/// flipped.
fn spawn_view_anchor_preview(commands: &mut Commands, parent: Entity, flipped: bool) {
    let view_b_color = if flipped { ACCENT3 } else { ACCENT2 };
    let side_color = if flipped { ACCENT2 } else { ACCENT4 };
    let side_label = if flipped { "Side B" } else { "Side A" };
    let main = Column::new()
        .w_px(190.0)
        .gap(6.0)
        .child(UiText::new("Anchor child").size(12.0).color(Color::WHITE))
        .child(
            Row::new().spacing(6.0).child(
                ViewCollection::new()
                    .child(
                        View::inheriting()
                            .w_px(84.0)
                            .h_px(46.0)
                            .rounded(6.0)
                            .bg(ACCENT)
                            .padding(4.0)
                            .child(UiText::new("View A").size(11.0).color(Color::WHITE)),
                    )
                    .child(
                        View::inheriting()
                            .w_px(84.0)
                            .h_px(46.0)
                            .rounded(6.0)
                            .bg(view_b_color)
                            .padding(4.0)
                            .child(UiText::new("View B").size(11.0).color(Color::WHITE)),
                    ),
            ),
        );
    let side = View::inheriting()
        .w_px(110.0)
        .h_px(64.0)
        .rounded(6.0)
        .bg(side_color)
        .padding(4.0)
        .child(UiText::new(side_label).size(11.0).color(Color::WHITE));
    ViewAnchor::new()
        .w_full()
        .h_px(124.0)
        .padding(8.0)
        .gap(8.0)
        .child(main)
        .view(side)
        .spawn_into(commands, Some(parent));
}

/// Demonstrates `ViewAnchor` hosting side views and `ViewCollection` grouping siblings.
pub(super) fn sample_viewanchor_viewcollection(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ViewAnchor + ViewCollection",
        "ViewAnchor hosts side views while ViewCollection groups sibling views; click to flip.",
    );
    let holder = panel(cx, page, 380.0, 224.0);
    let slot = Container::new()
        .w_full()
        .h_px(128.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    spawn_view_anchor_preview(cx.commands, slot, false);
    // The panes below all inherit this demo's single window; a real
    // host assigns each view its own window entity.
    caption(
        cx,
        holder,
        "Demo panes share the host window; a real host assigns distinct windows per view.",
    );
    let flipped = Arc::new(AtomicBool::new(false));
    let flipped_click = Arc::clone(&flipped);
    let button = button(cx, holder, "Flip side view");
    cx.commands
        .entity(button)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            let next = !flipped_click.load(Ordering::Relaxed);
            flipped_click.store(next, Ordering::Relaxed);
            commands.entity(slot).despawn_children();
            spawn_view_anchor_preview(&mut commands, slot, next);
        });
}

/// Demonstrates `TickerMode` gating animations in its subtree while starting a fade.
pub(super) fn sample_tickermode(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "TickerMode",
        "TickerMode gates animations in its subtree; toggle the ticker and start a fade.",
    );
    let holder = panel(cx, page, 340.0, 204.0);
    let ticker = TickerMode::new(true)
        .w_full()
        .h_px(76.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .padding(10.0)
        .spawn_into(cx.commands, Some(holder));
    let animated = AnimatedOpacity::new(1.0, 0.8)
        .w_px(170.0)
        .h_px(40.0)
        .rounded(8.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("AnimatedOpacity")
                .size(12.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(ticker));
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let toggle = button(cx, controls, "Ticker on/off");
    let fade = button(cx, controls, "Fade");
    // Textual state readout: the background colour alone does not
    // tell the viewer whether the ticker is currently muted.
    let status = caption(cx, holder, "Ticker: on");
    cx.commands.entity(toggle).observe(
        move |_: On<GestureActivated>,
              mut tickers: Query<(&mut TickerModeNode, &mut BackgroundColor)>,
              mut texts: Query<&mut Text>| {
            if let Ok((mut mode, mut background)) = tickers.get_mut(ticker) {
                mode.enabled = !mode.enabled;
                background.0 = if mode.enabled {
                    PANEL_LIGHT
                } else {
                    Color::srgb(0.32, 0.14, 0.14)
                };
                if let Ok(mut text) = texts.get_mut(status) {
                    text.0 = if mode.enabled {
                        "Ticker: on".to_owned()
                    } else {
                        "Ticker: off".to_owned()
                    };
                }
            }
        },
    );
    cx.commands.entity(fade).observe(
        move |_: On<GestureActivated>, mut states: Query<&mut AnimatedOpacityState>| {
            if let Ok(mut state) = states.get_mut(animated) {
                let next = if state.value() > 0.5 { 0.2 } else { 1.0 };
                state.set_target(next);
            }
        },
    );
}

/// Demonstrates `MediaQueryData` driving `SafeArea` and orientation as the query flips.
pub(super) fn sample_mediaquery(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "MediaQuery",
        "MediaQueryData drives SafeArea and orientation; click to flip the hosted media query.",
    );
    let holder = panel(cx, page, 340.0, 222.0);
    let stage = Container::new()
        .w_full()
        .h_px(110.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let mut media = MediaQueryData::new(Vec2::new(316.0, 110.0), 1.0);
    media.view_padding = SafeAreaInsets::new(8.0, 10.0, 8.0, 10.0);
    cx.commands
        .entity(stage)
        .insert(MediaQueryDataComponent::new(media));
    SafeArea::new()
        .w_full()
        .h_full()
        .rounded(8.0)
        .child(
            DeviceOrientationBuilder::new(|orientation, root, commands| {
                Container::new()
                    .w_full()
                    .h_full()
                    .rounded(8.0)
                    .bg(ACCENT)
                    .align_items(AlignItems::Center)
                    .justify_content(JustifyContent::Center)
                    .child(
                        UiText::new(format!("MediaQuery · {orientation:?}"))
                            .size(13.0)
                            .color(Color::WHITE),
                    )
                    .spawn_into(commands, Some(root));
            })
            .w_full()
            .h_full(),
        )
        .spawn_into(cx.commands, Some(stage));
    let button = button(cx, holder, "Flip media query");
    cx.commands.entity(button).observe(
        move |_: On<GestureActivated>, mut queries: Query<&mut MediaQueryDataComponent>| {
            if let Ok(mut media) = queries.get_mut(stage) {
                let landscape = media.0.size.x >= media.0.size.y;
                if landscape {
                    media.0.size = Vec2::new(150.0, 260.0);
                    media.0.view_padding = SafeAreaInsets::new(18.0, 22.0, 18.0, 22.0);
                } else {
                    media.0.size = Vec2::new(316.0, 110.0);
                    media.0.view_padding = SafeAreaInsets::new(8.0, 10.0, 8.0, 10.0);
                }
            }
        },
    );
}
