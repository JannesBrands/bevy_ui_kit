//! Spawning the date-picker calendar surface.

use super::common::{
    ARROW_DROP_DOWN_GLYPH, CHEVRON_LEFT_GLYPH, CHEVRON_RIGHT_GLYPH, DATE_PICKER_CELL_DP,
    DATE_PICKER_COLUMN_PERCENT, DATE_PICKER_HEADER_DP, DATE_PICKER_ICON_DP, DATE_PICKER_NAV_DP,
    DATE_PICKER_YEAR_PAGE_YEARS, Md3DatePageSlide, date_grid_pad_dp, date_grid_row_dp,
    spawn_picker_row, spawn_picker_text,
};
use super::date_actions::{
    on_date_day_activated, on_date_input_submitted, on_date_mode_toggled, on_date_month_step,
    on_date_year_picked, on_date_year_toggled,
};
use super::date_state::{
    Md3DatePickerSelection, Md3DatePickerState, date_headline, date_key, date_semantics_label,
    is_selected_date,
};
use super::date_visuals::{
    Md3DateBandCell, Md3DateDayCell, Md3DateGrid, Md3DateHeader, Md3DateHeadline,
    Md3DateInputField, Md3DateModeToggle, Md3DateMonthStep, Md3DateYearCell, Md3DateYearToggle,
};
use crate::components::text_inputs::Md3TextField;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Md3Date;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3DatePickerDayKind;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Color, Text, TextColor};
use bevy::text::{FontSize, Justify, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, FlexDirection, InteractionDisabled,
    JustifyContent, Node, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;

/// Spawns one calendar column wrapper.
///
/// The wrapper fills a seventh of the 318 dp grid width (45.43 dp) and centres
/// the 42 dp day circle inside it, matching Flutter's `SliverGrid` tile and its
/// row-height-clipped `CircleBorder` selection shape.
pub(super) fn spawn_date_cell(commands: &mut Commands, parent: Entity, row_dp: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(DATE_PICKER_COLUMN_PERCENT),
                height: Val::Px(row_dp),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns one calendar day button.
pub(super) fn spawn_date_day(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
    date: Md3Date,
) -> Entity {
    let scheme = theme.color_scheme();
    // WP-31/THEME-03: themed day roles (the builder passes the
    // effective merged theme, so builder and resource slots both land).
    let picker_theme = theme.date_picker_theme.clone().unwrap_or_default();
    let enabled = state.is_date_enabled(date);
    // Bounds-first paint (WP-9/DP2): a selected day outside the
    // constraints paints disabled, never selected.
    let selected = enabled && is_selected_date(state, date);
    // Flutter outlines today's circle unless it is already selected
    // (`calendar_date_picker.dart` `_DayPainter`).
    let today_date = state
        .today
        .is_some_and(|today| date_key(today) == date_key(date));
    let today = !selected && today_date;
    let kind = if !enabled {
        Md3DatePickerDayKind::Disabled
    } else if selected {
        Md3DatePickerDayKind::Selected
    } else if today_date {
        Md3DatePickerDayKind::Today
    } else if state.is_in_range(date) {
        Md3DatePickerDayKind::Range
    } else {
        Md3DatePickerDayKind::Default
    };
    let (background_token, text_token) = picker_theme.resolve_day(kind);
    let (today_border_token, today_border_width) = picker_theme.today_border();

    let mut meta =
        Md3A11yMeta::new(Md3A11yRole::Button).with_label(date_semantics_label(state, date));
    if !enabled {
        meta = meta.with_disabled();
    }

    let mut day = commands.spawn((
        UiWidgetButton,
        Md3DateDayCell { picker, date },
        PickingInteraction::default(),
        (TabIndex(0), Md3FocusRing::new()),
        Md3InteractionState {
            disabled: !enabled,
            selected,
            ..Md3InteractionState::new()
        },
        meta,
        Node {
            width: Val::Px(DATE_PICKER_CELL_DP),
            height: Val::Px(DATE_PICKER_CELL_DP),
            min_width: Val::Px(DATE_PICKER_CELL_DP),
            min_height: Val::Px(DATE_PICKER_CELL_DP),
            border: if today {
                UiRect::all(Val::Px(today_border_width))
            } else {
                UiRect::ZERO
            },
            border_radius: BorderRadius::all(Val::Px(DATE_PICKER_CELL_DP / 2.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..Node::default()
        },
        BackgroundColor(background_token.map_or(Color::NONE, |token| scheme.color(token))),
        BorderColor::all(if today {
            scheme.color(today_border_token)
        } else {
            Color::NONE
        }),
        ThemeTextColor::new(text_token),
        ChildOf(parent),
    ));
    if let Some(token) = background_token {
        day.insert(ThemeBackgroundColor::new(token));
    }
    if today {
        day.insert(ThemeBorderColor::new(today_border_token));
    }
    if !enabled {
        day.insert((InteractionDisabled, Md3Disabled));
    }
    let day_id = day.id();
    commands.entity(day_id).observe(on_date_day_activated);
    // Disabled days fade to `onSurface` at 38 % on the first visuals
    // sync (WP-9/DP2); the spawn snapshot keeps the token colour so
    // the themed repaint stays authoritative.
    spawn_picker_text(
        commands,
        day_id,
        theme,
        date.day.to_string(),
        text_token,
        picker_theme.day_style.unwrap_or(TypeScaleToken::BodyMedium),
    );
    day_id
}

/// Spawns an empty placeholder for an adjacent-month grid cell.
///
/// Flutter leaves these cells blank rather than rendering a dimmed date from
/// the neighbouring month.
pub(super) fn spawn_date_blank(commands: &mut Commands, parent: Entity, row_dp: f32) {
    commands.spawn((
        Node {
            width: Val::Px(DATE_PICKER_CELL_DP),
            height: Val::Px(row_dp),
            min_width: Val::Px(DATE_PICKER_CELL_DP),
            min_height: Val::Px(DATE_PICKER_CELL_DP),
            ..Node::default()
        },
        Pickable::IGNORE,
        ChildOf(parent),
    ));
}

/// Spawns one header icon glyph.
pub(super) fn spawn_date_icon(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    icon: crate::core::assets::Md3IconId,
    glyph: &str,
    token: SemanticToken,
) -> Entity {
    commands
        .spawn((
            crate::core::assets::Md3ButtonIcon { icon },
            Text::new(glyph),
            TextFont {
                // WP-13/X4 audit: date-picker text/icons clamp at 1.3.
                font_size: FontSize::Px(DATE_PICKER_ICON_DP * theme.clamped_text_scale(1.3)),
                ..TextFont::default()
            },
            TextColor(theme.color_scheme().color(token)),
            ThemeTextColor::new(token),
            TextLayout::justify(Justify::Center),
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns one 48 dp header icon button that pages the calendar by a month.
pub(super) fn spawn_date_month_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    picker: Entity,
    forward: bool,
) -> Entity {
    // WP-13/X3: under RTL the chevron glyphs mirror (previous points
    // right, next points left); the actions/labels stay semantic.
    let visual_forward = forward != theme.direction.is_rtl();
    let (label, icon, glyph) = if forward {
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::NextMonth),
            if visual_forward {
                crate::core::assets::Md3IconId::ChevronRight
            } else {
                crate::core::assets::Md3IconId::ChevronLeft
            },
            if visual_forward {
                CHEVRON_RIGHT_GLYPH
            } else {
                CHEVRON_LEFT_GLYPH
            },
        )
    } else {
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::PreviousMonth),
            if visual_forward {
                crate::core::assets::Md3IconId::ChevronRight
            } else {
                crate::core::assets::Md3IconId::ChevronLeft
            },
            if visual_forward {
                CHEVRON_RIGHT_GLYPH
            } else {
                CHEVRON_LEFT_GLYPH
            },
        )
    };
    let button = commands
        .spawn((
            UiWidgetButton,
            Md3DateMonthStep { picker, forward },
            PickingInteraction::default(),
            (TabIndex(0), Md3FocusRing::new()),
            Md3InteractionState::new(),
            Md3A11yMeta::new(Md3A11yRole::Button).with_label(label),
            Node {
                width: Val::Px(DATE_PICKER_NAV_DP),
                height: Val::Px(DATE_PICKER_NAV_DP),
                border_radius: BorderRadius::all(Val::Px(DATE_PICKER_NAV_DP / 2.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();
    let _ = spawn_date_icon(
        commands,
        button,
        theme,
        icon,
        glyph,
        SemanticToken::OnSurfaceVariant,
    );
    commands.entity(button).observe(on_date_month_step);
    button
}

/// Spawns the calendar/input toggle button of a toggleable modal
/// picker (48 dp icon button; glyph and label follow the
/// presentation via the visuals sync).
fn spawn_date_mode_toggle(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
) -> Entity {
    let (icon, glyph, label) = if state.input_active() {
        (
            crate::core::assets::Md3IconId::CalendarToday,
            crate::core::assets::material_symbol_glyph(
                &crate::core::assets::Md3IconId::CalendarToday,
            ),
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::ShowCalendar),
        )
    } else {
        (
            crate::core::assets::Md3IconId::Edit,
            crate::core::assets::material_symbol_glyph(&crate::core::assets::Md3IconId::Edit),
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::ShowInput),
        )
    };
    let button = commands
        .spawn((
            UiWidgetButton,
            Md3DateModeToggle { picker },
            PickingInteraction::default(),
            (TabIndex(0), Md3FocusRing::new()),
            Md3InteractionState::new(),
            Md3A11yMeta::new(Md3A11yRole::Button).with_label(label),
            Node {
                width: Val::Px(DATE_PICKER_NAV_DP),
                height: Val::Px(DATE_PICKER_NAV_DP),
                border_radius: BorderRadius::all(Val::Px(DATE_PICKER_NAV_DP / 2.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();
    let _ = spawn_date_icon(
        commands,
        button,
        theme,
        icon,
        glyph,
        SemanticToken::OnSurfaceVariant,
    );
    commands.entity(button).observe(on_date_mode_toggled);
    button
}

/// Spawns the dialog header block (md-inputs WP-10/DP3).
///
/// For modal modes this is the help text and the selected-date headline
/// (with the calendar/input toggle when the entry mode allows one,
/// WP-23-14/MAT-07), followed by the 52 dp month row. Docked pickers
/// spawn only the month row.
///
/// The month row mirrors Flutter's `_MonthPicker` sub-header: the title
/// sits at the start with an 8 dp inner padding and a year-toggle caret
/// (the title row is the year-grid button since WP-10). The two 48 dp
/// chevron buttons hug the trailing edge (`calendar_date_picker.dart`
/// `_subHeaderHeight`, `_monthNavButtonsWidth`).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the dialog header block (help/headline rows plus the month row)"
)]
pub(super) fn spawn_date_header(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
) -> Entity {
    // WP-31/THEME-03: header slots resolve from the effective picker
    // theme the builder threads through `theme`.
    let picker_theme = theme.date_picker_theme.clone().unwrap_or_default();
    let block = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    if let Some(token) = picker_theme.header_background_color {
        let scheme = theme.color_scheme();
        commands.entity(block).insert((
            BackgroundColor(scheme.color(token)),
            ThemeBackgroundColor::new(token),
        ));
    }

    if state.mode.is_modal() {
        let help_text = state
            .help_text
            .as_deref()
            .unwrap_or_else(|| md3_builtin_label(&theme.locale, Md3BuiltInLabel::SelectDate));
        let _ = spawn_picker_text(
            commands,
            block,
            theme,
            help_text,
            picker_theme
                .header_foreground_color
                .unwrap_or(SemanticToken::OnSurfaceVariant),
            picker_theme
                .header_help_style
                .unwrap_or(TypeScaleToken::LabelMedium),
        );
        let headline_row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..Node::default()
                },
                ChildOf(block),
            ))
            .id();
        let headline = spawn_picker_text(
            commands,
            headline_row,
            theme,
            date_headline(state),
            picker_theme
                .header_foreground_color
                .unwrap_or(SemanticToken::OnSurface),
            picker_theme
                .header_headline_style
                .unwrap_or(TypeScaleToken::HeadlineMedium),
        );
        commands.entity(headline).insert(Md3DateHeadline { picker });
        if state.has_input_toggle() {
            let _ = spawn_date_mode_toggle(commands, headline_row, theme, state, picker);
        }
    }

    let header = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(DATE_PICKER_HEADER_DP),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect {
                    left: Val::Px(16.0),
                    right: Val::Px(4.0),
                    ..UiRect::default()
                },
                ..Node::default()
            },
            ChildOf(block),
        ))
        .id();

    let title_row = commands
        .spawn((
            UiWidgetButton,
            Md3DateYearToggle { picker },
            PickingInteraction::default(),
            (TabIndex(0), Md3FocusRing::new()),
            Md3InteractionState::new(),
            Md3A11yMeta::new(Md3A11yRole::Button).with_label(format!(
                "{} {}",
                state.month_name(),
                state.visible_year
            )),
            Node {
                height: Val::Px(DATE_PICKER_HEADER_DP),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(8.0)),
                border_radius: BorderRadius::all(Val::Px(24.0)),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(header),
        ))
        .id();
    commands.entity(title_row).observe(on_date_year_toggled);
    let title = spawn_picker_text(
        commands,
        title_row,
        theme,
        format!("{} {}", state.month_name(), state.visible_year),
        picker_theme
            .sub_header_foreground_color
            .or(picker_theme.header_foreground_color)
            .unwrap_or(SemanticToken::OnSurface),
        TypeScaleToken::TitleMedium,
    );
    commands.entity(title).insert(Md3DateHeader { picker });
    let _ = spawn_date_icon(
        commands,
        title_row,
        theme,
        crate::core::assets::Md3IconId::ArrowDropDown,
        ARROW_DROP_DOWN_GLYPH,
        SemanticToken::OnSurfaceVariant,
    );

    let nav = commands
        .spawn((
            Node {
                height: Val::Px(DATE_PICKER_HEADER_DP),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..Node::default()
            },
            ChildOf(header),
        ))
        .id();
    let _ = spawn_date_month_button(commands, nav, theme, picker, false);
    let _ = spawn_date_month_button(commands, nav, theme, picker, true);

    // WP-31/THEME-03: the themed divider spawns only when set (the
    // previous layout carries none).
    if let Some(token) = picker_theme.divider_color {
        let scheme = theme.color_scheme();
        commands.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(1.0),
                flex_shrink: 0.0,
                ..Node::default()
            },
            BackgroundColor(scheme.color(token)),
            ThemeBackgroundColor::new(token),
            Pickable::IGNORE,
            ChildOf(block),
        ));
    }

    block
}

/// Spawns one year-grid button: a 52 dp tall cell in a three-column
/// row; the visible year paints in `primary`, others `onSurface`.
fn spawn_date_year_button(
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
fn spawn_date_year_placeholder(commands: &mut Commands, parent: Entity) {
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
fn spawn_date_years(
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

/// Spawns one input-presentation text field of a date picker.
///
/// Start/single fields carry the start date; range end fields
/// (`is_end`) carry the range end (empty while incomplete). Both
/// commit through [`on_date_input_submitted`].
fn spawn_date_input_field(
    commands: &mut Commands,
    container: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
    is_end: bool,
) {
    let (label, value) = if is_end {
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::EndDate),
            state.selection.end().map_or_else(String::new, |end| {
                format!("{:04}-{:02}-{:02}", end.year, end.month, end.day)
            }),
        )
    } else if matches!(state.selection, Md3DatePickerSelection::Range(_, _)) {
        let start = state.selection.start();
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::StartDate),
            format!("{:04}-{:02}-{:02}", start.year, start.month, start.day),
        )
    } else {
        let start = state.selection.start();
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::Date),
            format!("{:04}-{:02}-{:02}", start.year, start.month, start.day),
        )
    };
    let mut field_entity = None;
    commands.entity(container).with_children(|child| {
        field_entity = Some(
            Md3TextField::new(label)
                .value(value)
                .placeholder("YYYY-MM-DD")
                .spawn(child, theme),
        );
    });
    if let Some(field) = field_entity {
        commands
            .entity(field)
            .insert(Md3DateInputField {
                picker,
                invalid: false,
                is_end,
            })
            .observe(on_date_input_submitted);
    }
}

/// Spawns the content subtree of a date picker into its content
/// container (md-inputs WP-10/DP3).
///
/// This is the input field(s) for the input presentation, the year grid
/// while `show_years`, else the calendar (weekday row + six-week day
/// grid with its `Md3DateGrid` record).
///
/// Used both by the builder's initial spawn and by the visuals sync's
/// presentation rebuild, so the two paths cannot drift.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive content spawn: input fields, year grid, and calendar branches"
)]
pub(super) fn spawn_date_content(
    commands: &mut Commands,
    container: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
) {
    if state.input_active() {
        spawn_date_input_field(commands, container, theme, state, picker, false);
        if matches!(state.selection, Md3DatePickerSelection::Range(_, _)) {
            spawn_date_input_field(commands, container, theme, state, picker, true);
        }
        return;
    }
    if state.show_years {
        spawn_date_years(commands, container, theme, state, picker);
        return;
    }
    let scheme = theme.color_scheme();
    let row_dp = date_grid_row_dp(state.dialog_orientation);
    let calendar = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::horizontal(Val::Px(date_grid_pad_dp(state.dialog_orientation))),
                ..Node::default()
            },
            ChildOf(container),
        ))
        .id();

    // Weekday header: one localized narrow column per day of
    // `calendar_grid()`, ordered from the first weekday of the locale.
    // WP-13/X3: under RTL the columns mirror (visual order reversed).
    let rtl = theme.direction.is_rtl();
    let weekday_row = spawn_picker_row(commands, calendar, 0.0);
    let mut weekday_label_entities: Vec<Entity> = Vec::new();
    // WP-31/THEME-03: themed weekday roles.
    let picker_theme = theme.date_picker_theme.clone().unwrap_or_default();
    for label in state.weekday_labels_visual(rtl) {
        let cell = spawn_date_cell(commands, weekday_row, row_dp);
        weekday_label_entities.push(spawn_picker_text(
            commands,
            cell,
            theme,
            label,
            picker_theme
                .weekday_foreground_color
                .unwrap_or(SemanticToken::OnSurfaceVariant),
            picker_theme
                .weekday_style
                .unwrap_or(TypeScaleToken::BodySmall),
        ));
    }

    // Six week rows of seven cells. In-month days become headless-safe
    // buttons; adjacent-month cells stay blank like Flutter's calendar.
    let day_grid = commands
        .spawn((
            Md3DateGrid {
                picker,
                year: state.visible_year,
                month: state.visible_month,
                cells: Vec::new(),
                bands: Vec::new(),
                weekday_labels: Vec::new(),
            },
            Md3DatePageSlide {
                from_offset_dp: 0.0,
                elapsed: 0.0,
                active: false,
            },
            UiTransform::default(),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            },
            ChildOf(calendar),
        ))
        .id();
    let grid = state.calendar_grid();
    let mut grid_cells: Vec<Entity> = Vec::new();
    let mut grid_bands: Vec<Entity> = Vec::new();
    for week in grid.chunks(7) {
        let week_row = spawn_picker_row(commands, day_grid, 0.0);
        // WP-13/X3: RTL mirrors each week's columns.
        let cells_in_row: Vec<&Option<Md3Date>> = if rtl {
            week.iter().rev().collect()
        } else {
            week.iter().collect()
        };
        for cell in cells_in_row {
            let slot = spawn_date_cell(commands, week_row, row_dp);
            if let Some(date) = cell {
                commands.entity(slot).insert(Md3DateBandCell {
                    picker,
                    date: *date,
                });
                if state.is_in_range(*date) {
                    let range_token = picker_theme.range_background();
                    commands.entity(slot).insert((
                        BackgroundColor(scheme.color(range_token)),
                        ThemeBackgroundColor::new(range_token),
                    ));
                }
                grid_bands.push(slot);
                let day_entity = spawn_date_day(commands, slot, theme, state, picker, *date);
                grid_cells.push(day_entity);
            } else {
                spawn_date_blank(commands, slot, row_dp);
            }
        }
    }
    commands.entity(day_grid).insert(Md3DateGrid {
        picker,
        year: state.visible_year,
        month: state.visible_month,
        cells: grid_cells,
        bands: grid_bands,
        weekday_labels: weekday_label_entities,
    });
}
