//! Time-picker dial repainting and animation.

use super::common::{
    Md3PickerActionLabel, Md3PickerDialogOrientation, Md3TimeContainerTransition,
    Md3TimeDialHandAnimation, Md3TimePickerContent, TIME_DIAL_DIAMETER_DP, TIME_DIAL_DIGIT_DP,
    TIME_DIAL_HAND_WIDTH_DP, TIME_DIAL_INNER_RADIUS_DP, TIME_DIAL_RADIUS_DP, TIME_DIALOG_DIAL_DP,
    TIME_DIALOG_DIAL_INNER_RADIUS_DP, TIME_DIALOG_DIAL_RADIUS_DP, TIME_DIALOG_DIGIT_DP,
    TIME_DIALOG_HAND_WIDTH_DP, TIME_DIALOG_HEIGHT_DP, TIME_DIALOG_WIDTH_DP, period_segment_colors,
    picker_disabled_container, picker_disabled_content, time_dialog_geometry,
    time_dialog_text_scale, time_picker_mode_height,
};
use super::dialog_host::Md3PickerDialogHost;
use super::time_dial_spawn::{
    dial_hand_geometry_with, minute_marker, spawn_dial_children, spawn_time_content,
    write_dial_hand,
};
use super::time_state::{Md3TimePickerField, Md3TimePickerState};
use crate::components::text_inputs::Md3TextFieldState;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::Md3A11yMeta;
use crate::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3TimePickerThemeData;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, SystemParam};
use bevy::prelude::{Color, Text, TextColor};
use bevy::ui::{
    BackgroundColor, BorderColor, Display, InteractionDisabled, Node, UiTransform, Val,
};

/// One hour or minute marker of a spawned dial.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeDialDigit {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// Ring the marker belongs to.
    pub(super) field: Md3TimePickerField,
    /// Hour (`1..=12` / `0..=23`) or minute (`0..=55`) the marker represents.
    pub(super) value: u8,
}

/// Clip container riding a dial marker: replicates the parts of
/// neighbouring labels that fall inside the selected marker's
/// circle in the selected label colour (Flutter's `_DialPainter`
/// repaints the selected labels clipped to the focused circle).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeDialNeighbourClip;

/// One cloned neighbour label inside a [`Md3TimeDialNeighbourClip`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeDialNeighbourClone {
    /// Ring the cloned marker belongs to.
    pub(super) field: Md3TimePickerField,
    /// Marker value the clone replicates.
    pub(super) value: u8,
}

/// Root of a spawned dial and the ring it currently renders.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TimeDial {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// Ring rendered by the current child markers.
    pub(super) field: Md3TimePickerField,
}

/// Dial geometry attached to a spawned dial root.
///
/// The inline portrait dial uses the 256 dp clock with 100 dp label radius
/// and 44 dp markers, while Flutter's landscape dialog dial is constrained
/// to a 244 dp box with a 94 dp label radius and a 48 dp selected marker
/// (`time_picker.dart:51,1043-1049,3748`).
///
/// Keeping the geometry on the dial root lets ring respawns and hand tweens
/// repaint either clock correctly.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_field_names,
    reason = "every field is a dp quantity; the suffix keeps units explicit at dial geometry call sites"
)]
pub(super) struct Md3TimeDialLayout {
    /// Edge length of the circular dial box.
    pub(super) diameter_dp: f32,
    /// Radius on which the outer labels sit.
    pub(super) radius_dp: f32,
    /// Radius on which the inner 24-hour labels sit.
    pub(super) inner_radius_dp: f32,
    /// Edge length of one dial marker (the selected marker's circle).
    pub(super) digit_dp: f32,
    /// Width of the radial hand.
    pub(super) hand_width_dp: f32,
}

impl Md3TimeDialLayout {
    /// Geometry of the inline portrait dial.
    pub(super) const fn inline() -> Self {
        Self {
            diameter_dp: TIME_DIAL_DIAMETER_DP,
            radius_dp: TIME_DIAL_RADIUS_DP,
            inner_radius_dp: TIME_DIAL_INNER_RADIUS_DP,
            digit_dp: TIME_DIAL_DIGIT_DP,
            hand_width_dp: TIME_DIAL_HAND_WIDTH_DP,
        }
    }

    /// Geometry of the landscape dialog dial.
    pub(super) const fn dialog() -> Self {
        Self {
            diameter_dp: TIME_DIALOG_DIAL_DP,
            radius_dp: TIME_DIALOG_DIAL_RADIUS_DP,
            inner_radius_dp: TIME_DIALOG_DIAL_INNER_RADIUS_DP,
            digit_dp: TIME_DIALOG_DIGIT_DP,
            hand_width_dp: TIME_DIALOG_HAND_WIDTH_DP,
        }
    }
}

/// Marker on one landscape-dialog `HH`/`MM` field.
///
/// Dialog fields always paint a tile (selected `primaryContainer`, otherwise
/// `surfaceContainerHighest`, `time_picker.dart:3795-3830`), unlike the
/// inline headline fields, which stay transparent while inactive.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DialDialogField;

/// One half of the landscape `AM`/`PM` segmented control.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3PeriodSegment {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// `true` for the `PM` half, `false` for `AM`.
    pub(super) pm: bool,
}

/// Radial hand from the dial centre to the active value.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TimeDialHand {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// Marker set while a pointer drag owns the dial.
///
/// Bevy emits a trailing `PointerClick` after a drag gesture ends on the same
/// entity. Flutter's `GestureDetector` does not treat a pan as a tap, so the
/// pending marker makes the click handler ignore that event instead of
/// re-rounding the exact minute the drag selected.
#[derive(Component)]
pub(super) struct Md3TimeDialDragging;

/// Clickable `HH` or `MM` headline field of a dial picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeFieldButton {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// Field this headline segment selects.
    pub(super) field: Md3TimePickerField,
}

/// Large `HH : MM` headline of a dial picker.
///
/// The headline is split into two independently focusable `HH`/`MM` segments,
/// mirroring Flutter's `_DialHourControl`/`_DialMinuteControl`
/// (`time_picker.dart:395-570`). Clicking a segment switches the dial ring.
/// The value texts carry [`Md3TimeFieldValue`]; the separator is passive.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeHeadline {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// The `:` separator text of an input picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeSeparatorText {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// One `HH` or `MM` value text of a dial headline or input picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeFieldValue {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// Field the value belongs to.
    pub(super) field: Md3TimePickerField,
    /// Whether the text sits in the interactive dial headline.
    pub(super) dial: bool,
}

/// Default help headline of a dial/input picker, repainted between
/// the "Select time" and "Enter time" builtin labels on mode
/// toggles (custom help text carries no marker).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeHelpText {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// Editable `HH`/`MM` input box of an input-mode time picker.
///
/// The marker sits on the box entity next to its [`Md3TextFieldState`]
/// (the digits being typed); `invalid` latches when the committed digits
/// fail validation until a valid commit or a programmatic repaint clears
/// it. While invalid, the picker state keeps the last valid value and the
/// box paints its error colours.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeInputField {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// Field being edited.
    pub(super) field: Md3TimePickerField,
    /// Whether the last commit failed validation.
    pub(super) invalid: bool,
}

/// Last state the visuals were synced from, used to skip the duplicate
/// repaint when an observer sync and the `Changed` frame sync run in the
/// same frame.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3TimeVisualSnapshot {
    state: Md3TimePickerState,
    hour_invalid: bool,
    minute_invalid: bool,
    /// Scheme the paints were resolved from: a theme change differs
    /// here even when the picker state does not, so the sync does
    /// not gate out the repaint a scheme switch needs.
    scheme: Option<crate::foundations::color::Md3ColorScheme>,
}

/// Effective time-picker theme stamped by the builder at spawn
/// (WP-31/THEME-03): the builder `theme_data(…)` clone filled from
/// `Md3Theme::time_picker_theme`.
///
/// The frame sync repaints dial/field/period/input colours from it (falling
/// back to the resource theme's field), mirroring the date picker's stamp.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct Md3TimeEffectiveTheme {
    /// The merged picker theme resolved at spawn.
    pub(super) data: Md3TimePickerThemeData,
}

/// `AM`/`PM` badge text of a 12-hour picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3PeriodBadge {
    /// Owning time picker entity.
    pub(super) picker: Entity,
    /// Segment this text belongs to: `true` is `PM`, `false` is `AM`.
    pub(super) segment_pm: bool,
}

/// Clickable `AM`/`PM` badge of a 12-hour picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3PeriodButton {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// Dial/input toggle button of a toggleable time picker
/// (md-inputs WP-11/TP2): flips between `Dial` and `Input` modes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeModeToggle {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// The `OK` action of a spawned time picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeConfirm {
    /// Owning time picker entity.
    pub(super) picker: Entity,
}

/// Queries used to repaint a dial or input picker after its state changed.
#[derive(SystemParam)]
pub(in crate::components::selection) struct TimePickerVisuals<'w, 's> {
    pub(super) digits: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeDialDigit,
            &'static mut BackgroundColor,
            &'static mut Md3InteractionState,
            &'static mut Md3A11yMeta,
            &'static Children,
            &'static mut Node,
            &'static mut UiTransform,
        ),
        (
            Without<Md3TimeFieldButton>,
            Without<Md3TimeModeToggle>,
            Without<Md3TimeDialHand>,
            Without<Md3TimeContainerTransition>,
            Without<Md3TimeDialNeighbourClip>,
        ),
    >,
    pub(super) dials: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeDial,
            &'static Md3TimeDialLayout,
            &'static Children,
        ),
    >,
    pub(super) neighbour_clips: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeDialNeighbourClip,
            &'static ChildOf,
            &'static mut Node,
        ),
        (
            Without<Md3TimeDialDigit>,
            Without<Md3TimeDialHand>,
            Without<Md3TimeInputField>,
            Without<Md3TimeContainerTransition>,
            Without<Md3TimeDialNeighbourClone>,
        ),
    >,
    pub(super) neighbour_clones: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeDialNeighbourClone,
            &'static ChildOf,
            &'static mut Node,
        ),
        (
            Without<Md3TimeDialDigit>,
            Without<Md3TimeDialHand>,
            Without<Md3TimeInputField>,
            Without<Md3TimeContainerTransition>,
            Without<Md3TimeDialNeighbourClip>,
        ),
    >,

    pub(super) headline_labels: Query<
        'w,
        's,
        (&'static Md3TimeHeadline, &'static mut Md3A11yMeta),
        (
            Without<Md3TimeDialDigit>,
            Without<Md3TimeFieldButton>,
            Without<Md3PeriodButton>,
            Without<Md3TimeModeToggle>,
        ),
    >,
    pub(super) hands: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeDialHand,
            &'static mut Node,
            &'static mut UiTransform,
            Option<&'static mut Md3TimeDialHandAnimation>,
        ),
        (
            Without<Md3TimeContainerTransition>,
            Without<Md3TimeDialDigit>,
        ),
    >,
    pub(super) containers: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Node,
            &'static mut Md3TimeContainerTransition,
        ),
        (With<Md3TimeContainerTransition>, Without<Md3TimeDialHand>),
    >,
    pub(super) fields: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeFieldButton,
            &'static mut BackgroundColor,
            &'static mut Md3InteractionState,
            &'static mut Md3A11yMeta,
            Option<&'static Md3DialDialogField>,
        ),
        (
            Without<Md3TimeDialDigit>,
            Without<Md3PeriodButton>,
            Without<Md3TimeModeToggle>,
        ),
    >,
    pub(super) periods: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3PeriodButton,
            &'static mut BackgroundColor,
            &'static mut Md3InteractionState,
            &'static mut Md3A11yMeta,
            Option<&'static Md3PeriodSegment>,
        ),
        (
            Without<Md3TimeDialDigit>,
            Without<Md3TimeFieldButton>,
            Without<Md3TimeModeToggle>,
        ),
    >,
    pub(super) texts: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Text,
            &'static mut TextColor,
            Option<&'static mut ThemeTextColor>,
            Option<&'static Md3TimeFieldValue>,
            Option<&'static Md3PeriodBadge>,
            Option<&'static mut Md3ButtonIcon>,
            Option<&'static Md3TimeSeparatorText>,
            Option<&'static Md3PickerActionLabel>,
            Option<&'static Md3TimeHelpText>,
        ),
    >,
    pub(super) input_boxes: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Md3TimeInputField,
            &'static mut Md3TextFieldState,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
            &'static mut Node,
        ),
        (
            Without<Md3TimeFieldButton>,
            Without<Md3PeriodButton>,
            Without<Md3TimeDialDigit>,
            Without<Md3TimeContainerTransition>,
            Without<Md3TimeDialHand>,
        ),
    >,
    /// Dial/input toggle buttons (glyph + label follow the mode).
    pub(super) toggles: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TimeModeToggle,
            &'static mut Md3A11yMeta,
            &'static Children,
        ),
        (
            Without<Md3TimeDialDigit>,
            Without<Md3TimeFieldButton>,
            Without<Md3PeriodButton>,
        ),
    >,
    /// Content containers rebuilt on presentation changes (WP-11).
    pub(super) contents:
        Query<'w, 's, (Entity, &'static mut Md3TimePickerContent, &'static Children)>,
    pub(super) snapshots: Query<'w, 's, &'static Md3TimeVisualSnapshot>,
    /// Hosting-dialog back-references of modal presentations (WP-22-7):
    /// confirm/cancel dismiss the host dialog, barrier/Escape
    /// dismissal restores the committed snapshot through it.
    pub(super) hosts: Query<'w, 's, (Entity, &'static Md3PickerDialogHost)>,

    /// Builder-stamped effective picker themes (WP-31/THEME-03).
    pub(super) effective_themes: Query<'w, 's, &'static Md3TimeEffectiveTheme>,
}

impl TimePickerVisuals<'_, '_> {
    /// Returns true when `picker`'s content container still renders
    /// the presentation named by `state` (input kind + landscape).
    /// Pickers without a recorded container (legacy spawns) match.
    pub(super) fn content_matches(&self, picker: Entity, state: Md3TimePickerState) -> bool {
        let landscape = state.dialog_orientation.is_landscape()
            && matches!(state.mode, super::time_state::Md3TimePickerMode::Dial);
        self.contents.iter().all(|(_, content, _)| {
            content.owner != picker
                || (content.input_active == state.input_active() && content.landscape == landscape)
        })
    }

    /// Respawns the content container of `picker` for `state`'s
    /// presentation (WP-11 rebuild machinery, mirroring the date
    /// picker).
    ///
    /// Despawns the old body and spawns the new one through
    /// `spawn_time_content`, then records the new key.
    pub(super) fn rebuild_time_content(
        &mut self,
        picker: Entity,
        state: Md3TimePickerState,
        theme: &Md3Theme,
        commands: &mut Commands,
    ) {
        let landscape = state.dialog_orientation.is_landscape()
            && matches!(state.mode, super::time_state::Md3TimePickerMode::Dial);
        let Some((container, children)) =
            self.contents
                .iter()
                .find_map(|(entity, content, children)| {
                    (content.owner == picker)
                        .then_some((entity, children.iter().copied().collect::<Vec<_>>()))
                })
        else {
            return;
        };
        for child in children {
            commands.entity(child).despawn();
        }
        spawn_time_content(commands, container, theme, state, picker);
        if let Ok((_, mut content, _)) = self.contents.get_mut(container) {
            content.input_active = state.input_active();
            content.landscape = landscape;
        }
    }

    /// Repaints the active dial, hand, headline fields, and input values.
    ///
    /// Mirrors the roles the spawn helpers apply: the active hour or minute
    /// marker is a `primary` pill with an `onPrimary` label, the remaining
    /// markers stay transparent on `onSurface`, and the active headline field
    /// is a `primaryContainer` segment (`time_picker.dart` dial selection).
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive widget visual synchronisation step"
    )]
    pub(super) fn sync(
        &mut self,
        picker: Entity,
        state: Md3TimePickerState,
        theme: Option<&Md3Theme>,
        commands: &mut Commands,
    ) {
        // Skip the repaint when this exact state (and input-error flags)
        // was already synced: observers sync eagerly on interaction and
        // the `Changed` frame system would otherwise repaint everything
        // a second time in the same frame.
        let (mut hour_invalid, mut minute_invalid) = (false, false);
        for (_, marker, _, _, _, _) in &self.input_boxes {
            if marker.picker == picker {
                match marker.field {
                    Md3TimePickerField::Hour => hour_invalid = marker.invalid,
                    Md3TimePickerField::Minute => minute_invalid = marker.invalid,
                }
            }
        }
        let scheme = theme.map(Md3Theme::color_scheme);
        if let Ok(snapshot) = self.snapshots.get(picker)
            && snapshot.state == state
            && snapshot.hour_invalid == hour_invalid
            && snapshot.minute_invalid == minute_invalid
            && snapshot.scheme == scheme
        {
            return;
        }
        // Mode switches retarget the container-height run here (see the
        // date-picker sync for why the state is not borrowed in
        // `advance_containers`).
        if let Ok((_, node, mut transition)) = self.containers.get_mut(picker) {
            // Same single text-scale application as the spawn height
            // (WP-11/T19, clamped at 1.1) so the animation target
            // matches the grown dialog surface. Modal portrait
            // surfaces are the Flutter content size plus the dialog's
            // 24 dp padding on every side; the landscape content is
            // borderless, so its size stays the content size.
            let text_scale = theme.map_or(1.0, time_dialog_text_scale);
            let landscape_dial = state.dialog_orientation.is_landscape()
                && matches!(state.mode, super::time_state::Md3TimePickerMode::Dial);
            let current_width = match node.width {
                Val::Px(width) => width,
                _ => transition.anim.width_dp,
            };
            let (to_height_dp, to_width_dp) = if landscape_dial {
                (TIME_DIALOG_HEIGHT_DP * text_scale, TIME_DIALOG_WIDTH_DP)
            } else if state.modal
                && state.dialog_orientation == Md3PickerDialogOrientation::Portrait
            {
                if matches!(
                    state.mode,
                    super::time_state::Md3TimePickerMode::Input
                        | super::time_state::Md3TimePickerMode::InputOnly
                ) {
                    let (painted_w, painted_h) =
                        super::common::time_input_painted_content_size(state.use_24h);
                    (painted_h + 48.0, painted_w + 48.0)
                } else {
                    let (content_width, content_height) = time_dialog_geometry(
                        state.mode,
                        Md3PickerDialogOrientation::Portrait,
                        None,
                        text_scale,
                    );
                    (content_height + 48.0, content_width + 48.0)
                }
            } else {
                (
                    time_picker_mode_height(state.mode, text_scale),
                    current_width,
                )
            };
            transition
                .anim
                .retarget_if_changed(state.mode, to_height_dp, to_width_dp);
        }
        let scheme = theme.map(Md3Theme::color_scheme);
        // WP-31/THEME-03: the builder-stamped effective picker theme
        // wins over the resource field (spawn/sync parity); rebuilds
        // receive a merged theme clone when the two differ.
        let stamped_theme = self
            .effective_themes
            .get(picker)
            .ok()
            .map(|stamp| stamp.data.clone());
        let picker_theme = stamped_theme
            .clone()
            .or_else(|| theme.and_then(|theme| theme.time_picker_theme.clone()))
            .unwrap_or_default();
        let effective_theme_owned = match (&stamped_theme, theme) {
            (Some(data), Some(theme)) if theme.time_picker_theme.as_ref() != Some(data) => {
                let mut merged = theme.clone();
                merged.time_picker_theme.clone_from(&stamped_theme);
                Some(merged)
            }
            _ => None,
        };
        let rebuild_theme = effective_theme_owned.as_ref().or(theme);

        // Switching between the hour and minute rings respawns the markers;
        // the hand and centre dot stay part of the same dial surface.
        let respawned_ring = if let Some((dial, rendered, layout, children)) = self
            .dials
            .iter()
            .find(|(_, dial, _, _)| dial.picker == picker)
            .map(|(entity, dial, layout, children)| {
                (
                    entity,
                    *dial,
                    *layout,
                    children.iter().copied().collect::<Vec<_>>(),
                )
            })
            && rendered.field != state.active_field
            && let Some(theme) = theme
        {
            // Capture the outgoing hand pose so the respawned hand can tween
            // from it instead of snapping to the new ring's stop.
            let hand_from = self
                .hands
                .iter()
                .find(|(_, hand, _, _, _)| hand.picker == picker)
                .map(|(_, _, node, transform, _)| {
                    let length = match node.height {
                        Val::Px(height) => height,
                        _ => TIME_DIAL_RADIUS_DP,
                    };
                    (transform.rotation.as_radians(), length)
                });
            // The outgoing hand stops here: a run it still carries must
            // not repaint the markers despawned below.
            for (_, hand, _, _, animation) in &mut self.hands {
                if hand.picker == picker
                    && let Some(mut animation) = animation
                {
                    animation.active = false;
                }
            }
            for child in children {
                commands.entity(child).despawn();
            }
            spawn_dial_children(commands, dial, theme, picker, state, hand_from, layout);
            commands.entity(dial).insert(Md3TimeDial {
                picker,
                field: state.active_field,
            });
            true
        } else {
            false
        };

        let active_hour = if state.use_24h {
            state.hour
        } else {
            state.display_hour()
        };
        let active_minute = minute_marker(state.minute);

        // The old markers were despawned above; queueing further component
        // commands on them would fail once the despawn is applied.
        if !respawned_ring {
            for (entity, digit, mut background, mut interaction, mut a11y, children, ..) in
                &mut self.digits
            {
                if digit.picker != picker {
                    continue;
                }
                // Empty-initial pickers paint no active marker (WP-11).
                let active = state.value_set
                    && if digit.field.is_hour() {
                        digit.value == active_hour
                    } else {
                        digit.value == active_minute
                    };
                // WP-31/THEME-03: themed dial-marker roles.
                let (background_token, text_token) = picker_theme.dial_digit_colors(active);
                background.0 = background_token.map_or(Color::NONE, |token| {
                    scheme.map_or(Color::NONE, |scheme| scheme.color(token))
                });
                interaction.selected = active;
                interaction.disabled = state.disabled;
                a11y.selected = active;
                a11y.disabled = state.disabled;
                if state.disabled {
                    commands
                        .entity(entity)
                        .insert((InteractionDisabled, Md3Disabled));
                } else {
                    commands
                        .entity(entity)
                        .remove::<(InteractionDisabled, Md3Disabled)>();
                }
                if let Some(token) = background_token {
                    commands
                        .entity(entity)
                        .insert(ThemeBackgroundColor::new(token));
                } else {
                    commands.entity(entity).remove::<ThemeBackgroundColor>();
                }

                for child in children.iter().copied() {
                    if let Ok((_, _, mut color, theme_color, ..)) = self.texts.get_mut(child) {
                        if let Some(scheme) = scheme {
                            color.0 = scheme.color(text_token);
                        }
                        match theme_color {
                            Some(mut theme_color) => theme_color.0 = text_token,
                            None => {
                                commands
                                    .entity(child)
                                    .insert(ThemeTextColor::new(text_token));
                            }
                        }
                    }
                }
            }
        }

        let reduced_motion = theme.is_some_and(|theme| theme.reduced_motion);
        let hand_layout = self
            .dials
            .iter()
            .find_map(|(_, dial, layout, _)| (dial.picker == picker).then_some(*layout))
            .unwrap_or_else(Md3TimeDialLayout::inline);
        for (_entity, hand, mut node, mut transform, animation) in &mut self.hands {
            if hand.picker != picker {
                continue;
            }
            // Empty-initial pickers hide the hand entirely (WP-11/TP4).
            node.display = if state.value_set {
                Display::Flex
            } else {
                Display::None
            };
            let (_left, _top, _width, height, angle) = dial_hand_geometry_with(state, hand_layout);
            match animation {
                Some(mut animation) if !reduced_motion => {
                    // Retarget the 200 ms hand tween from the currently
                    // painted pose; `advance_hands` writes the interpolant.
                    let target_changed = (animation.to_angle - angle).abs() > 1.0e-4
                        || (animation.to_length - height).abs() > 1.0e-3;
                    if target_changed {
                        let current_length = match node.height {
                            Val::Px(value) => value,
                            _ => animation.to_length,
                        };
                        animation.from_angle = transform.rotation.as_radians();
                        animation.to_angle = angle;
                        animation.from_length = current_length;
                        animation.to_length = height;
                        animation.elapsed = 0.0;
                        animation.active = true;
                    }
                    if !animation.active {
                        write_dial_hand(&mut node, &mut transform, angle, height, hand_layout);
                    }
                }
                Some(mut animation) => {
                    animation.from_angle = angle;
                    animation.to_angle = angle;
                    animation.from_length = height;
                    animation.to_length = height;
                    animation.elapsed = 0.0;
                    animation.active = false;
                    write_dial_hand(&mut node, &mut transform, angle, height, hand_layout);
                }
                None => {
                    write_dial_hand(&mut node, &mut transform, angle, height, hand_layout);
                }
            }
        }

        // A running tween repaints the circle itself; respawned markers
        // do not exist yet.
        let tweening = self.hands.iter().any(|(_, hand, _, _, animation)| {
            hand.picker == picker && animation.is_some_and(|a| a.active)
        });
        if let Some(theme) = theme
            && !respawned_ring
            && !tweening
        {
            let field = state.active_field;
            self.paint_selector(
                picker,
                field,
                hand_layout,
                theme,
                bevy::math::Vec2::ZERO,
                state.value_set,
                commands,
            );
        }

        for (entity, button, mut background, mut interaction, mut a11y, dialog_field) in
            &mut self.fields
        {
            if button.picker != picker {
                continue;
            }
            let active = button.field == state.active_field;
            interaction.selected = active;
            interaction.disabled = state.disabled;
            a11y.selected = active;
            a11y.disabled = state.disabled;
            // Dialog fields always paint a tile: selected `primaryContainer`,
            // otherwise `surfaceContainerHighest` (`time_picker.dart:3795-3830`).
            // WP-31/THEME-03: themed hour/minute tile roles.
            let tile_token = if active {
                Some(
                    picker_theme
                        .hour_minute_background_color
                        .unwrap_or(SemanticToken::PrimaryContainer),
                )
            } else if dialog_field.is_some() {
                Some(
                    picker_theme
                        .hour_minute_inactive_background_color
                        .unwrap_or(SemanticToken::SurfaceContainerHighest),
                )
            } else {
                None
            };
            background.0 = tile_token.map_or(Color::NONE, |token| {
                scheme.map_or(Color::NONE, |scheme| scheme.color(token))
            });
            if let Some(token) = tile_token
                && !state.disabled
            {
                commands
                    .entity(entity)
                    .insert(ThemeBackgroundColor::new(token));
            } else {
                commands.entity(entity).remove::<ThemeBackgroundColor>();
            }
            if state.disabled {
                commands
                    .entity(entity)
                    .insert((InteractionDisabled, Md3Disabled));
            } else {
                commands
                    .entity(entity)
                    .remove::<(InteractionDisabled, Md3Disabled)>();
            }
        }

        // Input-mode boxes: keep the typed digits state in step with the
        // picker (unless the last commit was invalid), and paint the
        // focused/error borders at 2 dp while invalid (WP-11/TP4: the
        // error fill is gone — the error text below the tile carries
        // the message).
        for (_, marker, mut field_state, mut background, mut border, ..) in &mut self.input_boxes {
            if marker.picker != picker {
                continue;
            }
            // Empty-initial pickers show empty fields until a pick (WP-11).
            let formatted = if state.value_set {
                state.display_text(marker.field)
            } else {
                String::new()
            };
            let focused = field_state.focused && !state.disabled;
            background.0 = if state.disabled {
                scheme
                    .as_ref()
                    .map_or(Color::NONE, picker_disabled_container)
            } else {
                // WP-31/THEME-03: themed input tile fill.
                let token = picker_theme
                    .input_background_color
                    .unwrap_or(SemanticToken::SurfaceContainerHighest);
                scheme.map_or(Color::NONE, |scheme| scheme.color(token))
            };
            *border = BorderColor::all(if marker.invalid {
                scheme.map_or(Color::NONE, |scheme| scheme.color(SemanticToken::Error))
            } else if focused {
                scheme.map_or(Color::NONE, |scheme| scheme.color(SemanticToken::Primary))
            } else {
                Color::NONE
            });
            // Border width (2 dp focused/error) is owned by the shared
            // text-field decoration sync (`visual_sync`); this sync
            // owns the tile fill + border colour.
            if marker.invalid {
                continue;
            }
            if field_state.value != formatted {
                field_state.value = formatted;
                field_state.cursor = field_state.value.len();
                field_state.selection = None;
            }
        }

        for (
            entity,
            mut text,
            mut color,
            theme_color,
            field,
            badge,
            _button_icon,
            separator,
            action_label,
            help_text,
        ) in &mut self.texts
        {
            if let Some(field) = field {
                // An invalid input keeps the user's typed digits on screen
                // until a valid commit repaints them.
                let skip_invalid_input = !field.dial
                    && matches!(
                        (field.field, hour_invalid, minute_invalid),
                        (Md3TimePickerField::Hour, true, _) | (Md3TimePickerField::Minute, _, true)
                    );
                if field.picker == picker && !skip_invalid_input {
                    // Empty-initial pickers paint empty field texts (WP-11).
                    if !state.value_set {
                        text.0.clear();
                        continue;
                    }
                    // Flutter formats both the dial headline and the input
                    // fields with the picker's 12-hour/24-hour preference
                    // (`time_picker.dart:407-430,2170-2182`).
                    state.display_text(field.field).clone_into(&mut text.0);
                    if field.dial {
                        let active = field.field == state.active_field;
                        // WP-31/THEME-03: themed field label roles.
                        let text_token = if active {
                            picker_theme
                                .hour_minute_selected_text_color
                                .unwrap_or(SemanticToken::OnPrimaryContainer)
                        } else {
                            picker_theme
                                .hour_minute_text_color
                                .unwrap_or(SemanticToken::OnSurface)
                        };
                        if let Some(scheme) = scheme {
                            color.0 = scheme.color(text_token);
                        }
                        match theme_color {
                            Some(mut theme_color) => theme_color.0 = text_token,
                            None => {
                                commands
                                    .entity(entity)
                                    .insert(ThemeTextColor::new(text_token));
                            }
                        }
                    } else if state.disabled {
                        // Input-mode digits paint the solved disabled
                        // tint directly (their binding was removed at
                        // spawn); re-solve it for the current scheme.
                        if let Some(scheme) = scheme {
                            color.0 = picker_disabled_content(&scheme);
                        }
                    } else if theme_color.is_none() {
                        let token = picker_theme
                            .input_text_color
                            .unwrap_or(SemanticToken::OnSurface);
                        if let Some(scheme) = scheme {
                            color.0 = scheme.color(token);
                        }
                        commands.entity(entity).insert(ThemeTextColor::new(token));
                    }
                }
                continue;
            }
            if let Some(help) = help_text
                && help.picker == picker
            {
                // The default help headline follows the presentation:
                // "Select time" (dial) vs "Enter time" (input).
                let key = if state.input_active() {
                    Md3BuiltInLabel::EnterTime
                } else {
                    Md3BuiltInLabel::SelectTime
                };
                let label = theme.map_or_else(
                    || {
                        if state.input_active() {
                            "Enter time"
                        } else {
                            "Select time"
                        }
                    },
                    |theme| md3_builtin_label(&theme.locale, key),
                );
                label.clone_into(&mut text.0);
                continue;
            }
            if let Some(badge) = badge
                && badge.picker == picker
            {
                // Segment halves keep their own `AM`/`PM` label, painted
                // with the selected/unselected day-period label roles
                // (`time_picker.dart:3700-3725`).
                let segment_pm = badge.segment_pm;
                (if segment_pm { "PM" } else { "AM" }).clone_into(&mut text.0);
                // WP-31/THEME-03: themed period segment labels,
                // resolved with the spawn path. Disabled segments
                // paint the solved tint directly (binding removed at
                // spawn), mirroring `spawn_period_segment`.
                if state.disabled {
                    if let Some(scheme) = scheme {
                        color.0 = picker_disabled_content(&scheme);
                    }
                    continue;
                }
                let text_token =
                    period_segment_colors(&picker_theme, segment_pm == state.is_pm()).1;
                if let Some(scheme) = scheme {
                    color.0 = scheme.color(text_token);
                }
                match theme_color {
                    Some(mut theme_color) => theme_color.0 = text_token,
                    None => {
                        commands
                            .entity(entity)
                            .insert(ThemeTextColor::new(text_token));
                    }
                }
            }
            // The input separator and the Cancel/OK action labels
            // paint the solved disabled tint directly at spawn;
            // re-solve it here so a theme change reaches them too.
            if state.disabled
                && (separator.is_some_and(|separator| separator.picker == picker)
                    || action_label.is_some())
                && let Some(scheme) = scheme
            {
                color.0 = picker_disabled_content(&scheme);
            }
        }

        // The day-period badge is an actual button: keep its accessible label
        // and enabled state in step with the 12-hour picker. Segment halves
        // instead keep their own label and paint the selected/unselected
        // day-period fills (`time_picker.dart:3692-3700`).
        for (entity, button, mut background, mut interaction, mut a11y, segment) in
            &mut self.periods
        {
            if button.picker != picker {
                continue;
            }
            if let Some(segment) = segment {
                let segment_pm = segment.pm;
                let selected = segment_pm == state.is_pm();
                interaction.selected = selected;
                interaction.disabled = state.disabled;
                a11y.selected = selected;
                a11y.disabled = state.disabled;
                a11y.label = Some(if segment_pm { "PM" } else { "AM" }.to_owned());
                // WP-31/THEME-03: themed segment fill, resolved with
                // the spawn path (the unselected half paints its themed
                // role when set, transparent otherwise).
                let (background_token, _) = period_segment_colors(&picker_theme, selected);
                background.0 = if state.disabled {
                    scheme
                        .as_ref()
                        .map_or(Color::NONE, picker_disabled_container)
                } else {
                    background_token.map_or(Color::NONE, |token| {
                        scheme
                            .as_ref()
                            .map_or(Color::NONE, |scheme| scheme.color(token))
                    })
                };
                if let Some(token) = background_token
                    && !state.disabled
                {
                    commands
                        .entity(entity)
                        .insert(ThemeBackgroundColor::new(token));
                } else {
                    commands.entity(entity).remove::<ThemeBackgroundColor>();
                }
                if state.disabled {
                    commands
                        .entity(entity)
                        .insert((InteractionDisabled, Md3Disabled));
                } else {
                    commands
                        .entity(entity)
                        .remove::<(InteractionDisabled, Md3Disabled)>();
                }
                continue;
            }
            interaction.disabled = state.disabled;
            a11y.disabled = state.disabled;
            (if state.is_pm() { "PM" } else { "AM" })
                .clone_into(a11y.label.get_or_insert_with(String::new));
            // WP-31/THEME-03: themed period badge fill.
            let badge_token = picker_theme
                .day_period_background_color
                .unwrap_or(SemanticToken::Primary);
            background.0 = if state.disabled {
                scheme
                    .as_ref()
                    .map_or(Color::NONE, picker_disabled_container)
            } else {
                scheme
                    .as_ref()
                    .map_or(Color::NONE, |scheme| scheme.color(badge_token))
            };
            if state.disabled {
                commands
                    .entity(entity)
                    .insert((InteractionDisabled, Md3Disabled))
                    .remove::<ThemeBackgroundColor>();
            } else {
                commands
                    .entity(entity)
                    .remove::<(InteractionDisabled, Md3Disabled)>()
                    .insert(ThemeBackgroundColor::new(badge_token));
            }
        }

        // Mode toggle glyph/label follow the presentation (WP-11):
        // dial showing → keyboard glyph + "Enter time"; input
        // showing → schedule glyph + "Select time".
        for (_, toggle, mut a11y, children) in &mut self.toggles {
            if toggle.picker != picker {
                continue;
            }
            let (icon, label_key) = if state.input_active() {
                (Md3IconId::Schedule, Md3BuiltInLabel::SelectTime)
            } else {
                (Md3IconId::Keyboard, Md3BuiltInLabel::EnterTime)
            };
            if let Some(theme) = theme {
                a11y.label = Some(md3_builtin_label(&theme.locale, label_key).to_owned());
            }
            let glyph = material_symbol_glyph(&icon);
            for child in children.iter().copied() {
                if let Ok((_, mut text, _, _, _, _, mut button_icon, ..)) =
                    self.texts.get_mut(child)
                {
                    glyph.clone_into(&mut text.0);
                    // B22: keep the icon marker in step with the
                    // glyph so the icon font follows mode toggles.
                    if let Some(marker) = button_icon.as_deref_mut()
                        && marker.icon != icon
                    {
                        marker.icon = icon.clone();
                    }
                }
            }
        }

        // Keep the composite `H : MM` readout label on the dial headline in
        // step with the value: the headline paints split `HH`/`MM` text
        // nodes, so hosts resolving targets by the formatted time find the
        // readout through this label (`time_picker.dart:255-338`).
        for (headline_marker, mut a11y) in &mut self.headline_labels {
            if headline_marker.picker == picker {
                if state.value_set {
                    state
                        .headline_label()
                        .clone_into(a11y.label.get_or_insert_with(String::new));
                } else {
                    a11y.label.get_or_insert_with(String::new).clear();
                }
            }
        }

        // Presentation rebuilds (WP-11/TP2): mode toggles respawn the
        // content body (dial ↔ input) through `spawn_time_content`.
        // Without a theme the respawn waits for a later sync; the
        // snapshot is then skipped so the retry is not gated out.
        if !self.content_matches(picker, state) {
            let Some(theme) = rebuild_theme else {
                return;
            };
            self.rebuild_time_content(picker, state, theme, commands);
        }

        commands.entity(picker).insert(Md3TimeVisualSnapshot {
            state,
            hour_invalid,
            minute_invalid,
            scheme,
        });
    }
}
