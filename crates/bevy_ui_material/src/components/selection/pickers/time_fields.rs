//! Spawning time-picker input fields and period controls.

use super::common::{
    TIME_DIALOG_HEADER_WIDTH_DP, TIME_DIALOG_PERIOD_HEIGHT_DP, TIME_DIALOG_PERIOD_ROW_DP,
    picker_disabled_container, picker_disabled_content, spawn_picker_text,
};
use super::time_handlers::{
    on_time_input_clicked, on_time_input_submitted, on_time_period_activated,
    on_time_period_segment_activated,
};
use super::time_state::{Md3TimePickerField, Md3TimePickerOrientation, Md3TimePickerState};
use super::time_visuals::{
    Md3PeriodBadge, Md3PeriodButton, Md3PeriodSegment, Md3TimeFieldValue, Md3TimeInputField,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::components::text_inputs::{
    Md3NativeTextInput, Md3TextFieldState, digits_only, native_editable_text,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Color, TextColor};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, FlexDirection, InteractionDisabled,
    JustifyContent, Node, UiRect, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;

/// Spawns one structured, editable `HH` or `MM` input box with its
/// small field label underneath (WP-11/TP4).
///
/// The box carries a real [`Md3TextFieldState`] (two-grapheme limit,
/// digits-only formatter) whose value mirrors into a native `TextInput`
/// buffer, so digits can be typed headlessly and through the native
/// pipeline alike. `Enter` (submit) commits the digits through
/// `on_time_input_submitted`: a valid value updates the picker state, an
/// invalid one latches the field's error state (see [`Md3TimeInputField`])
/// without touching the picker. Clicking the box focuses the text and
/// selects its digits so typing replaces them. Tiles are 96 dp wide in
/// 12-hour mode and 114 dp in 24-hour mode, 80 dp tall (WP-11/TP4); the
/// returned entity is the box (the wrapper column carries the label).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of one structured time input box (tile, editable state, digit text, field label)"
)]
pub(super) fn spawn_time_field(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    picker: Entity,
    value: u8,
    label: &str,
    field_kind: Md3TimePickerField,
    disabled: bool,
    use_24h: bool,
) -> Entity {
    let scheme = theme.color_scheme();
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::TextInput).with_label(label);
    if disabled {
        a11y = a11y.with_disabled();
    }
    // WP-31/THEME-03: themed input tile roles.
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let input_token = picker_theme
        .input_background_color
        .unwrap_or(SemanticToken::SurfaceContainerHighest);
    let field_background = if disabled {
        picker_disabled_container(&scheme)
    } else {
        scheme.color(input_token)
    };
    let wrapper = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let mut field = commands.spawn((
        a11y,
        Node {
            width: Val::Px(if use_24h { 114.0 } else { 96.0 }),
            height: Val::Px(80.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..Node::default()
        },
        BackgroundColor(field_background),
        BorderColor::all(Color::NONE),
        ChildOf(wrapper),
    ));
    if disabled {
        field.insert((InteractionDisabled, Md3Disabled));
    } else {
        field.insert(ThemeBackgroundColor::new(input_token));
    }
    let field = field.id();
    let formatted = format!("{value:02}");
    let text = spawn_picker_text(
        commands,
        field,
        theme,
        formatted.clone(),
        picker_theme
            .input_text_color
            .unwrap_or(SemanticToken::OnSurface),
        TypeScaleToken::DisplaySmall,
    );
    if disabled {
        // `time_picker.dart` dims the input digits to 38 % `onSurface`.
        commands
            .entity(text)
            .remove::<ThemeTextColor>()
            .insert(TextColor(picker_disabled_content(&scheme)));
    }
    commands.entity(text).insert(Md3TimeFieldValue {
        picker,
        field: field_kind,
        dial: false,
    });
    // The editable state lives on the box (the native mirror's owner), so
    // the shared text-input keyboard and native sync systems drive it; the
    // text child carries the native `TextInput` buffer.
    let mut text_state = Md3TextFieldState::with_value(formatted.clone());
    text_state.max_chars = Some(2);
    text_state.read_only = disabled;
    text_state.formatters = vec![digits_only];
    commands.entity(field).insert((
        text_state,
        Md3TimeInputField {
            picker,
            field: field_kind,
            invalid: false,
        },
    ));
    let mut editable_entity = commands.entity(text);
    editable_entity.insert((
        Md3NativeTextInput::new(field, formatted.clone()),
        bevy::ui_widgets::TextInput,
        native_editable_text(&formatted, Some(2), false),
    ));
    if disabled {
        editable_entity.insert(bevy::text::TextReadWriteMode::ReadOnly);
    } else {
        editable_entity.insert(TabIndex(0));
        commands.entity(field).observe(on_time_input_submitted);
        commands.entity(field).observe(on_time_input_clicked);
    }
    // Small field label under the tile (WP-11/TP4).
    let _ = spawn_picker_text(
        commands,
        wrapper,
        theme,
        label,
        SemanticToken::OnSurfaceVariant,
        TypeScaleToken::LabelSmall,
    );
    field
}

/// Spawns a clickable `AM`/`PM` badge for 12-hour presentations.
///
/// Flutter's `_DialDayPeriodControl`/`_TimePickerInput` period selector flips
/// the day period when tapped (`time_picker.dart:600-700`), so the badge is a
/// real button rather than static text.
pub(super) fn spawn_period_badge(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
    height_dp: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    let period = if state.is_pm() { "PM" } else { "AM" };
    // WP-31/THEME-03: themed period badge roles + radius.
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let badge_token = picker_theme
        .day_period_background_color
        .unwrap_or(SemanticToken::Primary);
    let badge_radius = picker_theme.day_period_shape.map_or(8.0, |shape| {
        let radius = shape.top_left;
        if radius.is_finite() && radius >= 0.0 {
            radius
        } else {
            8.0
        }
    });
    let background = if state.disabled {
        picker_disabled_container(&scheme)
    } else {
        scheme.color(badge_token)
    };
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(period);
    if state.disabled {
        a11y = a11y.with_disabled();
    }
    let mut badge = commands.spawn((
        UiWidgetButton,
        Md3PeriodButton { picker },
        PickingInteraction::default(),
        Md3FocusRing::new(),
        Md3InteractionState {
            disabled: state.disabled,
            ..Md3InteractionState::new()
        },
        a11y,
        Node {
            // WP-11/TP4: vertical day-period segment, 52 dp wide and
            // `height_dp` tall (80 dial / 72 input).
            width: Val::Px(52.0),
            height: Val::Px(height_dp),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(badge_radius)),
            ..Node::default()
        },
        BackgroundColor(background),
        ChildOf(parent),
    ));
    if state.disabled {
        badge.insert((InteractionDisabled, Md3Disabled));
    } else {
        badge.insert((TabIndex(0), ThemeBackgroundColor::new(badge_token)));
    }
    let badge = badge.id();
    if !state.disabled {
        commands.entity(badge).observe(on_time_period_activated);
    }
    let text = spawn_picker_text(
        commands,
        badge,
        theme,
        period,
        picker_theme
            .period_badge_text_color
            .unwrap_or(SemanticToken::OnPrimary),
        TypeScaleToken::LabelLarge,
    );
    if state.disabled {
        commands
            .entity(text)
            .remove::<ThemeTextColor>()
            .insert(TextColor(picker_disabled_content(&scheme)));
    }
    commands.entity(text).insert(Md3PeriodBadge {
        picker,
        segment_pm: None,
    });
    badge
}

/// Spawns one half of the landscape `AM`/`PM` segmented control.
///
/// Each half is 108 dp wide and 38 dp tall (`dayPeriodLandscapeSize`
/// 216x38 split in two, `time_picker.dart:3682,702-746`); the selected half
/// paints `tertiaryContainer`, the other stays transparent on the dialog
/// surface inside an `outline` border with 8 dp outer corners
/// (`time_picker.dart:3692-3700`).
pub(super) fn spawn_dial_period_segment(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
    pm: bool,
) -> Entity {
    let scheme = theme.color_scheme();
    let selected = state.is_pm() == pm;
    // WP-31/THEME-03: themed period segment roles.
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let segment_token = picker_theme.selected_day_period_background();
    let label = if pm { "PM" } else { "AM" };
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(label);
    if selected {
        a11y = a11y.with_selected();
    }
    if state.disabled {
        a11y = a11y.with_disabled();
    }
    // AM rounds its left corners, PM its right corners
    // (`time_picker.dart:711-724`).
    let border_radius = if pm {
        BorderRadius::px(0.0, 8.0, 8.0, 0.0)
    } else {
        BorderRadius::px(8.0, 0.0, 0.0, 8.0)
    };
    let mut segment = commands.spawn((
        UiWidgetButton,
        Md3PeriodButton { picker },
        Md3PeriodSegment { picker, pm },
        PickingInteraction::default(),
        Md3FocusRing::new(),
        Md3InteractionState {
            disabled: state.disabled,
            selected,
            ..Md3InteractionState::new()
        },
        a11y,
        Node {
            width: Val::Px(TIME_DIALOG_HEADER_WIDTH_DP / 2.0),
            height: Val::Px(TIME_DIALOG_PERIOD_HEIGHT_DP),
            padding: UiRect::ZERO,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius,
            ..Node::default()
        },
        BackgroundColor(if selected && !state.disabled {
            scheme.color(segment_token)
        } else {
            Color::NONE
        }),
        BorderColor::all(scheme.color(SemanticToken::Outline)),
        ChildOf(parent),
    ));
    if selected && !state.disabled {
        segment.insert(ThemeBackgroundColor::new(segment_token));
    }
    if state.disabled {
        segment.insert((InteractionDisabled, Md3Disabled));
    } else {
        segment.insert(TabIndex(0));
    }
    let segment = segment.id();
    if !state.disabled {
        commands
            .entity(segment)
            .observe(on_time_period_segment_activated);
    }
    let text_token = if selected {
        picker_theme
            .selected_day_period_text_color
            .unwrap_or(SemanticToken::OnTertiaryContainer)
    } else {
        picker_theme
            .day_period_text_color
            .unwrap_or(SemanticToken::OnSurfaceVariant)
    };
    let text = spawn_picker_text(
        commands,
        segment,
        theme,
        label,
        text_token,
        TypeScaleToken::TitleMedium,
    );
    commands.entity(text).insert(Md3PeriodBadge {
        picker,
        segment_pm: Some(pm),
    });
    segment
}

/// Spawns the landscape `AM`/`PM` segmented row.
///
/// The row is padded to the 48 dp minimum interactive dimension with the
/// 38 dp buttons centred inside (`time_picker.dart:714-746`).
pub(super) fn spawn_dial_period_segmented(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
) -> Entity {
    let row = commands
        .spawn((
            Node {
                width: Val::Px(TIME_DIALOG_HEADER_WIDTH_DP),
                height: Val::Px(TIME_DIALOG_PERIOD_ROW_DP),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let _ = spawn_dial_period_segment(commands, row, theme, state, picker, false);
    let _ = spawn_dial_period_segment(commands, row, theme, state, picker, true);
    row
}

/// Spawns the structured `HH`/`MM` body used by input and scroll modes.
pub(super) fn spawn_time_input(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
) -> Entity {
    // WP-11/TP4: the row mirrors under RTL (period segment trails).
    let rtl = theme.direction.is_rtl();
    let flex_direction = match state.orientation {
        Md3TimePickerOrientation::Horizontal if rtl => FlexDirection::RowReverse,
        Md3TimePickerOrientation::Horizontal => FlexDirection::Row,
        Md3TimePickerOrientation::Vertical => FlexDirection::Column,
    };
    let body = commands
        .spawn((
            Node {
                flex_direction,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(8.0),
                column_gap: Val::Px(8.0),
                margin: UiRect::top(Val::Px(12.0)),
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let hour_value = if state.use_24h {
        state.hour
    } else {
        state.display_hour()
    };
    spawn_time_field(
        commands,
        body,
        theme,
        picker,
        hour_value,
        md3_builtin_label(&theme.locale, Md3BuiltInLabel::Hour),
        Md3TimePickerField::Hour,
        state.disabled,
        state.use_24h,
    );
    let separator = spawn_picker_text(
        commands,
        body,
        theme,
        ":",
        // WP-31/THEME-03: themed separator (this site's default is
        // `onSurfaceVariant`, kept when unset).
        theme
            .time_picker_theme
            .clone()
            .unwrap_or_default()
            .time_selector_separator_color
            .unwrap_or(SemanticToken::OnSurfaceVariant),
        TypeScaleToken::HeadlineLarge,
    );
    if state.disabled {
        commands
            .entity(separator)
            .remove::<ThemeTextColor>()
            .insert(TextColor(picker_disabled_content(&theme.color_scheme())));
    }
    spawn_time_field(
        commands,
        body,
        theme,
        picker,
        state.minute,
        md3_builtin_label(&theme.locale, Md3BuiltInLabel::Minute),
        Md3TimePickerField::Minute,
        state.disabled,
        state.use_24h,
    );
    if !state.use_24h {
        spawn_period_badge(commands, body, theme, state, picker, 72.0);
    }
    body
}
