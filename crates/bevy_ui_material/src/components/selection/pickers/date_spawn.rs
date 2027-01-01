//! Spawning the date-picker calendar surface.

use super::common::{
    ARROW_DROP_DOWN_GLYPH, CHEVRON_LEFT_GLYPH, CHEVRON_RIGHT_GLYPH, DATE_PICKER_CELL_DP,
    DATE_PICKER_COLUMN_PERCENT, DATE_PICKER_HEADER_DP, DATE_PICKER_ICON_DP, DATE_PICKER_NAV_DP,
    Md3DatePageSlide, date_grid_pad_dp, date_grid_row_dp, spawn_picker_row, spawn_picker_text,
};
use super::date_actions::{
    on_date_day_activated, on_date_input_submitted, on_date_mode_toggled, on_date_month_step,
    on_date_year_toggled,
};
use super::date_state::{
    Md3DatePickerSelection, Md3DatePickerState, date_headline, date_key, date_semantics_label,
    is_selected_date,
};
use super::date_visuals::{
    Md3DateBandCell, Md3DateDayCell, Md3DateGrid, Md3DateHeader, Md3DateHeadline,
    Md3DateInputAutoSelect, Md3DateInputField, Md3DateModeToggle, Md3DateMonthRow,
    Md3DateMonthStep, Md3DateYearToggle,
};
use super::date_year_spawn::spawn_date_years;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::components::text_inputs::{Md3TextField, Md3TextFieldState, Md3TextFieldVariant};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Md3Date;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::{Md3DatePickerDayKind, Md3DatePickerThemeData};
use crate::foundations::state_layer::srgb_matched_color;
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
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val,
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
                // Flutter's grid tiles clip their children to the
                // tile rect, so squashed rows cut the glyphs
                // instead of overflowing into the next row.
                overflow: bevy::ui::Overflow::clip(),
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
    cell_dp: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    // WP-31/THEME-03: themed day roles (the builder passes the
    // effective merged theme, so builder and resource slots both land).
    let picker_theme = theme.date_picker_theme.clone().unwrap_or_default();
    let enabled = state.is_date_enabled(date);
    // Bounds-first paint (WP-9/DP2): a selected day outside the
    // constraints paints disabled, never selected.
    let selected = enabled && is_selected_date(state, date);
    // Flutter outlines today's circle: in `primary` normally, and
    // in `onPrimary` inside the filled circle when today is the
    // selected day (measured 1dp ring at the circle edge in the
    // reference render).
    let today_date = state
        .today
        .is_some_and(|today| date_key(today) == date_key(date));
    let today = enabled && today_date;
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
    let today_ring_token = if selected {
        SemanticToken::OnPrimary
    } else {
        today_border_token
    };

    let mut meta =
        Md3A11yMeta::new(Md3A11yRole::Button).with_label(date_semantics_label(state, date));
    if !enabled {
        meta = meta.with_disabled();
    }

    let mut day = commands.spawn((
        bevy_ui_foundation::TapSlopGuard,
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
            width: Val::Px(cell_dp),
            height: Val::Px(cell_dp),
            min_width: Val::Px(cell_dp),
            min_height: Val::Px(cell_dp),
            border: if today {
                UiRect::all(Val::Px(today_border_width))
            } else {
                UiRect::ZERO
            },
            border_radius: BorderRadius::all(Val::Px(cell_dp / 2.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..Node::default()
        },
        BackgroundColor(background_token.map_or(Color::NONE, |token| scheme.color(token))),
        BorderColor::all(if today {
            scheme.color(today_ring_token)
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
        day.insert(ThemeBorderColor::new(today_ring_token));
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
        // Flutter's M3 `dayStyle` default is `bodyLarge`
        // (`date_picker_theme.dart` `_DatePickerDefaultsM3`).
        picker_theme.day_style.unwrap_or(TypeScaleToken::BodyLarge),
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

/// Returns Flutter's default sub-header foreground colour
/// (`onSurface` at 60 %, `date_picker_theme.dart` M3 defaults),
/// sRGB-matched over the picker surface fill.
fn subheader_blend_color(theme: &Md3Theme, picker_theme: &Md3DatePickerThemeData) -> Color {
    let scheme = theme.color_scheme();
    let backdrop = scheme.color(
        picker_theme
            .background_color
            .unwrap_or(SemanticToken::SurfaceContainerHigh),
    );
    srgb_matched_color(scheme.on_surface, backdrop, 0.60)
}

/// Repaints `entity`'s text with an explicit colour, dropping the
/// theme-token binding (the disabled-colour precedent).
fn patch_text_color(commands: &mut Commands, entity: Entity, color: Color) {
    commands
        .entity(entity)
        .remove::<ThemeTextColor>()
        .insert(TextColor(color));
}

/// Spawns one 48 dp header icon button that pages the calendar by a month.
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive spawn inputs: parent/theme/owner/direction plus the sub-header colour override"
)]
pub(super) fn spawn_date_month_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    picker: Entity,
    forward: bool,
    icon_color: Option<Color>,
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
            bevy_ui_foundation::TapSlopGuard,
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
    let glyph_entity = spawn_date_icon(
        commands,
        button,
        theme,
        icon,
        glyph,
        SemanticToken::OnSurfaceVariant,
    );
    if let Some(color) = icon_color {
        patch_text_color(commands, glyph_entity, color);
    }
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
            bevy_ui_foundation::TapSlopGuard,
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

    // Flutter's portrait dialog header (`_DatePickerHeader`,
    // `date_picker.dart:892,984-1005`): a 120 dp box padded start 24 /
    // end 12 / bottom 12 holding the help text 16 dp from the top, a
    // flexible gap, and the headline row (title + entry-mode toggle).
    // The legacy column (landscape modal spawns) keeps its rows.
    let portrait_header = state.mode.is_modal() && !state.dialog_orientation.is_landscape();
    if state.mode.is_modal() {
        let help_text = state
            .help_text
            .as_deref()
            .unwrap_or_else(|| md3_builtin_label(&theme.locale, Md3BuiltInLabel::SelectDate));
        let help_style = picker_theme
            .header_help_style
            .unwrap_or(TypeScaleToken::LabelLarge);
        let headline_style = picker_theme.header_headline_style.unwrap_or(
            if matches!(state.selection, Md3DatePickerSelection::Range(..)) {
                TypeScaleToken::HeadlineSmall
            } else {
                TypeScaleToken::HeadlineLarge
            },
        );
        let foreground = picker_theme.header_foreground_color;
        let (help_parent, headline_parent) = if portrait_header {
            let header_box = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(120.0),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        padding: UiRect {
                            left: Val::Px(24.0),
                            right: Val::Px(12.0),
                            bottom: Val::Px(12.0),
                            ..UiRect::default()
                        },
                        ..Node::default()
                    },
                    ChildOf(block),
                ))
                .id();
            commands.spawn((
                Node {
                    width: Val::Px(0.0),
                    height: Val::Px(16.0),
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                ChildOf(header_box),
            ));
            let help = spawn_picker_text(
                commands,
                header_box,
                theme,
                help_text,
                foreground.unwrap_or(SemanticToken::OnSurfaceVariant),
                help_style,
            );
            commands
                .entity(help)
                .insert(TextLayout::justify(Justify::Left));
            commands.spawn((
                Node {
                    width: Val::Px(0.0),
                    height: Val::Px(0.0),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..Node::default()
                },
                ChildOf(header_box),
            ));
            let row = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..Node::default()
                    },
                    ChildOf(header_box),
                ))
                .id();
            (header_box, row)
        } else {
            let _ = spawn_picker_text(
                commands,
                block,
                theme,
                help_text,
                foreground.unwrap_or(SemanticToken::OnSurfaceVariant),
                help_style,
            );
            let row = commands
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
            (block, row)
        };
        let headline = spawn_picker_text(
            commands,
            headline_parent,
            theme,
            date_headline(state),
            // Flutter's M3 header foreground is `onSurfaceVariant`
            // for both the help text and the headline
            // (`date_picker_theme.dart` defaults).
            foreground.unwrap_or(SemanticToken::OnSurfaceVariant),
            headline_style,
        );
        if portrait_header {
            commands
                .entity(headline)
                .insert(TextLayout::justify(Justify::Left));
        }
        commands.entity(headline).insert(Md3DateHeadline { picker });
        let _ = help_parent;
        if state.has_input_toggle() {
            let _ = spawn_date_mode_toggle(commands, headline_parent, theme, state, picker);
        }
    }

    let header = commands
        .spawn((
            Md3DateMonthRow { picker },
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(DATE_PICKER_HEADER_DP),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                // Hidden in the input presentation (the sync keeps
                // this in step on toggles).
                display: if state.input_active() {
                    bevy::ui::Display::None
                } else {
                    bevy::ui::Display::Flex
                },
                padding: UiRect {
                    // The portrait dialog's month row sits on the grid's
                    // 12 dp padding; legacy surfaces keep 16 dp.
                    left: Val::Px(if portrait_header { 12.0 } else { 16.0 }),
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
            bevy_ui_foundation::TapSlopGuard,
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
    // Flutter's month title is the `titleSmall` toggle-button style in
    // the sub-header foreground (`onSurface` at 60 % by default).
    let subheader_override = picker_theme
        .sub_header_foreground_color
        .is_none()
        .then(|| subheader_blend_color(theme, &picker_theme));
    let title = spawn_picker_text(
        commands,
        title_row,
        theme,
        format!("{} {}", state.month_name(), state.visible_year),
        picker_theme
            .sub_header_foreground_color
            .unwrap_or(SemanticToken::OnSurface),
        TypeScaleToken::TitleSmall,
    );
    if let Some(color) = subheader_override {
        patch_text_color(commands, title, color);
    }
    commands.entity(title).insert(Md3DateHeader { picker });
    let caret = spawn_date_icon(
        commands,
        title_row,
        theme,
        crate::core::assets::Md3IconId::ArrowDropDown,
        ARROW_DROP_DOWN_GLYPH,
        SemanticToken::OnSurfaceVariant,
    );
    if let Some(color) = subheader_override {
        patch_text_color(commands, caret, color);
    }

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
    let _ = spawn_date_month_button(commands, nav, theme, picker, false, subheader_override);
    let _ = spawn_date_month_button(commands, nav, theme, picker, true, subheader_override);

    if portrait_header {
        // Flutter's portrait dialog puts a 1 dp divider under the
        // 120 dp header (`Divider(height: 0)`, `date_picker.dart:793`):
        // the line sits on the header's bottom edge without taking
        // layout space, so it spawns absolutely over the seam.
        let scheme = theme.color_scheme();
        let token = picker_theme
            .divider_color
            .unwrap_or(SemanticToken::OutlineVariant);
        commands.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(1.0),
                position_type: PositionType::Absolute,
                top: Val::Px(119.0),
                ..Node::default()
            },
            BackgroundColor(scheme.color(token)),
            ThemeBackgroundColor::new(token),
            Pickable::IGNORE,
            ChildOf(block),
        ));
    } else if let Some(token) = picker_theme.divider_color {
        // WP-31/THEME-03: the themed divider spawns only when set (the
        // previous layout carries none).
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

/// Formats `date` in the locale's compact form (the text Flutter's
/// `InputDatePickerFormField` shows), falling back to ISO for dates
/// the civil calendar cannot represent.
/// Formats `date` the way Flutter's `formatCompactDate` does: the
/// locale's compact numeric order with zero-padded month/day and a
/// four-digit year (`05/22/2024` in `en_US`), expanding the
/// foundation's short ICU form (`5/22/24`). Separators and field
/// order come from the locale's compact pattern.
pub(super) fn compact_date_text(
    date: Md3Date,
    locale: &bevy_ui_foundation::date::Locale,
) -> String {
    let Some(civil) = date.to_civil_jiff() else {
        return format!("{:04}-{:02}-{:02}", date.year, date.month, date.day);
    };
    let compact = bevy_ui_foundation::date::format_date_compact(civil, locale);
    pad_compact_runs(&compact, date, locale)
}

/// Zero-pads the numeric runs of a compact date string to Flutter's
/// `formatCompactDate` widths (month/day two digits, year four),
/// keeping the locale's separators and field order.
fn pad_compact_runs(
    compact: &str,
    date: Md3Date,
    locale: &bevy_ui_foundation::date::Locale,
) -> String {
    let bytes = compact.as_bytes();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_digit() {
            let start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            runs.push((start, index));
        } else {
            index += 1;
        }
    }
    if runs.len() != 3 {
        return compact.to_owned();
    }
    let year_first = matches!(locale.language(), "ja" | "zh" | "ko" | "hu");
    let day_first = super::date_state::numeric_date_is_day_first(locale);
    let month = format!("{:02}", date.month);
    let day = format!("{:02}", date.day);
    let year = format!("{:04}", date.year);
    let fields: [&str; 3] = if year_first {
        if day_first {
            [&year, &day, &month]
        } else {
            [&year, &month, &day]
        }
    } else if day_first {
        [&day, &month, &year]
    } else {
        [&month, &day, &year]
    };
    let mut padded = String::with_capacity(compact.len() + 4);
    let mut cursor = 0;
    for ((start, end), field) in runs.iter().zip(fields.iter()) {
        padded.push_str(&compact[cursor..*start]);
        padded.push_str(field);
        cursor = *end;
    }
    padded.push_str(&compact[cursor..]);
    padded
}

/// Spawns one input-presentation text field of a date picker.
///
/// Mirrors Flutter's `InputDatePickerFormField` in the dialog input
/// presentation: an outlined field labelled from the locale's date
/// input label, carrying the compact formatted date, autofocused
/// with its text selected (`date_picker.dart` input form). Start/
/// single fields carry the start date; range end fields (`is_end`)
/// carry the range end (empty while incomplete). Both commit
/// through [`on_date_input_submitted`].
fn spawn_date_input_field(
    commands: &mut Commands,
    container: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    picker: Entity,
    is_end: bool,
) {
    let (label, date) = if is_end {
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::EndDate),
            state.selection.end(),
        )
    } else if matches!(state.selection, Md3DatePickerSelection::Range(_, _)) {
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::StartDate),
            Some(state.selection.start()),
        )
    } else {
        (
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::EnterDate),
            Some(state.selection.start()),
        )
    };
    let value = date.map_or_else(String::new, |day| compact_date_text(day, &theme.locale));
    let placeholder = compact_date_text(
        date.unwrap_or_else(|| state.selection.start()),
        &theme.locale,
    );
    let mut field_entity = None;
    commands.entity(container).with_children(|child| {
        field_entity = Some(
            Md3TextField::new(label)
                .variant(Md3TextFieldVariant::Outlined)
                .value(value)
                .placeholder(placeholder)
                .autofocus(!is_end)
                .select_all_on_focus(!is_end)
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
        if !is_end {
            // The sync keeps re-asserting the opening selection
            // until one survives a frame (see Md3DateInputAutoSelect).
            commands
                .entity(field)
                .insert(Md3DateInputAutoSelect { picker });
        }
        // Flutter's autofocused input field opens with its text
        // selected; mirror that once the spawn lands.
        commands.queue(move |world: &mut bevy::ecs::world::World| {
            if let Some(mut field_state) = world.get_mut::<Md3TextFieldState>(field) {
                field_state.select_all();
                field_state.selection_toolbar_override = Some(false);
            }
        });
    }
}

/// Spawns one weekday header row (seven localized narrow columns)
/// under `parent` and returns the row plus its label entities.
/// Shared by the calendar spawn and the month-slide outgoing page.
pub(super) fn spawn_weekday_row(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: &Md3DatePickerState,
    rtl: bool,
    row_dp: f32,
    page_padded: bool,
) -> (Entity, Vec<Entity>) {
    let weekday_row = spawn_picker_row(commands, parent, 0.0);
    commands.entity(weekday_row).insert(UiTransform::default());
    // The weekday row rides inside the month page, which carries
    // the page's 12dp (portrait) horizontal padding. Rows spawned
    // directly into the clip viewport inset themselves; rows
    // spawned into the outgoing overlay inherit the overlay's
    // page padding instead.
    if page_padded {
        let page_pad_dp = date_grid_pad_dp(state.dialog_orientation);
        commands.queue(move |world: &mut bevy::ecs::world::World| {
            if let Some(mut node) = world.get_mut::<Node>(weekday_row) {
                node.padding = UiRect::horizontal(Val::Px(page_pad_dp));
            }
        });
    }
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
            // Flutter's M3 `weekdayStyle` default is `bodyLarge` in
            // `onSurface` (`date_picker_theme.dart`).
            picker_theme
                .weekday_foreground_color
                .unwrap_or(SemanticToken::OnSurface),
            picker_theme
                .weekday_style
                .unwrap_or(TypeScaleToken::BodyLarge),
        ));
    }
    (weekday_row, weekday_label_entities)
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
        // Flutter's portrait input form (`_inputFormPortraitHeight` =
        // 98 dp, `date_picker.dart:52,662-668`) centres the outlined
        // field in a 98 dp band padded 24 dp horizontally.
        let portrait_single = state.mode.is_modal()
            && !state.dialog_orientation.is_landscape()
            && matches!(state.selection, Md3DatePickerSelection::Single(_));
        let fields: &[bool] = if matches!(state.selection, Md3DatePickerSelection::Range(..)) {
            &[false, true]
        } else {
            &[false]
        };
        for &is_end in fields {
            if portrait_single {
                let wrapper = commands
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect {
                                left: Val::Px(24.0),
                                right: Val::Px(24.0),
                                top: Val::Px(21.0),
                                bottom: Val::Px(21.0),
                            },
                            ..Node::default()
                        },
                        ChildOf(container),
                    ))
                    .id();
                spawn_date_input_field(commands, wrapper, theme, state, picker, is_end);
            } else {
                spawn_date_input_field(commands, container, theme, state, picker, is_end);
            }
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
                ..Node::default()
            },
            ChildOf(container),
        ))
        .id();

    // The weekday row and day grid slide together during a month
    // page change: Flutter's `PageView` viewport spans the whole
    // dialog surface and clips at the surface edges, while each
    // page carries its own 12dp horizontal padding
    // (`_monthPickerHorizontalPaddingPortraitM3`,
    // `calendar_date_picker.dart`). The pages below therefore pad
    // the weekday row and the day grid themselves; the clip area
    // is the full surface width.
    let clip_area = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                overflow: bevy::ui::Overflow::clip(),
                ..Node::default()
            },
            ChildOf(calendar),
        ))
        .id();

    // Weekday header: one localized narrow column per day of
    // `calendar_grid()`, ordered from the first weekday of the locale.
    // WP-13/X3: under RTL the columns mirror (visual order reversed).
    let rtl = theme.direction.is_rtl();
    let (weekday_row, weekday_label_entities) =
        spawn_weekday_row(commands, clip_area, theme, state, rtl, row_dp, true);
    // WP-31/THEME-03: themed range band role for the day slots below.
    let picker_theme = theme.date_picker_theme.clone().unwrap_or_default();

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
                weekday_row: Some(weekday_row),
                outgoing_page: None,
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
                // The page's own horizontal padding: the viewport
                // is the full surface width, the page content sits
                // 12dp (portrait) inside it.
                padding: UiRect::horizontal(Val::Px(date_grid_pad_dp(state.dialog_orientation))),
                ..Node::default()
            },
            ChildOf(clip_area),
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
                let day_entity = spawn_date_day(
                    commands,
                    slot,
                    theme,
                    state,
                    picker,
                    *date,
                    super::common::date_day_cell_dp(row_dp),
                );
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
        weekday_row: Some(weekday_row),
        outgoing_page: None,
    });
}
