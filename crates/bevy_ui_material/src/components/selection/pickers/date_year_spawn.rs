//! Spawning the date-picker year grid.

use super::common::{DATE_PICKER_YEAR_PAGE_YEARS, spawn_picker_row, spawn_picker_text};
use super::date_actions::on_date_year_picked;
use super::date_state::Md3DatePickerState;
use super::date_visuals::Md3DateYearCell;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Color;
use bevy::ui::{AlignItems, BackgroundColor, JustifyContent, Node, Val};
use bevy::ui_widgets::Button as UiWidgetButton;

/// Spawns one year-grid button: a 52 dp tall cell in a three-column
/// row; the visible year paints in `primary`, others `onSurface`.
pub(super) fn spawn_date_year_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
    year: i32,
) -> Entity {
    let selected = year == state.visible_year;
    // WP-31/THEME-03: themed year roles.
    let picker_theme = theme.date_picker_theme.clone().unwrap_or_default();
    let token = if selected {
        picker_theme
            .selected_year_foreground_color
            .unwrap_or(SemanticToken::Primary)
    } else {
        picker_theme
            .year_foreground_color
            .unwrap_or(SemanticToken::OnSurface)
    };
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(year.to_string());
    if selected {
        a11y = a11y.with_selected();
    }
    let button = commands
        .spawn((
            bevy_ui_foundation::TapSlopGuard,
            UiWidgetButton,
            Md3DateYearCell { picker, year },
            PickingInteraction::default(),
            (TabIndex(0), Md3FocusRing::new()),
            Md3InteractionState {
                selected,
                ..Md3InteractionState::new()
            },
            a11y,
            Node {
                width: Val::Percent(100.0 / 3.0),
                height: Val::Px(52.0),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ThemeTextColor::new(token),
            ChildOf(parent),
        ))
        .id();
    spawn_picker_text(
        commands,
        button,
        theme,
        year.to_string(),
        token,
        picker_theme.year_style.unwrap_or(TypeScaleToken::BodyLarge),
    );
    commands.entity(button).observe(on_date_year_picked);
    button
}

/// Spawns one inert filler cell for the short last year row.
///
/// Ten years in three columns leave the last row one cell short;
/// the filler keeps its width and column so the year above stays
/// aligned. It carries no button, focus, picking, or a11y so it is
/// never interacted with or announced.
pub(super) fn spawn_date_year_placeholder(commands: &mut Commands, parent: Entity) {
    commands.spawn((
        Node {
            width: Val::Percent(100.0 / 3.0),
            height: Val::Px(52.0),
            flex_shrink: 0.0,
            ..Node::default()
        },
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
        ChildOf(parent),
    ));
}

/// Spawns the year grid (WP-10/DP3): one decade page of ten years
/// in three columns of 52 dp rows, the last row padded with inert
/// placeholders; the header chevrons page decades while it shows.
pub(super) fn spawn_date_years(
    commands: &mut Commands,
    container: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
) {
    let decade = state.decade_start();
    for row_offset in [0, 3, 6, 9] {
        let row = spawn_picker_row(commands, container, 0.0);
        for column in 0..3 {
            if row_offset + column < DATE_PICKER_YEAR_PAGE_YEARS {
                let year = decade + row_offset + column;
                let _ = spawn_date_year_button(commands, row, theme, state, picker, year);
            } else {
                spawn_date_year_placeholder(commands, row);
            }
        }
    }
}
