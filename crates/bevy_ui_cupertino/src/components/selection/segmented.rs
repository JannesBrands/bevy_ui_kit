//! Classic bordered `CupertinoSegmentedControl`, modelled on Flutter's
//! `CupertinoSegmentedControl`.
//!
//! This module owns the widget builder, its runtime state, and the per-frame
//! step system. Shared helpers live in `segmented_shared`, painting in
//! `segmented_paint`, and interaction observers in `segmented_observers`.

use super::segmented_observers::{
    on_classic_segment_activate, on_classic_segment_cancel, on_classic_segment_drag,
    on_classic_segment_focused_input, on_classic_segment_press, on_classic_segment_release,
    on_cupertino_segment_group_value_change,
};
use super::segmented_paint::{
    ClassicSegmentBundle, ClassicSegmentLabel, classic_paint_colors, paint_classic_segments,
};
pub use super::segmented_shared::CupertinoSegmentedChanged;
use super::segmented_shared::{
    CupertinoSegmentLabels, apply_segment_focus_or_disabled, collect_segment_items,
    index_of_segment_value, label_intrinsic_width, segment_changed_event,
    segment_semantics_properties, segment_tab_stop_index, segment_values_and_selected,
    selected_segment_value, sync_segment_accessibility, sync_segment_focus_surface,
    text_layout_width,
};
use super::shared::{
    CupertinoControlPart, PartVisuals, apply_radio_checked_projection, lerp_dynamic_color,
    resized_width, step_context, sync_disabled_surface,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_text_style, project_text_font,
    rtl_row_direction, scaled_size_for_factor,
};
use crate::foundation::{KeyboardScrollExempt, UiMotionConfig, UiOpacity};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoTextColor, CupertinoThemeData,
};
use crate::usize_to_f32;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{Has, With};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, BorderColor, Text, TextColor};
use bevy::text::{
    FontSize, FontWeight, Justify, LetterSpacing, TextFont, TextLayout, TextLayoutInfo,
};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BorderRadius, Checked, ComputedNode, InteractionDisabled, JustifyContent, Node,
    Overflow, PositionType, UiRect, Val,
};
use bevy::ui_widgets::RadioButton as UiRadioButton;
use bevy::ui_widgets::RadioGroup as UiRadioGroup;
use bevy_ui_foundation::{SemanticsProperties, TapSlopGuard, TapSlopTracker};

// ── Segmented control geometry ─────────────────────────────────────────

/// Minimum height of a [`CupertinoSegmentedControl`]
/// (`_kMinSegmentedControlHeight`).
pub const SEGMENTED_CONTROL_MIN_HEIGHT_DP: f32 = 28.0;

/// Outer corner radius of a classic segmented control (`Radius.circular(3)`).
pub const SEGMENTED_CONTROL_RADIUS_DP: f32 = 3.0;

/// Border width of a classic segmented control in logical pixels.
pub const SEGMENTED_CONTROL_BORDER_DP: f32 = 1.0;

/// Default horizontal padding around a classic segmented control
/// (`_kHorizontalItemPadding`).
///
/// Flutter applies it as `Padding` around the *whole* control
/// (`segmented_control.dart:19,544-547`, overridable via the widget's
/// `padding`), never per segment — each segment sizes to the widest
/// child's intrinsic width (`segmented_control.dart:751-767`).
pub const SEGMENTED_CONTROL_PADDING_DP: f32 = 16.0;

/// Shared segment flex basis (border-box) for a widest unwrapped label
/// intrinsic: exactly the intrinsic width, like Flutter's
/// `_calculateChildSize` (`segmented_control.dart:751-767`), which sizes
/// every segment to the widest child's intrinsic width with no
fn segment_basis_for_intrinsic(intrinsic_width: f32) -> f32 {
    if intrinsic_width.is_finite() && intrinsic_width > 0.0 {
        intrinsic_width
    } else {
        0.0
    }
}

/// Duration of the classic segment colour fade (`_kFadeDuration`).
pub const SEGMENTED_CONTROL_FADE_SECS: f32 = 0.165;

/// Default font size of a classic segment label in logical pixels.
///
/// The ambient `DefaultTextStyle` size: Flutter's `textTheme.text`
/// (17 pt — `segmented_control.dart:473-474` copies the ambient style,
/// colour aside). Spawns read the live theme's text size; this
/// constant is the default-theme value hosts compare against.
pub const SEGMENTED_CONTROL_FONT_DP: f32 = 17.0;

// `CupertinoSegmentedChanged` lives in `segmented_shared` (shared by
// both segmented controls) and is re-exported above for the facade.

// ── CupertinoSegmentedControl ─────────────────────────────────────────

/// Per-segment colour fade of a classic segmented control (165 ms,
/// Flutter's `_kFadeDuration` with a linear `AnimationController`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSegmentFade {
    /// Background colour the fade started from.
    pub from_background: CupertinoDynamicColor,
    /// Background colour the fade is heading to.
    pub to_background: CupertinoDynamicColor,
    /// Text colour the fade started from.
    pub from_text: CupertinoDynamicColor,
    /// Text colour the fade is heading to.
    pub to_text: CupertinoDynamicColor,
    /// Seconds elapsed in the fade.
    pub elapsed: f32,
}

impl CupertinoSegmentFade {
    /// Creates a settled fade pinned at the given colours.
    #[must_use]
    pub const fn settled(background: CupertinoDynamicColor, text: CupertinoDynamicColor) -> Self {
        Self {
            from_background: background,
            to_background: background,
            from_text: text,
            to_text: text,
            elapsed: SEGMENTED_CONTROL_FADE_SECS,
        }
    }

    /// Linear fade progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if SEGMENTED_CONTROL_FADE_SECS <= 0.0 {
            1.0
        } else {
            (self.elapsed / SEGMENTED_CONTROL_FADE_SECS).clamp(0.0, 1.0)
        }
    }

    /// Returns `true` once the fade reached its target colours.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.elapsed >= SEGMENTED_CONTROL_FADE_SECS
    }

    /// Background colour at the current fade progress.
    #[must_use]
    pub fn background(&self) -> CupertinoDynamicColor {
        lerp_dynamic_color(self.from_background, self.to_background, self.progress())
    }

    /// Text colour at the current fade progress.
    #[must_use]
    pub fn text_color(&self) -> CupertinoDynamicColor {
        lerp_dynamic_color(self.from_text, self.to_text, self.progress())
    }

    /// Advances the fade; under reduced motion it snaps to the targets.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if self.is_complete() {
            return false;
        }
        if reduced_motion {
            self.elapsed = SEGMENTED_CONTROL_FADE_SECS;
            return true;
        }
        if dt_secs.is_finite() && dt_secs > 0.0 {
            self.elapsed = (self.elapsed + dt_secs).min(SEGMENTED_CONTROL_FADE_SECS);
            return true;
        }
        false
    }
}

/// Default disabled segment text colour (`_kDisableTextColor`,
/// `segmented_control.dart:25`): `(122, 122, 122)` at alpha 115.
pub const SEGMENTED_CONTROL_DISABLED_TEXT_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::new(bevy::color::Color::srgba_u8(122, 122, 122, 115));
// `CupertinoSegmentLabels` lives in `segmented_shared`.

/// Runtime state of a [`CupertinoSegmentedControl`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror Flutter's independent segmented properties and spawn-derived colour bindings"
)]
pub struct CupertinoSegmentedControlState {
    /// Application values in visual order.
    pub values: Vec<u32>,
    /// Index of the selected value inside [`Self::values`], or `None`
    /// for no selection (Flutter's null `groupValue`).
    pub selected_index: Option<usize>,
    /// Whether the whole control ignores input.
    pub disabled: bool,
    /// Values of individually disabled segments.
    pub disabled_segments: Vec<u32>,
    /// Per-segment colour fades, parallel to [`Self::values`].
    pub segment_fades: Vec<CupertinoSegmentFade>,
    /// Fill of the selected segment (Flutter's `selectedColor`;
    /// default theme primary at spawn).
    pub selected_color: CupertinoDynamicColor,
    /// Fill of unselected segments and text colour of the selected
    /// segment (Flutter's `unselectedColor`; default theme primary
    /// contrasting colour at spawn).
    pub unselected_color: CupertinoDynamicColor,
    /// Border/separator colour (Flutter's `borderColor`; default
    /// theme primary at spawn).
    pub border_color: CupertinoDynamicColor,
    /// Fill of the pressed unselected segment (Flutter's
    /// `pressedColor`; default theme primary at 20 % at spawn).
    pub pressed_color: CupertinoDynamicColor,
    /// Explicit disabled fill (Flutter's `disabledColor`), or `None`
    /// for the derived table (selected: `unselected_color` with
    /// readable text when the disabled text colour is also the
    /// default, else `selected_color` at 50 %; unselected:
    /// `unselected_color`).
    pub disabled_color: Option<CupertinoDynamicColor>,
    /// Text colour of disabled segments (Flutter's
    /// `disabledTextColor`).
    pub disabled_text_color: CupertinoDynamicColor,
    /// Segment currently pressed (pointer down), repainted with
    /// `pressed_color` while unselected.
    pub pressed_index: Option<usize>,
    /// Authored minimum control height in logical pixels (Flutter's
    /// `_kMinSegmentedControlHeight` floor; the laid-out height grows
    /// past it with taller label content).
    pub height: f32,
    /// Laid-out root width in logical pixels, adopted from the root's
    /// `ComputedNode` by the step system (`0.0` until layout resolves
    /// one). Post-layout adoption replaces spawn-time guesses for the
    /// equal-segment width every segment shares.
    pub width: f32,
    /// Laid-out per-segment widths in logical pixels, adopted from
    /// each segment's `ComputedNode` by the step system (parallel to
    /// `values`; `0.0` until layout resolves).
    ///
    /// Their maximum is the fallback shared basis for hand-built states
    /// without labels; labelled controls derive the equal widest-label
    /// basis from the internal intrinsic basis instead
    /// (`segmented_control.dart:751-766`).
    pub segment_widths: Vec<f32>,
    /// Whether the control's width is tight (laid out under a
    /// stretched/tight parent wider than its intrinsic basis): every
    /// segment then takes an equal share of the available width
    /// (`_calculateChildSize`, `segmented_control.dart:751-767`).
    pub width_is_tight: bool,
    /// Whether the laid-out width resolved *narrower* than the
    /// intrinsic total (a loose parent clamped the control): every
    /// segment then takes an equal share of the available width,
    /// like Flutter's `_calculateChildSize` cap at
    /// `maxWidth / childCount` under loose constraints.
    pub width_is_clamped: bool,
    /// Shared segment flex basis (border-box) at the current effective
    /// text scale: the widest label's unwrapped intrinsic width
    /// (CUP-16/17 basis).
    ///
    /// Post-layout adoption may only raise it from measured layouts (a
    /// wrapped measurement must never shrink it); a text-scale/theme
    /// change recomputes it.
    pub(super) intrinsic_basis: f32,
    /// Whether [`Self::disabled_text_color`] is the spawn default (no
    /// explicit `disabledTextColor`): the default colour takes the
    /// exact solve at paint time, an explicitly authored colour the
    /// matched-alpha solve so its RGB stays verbatim.
    pub(super) disabled_text_color_from_default: bool,
    /// Whether [`Self::selected_color`] was derived from the theme
    /// primary colour at spawn (no explicit `selectedColor`): the
    /// step system re-derives it on runtime `primary_color` changes.
    pub(super) selected_color_from_primary: bool,
    /// Whether [`Self::unselected_color`] was derived from the theme
    /// primary contrasting colour at spawn (no explicit
    /// `unselectedColor`): re-derived on runtime primary changes.
    pub(super) unselected_color_from_contrasting: bool,
    /// Whether [`Self::border_color`] was derived from the theme
    /// primary colour at spawn (no explicit `borderColor`).
    pub(super) border_color_from_primary: bool,
    /// Whether [`Self::pressed_color`] was derived from the theme
    /// primary colour at spawn (no explicit `pressedColor`).
    pub(super) pressed_color_from_primary: bool,
    /// Theme scaffold colour the translucent fills/text are solved
    /// against at paint time (the assumed backdrop); refreshed on
    /// theme changes so a scaffold edit re-solves the paint.
    pub(super) scaffold_color: CupertinoDynamicColor,
}

impl CupertinoSegmentedControlState {
    /// Currently selected application value.
    #[must_use]
    pub fn selected_value(&self) -> Option<u32> {
        selected_segment_value(&self.values, self.selected_index)
    }

    /// Selects by application value and reports whether the index changed.
    pub fn select_value(&mut self, value: u32) -> bool {
        let Some(index) = index_of_segment_value(&self.values, value) else {
            return false;
        };
        self.select_index(index)
    }

    /// Target settled `(background, text)` colours of segment
    /// `index` (`getBackgroundColor`/`getTextColor`,
    /// `segmented_control.dart:430-460`): disabled segments paint the
    /// disabled table, selected segments the selected fill with the
    /// unselected colour as text, and vice versa.
    #[must_use]
    pub fn segment_colors(&self, index: usize) -> (CupertinoDynamicColor, CupertinoDynamicColor) {
        self.segment_colors_for(index, self.selected_index == Some(index))
    }

    /// `segment_colors` for an explicit selection state (fade retargets).
    fn segment_colors_for(
        &self,
        index: usize,
        selected: bool,
    ) -> (CupertinoDynamicColor, CupertinoDynamicColor) {
        let Some(&value) = self.values.get(index) else {
            return (self.unselected_color, self.selected_color);
        };
        if self.is_segment_disabled(value) {
            if let Some(color) = self.disabled_color {
                return (color, self.disabled_text_color);
            }
            // Flutter's derived disabled table exactly (decision:
            // parity over the earlier audit's readable pairing keep):
            // selected at 50 % alpha, unselected at the unselected
            // colour, both under the disabled text colour (solved
            // against the fill at paint time).
            let background = if selected {
                self.selected_color.with_alpha(0.5)
            } else {
                self.unselected_color
            };
            return (background, self.disabled_text_color);
        }
        if selected {
            (self.selected_color, self.unselected_color)
        } else {
            (self.unselected_color, self.selected_color)
        }
    }

    /// Retargets every segment fade at a new selection (`next` index),
    /// from the currently painted colours so a mid-fade reselection
    /// never jumps.
    fn retarget_fades(&mut self, next: Option<usize>) {
        let previous = self.selected_index;
        let mut fades = Vec::with_capacity(self.values.len());
        for position in 0..self.values.len() {
            let (current_bg, from_text) = self.segment_fades.get(position).map_or_else(
                || self.segment_colors_for(position, previous == Some(position)),
                |fade| (fade.background(), fade.text_color()),
            );
            // Flutter's newly selected segment fades from the pressed
            // colour, not its unselected fill: `didUpdateWidget`
            // assigns `_forwardBackgroundColorTween` (pressed →
            // selected) and forwards from 0
            // (`segmented_control.dart:343,386-397`), so the fill
            // starts at 20 % primary alpha at the tap. The
            // deselecting segment's reverse tween (selected →
            // unselected) already matches a from-current fade.
            let from_bg = if next == Some(position)
                && self
                    .values
                    .get(position)
                    .is_some_and(|value| !self.is_segment_disabled(*value))
            {
                self.pressed_color
            } else {
                current_bg
            };
            let (to_bg, to_text) = self.segment_colors_for(position, next == Some(position));
            fades.push(CupertinoSegmentFade {
                from_background: from_bg,
                to_background: to_bg,
                from_text,
                to_text,
                elapsed: 0.0,
            });
        }
        self.segment_fades = fades;
    }

    /// Selects by index and reports whether the index changed.
    ///
    /// Retargets every segment's 165 ms colour fade from its currently
    /// painted colours, so a mid-fade reselection never jumps.
    pub fn select_index(&mut self, index: usize) -> bool {
        if index >= self.values.len() || self.selected_index == Some(index) {
            return false;
        }
        self.retarget_fades(Some(index));
        self.selected_index = Some(index);
        true
    }

    /// Clears the selection (null `groupValue`) and reports whether
    /// it changed.
    pub fn clear_selection(&mut self) -> bool {
        if self.selected_index.is_none() {
            return false;
        }
        self.retarget_fades(None);
        self.selected_index = None;
        true
    }

    /// Advances every segment colour fade and reports whether any fade
    /// changed this frame (so callers repaint only while needed).
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let mut changed = false;
        for fade in &mut self.segment_fades {
            changed |= fade.advance(dt_secs, reduced_motion);
        }
        changed
    }

    /// Returns `true` when `value` may not be activated.
    #[must_use]
    pub fn is_segment_disabled(&self, value: u32) -> bool {
        self.disabled || self.disabled_segments.contains(&value)
    }

    /// Builds the semantic change event for the current selection.
    #[must_use]
    pub fn changed_event(&self, entity: Entity) -> Option<CupertinoSegmentedChanged> {
        segment_changed_event(entity, &self.values, self.selected_index)
    }
}

// `paint_classic_segments` lives in `segmented_paint` (WP-10 split).
/// Builder for a classic bordered `iOS` segmented control.
///
/// Items are `(value, label)` pairs rendered in insertion order. Exactly one
/// value is selected by the control; activating a segment emits
/// [`CupertinoSegmentedChanged`] on the control root.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoSegmentedControl {
    items: Vec<(u32, String)>,
    group_value: Option<u32>,
    disabled: bool,
    disabled_segments: Vec<u32>,
    height: f32,
    padding: f32,
    selected_color: Option<CupertinoDynamicColor>,
    unselected_color: Option<CupertinoDynamicColor>,
    border_color: Option<CupertinoDynamicColor>,
    pressed_color: Option<CupertinoDynamicColor>,
    disabled_color: Option<CupertinoDynamicColor>,
    disabled_text_color: Option<CupertinoDynamicColor>,
}

impl CupertinoSegmentedControl {
    /// Creates a control from `(value, label)` items with an optional initial
    /// selection.
    #[must_use]
    pub fn new<I, S>(items: I, group_value: Option<u32>) -> Self
    where
        I: IntoIterator<Item = (u32, S)>,
        S: Into<String>,
    {
        Self {
            items: collect_segment_items(items),
            group_value,
            disabled: false,
            disabled_segments: Vec::new(),
            height: SEGMENTED_CONTROL_MIN_HEIGHT_DP,
            padding: SEGMENTED_CONTROL_PADDING_DP,
            selected_color: None,
            unselected_color: None,
            border_color: None,
            pressed_color: None,
            disabled_color: None,
            disabled_text_color: None,
        }
    }

    /// Disables the whole control.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Disables one segment value.
    #[must_use]
    pub fn disabled_segment(mut self, value: u32) -> Self {
        self.disabled_segments.push(value);
        self
    }

    /// Sets the control height in logical pixels.
    #[must_use]
    pub const fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Sets the horizontal padding around the control in logical pixels.
    #[must_use]
    pub const fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Overrides the selected segment fill (Flutter's `selectedColor`;
    /// default theme primary).
    #[must_use]
    pub const fn selected_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.selected_color = Some(color);
        self
    }

    /// Overrides the unselected fill / selected text colour
    /// (Flutter's `unselectedColor`; default theme primary
    /// contrasting colour).
    #[must_use]
    pub const fn unselected_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.unselected_color = Some(color);
        self
    }

    /// Overrides the border/separator colour (Flutter's
    /// `borderColor`; default theme primary).
    #[must_use]
    pub const fn border_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Overrides the pressed segment fill (Flutter's `pressedColor`;
    /// default theme primary at 20 %).
    #[must_use]
    pub const fn pressed_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.pressed_color = Some(color);
        self
    }

    /// Overrides the disabled segment fill (Flutter's `disabledColor`).
    #[must_use]
    pub const fn disabled_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.disabled_color = Some(color);
        self
    }

    /// Overrides the disabled segment text colour (Flutter's
    /// `disabledTextColor`).
    #[must_use]
    pub const fn disabled_text_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.disabled_text_color = Some(color);
        self
    }

    /// Spawns the control as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        debug_assert!(
            self.items.len() >= 2,
            "a segmented control needs at least two children"
        );
        let (values, selected_index) = segment_values_and_selected(&self.items, self.group_value);
        // Colour cascade (`segmented_control.dart:306-331`): explicit
        // fields win, else theme primary / primaryContrasting, pressed
        // at 20 % of primary, disabled text at the Flutter default.
        let primary = theme.primary_color;
        let selected_color = self.selected_color.unwrap_or(primary);
        let unselected_color = self
            .unselected_color
            .unwrap_or(theme.primary_contrasting_color);
        let border_color = self.border_color.unwrap_or(primary);
        let pressed_color = self
            .pressed_color
            .unwrap_or_else(|| primary.with_alpha(0.2));
        // Widest label intrinsic at the current text scale: the
        // shared segment flex basis under loose constraints
        // (CUP-16/17 basis).
        let spawn_font_size = theme.scaled_font_size(theme.text_theme.text.font_size);
        let spawn_intrinsic_basis = segment_basis_for_intrinsic(
            self.items
                .iter()
                .map(|(_, label)| label_intrinsic_width(label, spawn_font_size, None))
                .fold(0.0_f32, f32::max),
        );
        let state = CupertinoSegmentedControlState {
            values,
            selected_index,
            disabled: self.disabled,
            disabled_segments: self.disabled_segments.clone(),
            segment_fades: Vec::new(),
            selected_color,
            unselected_color,
            border_color,
            pressed_color,
            disabled_color: self.disabled_color,
            disabled_text_color: self
                .disabled_text_color
                .unwrap_or(SEGMENTED_CONTROL_DISABLED_TEXT_COLOR),
            pressed_index: None,
            height: self.height,
            width: 0.0,
            segment_widths: vec![0.0; self.items.len()],
            width_is_tight: false,
            width_is_clamped: false,
            intrinsic_basis: spawn_intrinsic_basis,
            disabled_text_color_from_default: self.disabled_text_color.is_none(),
            selected_color_from_primary: self.selected_color.is_none(),
            unselected_color_from_contrasting: self.unselected_color.is_none(),
            border_color_from_primary: self.border_color.is_none(),
            pressed_color_from_primary: self.pressed_color.is_none(),
            scaffold_color: theme.scaffold_background_color,
        };
        let mut state = state;
        let segment_fades = (0..state.values.len())
            .map(|index| {
                let (background, text) = state.segment_colors(index);
                CupertinoSegmentFade::settled(background, text)
            })
            .collect();
        state.segment_fades = segment_fades;
        let enabled_flags: Vec<bool> = state
            .values
            .iter()
            .map(|value| !state.is_segment_disabled(*value))
            .collect();
        let tab_stop = segment_tab_stop_index(&enabled_flags, state.selected_index);
        // Spawn paints the solved colours directly (see
        // `classic_paint_colors`); the step system's paint would
        // only reach them on a later triggering frame.
        let spawn_segment_colors: Vec<(CupertinoDynamicColor, CupertinoDynamicColor)> =
            (0..state.values.len())
                .map(|index| {
                    let (bg, text) = state.segment_colors(index);
                    let selected = state.selected_index == Some(index);
                    classic_paint_colors(&state, state.values[index], selected, &bg, &text)
                })
                .collect();

        let root = commands
            .spawn((
                state,
                // WP-10 consolidation: the classic control is a Bevy
                // `RadioGroup` (one exclusivity/roving owner for the
                // `RadioButton` segments), exactly like the radio
                // group owner in `radio/group.rs`.
                UiRadioGroup,
                // WP-7 follow-up: segment arrow keys stay with the
                // control while focus is on a segment (foundation
                // keyboard scrolling skips exempt subtrees).
                KeyboardScrollExempt,
                CupertinoSegmentLabels::from_items(&self.items),
                Node {
                    // Intrinsic width (auto): segments carry `flex_grow: 0`
                    // with the widest label's intrinsic width plus the
                    // as their shared flex basis (CUP-16),
                    // so the control shrink-wraps to the widest child
                    // times the count like Flutter; only a tight
                    // (parent-stretched) root changes the step system's
                    // basis to the equal available share.
                    //
                    // Height is the Flutter floor, not a tight size:
                    // `_calculateChildSize` takes
                    // `max(_kMinSegmentedControlHeight, childHeight)`
                    // (`segmented_control.dart:751-767`), so taller
                    // labels/text scaling grow the control instead of
                    // clipping at a hard 28 dp (re-audit C-28).
                    height: Val::Auto,
                    min_height: Val::Px(self.height),
                    // RTL spawn: segment order mirrors (Flutter
                    // `segmented_control.dart:809-814`).
                    flex_direction: rtl_row_direction(theme.direction),
                    align_items: AlignItems::Stretch,
                    // Flutter wraps the control in `_kHorizontalItemPadding`
                    // (16 dp) and centers the intrinsic box inside it.
                    margin: UiRect::horizontal(Val::Px(self.padding)),
                    // The outer frame is the root outline below
                    // (centred on the box edge, following the 3dp
                    // radius), so no border consumes layout width
                    // and the total stays the Flutter box width
                    // (segmented_control.dart:836-851).
                    border_radius: BorderRadius::all(Val::Px(SEGMENTED_CONTROL_RADIUS_DP)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                BorderColor::all(theme.resolved_color(&border_color)),
                CupertinoBorderColor(border_color),
                BackgroundColor(theme.resolved_color(&unselected_color)),
                CupertinoBgColor(unselected_color),
                ChildOf(parent),
            ))
            .id();
        if self.disabled {
            // Explicit disabled colours paint the segments; the root
            // only gates interaction (no opacity dim).
            commands.entity(root).insert(InteractionDisabled);
        }

        // Flutter's `_calculateChildSize` gives every segment the widest
        // label's intrinsic width (`segmented_control.dart:751-767`),
        // shrink-wrapping under loose constraints. Spawn the shared
        // intrinsic as every segment's flex basis with `flex_grow: 0`
        // (CUP-16): growth beyond that basis is capped, and the step
        // system applies the tight/loose Flutter split once layout is
        // known.
        let intrinsic_basis = spawn_intrinsic_basis;
        for (index, (value, label)) in self.items.iter().enumerate() {
            let selected = selected_index == Some(index);
            let (background, text_color) = spawn_segment_colors[index];
            let mut node = Node {
                // Flutter sizes every segment to the widest child's
                // intrinsic width; `flex_grow: 0` with that shared basis
                // keeps the control at its intrinsic width instead of
                // stretching into a loose parent (CUP-16).
                // `flex_shrink: 0` keeps a constrained row from
                // squeezing segments below it and wrapping their
                // labels — the step system re-asserts both.
                flex_grow: 0.0,
                flex_shrink: 0.0,
                flex_basis: Val::Px(intrinsic_basis),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                // No per-segment `padding` (CUP-07): `_kHorizontalItemPadding`
                // pads the whole control (the root margin above); the
                // centred label sits inside the border-box basis.
                ..Node::default()
            };
            // Side strokes ride on the segment outline below (centred
            // on each edge, consuming no layout width), so the node
            // border stays zero on the sides. `min_width: 0` still
            // lets a tight narrow parent shrink the basis below the
            // label so it wraps like Flutter's child Text.
            node.min_width = Val::Px(0.0);
            let segment_enabled = !self.disabled && !self.disabled_segments.contains(value);
            let segment = commands
                .spawn(ClassicSegmentBundle {
                    part: CupertinoControlPart::Segment(*value),
                    background: BackgroundColor(theme.resolved_color(&background)),
                    background_binding: CupertinoBgColor(background),
                    // The separator colour is bound (like the segment
                    // fills) so a theme flip re-resolves it instead of
                    // leaving the spawn-time colour stale (WP-10/C24);
                    // the zero-width sides paint nothing.
                    border: BorderColor::all(theme.resolved_color(&border_color)),
                    border_binding: CupertinoBorderColor(border_color),
                    radio_button: UiRadioButton,
                    tap_slop_guard: TapSlopGuard,
                    tap_slop_tracker: TapSlopTracker::default(),
                    picking_interaction: PickingInteraction::default(),
                    pickable: Pickable::default(),
                    // No focus halo: Flutter paints none on classic
                    // segments (re-audit C-47).
                    accessibility: segment_semantics_properties(label, selected, !segment_enabled),
                    node,
                    child_of: ChildOf(root),
                })
                .id();
            // Centred label child at its natural line height (Flutter's
            // `Center` + child Text, `segmented_control.dart:483`): the
            // container's alignment centres the natural line box, so
            // baselines match Flutter's paragraph centring at any size.
            commands.spawn((
                ClassicSegmentLabel,
                Text::new(label.clone()),
                TextFont {
                    // Ambient text style (re-audit C-28): Flutter
                    // copies the `DefaultTextStyle` size/weight
                    // (`segmented_control.dart:473-474`), which
                    // `CupertinoApp` installs from
                    // `textTheme.textStyle` — the theme `text`
                    // style (17 pt regular by default), not a
                    // hard-coded 14 pt. WP-26-5/CUP-F01: the
                    // style's font handle, slant, features, and
                    // variations ride along.
                    font: theme.text_theme.text.font_source(),
                    font_size: FontSize::Px(theme.text_theme.text.font_size),
                    weight: FontWeight(theme.text_theme.text.font_weight),
                    style: theme.text_theme.text.font_style.unwrap_or_default(),
                    font_features: theme
                        .text_theme
                        .text
                        .font_features
                        .clone()
                        .unwrap_or_default(),
                    font_variations: theme.text_theme.text.resolved_font_variations(),
                    ..TextFont::default()
                },
                // Flutter copies the ambient `DefaultTextStyle`
                // (colour aside, `cupertino/segmented_control.dart:473-474`);
                // `CupertinoApp` installs `textTheme.textStyle`
                // there (`cupertino/app.dart:597`), so the bound
                // tracking is the theme `text` style's (-0.41,
                // `cupertino/text_theme.dart:23`). Bevy has no
                // ambient text style, so the theme style is read
                // directly.
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
                TextLayout::justify(Justify::Center),
                TextColor(theme.resolved_color(&text_color)),
                CupertinoTextColor(text_color),
                Pickable::IGNORE,
                Node::default(),
                ChildOf(segment),
            ));
            // Bevy `Checked` projection of the spawn selection (the
            // step system keeps it in sync with programmatic writes).
            if selected {
                commands.entity(segment).insert(Checked);
            }
            // Roving tab stop only when enabled (runtime flips are
            // synced by the step system). Disabled segments paint
            // through the colour table — no opacity dim.
            apply_segment_focus_or_disabled(
                commands,
                segment,
                segment_enabled,
                tab_stop == Some(index),
            );
            commands
                .entity(segment)
                .observe(on_classic_segment_press)
                .observe(on_classic_segment_release)
                .observe(on_classic_segment_cancel)
                .observe(on_classic_segment_drag)
                .observe(on_classic_segment_activate)
                .observe(on_classic_segment_focused_input);
        }

        // Separator lines at the segment boundaries (Flutter's
        // centred segment-rect strokes): spawned after every
        // segment so they paint above the fills, centred on each
        // boundary, full height; the step layout pass repositions
        // them as the basis adopts.
        for index in 1..self.items.len() {
            commands.spawn((
                CupertinoControlPart::SegmentSeparator,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(
                        usize_to_f32(index)
                            .mul_add(intrinsic_basis, -0.5 * SEGMENTED_CONTROL_BORDER_DP),
                    ),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Px(SEGMENTED_CONTROL_BORDER_DP),
                    ..Node::default()
                },
                BackgroundColor(theme.resolved_color(&border_color)),
                CupertinoBgColor(border_color),
                Pickable::IGNORE,
                ChildOf(root),
            ));
        }

        // Outer frame as an inset overlay border (Flutter strokes
        // each segment rect centred on its edge,
        // `segmented_control.dart:836-851`): an absolute border-only
        // node following the 3dp radius, so the frame is rounded
        // without consuming layout width and segment content boxes
        // stay the full intrinsic basis.
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                border: UiRect::all(Val::Px(SEGMENTED_CONTROL_BORDER_DP)),
                border_radius: BorderRadius::all(Val::Px(SEGMENTED_CONTROL_RADIUS_DP)),
                ..Node::default()
            },
            BorderColor::all(theme.resolved_color(&border_color)),
            CupertinoBorderColor(border_color),
            // Above the corner occluders (foundation ZIndex 1000):
            // the frame stroke itself is never cut by them.
            bevy::ui::ZIndex(1001),
            Pickable::IGNORE,
            ChildOf(root),
        ));

        // Corner occluders cut the segment fills along the 3dp
        // frame arc; the backdrop is the scaffold colour the
        // control sits on.
        bevy_ui_foundation::spawn_shape_clip_occluders(
            commands,
            root,
            [SEGMENTED_CONTROL_RADIUS_DP; 4],
            theme.resolved_scaffold_background_color(),
        );

        // Bevy `RadioGroup` proposals (clicks, focused Space/Enter,
        // group-focused arrows/Home/End) land here and are applied by
        // the single segmented selection routine.
        commands
            .entity(root)
            .observe(on_cupertino_segment_group_value_change);

        root
    }
}

impl Default for CupertinoSegmentedControl {
    fn default() -> Self {
        Self::new(Vec::<(u32, String)>::new(), None)
    }
}

// The classic segment observers (press feedback, Bevy `RadioGroup`
// proposals, semantic activation, item-focused arrows) live in
// `segmented_observers` (WP-10 split); the paint lives in
// `segmented_paint`.

/// Advances classic segmented-control colour fades and syncs per-segment state.
///
/// Syncs each segment's focus surface (tab stop iff the segment is enabled),
/// its accessibility and Bevy `Checked` state, the post-layout width
/// adoption, and the runtime RTL row/separator mirroring. The RTL work also
/// covers programmatic `select_index`/`select_value` writes, which no
/// observer sees.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-frame sync of fade, focus, a11y, checked, width, and RTL state"
)]
pub(super) fn step_cupertino_classic_segment_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut controls: Query<(
        Entity,
        &mut CupertinoSegmentedControlState,
        Option<&CupertinoSegmentLabels>,
        &Children,
        Has<InteractionDisabled>,
        Option<&UiOpacity>,
        Option<&ComputedNode>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    mut segments: Query<(
        Entity,
        &CupertinoControlPart,
        Option<&TabIndex>,
        Has<Checked>,
        Option<&mut SemanticsProperties>,
        Has<InteractionDisabled>,
        Option<&UiOpacity>,
        Option<&ComputedNode>,
    )>,
    segment_children: Query<&Children>,
    label_marker: Query<(), With<ClassicSegmentLabel>>,
    mut occluders: Query<&mut bevy_ui_foundation::ClipCornerOccluder>,
    label_layouts: Query<&TextLayoutInfo>,
    mut fonts: Query<&mut TextFont>,
    mut spacings: Query<&mut LetterSpacing>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    mut commands: Commands,
) {
    let step = step_context(time.as_deref(), theme.as_deref(), motion.as_deref());
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    // WP-16 live text scaling, WP-3 subtree gate: re-derive from
    // the bound ambient text style (`theme.text_theme.text`,
    // re-audit C-28) whenever a scale input changed (idle frames
    // write nothing); the factor resolves per segment entity.
    let scale_dirty = scale_inputs.dirty(
        theme_changed,
        theme
            .as_deref()
            .map(CupertinoThemeData::effective_text_scale),
    );
    for (
        root,
        mut state,
        labels,
        children,
        has_interaction_disabled,
        root_opacity,
        root_computed,
    ) in &mut controls
    {
        // WP-26-5/CUP-F02: direction resolves through the nearest
        // scope governing this control for the row flip below.
        // Runtime disabled flips mirror onto the root surface (and
        // repaint) in both directions.
        // Disabled colours paint explicitly per segment, so the root
        // surface tracks only `InteractionDisabled`.
        let surface_changed = sync_disabled_surface(
            &mut commands,
            root,
            state.disabled,
            has_interaction_disabled,
            root_opacity,
            false,
        );
        if surface_changed {
            paint_classic_segments(
                children,
                &state,
                &mut parts,
                &label_marker,
                &segment_children,
                &mut commands,
            );
        }
        // Primary-colour refresh: spawn-derived colours copied the
        // theme primary *value*, so re-derive the flagged ones (and
        // settle the per-segment fades at the new colours) on runtime
        // primary changes. Root border/background bindings follow via
        // deferred inserts.
        if theme_changed && let Some(theme) = theme.as_deref() {
            let selected_changed =
                state.selected_color_from_primary && state.selected_color != theme.primary_color;
            let unselected_changed = state.unselected_color_from_contrasting
                && state.unselected_color != theme.primary_contrasting_color;
            let border_changed =
                state.border_color_from_primary && state.border_color != theme.primary_color;
            let pressed_color = theme.primary_color.with_alpha(0.2);
            let pressed_changed =
                state.pressed_color_from_primary && state.pressed_color != pressed_color;
            let colors_changed =
                selected_changed || unselected_changed || border_changed || pressed_changed;
            if selected_changed {
                state.selected_color = theme.primary_color;
            }
            if unselected_changed {
                state.unselected_color = theme.primary_contrasting_color;
            }
            if border_changed {
                state.border_color = theme.primary_color;
            }
            if pressed_changed {
                state.pressed_color = pressed_color;
            }
            let scaffold_changed = state.scaffold_color != theme.scaffold_background_color;
            if scaffold_changed {
                state.scaffold_color = theme.scaffold_background_color;
            }
            if colors_changed {
                let fades: Vec<CupertinoSegmentFade> = (0..state.values.len())
                    .map(|index| {
                        let (background, text) = state.segment_colors(index);
                        CupertinoSegmentFade::settled(background, text)
                    })
                    .collect();
                state.segment_fades = fades;
                commands.entity(root).insert((
                    CupertinoBgColor(state.unselected_color),
                    BackgroundColor(theme.resolved_color(&state.unselected_color)),
                    CupertinoBorderColor(state.border_color),
                    BorderColor::all(theme.resolved_color(&state.border_color)),
                ));
            }
            if scaffold_changed {
                // Corner occluders paint the scaffold outside the
                // frame arc; recolour them with the scaffold.
                let backdrop = theme.resolved_scaffold_background_color().to_linear();
                for child in children.iter().copied() {
                    if let Ok(mut occluder) = occluders.get_mut(child) {
                        occluder.color = backdrop;
                    }
                }
            }
            if colors_changed || scaffold_changed {
                paint_classic_segments(
                    children,
                    &state,
                    &mut parts,
                    &label_marker,
                    &segment_children,
                    &mut commands,
                );
            }
        }
        // Occluder radii are physical pixels: rescale once the
        // layout's inverse scale factor is known (read-only at rest).
        if let Some(computed) = root_computed {
            super::segmented_shared::scale_corner_occluders(
                &mut occluders,
                children,
                SEGMENTED_CONTROL_RADIUS_DP,
                computed.inverse_scale_factor,
            );
        }
        if let Some((dt, _global_reduced_motion)) = step {
            // WP-26-5/CUP-F02: the step honours the nearest scope
            // snapshot's `reduced_motion` for this control.
            let reduced_motion =
                scale_inputs.reduced_motion_for(root, theme.as_deref(), motion.as_deref());
            if state.advance(dt, reduced_motion) {
                paint_classic_segments(
                    children,
                    &state,
                    &mut parts,
                    &label_marker,
                    &segment_children,
                    &mut commands,
                );
            }
        }
        // Post-layout width adoption (WP-10/C24): the root width and
        // every segment width come from `ComputedNode` (the
        // `width_sync.rs` pattern) instead of spawn-time guesses.
        if let Some(computed) = root_computed
            && let Some(width) = resized_width(computed, state.width)
        {
            state.width = width;
        }
        if state.segment_widths.len() != state.values.len() {
            let value_count = state.values.len();
            state.segment_widths.resize(value_count, 0.0);
        }
        let mut widest_segment_width = 0.0_f32;
        for child in children.iter().copied() {
            let Ok((_, part, _, _, _, _, _, computed)) = segments.get(child) else {
                continue;
            };
            let CupertinoControlPart::Segment(value) = *part else {
                continue;
            };
            let Some(index) = index_of_segment_value(&state.values, value) else {
                continue;
            };
            if let Some(computed) = computed
                && let Some(slot) = state.segment_widths.get_mut(index)
            {
                let width = computed.size().x * computed.inverse_scale_factor;
                if width.is_finite() && width > 0.0 && (width - *slot).abs() > 0.5 {
                    *slot = width;
                }
            }
            if let Some(&width) = state.segment_widths.get(index) {
                widest_segment_width = widest_segment_width.max(width);
            }
        }
        // Runtime RTL flip (WP-10/C24): the row direction was a
        // spawn-only property before; re-derive it from the live
        // theme direction on theme change (`segmented_control.dart`
        // lays out from the ambient `TextDirection` every build).
        // The root `Node` is outside the parts query, so the write is
        // queued as a world command that re-reads the live node.
        if theme_changed || scale_dirty {
            let desired = rtl_row_direction(theme.as_deref().map_or(
                crate::foundations::theme::CupertinoTextDirection::Ltr,
                |root_theme| scale_inputs.direction_for(root, root_theme),
            ));
            commands.queue(move |world: &mut World| {
                if let Some(mut node) = world.get_mut::<Node>(root) {
                    node.flex_direction = desired;
                }
            });
        }
        let enabled_flags: Vec<bool> = state
            .values
            .iter()
            .map(|candidate| !state.is_segment_disabled(*candidate))
            .collect();
        let tab_stop = segment_tab_stop_index(enabled_flags.as_slice(), state.selected_index);
        let mut checked_mismatches: Vec<(Entity, bool)> = Vec::new();
        let mut measured_intrinsic_basis = 0.0_f32;
        let mut any_label_wrapped = false;
        for child in children.iter().copied() {
            let Ok((
                entity,
                part,
                tab_index,
                has_checked,
                mut accessibility,
                segment_has_interaction_disabled,
                segment_opacity,
                _segment_computed,
            )) = segments.get_mut(child)
            else {
                continue;
            };
            let CupertinoControlPart::Segment(value) = *part else {
                continue;
            };
            let segment_disabled = state.is_segment_disabled(value);
            let index = index_of_segment_value(&state.values, value);
            // The label child carries the text state (font, layout,
            // colour binding); the segment container carries the rest.
            let label_entity = segment_children
                .get(entity)
                .ok()
                .and_then(|label_children| {
                    label_children
                        .iter()
                        .copied()
                        .find(|candidate| label_marker.contains(*candidate))
                });
            let text_layout = label_entity.and_then(|label| label_layouts.get(label).ok());
            sync_segment_focus_surface(
                &mut commands,
                entity,
                tab_index,
                segment_disabled,
                segment_has_interaction_disabled,
                segment_opacity,
                false,
                index.is_some_and(|index| Some(index) == tab_stop),
            );
            // `Checked` projection for programmatic selection writes
            // (observer paths sync it in the apply routine).
            let want_checked = index.is_some_and(|index| Some(index) == state.selected_index);
            if want_checked != has_checked {
                checked_mismatches.push((entity, want_checked));
            }
            // WP-24-7/CUP-F02 + WP-26-5 (CUP-F01/F05): the bound
            // `text` style resolves through the nearest theme scope
            // snapshot when one governs the segment, and the whole
            // effective style projects (font/slant/features/
            // variations/weight/tracking with the media overrides).
            // The segment colour stays state-painted (PartVisuals).
            let text_style = theme.as_deref().map(|root_theme| {
                let scoped_theme = scale_inputs.theme_for(entity, root_theme);
                effective_text_style(&scoped_theme.text_theme.text, &scoped_theme)
            });
            let segment_font_size = match (&text_style, theme.as_deref()) {
                (Some(style), Some(root_theme)) if scale_dirty => Some(scaled_size_for_factor(
                    style.font_size,
                    scale_inputs.factor(entity, root_theme),
                )),
                _ => None,
            };
            if (scale_dirty || text_layout.is_some())
                && let (Some(label), Some(style), Some(root_theme)) = (
                    index
                        .and_then(|index| labels.and_then(|labels| labels.0.get(index)))
                        .map(String::as_str),
                    text_style.as_ref(),
                    theme.as_deref(),
                )
            {
                let effective = scaled_size_for_factor(
                    style.font_size,
                    scale_inputs.factor(entity, root_theme),
                );
                let measured = text_layout.and_then(text_layout_width);
                // A single-line layout measures the label's true
                // unwrapped intrinsic width (Flutter's `_calculateChildSize`
                // input); a wrapped layout only reports its widest
                // line, so it stays floored at the full-label
                // approximation and blocks shrink adoption below.
                let single_line = text_layout.is_some_and(|layout| {
                    !layout.glyphs.is_empty()
                        && layout
                            .glyphs
                            .iter()
                            .map(|glyph| glyph.line_index)
                            .max()
                            .is_none_or(|max_line| max_line == 0)
                });
                if !single_line && text_layout.is_some() {
                    any_label_wrapped = true;
                }
                let candidate = match measured {
                    Some(width) if single_line => width,
                    other => label_intrinsic_width(label, effective, other),
                };
                measured_intrinsic_basis =
                    measured_intrinsic_basis.max(segment_basis_for_intrinsic(candidate));
            }
            // Font projection runs on scale changes and on the
            // frame a segment's `TextFont` was added (so a registry
            // font replaces the spawn-time default source on the
            // first pass, like the button label sync); the
            // `is_added` check reads without marking a change, so
            // idle frames write nothing.
            let font_added = label_entity
                .is_some_and(|label| fonts.get_mut(label).is_ok_and(|font| font.is_added()));
            if (segment_font_size.is_some() || font_added)
                && let Some(label_entity) = label_entity
                && let Ok(mut font) = fonts.get_mut(label_entity)
            {
                if let Some(size) = segment_font_size {
                    crate::components::shared::write_font_size_if_changed(&mut font, size);
                }
                if let Some(style) = &text_style {
                    project_text_font(
                        font.reborrow(),
                        style,
                        scale_inputs.bold_text(),
                        registry.as_deref(),
                        None,
                    );
                }
            }
            if scale_dirty
                && let Some(style) = &text_style
                && let Some(label_entity) = label_entity
                && let Ok(mut spacing) = spacings.get_mut(label_entity)
            {
                let tracking = LetterSpacing::Px(effective_letter_spacing(
                    style,
                    scale_inputs.letter_spacing_override(),
                ));
                if *spacing != tracking {
                    *spacing = tracking;
                }
            }
            // No forced line height: the label child keeps its
            // natural line box (centred by the container), which
            // grows with scaled text so a taller intrinsic height
            // can grow the control (min-height row) instead of
            // clipping (C-28).
            if let Some(accessibility) = accessibility.as_mut() {
                let label = index
                    .and_then(|index| labels.and_then(|labels| labels.0.get(index)))
                    .map(String::as_str);
                sync_segment_accessibility(
                    accessibility,
                    label,
                    index.is_some_and(|index| Some(index) == state.selected_index),
                    segment_disabled,
                );
            }
        }
        apply_radio_checked_projection(&mut commands, checked_mismatches);
        // The tight check below compares the adopted layout width
        // (laid out from the *previous* basis) against the intrinsic
        // total, so it must read the basis as of that layout — using
        // this frame's just-adopted basis misreads a shrink as a
        // parent stretch and locks the old wider basis in place.
        let basis_at_layout = state.intrinsic_basis;
        if measured_intrinsic_basis > 0.0 {
            // Adoption from a laid-out measurement may only grow the
            // basis while any label was measured wrapped: a wrapped
            // measurement must never shrink the basis back onto that
            // wrapped width (the F05/F08/F16 lock-in). When every
            // label measured on one line, the measured widths are
            // the true unwrapped intrinsics and may also shrink the
            // spawn approximation down to them. A text-scale/theme
            // change legitimately recomputes the basis at the new
            // scale (up or down), floored by the unwrapped
            // approximation inside the candidate itself.
            let next_basis = if scale_dirty || !any_label_wrapped {
                measured_intrinsic_basis
            } else {
                measured_intrinsic_basis.max(state.intrinsic_basis)
            };
            if (next_basis - state.intrinsic_basis).abs() > 0.5 {
                state.intrinsic_basis = next_basis;
            }
        }
        // Layout pass over the segment nodes: the separator side
        // follows the live direction (RowReverse flips the physical
        // side), and every segment adopts the Flutter equal-width
        // basis (`_calculateChildSize`, `segmented_control.dart:751-767`):
        // a tight/stretched parent divides the available width equally
        // (including upscaling), while a loose control shrink-wraps to
        // its widest label intrinsic basis.
        let intrinsic_basis = if state.intrinsic_basis > 0.0 {
            state.intrinsic_basis
        } else if labels.is_none() {
            widest_segment_width
        } else {
            0.0
        };
        let segment_count = usize_to_f32(state.values.len().max(1));
        let has_layout_width = state.width > 0.0;
        // Tightness reads the basis as of the layout that produced
        // `state.width` (see `basis_at_layout` above); a zero basis
        // (no layout yet) falls back to the current intrinsic basis.
        let layout_basis = if basis_at_layout > 0.0 {
            basis_at_layout
        } else {
            intrinsic_basis
        };
        let intrinsic_total = layout_basis * segment_count;
        let tight = has_layout_width && state.width > intrinsic_total + 0.5;
        state.width_is_tight = tight;
        // Clamped loose: the resolved width is narrower than the
        // intrinsic total the segments were laid out from, so a
        // parent max-width clamped the shrink-wrapped root (a
        // shrink-wrapped root resolves at the intrinsic total and
        // never reads as clamped).
        let clamped = has_layout_width && state.width < intrinsic_total - 0.5;
        state.width_is_clamped = clamped;
        let available = state.width.max(0.0) / segment_count;
        // Loose roots keep the intrinsic basis uncapped: the root's
        // computed width under loose constraints is the *result* of
        // the segments' bases, not an incoming max-width constraint,
        // so capping at the root-derived share (`available`) shrank
        // every segment onto its wrapped measurement and made the
        // widths unequal (F16). Only a tight (parent-stretched) root
        // — wider than the intrinsic total — divides its width
        // equally, as Flutter's `_calculateChildSize` does under
        // tight constraints.
        let adopted_basis = if tight || clamped {
            available
        } else {
            intrinsic_basis
        };
        let mut separator_count = 0_usize;
        for child in children.iter().copied() {
            let Ok((part, node, ..)) = parts.get_mut(child) else {
                continue;
            };
            if *part == CupertinoControlPart::SegmentSeparator {
                // Separator lines sit centred on the segment
                // boundaries (Flutter's shared segment-rect stroke).
                separator_count += 1;
                if let Some(mut node) = node {
                    let left = usize_to_f32(separator_count)
                        .mul_add(adopted_basis, -0.5 * SEGMENTED_CONTROL_BORDER_DP);
                    if node.left != Val::Px(left) {
                        node.left = Val::Px(left);
                    }
                }
                continue;
            }
            let CupertinoControlPart::Segment(value) = *part else {
                continue;
            };
            if index_of_segment_value(&state.values, value).is_none() {
                continue;
            }
            let Some(mut node) = node else {
                continue;
            };
            if adopted_basis > 0.0
                && !matches!(node.flex_basis, Val::Px(width) if (width - adopted_basis).abs() <= 0.5)
            {
                node.flex_basis = Val::Px(adopted_basis);
            }
            if node.flex_grow != 0.0 {
                node.flex_grow = 0.0;
            }
            if node.flex_shrink != 0.0 {
                node.flex_shrink = 0.0;
            }
        }
    }
}
