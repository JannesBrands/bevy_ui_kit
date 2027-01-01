//! Spawning time-picker input fields and period controls.

use super::common::{
    TIME_DIALOG_HEADER_WIDTH_DP, TIME_DIALOG_PERIOD_HEIGHT_DP, TIME_DIALOG_PERIOD_ROW_DP,
    period_segment_colors, picker_disabled_container, picker_disabled_content, spawn_picker_text,
};
use super::time_handlers::{
    on_time_input_clicked, on_time_input_submitted, on_time_period_segment_activated,
};
use super::time_state::{Md3TimePickerField, Md3TimePickerOrientation, Md3TimePickerState};
use super::time_visuals::{
    Md3PeriodBadge, Md3PeriodButton, Md3PeriodSegment, Md3TimeFieldValue, Md3TimeInputField,
    Md3TimeSeparatorText,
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
use bevy::text::{Justify, TextLayout};
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, FlexDirection,
    InteractionDisabled, JustifyContent, Node, UiRect, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;

/// Spawns one structured, editable `HH` or `MM` input box with its
/// small field label underneath (WP-11/TP4).
///
/// The box carries a real [`Md3TextFieldState`] (two-grapheme limit,
/// digits-only formatter) whose value mirrors into a native `TextInput`
/// buffer, so digits can be typed headlessly and through the native
/// pipeline alike.
///
/// `Enter` (submit) commits the digits through `on_time_input_submitted`:
/// a valid value updates the picker state, an invalid one latches the
/// field's error state (see [`Md3TimeInputField`]) without touching the
/// picker. Clicking the box focuses the text and selects its digits so
/// typing replaces them.
///
/// In the modal portrait dialog (`fill`) the tiles share the row's width
/// like Flutter's `Expanded` columns, also while the dialog resizes;
/// elsewhere they are 96 dp wide in 12-hour mode and 114 dp in 24-hour
/// mode. They are 72 dp tall (`hourMinuteInputSize`, WP-11/TP4); the returned entity is the
/// box (the wrapper column carries the label).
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
    fill: bool,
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
                align_items: AlignItems::FlexStart,
                // Flutter's input header pads 10 dp below each field
                // before its label (`time_picker.dart` input header).
                row_gap: Val::Px(10.0),
                flex_grow: if fill { 1.0 } else { 0.0 },
                flex_basis: if fill { Val::Px(0.0) } else { Val::Auto },
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let mut field = commands.spawn((
        a11y,
        Node {
            width: if fill {
                Val::Percent(100.0)
            } else {
                Val::Px(if use_24h { 114.0 } else { 96.0 })
            },
            height: Val::Px(72.0),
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
    let formatted = field_kind.format_value(value, use_24h);
    let text = spawn_picker_text(
        commands,
        field,
        theme,
        formatted.clone(),
        picker_theme
            .input_text_color
            .unwrap_or(SemanticToken::OnSurface),
        // Flutter's input-mode hour/minute style is `displayMedium`
        // (`time_picker.dart` `_hourMinuteTextStyle`).
        TypeScaleToken::DisplayMedium,
    );
    // An `EditableText` with no `visible_width` has no intrinsic width:
    // an `Auto`-width node measures 0 and Bevy syncs the editor viewport
    // to that empty content box, scrolling the shaped glyphs out of the
    // clip. Size the value to the fixed tile instead, like the
    // text-field value node. No `NoWrap` here: Bevy's layout of the
    // plain `Text` on this entity would then ignore the centring.
    commands.entity(text).insert((
        Node {
            width: Val::Percent(100.0),
            flex_shrink: 0.0,
            ..Node::default()
        },
        TextLayout::justify(Justify::Center),
    ));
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
    // text child carries the native `TextInput` buffer. Flutter's
    // hour/minute input decoration has no underline: the filled box
    // carries a transparent 8dp-rounded outline border
    // (`_TimePickerDefaultsM3.inputDecorationTheme`), painted here
    // by the box node's own border/radius.
    let mut text_state = Md3TextFieldState::with_value(formatted.clone());
    text_state.border = Some(crate::components::text_inputs::Md3InputBorder::None);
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
    // Field label under the tile in `bodySmall` (WP-11/TP4).
    let _ = spawn_picker_text(
        commands,
        wrapper,
        theme,
        label,
        SemanticToken::OnSurface,
        TypeScaleToken::BodySmall,
    );
    field
}

/// Geometry of one `AM`/`PM` period segment.
struct PeriodSegmentGeometry {
    width: Val,
    height: Val,
    border_radius: BorderRadius,
}

/// Spawns one `AM`/`PM` period segment button.
///
/// Shared by the landscape row (108x38 halves, left/right rounding), the
/// portrait dial column and the input-mode column (52 dp wide halves stacked
/// vertically, top/bottom rounding).
///
/// Each half is a real button: the selected half paints the selected
/// day-period background and text roles, the other paints the unselected
/// day-period roles (transparent fill when unset) inside the outline border
/// (Flutter `_AmPmButton`, `time_picker.dart:702-746`).
fn spawn_period_segment(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
    pm: bool,
    geometry: PeriodSegmentGeometry,
) -> Entity {
    let scheme = theme.color_scheme();
    let selected = state.is_pm() == pm;
    // WP-31/THEME-03: themed period segment roles, resolved once for
    // spawn and the runtime sync alike.
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let (background_token, text_token) = period_segment_colors(&picker_theme, selected);
    let label = if pm { "PM" } else { "AM" };
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(label);
    if selected {
        a11y = a11y.with_selected();
    }
    if state.disabled {
        a11y = a11y.with_disabled();
    }
    let mut segment = commands.spawn((
        bevy_ui_foundation::TapSlopGuard,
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
            width: geometry.width,
            height: geometry.height,
            padding: UiRect::ZERO,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: geometry.border_radius,
            ..Node::default()
        },
        BackgroundColor(if state.disabled {
            Color::NONE
        } else {
            background_token.map_or(Color::NONE, |token| scheme.color(token))
        }),
        BorderColor::all(scheme.color(SemanticToken::Outline)),
        ChildOf(parent),
    ));
    if let Some(token) = background_token
        && !state.disabled
    {
        segment.insert(ThemeBackgroundColor::new(token));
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
    let text = spawn_picker_text(
        commands,
        segment,
        theme,
        label,
        text_token,
        TypeScaleToken::TitleMedium,
    );
    if state.disabled {
        commands
            .entity(text)
            .remove::<ThemeTextColor>()
            .insert(TextColor(picker_disabled_content(&scheme)));
    }
    commands.entity(text).insert(Md3PeriodBadge {
        picker,
        segment_pm: pm,
    });
    segment
}

/// Spawns the portrait/input `AM`/`PM` control for 12-hour presentations.
///
/// Flutter's `_DayPeriodControl` stacks both halves in a column in portrait
/// dial and input mode (`time_picker.dart:651-700`): `AM` on top with its top
/// corners rounded, `PM` below with its bottom corners rounded, the whole
/// control 52 dp wide and `height_dp` tall (80 dial / 72 input).
///
/// Showing both halves (instead of one toggling badge) makes the inactive
/// period visible and tap-selectable.
pub(super) fn spawn_period_badge(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
    height_dp: f32,
) -> Entity {
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let badge_radius = picker_theme.day_period_shape.map_or(8.0, |shape| {
        let radius = shape.top_left;
        if radius.is_finite() && radius >= 0.0 {
            radius
        } else {
            8.0
        }
    });
    let column = commands
        .spawn((
            Node {
                width: Val::Px(52.0),
                height: Val::Px(height_dp),
                flex_direction: FlexDirection::Column,
                // The badge tops align with the field tiles
                // (Flutter's header rows are start-aligned), they
                // do not centre in the taller field+label column.
                align_self: AlignSelf::FlexStart,
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let half = height_dp / 2.0;
    let _ = spawn_period_segment(
        commands,
        column,
        theme,
        state,
        picker,
        false,
        PeriodSegmentGeometry {
            width: Val::Percent(100.0),
            height: Val::Px(half),
            border_radius: BorderRadius::px(badge_radius, badge_radius, 0.0, 0.0),
        },
    );
    let _ = spawn_period_segment(
        commands,
        column,
        theme,
        state,
        picker,
        true,
        PeriodSegmentGeometry {
            width: Val::Percent(100.0),
            height: Val::Px(half),
            border_radius: BorderRadius::px(0.0, 0.0, badge_radius, badge_radius),
        },
    );
    column
}

/// Spawns one half of the landscape `AM`/`PM` segmented control.
///
/// Each half is 108 dp wide and 38 dp tall (`dayPeriodLandscapeSize` 216x38
/// split in two, `time_picker.dart:3682,702-746`).
///
/// The selected half paints the selected day-period role, the other the
/// unselected role when themed (transparent otherwise) on the dialog surface
/// inside an `outline` border with 8 dp outer corners
/// (`time_picker.dart:3692-3700`).
pub(super) fn spawn_dial_period_segment(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
    pm: bool,
) -> Entity {
    // AM rounds its left corners, PM its right corners
    // (`time_picker.dart:711-724`).
    let border_radius = if pm {
        BorderRadius::px(0.0, 8.0, 8.0, 0.0)
    } else {
        BorderRadius::px(8.0, 0.0, 0.0, 8.0)
    };
    spawn_period_segment(
        commands,
        parent,
        theme,
        state,
        picker,
        pm,
        PeriodSegmentGeometry {
            width: Val::Px(TIME_DIALOG_HEADER_WIDTH_DP / 2.0),
            height: Val::Px(TIME_DIALOG_PERIOD_HEIGHT_DP),
            border_radius,
        },
    )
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
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the input header row (two fields, separator, period badge)"
)]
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
    // Modal portrait dialogs follow Flutter's input header spacing:
    // the row drops 8 dp below the help text and the actions row
    // sits at the fixed dialog height's foot (the flexing content
    // container absorbs the slack), with no inter-field gaps beyond
    // the 24 dp separator column and the period inset.
    let dialog_portrait = state.modal && !state.dialog_orientation.is_landscape();
    let fill = dialog_portrait && flex_direction != FlexDirection::Column;
    let body = commands
        .spawn((
            Node {
                flex_direction,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(if dialog_portrait { 0.0 } else { 8.0 }),
                column_gap: Val::Px(if dialog_portrait { 0.0 } else { 8.0 }),
                margin: UiRect::top(Val::Px(if dialog_portrait { 16.0 } else { 12.0 })),
                width: if fill { Val::Percent(100.0) } else { Val::Auto },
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
        fill,
    );
    // Flutter's `_TimeSelectorSeparator` in the input header is a
    // 24dp-wide, one-input-tile-tall (72dp) box with the colon
    // centred in it, top-aligned with the fields in the
    // start-aligned header row (`time_picker.dart:466-524,1924`).
    let separator_parent = if dialog_portrait {
        commands
            .spawn((
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(72.0),
                    align_self: AlignSelf::FlexStart,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                ChildOf(body),
            ))
            .id()
    } else {
        body
    };
    let separator = spawn_picker_text(
        commands,
        separator_parent,
        theme,
        ":",
        // WP-31/THEME-03: themed separator. Flutter's M3 separator
        // style is `displayLarge` in `onSurface`
        // (`time_picker.dart` `_TimePickerDefaultsM3`
        // `timeSelectorSeparatorTextStyle`/`...Color`).
        theme
            .time_picker_theme
            .clone()
            .unwrap_or_default()
            .time_selector_separator_color
            .unwrap_or(SemanticToken::OnSurface),
        TypeScaleToken::DisplayLarge,
    );
    commands
        .entity(separator)
        .insert(Md3TimeSeparatorText { picker });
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
        fill,
    );
    if !state.use_24h {
        let badge = spawn_period_badge(commands, body, theme, state, picker, 72.0);
        if dialog_portrait {
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                if let Some(mut node) = world.get_mut::<Node>(badge) {
                    node.margin.left = Val::Px(12.0);
                }
            });
        }
    }
    body
}
