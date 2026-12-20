//! Shared helpers for the Scrolling, Virtualization & Slivers samples.

use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent, Val};
use bevy_ui_foundation::prelude::*;

use crate::runtime::SampleContext;
use crate::ui::Fluid;

pub(super) const PANEL: Color = Color::srgb(0.12, 0.14, 0.20);
pub(super) const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);
pub(super) const ROW_A: Color = Color::srgb(0.18, 0.21, 0.29);
pub(super) const ROW_B: Color = Color::srgb(0.22, 0.25, 0.34);
pub(super) const BORDER: Color = Color::srgb(0.26, 0.31, 0.42);
pub(super) const TEXT: Color = Color::srgb(0.94, 0.96, 1.0);
pub(super) const MUTED: Color = Color::srgb(0.68, 0.72, 0.80);
pub(super) const ACCENT: Color = Color::srgb(0.36, 0.56, 0.96);
pub(super) const ACCENT2: Color = Color::srgb(0.92, 0.55, 0.30);
pub(super) const ACCENT3: Color = Color::srgb(0.32, 0.76, 0.52);
pub(super) const ACCENT4: Color = Color::srgb(0.66, 0.46, 0.92);

/// Spawns a dark rounded column panel with a fixed size.
pub(super) fn panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
) -> Entity {
    Column::new()
        .fluid_w(width)
        .min_height_px(height)
        .padding(12.0)
        .gap(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .rounded(12.0)
        .bg(PANEL)
        .border(1.0, BORDER)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a full-width wrapping row for side-by-side panels or controls.
pub(super) fn flow_row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::FlexStart,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(10.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a small muted caption label.
pub(super) fn caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    UiText::new(text)
        .size(12.0)
        .color(MUTED)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a brighter section heading label.
pub(super) fn heading(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    UiText::new(text)
        .size(14.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a compact foundation InkWell button that emits `GestureActivated`.
pub(super) fn button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    InkWell::new()
        .shrink_wrap()
        .padding_xy(12.0, 7.0)
        .rounded(8.0)
        .bg(Color::srgb(0.22, 0.29, 0.45))
        .child(UiText::new(text).size(12.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(parent))
}

/// Alternating row background color.
pub(super) fn row_color(index: usize) -> Color {
    if index % 2 == 0 { ROW_A } else { ROW_B }
}

/// Builds a full-width fixed-height row element (not spawned yet).
pub(super) fn row_element(index: usize, height: f32, text: impl Into<String>) -> Container {
    let mut row = Container::new()
        .w_full()
        .h_px(height)
        .padding_xy(12.0, 0.0)
        .bg(row_color(index))
        .align_items(AlignItems::Center);
    row.style_mut().min_height = Val::Px(height);
    row.style_mut().flex_shrink = 0.0;
    row.child(UiText::new(text).size(12.0).color(TEXT))
}

/// Iterator of numbered fixed-height rows for builder children.
pub(super) fn numbered_rows(
    count: usize,
    height: f32,
    prefix: &'static str,
) -> impl Iterator<Item = Container> {
    (0..count).map(move |index| row_element(index, height, format!("{prefix} {:02}", index + 1)))
}

/// Builds a horizontal page element for page-snap views (not spawned yet).
pub(super) fn page_element(
    width: f32,
    height: f32,
    text: impl Into<String>,
    color: Color,
) -> Container {
    let mut page = Container::new()
        .w_px(width)
        .h_px(height)
        .bg(color)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new(text).size(18.0).color(Color::WHITE));
    page.style_mut().flex_shrink = 0.0;
    page
}
