//! Shared layout, status, text, and swatch helpers for Material Foundations.

use bevy::color::Alpha;
use bevy::ecs::observer::On;
use bevy::ecs::query::QueryFilter;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight};
use bevy_ui_foundation::{
    Column, CrossAxisAlignment, IntoUiElement, ParentElement, Styled, UiText,
};
use bevy_ui_material::components::actions::{Md3ButtonSize, Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::foundations::theme::Md3Theme;
use bevy_ui_material::{SemanticToken, ThemeBackgroundColor, ThemeTextColor};

use crate::runtime::SampleContext;

/// A full-width section with a Material-styled heading.
pub(super) fn section(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, title: &str) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    Column::new()
        .w_full()
        .spacing(8.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .child(
            UiText::new(title)
                .size(15.0)
                .color(scheme.on_surface)
                .weight(FontWeight::SEMIBOLD),
        )
        .spawn_into(cx.commands, Some(parent))
}

/// A full-width wrapping row for holding specimens.
pub(super) fn row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A full-width column for stacking specimens.
pub(super) fn column(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// A flexible grid cell for side-by-side specimens.
pub(super) fn cell(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width_percent: f32,
) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(width_percent),
                max_width: Val::Percent(100.0),
                min_width: Val::Px(180.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Small muted caption text.
pub(super) fn caption(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    UiText::new(text)
        .size(12.0)
        .color(scheme.on_surface_variant)
        .spawn_into(cx.commands, Some(parent))
}

/// An inverse-surface status pill with a readable label.
pub(super) fn status(cx: &mut SampleContext<'_, '_, '_>, parent: Entity, initial: &str) -> Entity {
    let scheme = cx.md3_theme.color_scheme();
    let pill = cx
        .commands
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                align_self: AlignSelf::FlexStart,
                max_width: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(scheme.inverse_surface),
            ChildOf(parent),
        ))
        .id();
    crate::ui::label_with_color(cx, pill, initial, scheme.inverse_on_surface)
}

/// Updates the `Text` component backing a status label.
pub(super) fn update_status<F: QueryFilter>(
    texts: &mut Query<&mut Text, F>,
    entity: Entity,
    message: impl Into<String>,
) {
    if let Ok(mut text) = texts.get_mut(entity) {
        text.0 = message.into();
    }
}

/// A full-width wrapping row whose items align to the start (top) instead
/// of being vertically centred.
pub(super) fn top_aligned_row(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let row = row(cx, parent);
    cx.commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(row) {
            node.align_items = AlignItems::FlexStart;
        }
    });
    row
}

/// Marks an entity's `Node` as non-shrinking so a wrap row moves the whole
/// widget to the next line instead of crushing it below intrinsic width.
pub(super) fn set_no_shrink(cx: &mut SampleContext<'_, '_, '_>, entity: Entity) {
    cx.commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(entity) {
            node.flex_shrink = 0.0;
        }
    });
}

/// Spawns a compact tonal common button for driving a sample interaction.
pub(super) fn action_button(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    label: &str,
) -> Entity {
    let button = Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp())
        .spawn(cx.commands, parent, cx.md3_theme);
    // Sample-side guard against the shared button root shrinking below its
    // intrinsic width (shared handoff in bevy_ui_material): the wrap row
    // must break whole buttons onto the next line, not wrap their labels.
    set_no_shrink(cx, button);
    button
}

/// Observes `Activate` on a button and reports it in the status pill.
pub(super) fn observe_activate(
    cx: &mut SampleContext<'_, '_, '_>,
    entity: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands
        .entity(entity)
        .observe(move |_: On<Activate>, mut texts: Query<&mut Text>| {
            update_status(&mut texts, status, format!("{label} activated"));
        });
}

/// Spawns a plain text label with an explicit size and color.
pub(super) fn spawn_text(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    let theme = cx.md3_theme;
    cx.commands
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(size)),
                ..default()
            },
            TextColor(color),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a text label bound to a semantic color token.
pub(super) fn bound_text(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    text: impl Into<String>,
    size: f32,
    token: SemanticToken,
) -> Entity {
    let theme = cx.md3_theme;
    let color = theme.color_scheme().color(token);
    cx.commands
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(size)),
                ..default()
            },
            TextColor(color),
            ThemeTextColor::new(token),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a text child inside a child-spawner closure.
pub(super) fn spawn_text_in(
    spawner: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: impl Into<String>,
    size_sp: f32,
    color: Color,
) {
    spawner.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(size_sp)),
            ..default()
        },
        TextColor(color),
    ));
}

/// Spawns a rounded color swatch.
pub(super) fn swatch(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
    color: Color,
) -> Entity {
    cx.commands
        .spawn((
            Node {
                width: Val::Px(width),
                max_width: Val::Percent(100.0),
                height: Val::Px(height),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(color),
            BorderColor::all(cx.md3_theme.color_scheme().outline_variant),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a rounded swatch bound to a semantic token (repaints live).
pub(super) fn bound_swatch(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    width: f32,
    height: f32,
    token: SemanticToken,
) -> Entity {
    let color = cx.md3_theme.color_scheme().color(token);
    cx.commands
        .spawn((
            Node {
                width: Val::Px(width),
                max_width: Val::Percent(100.0),
                height: Val::Px(height),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(color),
            ThemeBackgroundColor::new(token),
            BorderColor::all(cx.md3_theme.color_scheme().outline_variant),
            ChildOf(parent),
        ))
        .id()
}

/// A token-bound surface panel whose children inherit the active scope/theme.
pub(super) fn bound_panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    token: SemanticToken,
    padding: f32,
) -> Entity {
    let color = cx.md3_theme.color_scheme().color(token);
    cx.commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(padding)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(color),
            ThemeBackgroundColor::new(token),
            ChildOf(parent),
        ))
        .id()
}

/// Formats an sRGB color as `#RRGGBB`.
pub(super) fn hex(color: Color) -> String {
    let s = color.to_srgba();
    format!(
        "#{:02X}{:02X}{:02X}",
        (s.red * 255.0).round() as u8,
        (s.green * 255.0).round() as u8,
        (s.blue * 255.0).round() as u8
    )
}

/// Applies an alpha multiplier to a color.
pub(super) fn with_alpha(color: Color, alpha: f32) -> Color {
    color.with_alpha(alpha.clamp(0.0, 1.0))
}
