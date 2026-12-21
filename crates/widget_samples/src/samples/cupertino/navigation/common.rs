//! Shared layout, text, status, and navigation helpers for the Cupertino
//! navigation samples.

use bevy::asset::{AssetServer, Assets};
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontWeight, Justify, LetterSpacing, TextLayout};
use bevy::ui::{BorderRadius, Overflow};
use bevy_ui_cupertino::{
    CupertinoBgColor, CupertinoButton, CupertinoButtonSize, CupertinoButtonVariant,
    CupertinoColors, CupertinoDynamicColor, CupertinoIcon, CupertinoIconFontOverride,
    CupertinoNavigatorState, CupertinoRouteKind, CupertinoSwitch, CupertinoTextColor,
    CupertinoThemeData, CupertinoWidgetContent,
};
use bevy_ui_foundation::{AnyUiElement, IntoUiElement, ParentElement, ScrollAxis, ScrollView};
use std::cell::Cell;
use std::rc::Rc;

use crate::runtime::SampleContext;

/// Spawns a plain layout node under `parent`.
pub(super) fn spawn_node(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, node: Node) -> Entity {
    cx.commands.spawn((node, ChildOf(parent))).id()
}

/// Spawns a rounded card that follows the Cupertino grouped background binding.
pub(super) fn spawn_card(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let theme = cx.cupertino_theme;
    let bg = CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND;
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            CupertinoBgColor(bg),
            BackgroundColor(theme.resolved_color(&bg)),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a wrapping horizontal row.
pub(super) fn spawn_row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, gap: f32) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: Val::Px(gap),
            row_gap: Val::Px(gap),
            ..default()
        },
    )
}

/// Spawns a vertical column.
pub(super) fn spawn_column(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, gap: f32) -> Entity {
    spawn_node(
        cx,
        parent,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(gap),
            ..default()
        },
    )
}

/// Spawns a Cupertino-bound text label from raw commands and a theme.
pub(super) fn spawn_text_raw(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    content: impl Into<String>,
    size: f32,
    weight: u16,
    color: CupertinoDynamicColor,
) -> Entity {
    commands
        .spawn((
            Text::new(content),
            TextFont {
                font_size: FontSize::Px(theme.scaled_font_size(size)),
                weight: FontWeight(weight),
                ..default()
            },
            TextColor(theme.resolved_color(&color)),
            CupertinoTextColor(color),
            LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a Cupertino-bound text label at `size` logical pixels.
pub(super) fn spawn_text(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
    size: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    spawn_text_weighted(cx, parent, content, size, 400, color)
}

/// Spawns a Cupertino-bound text label with an explicit font weight.
pub(super) fn spawn_text_weighted(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
    size: f32,
    weight: u16,
    color: CupertinoDynamicColor,
) -> Entity {
    spawn_text_raw(
        cx.commands,
        parent,
        cx.cupertino_theme,
        content,
        size,
        weight,
        color,
    )
}

/// Constrains `entity` to the parent width so longer text wraps on words.
pub(super) fn wrap_text(cx: &mut SampleContext<'_, '_, '_>, entity: Entity) {
    cx.commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
        });
}

/// Constrains `entity` to the parent width from raw commands.
pub(super) fn wrap_text_commands(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
        });
}

/// Spawns a secondary-colour caption, wrapping long copy to the parent width.
pub(super) fn spawn_caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: impl Into<String>,
) -> Entity {
    let content = content.into();
    let wrap = content.chars().count() > 44;
    let entity = spawn_text(cx, parent, content, 13.0, CupertinoColors::SECONDARY_LABEL);
    if wrap {
        wrap_text(cx, entity);
    }
    entity
}

/// Center-justifies a text entity (for captions sitting under a
/// centered title, where the full-width wrap would otherwise pin the
/// text to the left edge).
pub(super) fn center_text(cx: &mut SampleContext<'_, '_, '_>, entity: Entity) {
    cx.commands
        .entity(entity)
        .insert(TextLayout::justify(Justify::Center));
}

/// Center-justifies a text entity from raw commands.
pub(super) fn center_text_commands(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .insert(TextLayout::justify(Justify::Center));
}

/// Spawns a full-width secondary-colour caption from raw commands and theme.
pub(super) fn spawn_caption_raw(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    content: impl Into<String>,
) -> Entity {
    let entity = spawn_text_raw(
        commands,
        parent,
        theme,
        content,
        13.0,
        400,
        CupertinoColors::SECONDARY_LABEL,
    );
    wrap_text_commands(commands, entity);
    entity
}

/// Spawns a bordered, clipped preview stage with a Cupertino grouped fill.
pub(super) fn spawn_stage(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    height: f32,
) -> Entity {
    let theme = cx.cupertino_theme;
    let bg = CupertinoColors::SYSTEM_GROUPED_BACKGROUND;
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                min_height: Val::Px(height),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BorderColor::all(Color::srgb(0.78, 0.78, 0.82)),
            CupertinoBgColor(bg),
            BackgroundColor(theme.resolved_color(&bg)),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a small icon-only Cupertino button (32 dp square) from raw commands.
///
/// `label` is the button's accessibility label: with icon content the
/// label string is what the button publishes to semantics, so every
/// icon-only button must pass its spoken name here.
pub(super) fn spawn_icon_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    icon: CupertinoIcon,
    label: &str,
) -> Entity {
    CupertinoButton::new(label)
        .variant(CupertinoButtonVariant::Plain)
        .content(CupertinoWidgetContent::Icon(icon))
        .size(CupertinoButtonSize::Small)
        .minimum_size(Some((32.0, 32.0)))
        .padding(UiRect::all(Val::ZERO))
        .spawn(commands, parent, theme)
}

/// Ensures the `CupertinoIcons.ttf` font override points at a loaded font
/// once per app. A path-based handle inserted by the runtime may never
/// resolve (e.g. native capture without an `assets/` directory), so when the
/// existing handle has no loaded asset, fall back to the embedded font.
pub(super) fn ensure_icon_font(cx: &mut SampleContext<'_, '_, '_>) {
    cx.commands.queue(|world: &mut World| {
        if let Some(existing) = world.get_resource::<CupertinoIconFontOverride>() {
            let loaded = world
                .get_resource::<Assets<Font>>()
                .is_some_and(|assets| assets.get(&existing.0).is_some());
            if loaded {
                return;
            }
        }
        if let Some(mut assets) = world.get_resource_mut::<Assets<Font>>() {
            let handle = assets.add(Font::from_bytes(
                include_bytes!("../../../../../../assets/fonts/CupertinoIcons.ttf").to_vec(),
            ));
            world.insert_resource(CupertinoIconFontOverride(handle));
            return;
        }
        let handle = {
            let Some(server) = world.get_resource::<AssetServer>() else {
                return;
            };
            server.load::<Font>("fonts/CupertinoIcons.ttf")
        };
        world.insert_resource(CupertinoIconFontOverride(handle));
    });
}

/// Spawns a small tinted Cupertino button.
pub(super) fn small_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: impl Into<String>,
) -> Entity {
    CupertinoButton::tinted(label)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, parent, cx.cupertino_theme)
}

/// Spawns a labelled Cupertino switch column and returns the switch entity.
pub(super) fn spawn_toggle(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
    value: bool,
) -> Entity {
    let column = spawn_column(cx, parent, 4.0);
    spawn_text(cx, column, label, 12.0, CupertinoColors::SECONDARY_LABEL);
    CupertinoSwitch::new(value).spawn(cx.commands, column, cx.cupertino_theme)
}

/// Spawns a vertical foundation `ScrollView` and returns `(scroll, body)`.
///
/// `body` is the full-width content column inside the scroll view. When
/// `parent` is `None`, the caller can attach the scroll view afterwards (for
/// example after spawning a header that should lay out above it).
pub(super) fn spawn_scroll_raw(
    commands: &mut Commands,
    parent: Option<Entity>,
    gap: f32,
) -> (Entity, Entity) {
    let body_slot = Rc::new(Cell::new(Entity::PLACEHOLDER));
    let child_slot = Rc::clone(&body_slot);
    let scroll = ScrollView::new(ScrollAxis::Vertical)
        .show_scrollbar(true)
        .child(AnyUiElement::from_fn(move |commands, parent| {
            let Some(parent) = parent else {
                return Entity::PLACEHOLDER;
            };
            let body = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        row_gap: Val::Px(gap),
                        padding: UiRect::right(Val::Px(10.0)),
                        ..default()
                    },
                    ChildOf(parent),
                ))
                .id();
            child_slot.set(body);
            body
        }))
        .spawn_into(commands, parent);
    commands
        .entity(scroll)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.flex_grow = 1.0;
            node.min_height = Val::Px(0.0);
        });
    (scroll, body_slot.get())
}

/// Spawns a full-width scroll body under `page` and returns its content column.
pub(super) fn spawn_scroll_body(_cx: &mut SampleContext<'_, '_, '_>, page: Entity) -> Entity {
    // The shared page shell already owns a vertical ScrollView; sample content
    // simply appends to its body column.
    page
}

/// A dynamic headline plus a short rolling event log rendered into one label.
#[derive(Component, Default)]
pub(super) struct SampleStatus {
    /// First line describing the current state.
    pub headline: String,
    entries: Vec<String>,
}

impl SampleStatus {
    /// Creates a status with the given headline and an empty log.
    pub(super) fn new(headline: impl Into<String>) -> Self {
        Self {
            headline: headline.into(),
            entries: Vec::new(),
        }
    }

    /// Appends an event to the rolling log (keeps the last six entries).
    pub(super) fn record(&mut self, entry: impl Into<String>) {
        self.entries.push(entry.into());
        if self.entries.len() > 6 {
            self.entries.remove(0);
        }
    }

    /// Renders the headline and event log as one multi-line string.
    pub(super) fn render(&self) -> String {
        let log = if self.entries.is_empty() {
            "no events yet".to_owned()
        } else {
            self.entries.join(" · ")
        };
        format!("{}\nEvent log: {log}", self.headline)
    }
}

/// Spawns a dark status/log panel using `crate::ui::label` and returns its
/// label entity carrying [`SampleStatus`].
pub(super) fn spawn_status_panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    status: SampleStatus,
) -> Entity {
    let panel = spawn_node(
        cx,
        parent,
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(8.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
    );
    cx.commands
        .entity(panel)
        .insert(BackgroundColor(Color::srgb(0.11, 0.13, 0.18)));
    let rendered = status.render();
    let label = crate::ui::label(cx, panel, rendered);
    wrap_text(cx, label);
    cx.commands.entity(label).insert(status);
    label
}

/// Nearest ancestor (or self) carrying a `CupertinoNavigatorState`.
pub(super) fn nearest_navigator(
    start: Entity,
    parents: &Query<&ChildOf>,
    navigators: &Query<&CupertinoNavigatorState>,
) -> Option<Entity> {
    let mut current = Some(start);
    while let Some(entity) = current {
        if navigators.get(entity).is_ok() {
            return Some(entity);
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    None
}

/// Human-readable route kind name.
pub(super) fn route_kind_label(kind: CupertinoRouteKind) -> &'static str {
    if kind.is_page() {
        "page"
    } else if kind.is_dialog() {
        "dialog"
    } else if kind.is_modal_popup() {
        "modal popup"
    } else {
        "route"
    }
}

/// Human-readable on/off word.
pub(super) const fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}
