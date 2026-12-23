//! Shared UI helpers for sample pages and host panels.

use std::cell::Cell;
use std::rc::Rc;

use bevy::prelude::*;
use bevy::ui::UiRect;
use bevy_ui_foundation::{
    AnyUiElement, Column, CrossAxisAlignment, IntoUiElement, ParentElement, ScrollAxis, ScrollView,
    Styled, UiText,
};

use crate::runtime::{SampleContext, SampleEnv};

const FOUNDATION_BG: Color = Color::srgb(0.07, 0.08, 0.11);
const FOUNDATION_FG: Color = Color::srgb(0.96, 0.97, 1.0);
const FOUNDATION_MUTED: Color = Color::srgb(0.68, 0.72, 0.8);

/// Responsive helpers shared by the sample builders.
pub trait Fluid: Styled + Sized {
    /// Preferred desktop width in logical pixels, capped to the parent width.
    fn fluid_w(mut self, max_px: f32) -> Self {
        let style = self.style_mut();
        style.width = Val::Px(max_px);
        style.max_width = Val::Percent(100.0);
        self
    }

    /// Caps the node to the available parent width.
    fn max_full(mut self) -> Self {
        self.style_mut().max_width = Val::Percent(100.0);
        self
    }

    /// Keeps `height` as a minimum while letting the node grow with wrapped content.
    fn min_height_px(mut self, min_px: f32) -> Self {
        let style = self.style_mut();
        style.height = Val::Auto;
        style.min_height = Val::Px(min_px);
        self
    }

    /// Enables wrapping for a flex row.
    fn wrap_row(mut self) -> Self {
        self.style_mut().flex_wrap = FlexWrap::Wrap;
        self
    }
}

impl<T: Styled> Fluid for T {}

/// Caps an already-spawned node to its parent's width.
pub fn cap_width(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.max_width = Val::Percent(100.0);
        });
}

/// Spawns a full-width wrapping row for controls and specimens.
pub fn flow_row(commands: &mut Commands, parent: Entity, gap: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(gap),
                row_gap: Val::Px(gap),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Spawns the shared page frame and returns the scrolling body entity.
///
/// The frame is a full-size viewport with the given background colour, a
/// vertical `ScrollView` pinned to the viewport width, and a padded body
/// column. The title is scaled down for long widget names so the full title
/// stays visible on phones, and `intro` is skipped when empty.
fn base_page(
    commands: &mut Commands,
    parent: Entity,
    title: &str,
    intro: &str,
    bg: Color,
    fg: Color,
    muted: Color,
) -> Entity {
    let viewport = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(bg),
            ChildOf(parent),
        ))
        .id();

    let body_slot = Rc::new(Cell::new(Entity::PLACEHOLDER));
    let child_slot = Rc::clone(&body_slot);
    let scroll = ScrollView::vertical()
        .show_scrollbar(true)
        .child(AnyUiElement::from_fn(move |commands, wrapper| {
            let Some(wrapper) = wrapper else {
                return Entity::PLACEHOLDER;
            };
            // The scrolled content wrapper defaults to `width: auto`, which lets
            // wide children expand it past the viewport. Pin it to the viewport
            // so percentage widths and text wrapping resolve against the frame.
            commands
                .entity(wrapper)
                .entry::<Node>()
                .and_modify(|mut node| {
                    node.width = Val::Percent(100.0);
                    node.min_width = Val::Px(0.0);
                    node.max_width = Val::Percent(100.0);
                });
            let body = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        row_gap: Val::Px(10.0),
                        // Fluid page padding: small on phones, roomier on desktop.
                        padding: UiRect::axes(Val::VMin(4.0), Val::VMin(3.0)),
                        ..default()
                    },
                    ChildOf(wrapper),
                ))
                .id();
            child_slot.set(body);
            body
        }))
        .spawn_into(commands, Some(viewport));
    commands
        .entity(scroll)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.height = Val::Percent(100.0);
            node.flex_grow = 1.0;
            node.min_height = Val::Px(0.0);
        });

    let root = body_slot.get();
    // Long camel-case widget names have no word break in a narrow viewport;
    // scale the heading down so the full title stays visible on phones.
    let title_size = match title.chars().count() {
        0..=22 => 24.0,
        23..=28 => 20.0,
        _ => 16.5,
    };
    UiText::new(title)
        .size(title_size)
        .color(fg)
        .w_full()
        .spawn_into(commands, Some(root));
    if !intro.is_empty() {
        UiText::new(intro)
            .size(13.5)
            .color(muted)
            .w_full()
            .spawn_into(commands, Some(root));
    }
    root
}

/// Spawns a dark full-page container for `bevy_ui_foundation` samples.
pub fn foundation_page(cx: &mut SampleContext<'_, '_, '_>, title: &str, intro: &str) -> Entity {
    base_page(
        cx.commands,
        cx.parent,
        title,
        intro,
        FOUNDATION_BG,
        FOUNDATION_FG,
        FOUNDATION_MUTED,
    )
}

/// Spawns a neutral dark message page (index / error panel).
pub fn spawn_message_page(commands: &mut Commands, parent: Entity, title: &str, body: &str) {
    base_page(
        commands,
        parent,
        title,
        body,
        FOUNDATION_BG,
        FOUNDATION_FG,
        FOUNDATION_MUTED,
    );
}

/// Spawns the runtime index panel shown when no `sample` parameter is given.
pub fn spawn_index_page(commands: &mut Commands, parent: Entity, env: &SampleEnv) {
    let body = format!(
        "Select a sample with ?sample=<id> in the URL. Family binaries live at /demo/foundation/, /demo/material/, and /demo/cupertino/. Requested theme override: {}.",
        env.theme.as_deref().unwrap_or("default")
    );
    spawn_message_page(commands, parent, "bevy_ui_kit — Widget Samples", &body);
}

/// Spawns a full-page container for Material Design 3 samples.
#[cfg(feature = "runtime-material")]
pub fn material_page(cx: &mut SampleContext<'_, '_, '_>, title: &str, intro: &str) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    base_page(
        cx.commands,
        cx.parent,
        title,
        intro,
        scheme.surface,
        scheme.on_surface,
        scheme.on_surface_variant,
    )
}

/// Spawns a full-page container for Cupertino samples.
#[cfg(feature = "runtime-cupertino")]
pub fn cupertino_page(cx: &mut SampleContext<'_, '_, '_>, title: &str, intro: &str) -> Entity {
    let theme = cx.cupertino_theme;
    let label = theme.resolved_color(&bevy_ui_cupertino::CupertinoColors::LABEL);
    base_page(
        cx.commands,
        cx.parent,
        title,
        intro,
        theme.resolved_color(&bevy_ui_cupertino::CupertinoColors::SYSTEM_GROUPED_BACKGROUND),
        label,
        label.with_alpha(0.75),
    )
}

/// Spawns a small label text using the foundation text builder.
pub fn label(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    label_with_color(cx, parent, text, FOUNDATION_FG)
}

/// Spawns a small label text in an explicit colour (for surfaces whose
/// background follows the active theme, where the fixed light label
/// colour would be unreadable in one appearance).
pub fn label_with_color(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
    color: Color,
) -> Entity {
    UiText::new(text)
        .size(14.0)
        .color(color)
        .spawn_into(cx.commands, Some(parent))
}

/// Spawns a neutral button-like InkWell that emits `GestureActivated`.
pub fn neutral_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    let button = bevy_ui_foundation::InkWell::new()
        .padding_xy(14.0, 8.0)
        .rounded(8.0)
        .bg(Color::srgb(0.23, 0.3, 0.48))
        .child(UiText::new(text).size(14.0).color(Color::WHITE))
        .spawn_into(cx.commands, Some(parent));
    button
}
