//! Spawning the time-picker dial.

use super::common::{
    Md3TimeDialHandAnimation, TIME_DIAL_CENTER_DOT_DP, TIME_DIAL_MINUTE_STEP,
    TIME_DIALOG_FIELD_HEIGHT_DP, spawn_picker_row, spawn_picker_text,
};
use super::time_fields::spawn_period_badge;
use super::time_handlers::{
    on_time_dial_clicked, on_time_dial_digit_activated, on_time_dial_drag_ended,
    on_time_dial_dragged, on_time_field_activated,
};
use super::time_state::{Md3TimePickerField, Md3TimePickerState};
use super::time_visuals::{
    Md3DialDialogField, Md3TimeDial, Md3TimeDialDigit, Md3TimeDialHand, Md3TimeDialLayout,
    Md3TimeFieldButton, Md3TimeFieldValue, Md3TimeHeadline,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Color;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, InteractionDisabled, JustifyContent, Node,
    PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;

/// Returns the five-minute marker nearest to `minute`.
pub(super) const fn minute_marker(minute: u8) -> u8 {
    let step = TIME_DIAL_MINUTE_STEP;
    ((minute + step / 2) / step * step) % 60
}

/// Resolves the radial hand geometry for the active dial field.
///
/// Returns `(left, top, width, height, angle)` in dial-local logical pixels.
pub(super) fn dial_hand_geometry_with(
    state: Md3TimePickerState,
    layout: Md3TimeDialLayout,
) -> (f32, f32, f32, f32, f32) {
    let (fraction, length) = match state.active_field {
        Md3TimePickerField::Hour => {
            let fraction = f32::from(state.display_hour() % 12) / 12.0;
            let length = if state.use_24h && state.hour >= 12 {
                layout.inner_radius_dp
            } else {
                layout.radius_dp
            };
            (fraction, length)
        }
        Md3TimePickerField::Minute => (f32::from(state.minute) / 60.0, layout.radius_dp),
    };
    let angle = fraction * core::f32::consts::TAU;
    let width = layout.hand_width_dp;
    let (left, top) = dial_hand_left_top(angle, length, width, layout.diameter_dp);
    (left, top, width, length, angle)
}

/// Returns the `(left, top)` dial-local position of a hand at `angle` with
/// the given `length`.
///
/// The bar's centre sits half-way along the hand so that one end touches the
/// dial centre and the other reaches the active ring.
pub(super) fn dial_hand_left_top(
    angle: f32,
    length: f32,
    width: f32,
    diameter_dp: f32,
) -> (f32, f32) {
    let center = diameter_dp / 2.0;
    let left = (length * 0.5).mul_add(angle.sin(), center) - width / 2.0;
    let top = (length * 0.5).mul_add(-angle.cos(), center) - length / 2.0;
    (left, top)
}

/// Paints the dial hand node and transform for an interpolated pose.
pub(super) fn write_dial_hand(
    node: &mut Node,
    transform: &mut UiTransform,
    angle: f32,
    length: f32,
    layout: Md3TimeDialLayout,
) {
    let (left, top) = dial_hand_left_top(angle, length, layout.hand_width_dp, layout.diameter_dp);
    node.left = Val::Px(left);
    node.top = Val::Px(top);
    node.width = Val::Px(layout.hand_width_dp);
    node.height = Val::Px(length);
    transform.rotation = Rot2::radians(angle);
}

/// Spawns the small `primary` dot at the dial centre.
pub(super) fn spawn_dial_center_dot(
    commands: &mut Commands,
    dial: Entity,
    theme: &Md3Theme,
    diameter_dp: f32,
) {
    let scheme = theme.color_scheme();
    // WP-31/THEME-03: themed dial hand colour.
    let hand_token = theme
        .time_picker_theme
        .clone()
        .unwrap_or_default()
        .dial_hand_color
        .unwrap_or(SemanticToken::Primary);
    commands.spawn((
        Node {
            width: Val::Px(TIME_DIAL_CENTER_DOT_DP),
            height: Val::Px(TIME_DIAL_CENTER_DOT_DP),
            position_type: PositionType::Absolute,
            left: Val::Px((diameter_dp - TIME_DIAL_CENTER_DOT_DP) / 2.0),
            top: Val::Px((diameter_dp - TIME_DIAL_CENTER_DOT_DP) / 2.0),
            border_radius: BorderRadius::all(Val::Px(TIME_DIAL_CENTER_DOT_DP / 2.0)),
            ..Node::default()
        },
        BackgroundColor(scheme.color(hand_token)),
        ThemeBackgroundColor::new(hand_token),
        Pickable::IGNORE,
        ChildOf(dial),
    ));
}

/// Spawns the radial hand from the dial centre to the active value.
///
/// `hand_from` carries the outgoing hand pose when a ring switch respawns
/// the dial, so the fresh hand tweens from the old stop instead of snapping.
pub(super) fn spawn_dial_hand(
    commands: &mut Commands,
    dial: Entity,
    theme: &Md3Theme,
    picker: Entity,
    state: Md3TimePickerState,
    hand_from: Option<(f32, f32)>,
    layout: Md3TimeDialLayout,
) {
    let scheme = theme.color_scheme();
    // WP-31/THEME-03: themed dial hand colour.
    let hand_token = theme
        .time_picker_theme
        .clone()
        .unwrap_or_default()
        .dial_hand_color
        .unwrap_or(SemanticToken::Primary);
    let (left, top, width, height, angle) = dial_hand_geometry_with(state, layout);
    let (from_angle, from_length, hand_active) = hand_from
        .map_or((angle, height, false), |(from_angle, from_length)| {
            (from_angle, from_length, true)
        });
    commands.spawn((
        Md3TimeDialHand { picker },
        Md3TimeDialHandAnimation {
            from_angle,
            to_angle: angle,
            from_length,
            to_length: height,
            elapsed: 0.0,
            active: hand_active,
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(left),
            top: Val::Px(top),
            width: Val::Px(width),
            height: Val::Px(height),
            border_radius: BorderRadius::all(Val::Px(width / 2.0)),
            ..Node::default()
        },
        UiTransform::from_rotation(Rot2::radians(angle)),
        BackgroundColor(scheme.color(hand_token)),
        ThemeBackgroundColor::new(hand_token),
        Pickable::IGNORE,
        ChildOf(dial),
    ));
}

/// Spawns one selectable dial marker at its ring position.
pub(super) fn spawn_dial_digit(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    picker: Entity,
    field: Md3TimePickerField,
    radius_dp: f32,
    value: u8,
    active: bool,
    disabled: bool,
    layout: Md3TimeDialLayout,
) {
    let scheme = theme.color_scheme();
    let half_digit = layout.digit_dp / 2.0;
    let center = layout.diameter_dp / 2.0;
    let fraction = if field.is_hour() {
        f32::from(value % 12) / 12.0
    } else {
        f32::from(value) / 60.0
    };
    let angle = fraction * core::f32::consts::TAU;
    let left = radius_dp.mul_add(angle.sin(), center) - half_digit;
    let top = radius_dp.mul_add(-angle.cos(), center) - half_digit;
    // WP-31/THEME-03: themed dial-marker roles + label style.
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let (background_token, text_token) = picker_theme.dial_digit_colors(active);
    // Localized digit semantics (WP-11/TP5): en `3 o'clock` /
    // `05 minutes`, de `3 Uhr` / `05 Minuten`.
    let label = crate::components::text_inputs::labels::md3_time_digit_label(
        &theme.locale,
        field.is_hour(),
        value,
    );
    let text = if field.is_hour() {
        value.to_string()
    } else {
        format!("{value:02}")
    };
    let mut digit = commands.spawn((
        UiWidgetButton,
        Md3TimeDialDigit {
            picker,
            field,
            value,
        },
        PickingInteraction::default(),
        (TabIndex(0), Md3FocusRing::new()),
        Md3InteractionState {
            disabled,
            selected: active,
            ..Md3InteractionState::new()
        },
        Md3A11yMeta::new(Md3A11yRole::Button).with_label(label),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(left),
            top: Val::Px(top),
            width: Val::Px(layout.digit_dp),
            height: Val::Px(layout.digit_dp),
            border_radius: BorderRadius::all(Val::Px(half_digit)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..Node::default()
        },
        BackgroundColor(background_token.map_or(Color::NONE, |token| scheme.color(token))),
        ChildOf(parent),
    ));
    if let Some(token) = background_token {
        digit.insert(ThemeBackgroundColor::new(token));
    }
    if disabled {
        digit.insert((InteractionDisabled, Md3Disabled));
    }
    let digit_id = digit.id();
    commands
        .entity(digit_id)
        .observe(on_time_dial_digit_activated)
        // Bevy's stock `Button` observer calls `drag_end.propagate(false)`, so a
        // gesture that starts on a digit never bubbles its end to the dial.
        // Handle it on the digit itself to clear the in-flight drag marker.
        .observe(on_time_dial_drag_ended);
    spawn_picker_text(
        commands,
        digit_id,
        theme,
        text,
        text_token,
        picker_theme
            .dial_text_style
            .unwrap_or(TypeScaleToken::TitleMedium),
    );
}

/// Spawns the centre dot, hand, and ring markers of one dial field.
pub(super) fn spawn_dial_children(
    commands: &mut Commands,
    dial: Entity,
    theme: &Md3Theme,
    picker: Entity,
    state: Md3TimePickerState,
    hand_from: Option<(f32, f32)>,
    layout: Md3TimeDialLayout,
) {
    spawn_dial_center_dot(commands, dial, theme, layout.diameter_dp);
    spawn_dial_hand(commands, dial, theme, picker, state, hand_from, layout);

    match state.active_field {
        Md3TimePickerField::Hour if state.use_24h => {
            for hour in 0_u8..24 {
                let radius = if hour < 12 {
                    layout.radius_dp
                } else {
                    layout.inner_radius_dp
                };
                spawn_dial_digit(
                    commands,
                    dial,
                    theme,
                    picker,
                    Md3TimePickerField::Hour,
                    radius,
                    hour,
                    hour == state.hour,
                    state.disabled,
                    layout,
                );
            }
        }
        Md3TimePickerField::Hour => {
            let active_hour = state.display_hour();
            for hour in 1_u8..=12 {
                spawn_dial_digit(
                    commands,
                    dial,
                    theme,
                    picker,
                    Md3TimePickerField::Hour,
                    layout.radius_dp,
                    hour,
                    hour == active_hour,
                    state.disabled,
                    layout,
                );
            }
        }
        Md3TimePickerField::Minute => {
            let active_minute = minute_marker(state.minute);
            for minute in (0_u8..60).step_by(usize::from(TIME_DIAL_MINUTE_STEP)) {
                spawn_dial_digit(
                    commands,
                    dial,
                    theme,
                    picker,
                    Md3TimePickerField::Minute,
                    layout.radius_dp,
                    minute,
                    minute == active_minute,
                    state.disabled,
                    layout,
                );
            }
        }
    }
}

/// Spawns one clickable `HH` or `MM` segment of the dial headline.
///
/// Flutter swaps between the hour and minute rings when the corresponding
/// `_DialTimeSelectorControl` is tapped (`time_picker.dart:395-570`); the
/// active segment is a `primaryContainer` pill with `onPrimaryContainer` text.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of one dial headline segment (tile paint, text, activation observer)"
)]
pub(super) fn spawn_dial_time_field(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
    field: Md3TimePickerField,
    dialog: bool,
) -> Entity {
    let scheme = theme.color_scheme();
    let active = state.active_field == field;
    let value = match field {
        Md3TimePickerField::Hour if !state.use_24h => state.display_hour(),
        Md3TimePickerField::Hour => state.hour,
        Md3TimePickerField::Minute => state.minute,
    };
    let label = if field.is_hour() { "Hour" } else { "Minute" };
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(label);
    if state.disabled {
        a11y = a11y.with_disabled();
    }
    // Dialog tiles always paint: selected `primaryContainer`, otherwise
    // `surfaceContainerHighest` (`time_picker.dart:3795-3830`). The inline
    // headline stays transparent while inactive.
    // WP-31/THEME-03: themed hour/minute tile roles + shape radius.
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let tile_token = if active {
        Some(
            picker_theme
                .hour_minute_background_color
                .unwrap_or(SemanticToken::PrimaryContainer),
        )
    } else if dialog {
        Some(
            picker_theme
                .hour_minute_inactive_background_color
                .unwrap_or(SemanticToken::SurfaceContainerHighest),
        )
    } else {
        None
    };
    let tile_radius = picker_theme.hour_minute_shape.map_or(8.0, |shape| {
        let radius = shape.top_left;
        if radius.is_finite() && radius >= 0.0 {
            radius
        } else {
            8.0
        }
    });
    let background = if let Some(token) = tile_token
        && !state.disabled
    {
        scheme.color(token)
    } else {
        Color::NONE
    };
    let mut button = commands.spawn((
        UiWidgetButton,
        Md3TimeFieldButton { picker, field },
        PickingInteraction::default(),
        Md3FocusRing::new(),
        Md3InteractionState {
            disabled: state.disabled,
            selected: active,
            ..Md3InteractionState::new()
        },
        a11y,
        Node {
            width: Val::Px(96.0),
            // WP-11/TP4 tiles: portrait dial headline 96x80; the
            // landscape dialog tile is 96x72 (`TIME_DIALOG_FIELD_HEIGHT_DP`).
            height: Val::Px(if dialog {
                TIME_DIALOG_FIELD_HEIGHT_DP
            } else {
                80.0
            }),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(tile_radius)),
            ..Node::default()
        },
        BackgroundColor(background),
        ChildOf(parent),
    ));
    if dialog {
        button.insert(Md3DialDialogField);
    }
    if let Some(token) = tile_token
        && !state.disabled
    {
        button.insert(ThemeBackgroundColor::new(token));
    }
    if state.disabled {
        button.insert((InteractionDisabled, Md3Disabled));
    } else {
        button.insert(TabIndex(0));
    }
    let button = button.id();
    if !state.disabled {
        commands.entity(button).observe(on_time_field_activated);
    }
    let text_token = if active {
        picker_theme
            .hour_minute_selected_text_color
            .unwrap_or(SemanticToken::OnPrimaryContainer)
    } else {
        picker_theme
            .hour_minute_text_color
            .unwrap_or(SemanticToken::OnSurface)
    };
    let text = spawn_picker_text(
        commands,
        button,
        theme,
        format!("{value:02}"),
        text_token,
        // The inline headline is 32/40; dialog tiles use `displayLarge`
        // (`time_picker.dart:3870-3880`). A themed label style wins.
        picker_theme.hour_minute_text_style.unwrap_or(if dialog {
            TypeScaleToken::DisplayLarge
        } else {
            TypeScaleToken::HeadlineLarge
        }),
    );
    commands.entity(text).insert(Md3TimeFieldValue {
        picker,
        field,
        dial: true,
    });
    button
}

/// Spawns the clickable `HH : MM` headline of a dial picker.
pub(super) fn spawn_time_display(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
) -> Entity {
    // WP-11/TP4: the headline row mirrors under RTL.
    let display_row = if theme.direction.is_rtl() {
        commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: bevy::ui::FlexDirection::RowReverse,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(4.0),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id()
    } else {
        spawn_picker_row(commands, parent, 4.0)
    };
    // Composite `HH : MM` readout label for hosts that resolve the headline
    // as one formatted time (see `TimePickerVisuals::sync`).
    let headline_hour = if state.use_24h {
        state.hour
    } else {
        state.display_hour()
    };
    commands.entity(display_row).insert((
        Md3TimeHeadline { picker },
        Md3A11yMeta::new(Md3A11yRole::Generic)
            .with_label(format!("{headline_hour:02} : {:02}", state.minute)),
    ));
    let _ = spawn_dial_time_field(
        commands,
        display_row,
        theme,
        state,
        picker,
        Md3TimePickerField::Hour,
        false,
    );
    let picker_theme = theme.time_picker_theme.clone().unwrap_or_default();
    let separator = spawn_picker_text(
        commands,
        display_row,
        theme,
        ":",
        picker_theme
            .time_selector_separator_color
            .unwrap_or(SemanticToken::OnSurface),
        picker_theme
            .time_selector_separator_style
            .unwrap_or(TypeScaleToken::HeadlineLarge),
    );
    commands
        .entity(separator)
        .insert(Md3TimeHeadline { picker });
    let _ = spawn_dial_time_field(
        commands,
        display_row,
        theme,
        state,
        picker,
        Md3TimePickerField::Minute,
        false,
    );
    if !state.use_24h {
        let _ = spawn_period_badge(commands, display_row, theme, state, picker, 80.0);
    }
    display_row
}

/// Spawns the dial surface inside `parent` for the picker `picker`.
///
/// The landscape dialog dial lives in a padded dial area beside the header,
/// so its layout parent and its owning picker differ. A 12-hour dial shows
/// `1..=12` on one ring; the 24-hour dial shows `00..=23` across an outer
/// and an inner ring (`_dialRingFor24Hour`); the minute ring shows the
/// twelve five-minute markers.
pub(super) fn spawn_time_dial_in(
    commands: &mut Commands,
    parent: Entity,
    picker: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    layout: Md3TimeDialLayout,
    margin_top_dp: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    // WP-31/THEME-03: themed dial disc fill.
    let dial_token = theme
        .time_picker_theme
        .clone()
        .unwrap_or_default()
        .dial_background_color
        .unwrap_or(SemanticToken::SurfaceContainerHighest);
    let dial = commands
        .spawn((
            Md3TimeDial {
                picker,
                field: state.active_field,
            },
            layout,
            PickingInteraction::default(),
            Md3InteractionState {
                disabled: state.disabled,
                ..Md3InteractionState::new()
            },
            Node {
                width: Val::Px(layout.diameter_dp),
                height: Val::Px(layout.diameter_dp),
                position_type: PositionType::Relative,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(layout.diameter_dp / 2.0)),
                margin: UiRect::top(Val::Px(margin_top_dp)),
                ..Node::default()
            },
            BackgroundColor(scheme.color(dial_token)),
            ThemeBackgroundColor::new(dial_token),
            ChildOf(parent),
        ))
        .id();
    if state.disabled {
        commands
            .entity(dial)
            .insert((InteractionDisabled, Md3Disabled));
    }

    spawn_dial_children(commands, dial, theme, picker, state, None, layout);

    commands
        .entity(dial)
        .observe(on_time_dial_clicked)
        .observe(on_time_dial_dragged)
        .observe(on_time_dial_drag_ended);
    dial
}

/// Spawns the dial/input toggle button (WP-11/TP2): a 48 dp icon
/// button whose glyph/label name the *target* presentation — edit
/// glyph + "Enter time" while the dial shows, schedule glyph +
/// "Select time" while the inputs show.
pub(super) fn spawn_time_mode_toggle(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
) -> Entity {
    use super::time_handlers::on_time_mode_toggled;
    use super::time_visuals::Md3TimeModeToggle;
    use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
    use crate::core::assets::{Md3IconId, material_symbol_glyph};
    use crate::core::interaction::Md3InteractionState;
    let (icon, label) = if state.input_active() {
        (
            Md3IconId::Schedule,
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::SelectTime),
        )
    } else {
        (
            Md3IconId::Edit,
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::EnterTime),
        )
    };
    let glyph = material_symbol_glyph(&icon);
    let button = commands
        .spawn((
            UiWidgetButton,
            Md3TimeModeToggle { picker },
            PickingInteraction::default(),
            (TabIndex(0), Md3FocusRing::new()),
            Md3InteractionState {
                disabled: state.disabled,
                ..Md3InteractionState::new()
            },
            Md3A11yMeta::new(Md3A11yRole::Button).with_label(label),
            Node {
                width: Val::Px(48.0),
                height: Val::Px(48.0),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(24.0)),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ChildOf(parent),
        ))
        .id();
    if state.disabled {
        commands
            .entity(button)
            .insert((InteractionDisabled, Md3Disabled));
    }
    let glyph_entity = spawn_picker_text(
        commands,
        button,
        theme,
        glyph,
        // WP-31/THEME-03: themed entry-mode icon colour.
        theme
            .time_picker_theme
            .clone()
            .unwrap_or_default()
            .entry_mode_icon_color
            .unwrap_or(SemanticToken::OnSurfaceVariant),
        TypeScaleToken::TitleLarge,
    );
    // B22: the glyph is a Material Symbols icon; carry the button
    // icon marker so the icon-font override applies (the date
    // picker's header icons do the same). The visuals sync keeps
    // the marker in step with the mode.
    commands
        .entity(glyph_entity)
        .insert(crate::core::assets::Md3ButtonIcon { icon: icon.clone() });
    if !state.disabled {
        commands.entity(button).observe(on_time_mode_toggled);
    }
    button
}

/// Spawns the mode-dependent body into a content container
/// (WP-11/TP2 rebuild machinery, mirroring the date picker): the
/// headline+dial for dial presentations (incl. the deprecated
/// `Scroll` alias), the structured inputs for input presentations.
/// Used by the builder's initial spawn and the visuals rebuild.
pub(super) fn spawn_time_content(
    commands: &mut Commands,
    container: Entity,
    theme: &Md3Theme,
    state: Md3TimePickerState,
    picker: Entity,
) {
    use super::time_fields::spawn_time_input;
    use super::time_state::Md3TimePickerMode;
    if state.input_active() {
        let _ = spawn_time_input(commands, container, theme, state, picker);
    } else {
        debug_assert!(matches!(
            state.mode,
            Md3TimePickerMode::Dial | Md3TimePickerMode::Scroll | Md3TimePickerMode::DialOnly
        ));
        let _ = spawn_time_display(commands, container, theme, state, picker);
        // The dial's owning picker is the root, not the container.
        let _ = spawn_time_dial_in(
            commands,
            container,
            picker,
            theme,
            state,
            Md3TimeDialLayout::inline(),
            12.0,
        );
    }
}
