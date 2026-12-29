//! Cupertino switch extras split out of `switch.rs` for the 1000-line LOC
//! limit: state-resolved outline/icon/label helpers, label/icon spawning, and
//! the shared paint pass (CUP-01).

use super::checkbox::{
    CupertinoStateColor, CupertinoStateNumber, CupertinoStateProperty, CupertinoWidgetStates,
};
use super::shared::{
    CupertinoControlPart, PRESS_TIMEOUT_SECS, PartVisuals, fast_out_slow_in, press_deadline_reached,
};
use super::switch::{
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoSwitchState, SWITCH_INACTIVE_TRACK,
    SWITCH_THUMB_DIAMETER_DP, SWITCH_THUMB_INSET_DP, SWITCH_TRACK_HEIGHT_DP,
    SWITCH_TRACK_OFFSET_DP, SWITCH_TRACK_WIDTH_DP, switch_track_color_at,
    sync_switch_accessibility, write_checked,
};
use crate::components::shared::spawn_text;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::theme::{CupertinoBgColor, CupertinoBorderColor, CupertinoThemeData};
use bevy::color::{Alpha as _, Color};
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::text::{FontWeight, Justify, TextLayout};
use bevy::ui::{
    BackgroundColor, BorderColor, BorderRadius, Display, Node, PositionType, UiRect, Val,
};
use bevy_ui_foundation::color_blend::{srgb_exact_color, srgb_matched_color};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    ControlledOutcome, ControlledSync, DragStartBehavior, MouseCursor, SemanticsProperties,
    reconcile,
};

/// On-label (`|`) colour (`switch.dart:687-691`, default white).
pub const SWITCH_ON_LABEL_COLOR: CupertinoDynamicColor = CupertinoColors::WHITE;

/// Off-label (`O`) colour (`_kOffLabelColor`, `switch.dart:57-66`).
pub const SWITCH_OFF_LABEL_COLOR: CupertinoDynamicColor = CupertinoDynamicColor {
    color: Color::srgba_u8(179, 179, 179, 255),
    dark_color: Color::srgba_u8(179, 179, 179, 255),
    high_contrast_color: Color::srgba_u8(255, 255, 255, 255),
    dark_high_contrast_color: Color::srgba_u8(255, 255, 255, 255),
    elevated_color: Color::srgba_u8(179, 179, 179, 255),
    dark_elevated_color: Color::srgba_u8(179, 179, 179, 255),
    high_contrast_elevated_color: Color::srgba_u8(255, 255, 255, 255),
    dark_high_contrast_elevated_color: Color::srgba_u8(255, 255, 255, 255),
};

/// Default thumb-icon glyph colour (`switch.dart:733`, black).
pub const SWITCH_THUMB_ICON_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::new(Color::BLACK);

/// On-label bar dimensions (`_kOnLabelWidth` / `_kOnLabelHeight`,
/// `switch.dart:51-52`).
pub const SWITCH_ON_LABEL_WIDTH_DP: f32 = 1.0;
/// On-label bar height.
pub const SWITCH_ON_LABEL_HEIGHT_DP: f32 = 10.0;
/// On-label horizontal padding from the track centre (`switch.dart:53`).
pub const SWITCH_ON_LABEL_PADDING_DP: f32 = 11.0;
/// Off-label ring diameter (`_kOffLabelRadius * 2`, `switch.dart:55-56`).
pub const SWITCH_OFF_LABEL_SIZE_DP: f32 = 10.0;
/// Off-label horizontal padding from the track centre (`switch.dart:55`).
pub const SWITCH_OFF_LABEL_PADDING_DP: f32 = 12.0;
/// Default track outline width when `track_outline_color` resolves
/// (`switch.dart:1285`).
pub const SWITCH_DEFAULT_OUTLINE_WIDTH_DP: f32 = 2.0;
/// Default thumb icon glyph size (`switch.dart:1336`).
pub const SWITCH_THUMB_ICON_SIZE_DP: f32 = 16.0;

/// Resolved icon shown on a [`CupertinoSwitch`] thumb (`thumbIcon`,
/// `switch.dart:355-383`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSwitchThumbIcon {
    /// Glyph text rendered inside the thumb.
    pub glyph: &'static str,
    /// Explicit glyph colour; defaults to black (`switch.dart:733`).
    pub color: Option<CupertinoDynamicColor>,
}

impl CupertinoSwitchThumbIcon {
    /// Creates an icon with the default black colour.
    #[must_use]
    pub const fn new(glyph: &'static str) -> Self {
        Self { glyph, color: None }
    }

    /// Sets the icon glyph colour.
    #[must_use]
    pub const fn color(mut self, color: CupertinoDynamicColor) -> Self {
        self.color = Some(color);
        self
    }
}

impl CupertinoSwitchState {
    /// Current reaction (stretch) amount in `0.0..=1.0` for the current
    /// animated position.
    ///
    /// Flutter's reaction is a `CurvedAnimation` over the reaction
    /// controller with `Curves.fastOutSlowIn` and no reverse curve
    /// (`widgets/toggleable.dart` `_reaction`): the same curve shapes
    /// both directions applied to the raw controller value, so a
    /// release from full reaction reads `fastOutSlowIn(raw)` as the
    /// raw value falls — the segment form below (`1 - fos(1 - p)`
    /// into the `from..to` span) reproduces that for uninterrupted
    /// runs.
    #[must_use]
    pub fn reaction_value(&self) -> f32 {
        let progress = self.reaction.progress();
        let eased = if self.reaction.to >= self.reaction.from {
            fast_out_slow_in(progress)
        } else {
            1.0 - fast_out_slow_in(1.0 - progress)
        };
        if self.reaction.is_complete() {
            self.reaction.to
        } else {
            (self.reaction.to - self.reaction.from).mul_add(eased, self.reaction.from)
        }
    }

    /// Starts the reaction towards `target` (`1.0` pressed, `0.0` released)
    /// from the currently rendered reaction value, so retargeting never
    /// jumps.
    pub fn begin_reaction(&mut self, target: f32) {
        self.reaction.from = self.reaction_value();
        self.reaction.to = target;
        self.reaction.elapsed_secs = 0.0;
        self.reaction.completed =
            self.reaction.from.total_cmp(&target) == std::cmp::Ordering::Equal;
    }

    /// Arms the tap-deadline delay for a fresh press: the reaction
    /// starts only once [`PRESS_TIMEOUT_SECS`] elapses in
    /// [`Self::advance`] (or a drag arena win calls
    /// [`Self::start_press_reaction`] first).
    pub(super) const fn arm_press_reaction(&mut self) {
        self.press_secs = 0.0;
        self.reaction_delay_pending = true;
    }

    /// Starts the press reaction now (tap deadline elapsed, or the
    /// drag won the arena — Flutter's `_handleDragStart` forwards the
    /// reaction controller, `switch.dart:632`).
    pub(super) fn start_press_reaction(&mut self) {
        if self.reaction_delay_pending {
            self.reaction_delay_pending = false;
            self.begin_reaction(1.0);
        }
    }

    /// Disarms the tap-deadline delay without starting the reaction
    /// (release/cancel before the deadline: Flutter forwards then
    /// reverses the reaction controller in the same frame on the
    /// arena-winning tap-up, so the thumb never stretches).
    pub(super) const fn cancel_press_reaction(&mut self) {
        self.reaction_delay_pending = false;
        self.press_secs = 0.0;
    }

    /// Accrues held-press time towards the tap deadline; returns
    /// `true` only on the frame the deadline elapses.
    pub(super) fn accrue_press(&mut self, dt_secs: f32) -> bool {
        if !self.reaction_delay_pending || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return false;
        }
        let before = self.press_secs;
        self.press_secs += dt_secs;
        before < PRESS_TIMEOUT_SECS && press_deadline_reached(self.press_secs)
    }

    /// Widget states for this switch with `selected` forced
    /// (`CupertinoWidgetStates` passed to `trackOutlineColor`,
    /// `trackOutlineWidth`, and `thumbIcon` resolution).
    #[must_use]
    pub const fn widget_states_for(&self, selected: bool) -> CupertinoWidgetStates {
        let mut states = CupertinoWidgetStates::NONE;
        if selected {
            states = states.union(CupertinoWidgetStates::SELECTED);
        }
        if self.hovered {
            states = states.union(CupertinoWidgetStates::HOVERED);
        }
        if self.focused {
            states = states.union(CupertinoWidgetStates::FOCUSED);
        }
        if self.disabled {
            states = states.union(CupertinoWidgetStates::DISABLED);
        }
        if self.pressed {
            states = states.union(CupertinoWidgetStates::PRESSED);
        }
        states
    }

    /// Widget states for the committed value.
    #[must_use]
    pub const fn widget_states(&self) -> CupertinoWidgetStates {
        self.widget_states_for(self.value)
    }

    /// Returns the on-label colour for `opacity`, defaulting to white.
    #[must_use]
    pub fn on_label_color_at(&self, opacity: f32) -> CupertinoDynamicColor {
        self.on_label_color
            .unwrap_or(SWITCH_ON_LABEL_COLOR)
            .scaled_alpha(opacity.clamp(0.0, 1.0))
    }

    /// Returns the off-label colour for `opacity`, defaulting to the iOS
    /// grey.
    #[must_use]
    pub fn off_label_color_at(&self, opacity: f32) -> CupertinoDynamicColor {
        self.off_label_color
            .unwrap_or(SWITCH_OFF_LABEL_COLOR)
            .scaled_alpha(opacity.clamp(0.0, 1.0))
    }

    /// Resolves the track outline for `states` as `(colour, width_dp)`.
    #[must_use]
    pub fn resolved_track_outline(
        &self,
        states: CupertinoWidgetStates,
    ) -> (Option<CupertinoDynamicColor>, f32) {
        let Some(color) = self
            .track_outline_color
            .and_then(|property| property.resolve(states))
        else {
            return (None, 0.0);
        };
        let width = self
            .track_outline_width
            .and_then(|property| property.resolve(states))
            .unwrap_or(SWITCH_DEFAULT_OUTLINE_WIDTH_DP);
        let width = positive_or(width, 0.0);
        (Some(color), width)
    }

    /// Resolves the thumb icon for the painted position (`currentValue`
    /// side, `switch.dart:1146`).
    #[must_use]
    pub fn resolved_thumb_icon(&self) -> Option<CupertinoSwitchThumbIcon> {
        let property = self.thumb_icon?;
        let selected = self.position_value() >= 0.5;
        property.resolve(self.widget_states_for(selected))
    }
}

/// Returns the track colour at animated `position`, solved so
/// Bevy's linear compositing over `surface` lands on Flutter's sRGB
/// blend (the inactive track is translucent `secondarySystemFill`,
/// alpha 40/255, over the scaffold: Flutter (234,234,235) over
/// white, unsolved Bevy (240,240,241)).
///
/// The theme-default inactive track (`exact`) uses
/// [`srgb_exact_color`], which moves RGB+alpha to land byte-exact
/// over the assumed scaffold; an explicit host inactive colour uses
/// [`srgb_matched_color`], moving only the alpha so its hue is kept.
/// The solve runs per appearance variant (each variant against its
/// own surface variant), so a runtime light/dark switch re-resolves
/// correctly through the dynamic binding.
pub(super) fn solved_track_color_at(
    position: f32,
    active: CupertinoDynamicColor,
    inactive: CupertinoDynamicColor,
    surface: CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    let exact = inactive == SWITCH_INACTIVE_TRACK;
    let lerped = switch_track_color_at(position, active, inactive);
    let solve = |fg: Color, backdrop: Color| {
        // An opaque lerp result (the fully-on track) paints
        // identically over any backdrop; solving it would only
        // trade RGB for alpha that shifts off-scaffold.
        if fg.alpha() >= 1.0 {
            return fg;
        }
        if exact {
            srgb_exact_color(fg, backdrop, fg.alpha())
        } else {
            srgb_matched_color(fg, backdrop, fg.alpha())
        }
    };
    CupertinoDynamicColor {
        color: solve(lerped.color, surface.color),
        dark_color: solve(lerped.dark_color, surface.dark_color),
        high_contrast_color: solve(lerped.high_contrast_color, surface.high_contrast_color),
        dark_high_contrast_color: solve(
            lerped.dark_high_contrast_color,
            surface.dark_high_contrast_color,
        ),
        elevated_color: solve(lerped.elevated_color, surface.elevated_color),
        dark_elevated_color: solve(lerped.dark_elevated_color, surface.dark_elevated_color),
        high_contrast_elevated_color: solve(
            lerped.high_contrast_elevated_color,
            surface.high_contrast_elevated_color,
        ),
        dark_high_contrast_elevated_color: solve(
            lerped.dark_high_contrast_elevated_color,
            surface.dark_high_contrast_elevated_color,
        ),
    }
}

/// Paints the switch track/thumb colours, thumb geometry, track outline,
/// in-track labels, and thumb icon (`switch.dart:1110-1235`; `rtl` mirrors
/// the geometry and labels).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive paint pass over track, thumb, labels, outline, and thumb icon"
)]
pub(super) fn paint_switch(
    children: &Children,
    part_children: &Query<&Children>,
    state: &CupertinoSwitchState,
    rtl: bool,
    parts: &mut Query<PartVisuals<'_>>,
) {
    let (left, width) = state.thumb_geometry_rtl(rtl);
    let states = state.widget_states();
    let (outline_color, outline_width) = state.resolved_track_outline(states);
    let outline_binding = outline_color.unwrap_or_else(|| CupertinoDynamicColor::new(Color::NONE));
    let visual = state.visual_position(rtl);
    let reaction_fade = 1.0 - state.reaction_value();
    let left_opacity = visual * reaction_fade;
    let right_opacity = (1.0 - visual) * reaction_fade;
    let (on_opacity, off_opacity) = if rtl {
        (right_opacity, left_opacity)
    } else {
        (left_opacity, right_opacity)
    };
    let on_color = state.on_label_color_at(on_opacity);
    let off_color = state.off_label_color_at(off_opacity);
    let on_center_x = if rtl {
        SWITCH_TRACK_OFFSET_DP + SWITCH_TRACK_WIDTH_DP - SWITCH_ON_LABEL_PADDING_DP
    } else {
        SWITCH_TRACK_OFFSET_DP + SWITCH_ON_LABEL_PADDING_DP
    };
    let off_center_x = if rtl {
        SWITCH_TRACK_OFFSET_DP + SWITCH_OFF_LABEL_PADDING_DP
    } else {
        SWITCH_TRACK_OFFSET_DP + SWITCH_TRACK_WIDTH_DP - SWITCH_OFF_LABEL_PADDING_DP
    };
    let center_y = SWITCH_TRACK_HEIGHT_DP.mul_add(0.5, SWITCH_TRACK_OFFSET_DP);
    let thumb_icon = state.resolved_thumb_icon();
    let thumb_icon_color = thumb_icon
        .and_then(|icon| icon.color)
        .unwrap_or(SWITCH_THUMB_ICON_COLOR);
    // The thumb (and its icon) live under the track clip node;
    // expand its children into the paint targets (the clip node
    // itself has no visuals).
    let mut targets: Vec<Entity> = children.iter().copied().collect();
    for child in children.iter().copied() {
        let is_clip = parts
            .get(child)
            .is_ok_and(|(part, ..)| *part == CupertinoControlPart::SwitchTrackClip);
        if is_clip && let Ok(grandchildren) = part_children.get(child) {
            targets.extend(grandchildren.iter().copied());
        }
    }
    for child in targets {
        let Ok((
            part,
            node,
            _background,
            _border,
            binding,
            border_binding,
            text,
            _text_color,
            cupertino_text_color,
            _transform,
        )) = parts.get_mut(child)
        else {
            continue;
        };
        match *part {
            CupertinoControlPart::SwitchTrack => {
                if let Some(mut binding) = binding {
                    binding.0 = solved_track_color_at(
                        state.position_value(),
                        state.active_track_color,
                        state.inactive_track_color,
                        state.surface_color,
                    );
                }
                if let Some(mut border_binding) = border_binding {
                    border_binding.0 = outline_binding;
                }
                if let Some(mut node) = node {
                    node.border = UiRect::all(Val::Px(outline_width));
                }
            }
            CupertinoControlPart::SwitchThumb => {
                if let Some(mut node) = node {
                    node.left = Val::Px(left);
                    node.width = Val::Px(width);
                }
                if let Some(mut binding) = binding {
                    binding.0 = state.current_thumb_color();
                }
            }
            CupertinoControlPart::SwitchOnLabel => {
                if let Some(mut node) = node {
                    node.display = if state.on_off_labels {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    node.left = Val::Px(SWITCH_ON_LABEL_WIDTH_DP.mul_add(-0.5, on_center_x));
                    node.top = Val::Px(SWITCH_ON_LABEL_HEIGHT_DP.mul_add(-0.5, center_y));
                }
                if let Some(mut binding) = binding {
                    binding.0 = on_color;
                }
            }
            CupertinoControlPart::SwitchOffLabel => {
                if let Some(mut node) = node {
                    node.display = if state.on_off_labels {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    node.left = Val::Px(SWITCH_OFF_LABEL_SIZE_DP.mul_add(-0.5, off_center_x));
                    node.top = Val::Px(SWITCH_OFF_LABEL_SIZE_DP.mul_add(-0.5, center_y));
                }
                if let Some(mut border_binding) = border_binding {
                    border_binding.0 = off_color;
                }
            }
            CupertinoControlPart::SwitchThumbIcon => {
                if let Some(mut node) = node {
                    node.display = if thumb_icon.is_some() {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    node.left = Val::Px((width - SWITCH_THUMB_ICON_SIZE_DP).mul_add(0.5, left));
                    node.top = Val::Px(
                        (SWITCH_THUMB_DIAMETER_DP - SWITCH_THUMB_ICON_SIZE_DP)
                            .mul_add(0.5, SWITCH_THUMB_INSET_DP),
                    );
                }
                if let Some(mut text) = text
                    && let Some(icon) = thumb_icon
                {
                    icon.glyph.clone_into(&mut text.0);
                }
                if let Some(mut text_color) = cupertino_text_color {
                    text_color.0 = thumb_icon_color;
                }
            }
            _ => {}
        }
    }
}

/// Spawns the in-track `|` / `O` labels (`switch.dart:1181-1217`) as
/// children of the switch root.
pub(super) fn spawn_switch_labels(
    commands: &mut Commands,
    root: Entity,
    state: &CupertinoSwitchState,
    theme: &CupertinoThemeData,
) {
    let rtl = theme.direction.is_rtl();
    let visual = state.visual_position(rtl);
    let reaction_fade = 1.0 - state.reaction_value();
    let left_opacity = visual * reaction_fade;
    let right_opacity = (1.0 - visual) * reaction_fade;
    let (on_opacity, off_opacity) = if rtl {
        (right_opacity, left_opacity)
    } else {
        (left_opacity, right_opacity)
    };
    let on_color = state.on_label_color_at(on_opacity);
    let off_color = state.off_label_color_at(off_opacity);
    let on_center_x = if rtl {
        SWITCH_TRACK_OFFSET_DP + SWITCH_TRACK_WIDTH_DP - SWITCH_ON_LABEL_PADDING_DP
    } else {
        SWITCH_TRACK_OFFSET_DP + SWITCH_ON_LABEL_PADDING_DP
    };
    let off_center_x = if rtl {
        SWITCH_TRACK_OFFSET_DP + SWITCH_OFF_LABEL_PADDING_DP
    } else {
        SWITCH_TRACK_OFFSET_DP + SWITCH_TRACK_WIDTH_DP - SWITCH_OFF_LABEL_PADDING_DP
    };
    let center_y = SWITCH_TRACK_HEIGHT_DP.mul_add(0.5, SWITCH_TRACK_OFFSET_DP);
    commands.spawn((
        CupertinoControlPart::SwitchOnLabel,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(SWITCH_ON_LABEL_WIDTH_DP.mul_add(-0.5, on_center_x)),
            top: Val::Px(SWITCH_ON_LABEL_HEIGHT_DP.mul_add(-0.5, center_y)),
            width: Val::Px(SWITCH_ON_LABEL_WIDTH_DP),
            height: Val::Px(SWITCH_ON_LABEL_HEIGHT_DP),
            display: if state.on_off_labels {
                Display::Flex
            } else {
                Display::None
            },
            ..Node::default()
        },
        BackgroundColor(theme.resolved_color(&on_color)),
        CupertinoBgColor(on_color),
        Pickable::IGNORE,
        ChildOf(root),
    ));
    commands.spawn((
        CupertinoControlPart::SwitchOffLabel,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(SWITCH_OFF_LABEL_SIZE_DP.mul_add(-0.5, off_center_x)),
            top: Val::Px(SWITCH_OFF_LABEL_SIZE_DP.mul_add(-0.5, center_y)),
            width: Val::Px(SWITCH_OFF_LABEL_SIZE_DP),
            height: Val::Px(SWITCH_OFF_LABEL_SIZE_DP),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(SWITCH_OFF_LABEL_SIZE_DP * 0.5)),
            display: if state.on_off_labels {
                Display::Flex
            } else {
                Display::None
            },
            ..Node::default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(theme.resolved_color(&off_color)),
        CupertinoBorderColor(off_color),
        Pickable::IGNORE,
        ChildOf(root),
    ));
}

/// Spawns the optional thumb icon glyph child (`switch.dart:1334-1347`)
/// under the track clip node (`parent`), in clip-local coordinates.
pub(super) fn spawn_switch_thumb_icon(
    commands: &mut Commands,
    parent: Entity,
    state: &CupertinoSwitchState,
    theme: &CupertinoThemeData,
) {
    let initial_icon = state.resolved_thumb_icon();
    let color = initial_icon
        .and_then(|icon| icon.color)
        .unwrap_or(SWITCH_THUMB_ICON_COLOR);
    let (thumb_left, thumb_width) = state.thumb_geometry_rtl(theme.direction.is_rtl());
    let icon_text = spawn_text(
        commands,
        parent,
        initial_icon.map_or("", |icon| icon.glyph),
        SWITCH_THUMB_ICON_SIZE_DP,
        FontWeight::NORMAL,
        color,
        theme,
    );
    commands.entity(icon_text).insert((
        CupertinoControlPart::SwitchThumbIcon,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px((thumb_width - SWITCH_THUMB_ICON_SIZE_DP).mul_add(0.5, thumb_left)),
            top: Val::Px(
                (SWITCH_THUMB_DIAMETER_DP - SWITCH_THUMB_ICON_SIZE_DP)
                    .mul_add(0.5, SWITCH_THUMB_INSET_DP),
            ),
            width: Val::Px(SWITCH_THUMB_ICON_SIZE_DP),
            height: Val::Px(SWITCH_THUMB_ICON_SIZE_DP),
            display: if initial_icon.is_some() {
                Display::Flex
            } else {
                Display::None
            },
            ..Node::default()
        },
        TextLayout::justify(Justify::Center),
    ));
}

impl CupertinoSwitch {
    /// Deprecated Flutter alias for [`Self::active_track_color`]
    /// (`activeColor`, `switch.dart:195-201`).
    #[must_use]
    pub const fn active_color(self, color: CupertinoDynamicColor) -> Self {
        self.active_track_color(color)
    }

    /// Deprecated Flutter alias for [`Self::inactive_track_color`]
    /// (`trackColor` / `inactiveColor`, `switch.dart:203-212`).
    #[must_use]
    pub const fn inactive_color(self, color: CupertinoDynamicColor) -> Self {
        self.inactive_track_color(color)
    }

    /// Enables the in-track `|`/`O` labels (Flutter
    /// `MediaQuery.onOffSwitchLabelsOf`, `switch.dart:687-692`).
    #[must_use]
    pub const fn on_off_labels(mut self, show: bool) -> Self {
        self.on_off_labels = show;
        self
    }

    /// Sets the on-label colour (`onLabelColor`, default white).
    #[must_use]
    pub const fn on_label_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.on_label_color = Some(color);
        self
    }

    /// Sets the off-label colour (`offLabelColor`, default iOS grey).
    #[must_use]
    pub const fn off_label_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.off_label_color = Some(color);
        self
    }

    /// Sets the state-resolved track outline colour
    /// (`trackOutlineColor`, `switch.dart:301-320`). Without it the track
    /// has no outline.
    #[must_use]
    pub const fn track_outline_color(mut self, color: CupertinoStateColor) -> Self {
        self.track_outline_color = Some(color);
        self
    }

    /// Sets the state-resolved track outline width
    /// (`trackOutlineWidth`, `switch.dart:331-353`); defaults to 2 dp when
    /// an outline colour resolves.
    #[must_use]
    pub const fn track_outline_width(mut self, width: CupertinoStateNumber) -> Self {
        self.track_outline_width = Some(width);
        self
    }

    /// Sets the state-resolved thumb icon (`thumbIcon`,
    /// `switch.dart:355-383`).
    #[must_use]
    pub const fn thumb_icon(
        mut self,
        icon: CupertinoStateProperty<CupertinoSwitchThumbIcon>,
    ) -> Self {
        self.thumb_icon = Some(icon);
        self
    }

    /// Sets an explicit mouse cursor (`mouseCursor`, `switch.dart:387`).
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: MouseCursor) -> Self {
        self.mouse_cursor = Some(cursor);
        self
    }

    /// Sets the drag start behavior (`dragStartBehavior`,
    /// `switch.dart:155`).
    #[must_use]
    pub const fn drag_start_behavior(mut self, behavior: DragStartBehavior) -> Self {
        self.drag_start_behavior = behavior;
        self
    }

    /// Requests keyboard focus at spawn (`autofocus`, `switch.dart:156`).
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }
}

/// Copies whichever side moved since the last `ControlledSync`
/// agreement to the other side, exactly once (F-15).
///
/// Native-led writes adopt into the Cupertino state; own-led writes
/// mirror into `Checked`. Observer writes already adopt the consensus,
/// so this only fires on direct host writes (`state.value = ..`,
/// `state.set_value(..)` without the observer write-back, or a direct
/// `Checked` insert/remove).
///
/// Returns whether either side changed (the caller then repaints).
/// Freeze rules (no `Checkbox`, disabled, no marker) return `false`
/// with the marker untouched.
#[allow(
    clippy::too_many_arguments,
    reason = "step-system facet wiring; each parameter mirrors one switch facet"
)]
pub(super) fn reconcile_switch_checked(
    entity: Entity,
    state: &mut CupertinoSwitchState,
    sync: Option<&mut ControlledSync<bool>>,
    accessibility: Option<&mut Mut<SemanticsProperties>>,
    has_checked: bool,
    has_checkbox: bool,
    commands: &mut Commands,
) -> bool {
    if !has_checkbox || state.disabled {
        return false;
    }
    let Some(sync) = sync else {
        return false;
    };
    let previous_own = state.value;
    let mut changed = false;
    match reconcile(Some(&has_checked), &previous_own, sync) {
        ControlledOutcome::Native(native_value) if native_value != previous_own => {
            let _ = state.set_value(native_value);
            changed = true;
        }
        ControlledOutcome::Own(own_value) => {
            state.animate_position_to(own_value);
            write_checked(commands, entity, own_value);
            changed = true;
        }
        ControlledOutcome::Native(_) | ControlledOutcome::Unchanged(_) => {}
    }
    if state.value != previous_own {
        sync_switch_accessibility(accessibility, state.value, state.disabled);
        commands.trigger(CupertinoSwitchChanged {
            entity,
            value: state.value,
        });
    }
    changed
}
