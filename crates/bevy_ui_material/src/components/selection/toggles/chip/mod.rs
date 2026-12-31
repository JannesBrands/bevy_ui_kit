//! Chip kinds, state, builder, and visuals.

mod spawn;
mod tokens;
mod transition;

pub(super) use transition::Md3ChipSelectionAnimation;
pub(in crate::components::selection) use transition::advance_chip_border_transition_system;
pub(in crate::components::selection) use transition::advance_chip_selection_system;
pub(in crate::components::selection) use transition::advance_chip_shadow_suppression_system;
use transition::{Md3ChipBorderTransition, Md3ChipShadowPendingSuppression};

use bevy_ui_foundation::numeric::positive_or;
use tokens::{
    ChipPaint, chip_background_color, chip_background_token, chip_checkmark_slot_capable,
    chip_paint_color, chip_paint_token, chip_show_checkmark, chip_visual_tokens,
    resolve_chip_background,
};

use super::common::{CHECK_GLYPH, disabled_content_color, sync_toggle_disabled_marker};
use super::transition::{CHIP_ENABLE_SECS, CHIP_SELECT_SECS, Md3SelectionTransition};
use crate::core::a11y::{Md3A11yMeta, Md3KeyboardPress, sync_tab_stop};
use crate::core::events::{Activate, Md3Toggled};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Selected;
use crate::effects::state_layer::Md3BaseElevation;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3ChipThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeShadowColor};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, Or, With, Without};
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::EntityEvent;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{BackgroundColor, BorderColor, Display, Node, Pressed, Val};
use bevy::ui_widgets::Button as UiWidgetButton;

/// The Material Design 3 chip kinds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ChipKind {
    /// Assist chip that represents a smart action.
    #[default]
    Assist,
    /// Filter chip that toggles a selected state.
    Filter,
    /// Choice chip: single-select sibling of the filter chip
    /// (`choice_chip.dart`), with the same token row and checkmark.
    Choice,
    /// Input chip that represents user-provided content.
    Input,
    /// Suggestion chip that proposes a value.
    ///
    /// Deprecated alias: Flutter has no `SuggestionChip` class; hosts
    /// should migrate to [`Self::Choice`] (selectable) or [`Self::Plain`].
    /// Kept working (filter-like token row) to avoid a breaking removal
    /// for a phantom kind.
    Suggestion,
    /// Plain chip: not selectable, no checkmark (`chip.dart` `Chip`),
    /// with optional avatar/delete affordances.
    Plain,
}

impl Md3ChipKind {
    /// Returns `true` for [`Self::Filter`], the toggling chip kind whose
    /// name predates [`Self::Choice`].
    #[must_use]
    pub const fn is_filter(self) -> bool {
        matches!(self, Self::Filter)
    }

    /// Returns `true` for kinds whose activation toggles the selection
    /// state (filter, choice, and input chips; Flutter `RawChip` is
    /// tappable whenever `onSelected` is set, `chip.dart:1016-1020`, and
    /// `InputChip` reports `onSelected(!selected)` on tap,
    /// `chip.dart:1128`).
    #[must_use]
    pub const fn is_toggling(self) -> bool {
        matches!(self, Self::Filter | Self::Choice | Self::Input)
    }

    /// Returns the background token role for a chip in the given state, or
    /// `None` when the framework row paints transparent (or the disabled
    /// 12 % tint, which carries no theme binding).
    ///
    /// This is the parametrized matrix of `chip_visual_tokens`
    /// (`filter_chip.dart:341-361`, `input_chip.dart:299-311`,
    /// `action_chip.dart:296-306`): flat unselected is transparent,
    /// elevated unselected is `surfaceContainerLow`, and a selectable
    /// selected chip is `secondaryContainer`.
    #[must_use]
    pub const fn background_token_for(
        self,
        elevated: bool,
        selected: bool,
        disabled: bool,
    ) -> Option<SemanticToken> {
        chip_paint_token(chip_visual_tokens(self, elevated, selected, disabled).background)
    }

    /// Returns the border token role for a chip in the given state, or
    /// `None` when the framework row draws no side (or the disabled 12 %
    /// tint, which carries no theme binding).
    ///
    /// The side exists only on a flat unselected chip
    /// (`filter_chip.dart:386-390`, `input_chip.dart:334-338`).
    #[must_use]
    pub const fn border_token_for(
        self,
        elevated: bool,
        selected: bool,
        disabled: bool,
    ) -> Option<SemanticToken> {
        chip_paint_token(chip_visual_tokens(self, elevated, selected, disabled).border)
    }

    /// Returns the background role for this chip kind.
    #[deprecated(
        note = "state-independent and contradicts the paint matrix; use background_token_for(elevated, selected, disabled)"
    )]
    #[must_use]
    pub const fn background_token(self) -> SemanticToken {
        match self {
            Self::Assist | Self::Filter | Self::Choice | Self::Suggestion | Self::Plain => {
                SemanticToken::Surface
            }
            Self::Input => SemanticToken::SurfaceContainerHigh,
        }
    }

    /// Returns the border role for this chip kind.
    ///
    /// Flutter's Material 3 chip defaults draw every unselected chip with the
    /// `outlineVariant` role.
    #[deprecated(
        note = "state-independent and contradicts the paint matrix; use border_token_for(elevated, selected, disabled)"
    )]
    #[must_use]
    pub const fn border_token(self) -> SemanticToken {
        match self {
            Self::Assist
            | Self::Filter
            | Self::Choice
            | Self::Input
            | Self::Suggestion
            | Self::Plain => SemanticToken::OutlineVariant,
        }
    }
}

/// Content of a chip's leading slot.
///
/// Replaces the former `checkmark` / `avatar` bool pair plus
/// `leading_icon: Option<String>`, which allowed illegal combinations such
/// as a checkmark and an avatar competing for the same slot: the slot now
/// holds exactly one kind of content.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChipLeading {
    /// The leading slot is empty.
    #[default]
    None,
    /// The leading slot shows a checkmark.
    Checkmark,
    /// The leading slot shows an avatar.
    Avatar,
    /// The leading slot shows the named icon.
    Icon(String),
    /// The leading slot hosts a host-provided entity (a Flutter avatar
    /// widget: initials, a photo, a badge) clipped into a 24 dp circle.
    Entity(Entity),
}

impl ChipLeading {
    /// Returns `true` when the leading slot shows a checkmark.
    #[must_use]
    pub const fn is_checkmark(&self) -> bool {
        matches!(self, Self::Checkmark)
    }

    /// Returns `true` when the leading slot shows an avatar.
    #[must_use]
    pub const fn is_avatar(&self) -> bool {
        matches!(self, Self::Avatar)
    }

    /// Returns `true` when the leading slot is empty.
    #[must_use]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Returns the leading icon name, if the slot shows an icon.
    #[must_use]
    pub const fn icon_name(&self) -> Option<&str> {
        match self {
            Self::Icon(name) => Some(name.as_str()),
            _ => None,
        }
    }
}

/// Runtime state of a Material Design 3 chip.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter properties"
)]
pub struct Md3ChipState {
    /// Chip kind.
    pub kind: Md3ChipKind,
    /// Whether the chip uses the elevated surface tier.
    pub elevated: bool,
    /// Whether the chip is selected.
    pub selected: bool,
    /// Whether the chip ignores user activation.
    pub disabled: bool,
    /// Leading slot content.
    pub leading: ChipLeading,
    /// Whether the trailing slot shows a remove affordance.
    pub trailing_remove: bool,
    /// Visible chip label.
    pub label: String,
    /// Whether a selected toggling chip draws its checkmark over the
    /// leading slot (Flutter `showCheckmark`).
    ///
    /// `None` keeps the framework default resolution: selected filter,
    /// choice, and input chips (and any chip with an explicit checkmark
    /// leading slot) show the checkmark (`chip.dart:1363-1364`);
    /// `Some(false)` suppresses it so an avatar or leading icon stays
    /// mounted (`chip.dart:1808`). An explicit `Some(true)` still
    /// requires the selection gate of the default formula.
    pub show_checkmark: Option<bool>,
    /// Duration of the selection animation in seconds
    /// (`ChipAnimationStyle.selectAnimation`, default 195 ms —
    /// `_kSelectDuration`, `chip.dart:42`).
    ///
    /// Drives both the checkmark/avatar-drawer transition and the colour
    /// blend on selection changes; the checkmark interval tails scale
    /// proportionally with the run. Non-finite or non-positive values fall
    /// back to the framework default.
    pub select_duration_secs: f32,
    /// Duration of the enable/disable colour animation in seconds
    /// (`ChipAnimationStyle.enableAnimation`, default 75 ms —
    /// `_kDisableDuration`, `chip.dart:47,1053`).
    ///
    /// Used for the colour repaint when the chip flips between enabled
    /// and disabled; selection repaints while enabled use
    /// [`Self::select_duration_secs`]. Non-finite or non-positive values
    /// fall back to the framework default.
    pub enable_duration_secs: f32,
    /// Per-state mouse cursor (`RawChip.mouseCursor`,
    /// `chip.dart:772,1426`); published as an
    /// [`Md3MouseCursor`](crate::core::interaction::Md3MouseCursor) on the
    /// chip root. Unset keeps the adaptive clickable default.
    pub mouse_cursor: Option<Md3StateProperty<bevy_ui_foundation::MouseCursor>>,
}

impl Default for Md3ChipState {
    fn default() -> Self {
        Self {
            kind: Md3ChipKind::default(),
            elevated: false,
            selected: false,
            disabled: false,
            leading: ChipLeading::default(),
            trailing_remove: false,
            label: String::new(),
            show_checkmark: None,
            select_duration_secs: CHIP_SELECT_SECS,
            enable_duration_secs: CHIP_ENABLE_SECS,
            mouse_cursor: None,
        }
    }
}

impl Md3ChipState {
    /// Builds the semantic toggle event for a toggling chip.
    #[must_use]
    pub const fn toggled_event(&self, entity: Entity) -> Md3Toggled {
        Md3Toggled {
            entity,
            selected: self.selected,
        }
    }

    /// Returns the effective selection-animation duration in seconds,
    /// sanitizing non-finite or non-positive host values to the
    /// framework default (195 ms, `chip.dart:42`).
    #[must_use]
    pub const fn effective_select_duration_secs(&self) -> f32 {
        positive_or(self.select_duration_secs, CHIP_SELECT_SECS)
    }

    /// Returns the effective enable/disable-animation duration in
    /// seconds, sanitizing non-finite or non-positive host values to the
    /// framework default (75 ms, `chip.dart:47`).
    #[must_use]
    pub const fn effective_enable_duration_secs(&self) -> f32 {
        positive_or(self.enable_duration_secs, CHIP_ENABLE_SECS)
    }
}

/// Marker for the leading checkmark glyph of a chip.
///
/// `base_alpha` is the glyph colour's alpha at full selection; the transition
/// system multiplies it by the checkmark reveal progress each frame, so the
/// alpha never compounds across frames. Flutter fades and scales the
/// checkmark (`chip.dart:1067-1070`) instead of resizing its glyph.
#[derive(Component)]
pub(in crate::components::selection) struct Md3ChipCheckmark {
    /// Alpha of the checkmark colour at full reveal.
    pub(super) base_alpha: f32,
    /// Width of the checkmark slot box at full reveal (Flutter's
    /// `contentSize` avatar box, `chip.dart:1880-1888`); the selection
    /// transition animates the node width between 0 and this value for
    /// slot-capable chips.
    pub(super) slot_width_dp: f32,
}

/// Marker for the visible label of a chip.
#[derive(Component)]
pub(super) struct Md3ChipLabel;

/// Marker for a leading/trailing chip icon glyph (avatar, leading icon, or
/// remove affordance) so the filter toggle does not re-colour it as a label.
#[derive(Component)]
pub(super) struct Md3ChipSlotIcon;

/// Marker for the avatar/leading-icon slot, which yields to the checkmark when
/// a chip becomes selected.
#[derive(Component)]
pub(super) struct Md3ChipLeadingSlot;

/// Marker for the trailing remove affordance of a chip.
#[derive(Component)]
pub(super) struct Md3ChipDelete;

/// Marker for the painted surface centred in the chip's tap target
/// (the segmented-button pattern): background, border, padding,
/// and content live here while interaction and ripple live on the root.
/// [`Md3ChipBorderOverlay`] repaints the same border over the ink.
#[derive(Component)]
pub(super) struct Md3ChipPaint;

/// Marker carried by the chip's foreground border overlay child.
///
/// Flutter's `RawChip` builds a plain `Material`
/// (`chip.dart:1404`, no `borderOnForeground` override), so the shape
/// border paints as the Material's foreground painter *over* the ink
/// splash and state layer (`material.dart:203,949-953`) — unlike
/// button-style surfaces, which pass `borderOnForeground: false`. The
/// kit mirrors that with this absolutely-positioned last child of the
/// paint surface carrying the 1 dp border; hosts/tests find it through
/// this marker. It never intercepts picking and takes no part in layout.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ChipBorderOverlay;

/// Marker for the avatar drawer container, whose width the selection
/// transition animates (150 ms in / 100 ms out, `chip.dart:1876-1888`).
#[derive(Component)]
pub(in crate::components::selection) struct Md3ChipAvatar;

/// Marker recording that a chip's remove affordance already fired.
///
/// The delete button reports through two paths (pointer click and keyboard
/// `Activate`); the first one wins and marks the button so a second delivery
/// of the same interaction cannot emit a duplicate [`Md3ChipDeleted`].
#[derive(Component)]
pub(super) struct Md3ChipDeleteFired;

/// Diameter of a chip avatar in logical pixels.
///
/// Flutter's `RawChip` uses a 24 dp avatar (`chip.dart` `_ChipSlot.avatar`).
pub(super) const CHIP_AVATAR_DP: f32 = 24.0;

/// Edge length of a chip leading/trailing icon in logical pixels.
///
/// `RawChip` uses an 18 dp checkmark, leading icon, and delete icon.
pub(super) const CHIP_ICON_DP: f32 = 18.0;

/// Emitted when the user activates a chip's trailing remove affordance.
///
/// Mirrors Flutter's `RawChip.onDeleted`: the chip itself is not removed by
/// the crate; the host observes this event and rebuilds its data set.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3ChipDeleted {
    /// The chip that owns the remove affordance.
    pub entity: Entity,
}

/// Builder for a Material Design 3 chip.
#[derive(Debug, Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3Chip {
    pub(super) kind: Md3ChipKind,
    pub(super) elevated: bool,
    pub(super) selected: bool,
    pub(super) disabled: bool,
    pub(super) leading: ChipLeading,
    pub(super) trailing_remove: bool,
    pub(super) label: String,
    pub(super) label_padding_dp: Option<f32>,
    pub(super) padding_dp: Option<f32>,
    pub(super) checkmark_color: Option<Color>,
    pub(super) delete_icon_color: Option<Color>,
    pub(super) tooltip: Option<String>,
    pub(super) delete_tooltip: Option<String>,
    pub(super) tap_target_size: Option<crate::components::actions::buttons::Md3TapTargetSize>,
    pub(super) show_checkmark: Option<bool>,
    pub(super) select_duration_secs: Option<f32>,
    pub(super) enable_duration_secs: Option<f32>,
    pub(super) background_color: Option<Md3StateProperty<SemanticToken>>,
    pub(super) elevation: Option<ElevationLevel>,
    pub(super) shape: Option<ShapeSpec>,
    pub(super) label_style: Option<TypeScaleToken>,
    pub(super) mouse_cursor: Option<Md3StateProperty<bevy_ui_foundation::MouseCursor>>,
    pub(super) theme_data: Option<Md3ChipThemeData>,
}

impl Md3Chip {
    /// Creates a chip with a label and kind.
    #[must_use]
    pub fn new(label: impl Into<String>, kind: Md3ChipKind) -> Self {
        Self {
            kind,
            label: label.into(),
            ..Self::default()
        }
    }

    /// Enables the elevated surface tier.
    #[must_use]
    pub const fn elevated(mut self) -> Self {
        self.elevated = true;
        self
    }

    /// Marks the chip as selected.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Disables user activation.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Shows a checkmark in the leading slot.
    #[must_use]
    pub fn checkmark(mut self) -> Self {
        self.leading = ChipLeading::Checkmark;
        self
    }

    /// Shows a remove affordance in the trailing slot.
    #[must_use]
    pub const fn trailing_remove(mut self) -> Self {
        self.trailing_remove = true;
        self
    }

    /// Shows an avatar in the leading slot.
    #[must_use]
    pub fn avatar(mut self) -> Self {
        self.leading = ChipLeading::Avatar;
        self
    }

    /// Sets the leading slot content directly.
    #[must_use]
    pub fn leading(mut self, leading: ChipLeading) -> Self {
        self.leading = leading;
        self
    }

    /// Sets the leading icon name.
    #[must_use]
    pub fn leading_icon(mut self, icon: impl Into<String>) -> Self {
        self.leading = ChipLeading::Icon(icon.into());
        self
    }

    /// Hosts a pre-spawned entity in the leading avatar slot (24 dp,
    /// clipped, drawer-animated with the selection), the ECS equivalent
    /// of Flutter's arbitrary avatar widget (`chip.dart:1453-1457`).
    #[must_use]
    pub fn avatar_entity(mut self, entity: Entity) -> Self {
        self.leading = ChipLeading::Entity(entity);
        self
    }

    /// Overrides the label padding in logical pixels (Flutter
    /// `labelPadding`); unset, it lerps 8 → 4 dp with the text scale.
    #[must_use]
    pub const fn label_padding_dp(mut self, padding_dp: f32) -> Self {
        self.label_padding_dp = Some(padding_dp);
        self
    }

    /// Overrides the chip content padding (both horizontal insets) in
    /// logical pixels (Flutter `padding`).
    #[must_use]
    pub const fn padding_dp(mut self, padding_dp: f32) -> Self {
        self.padding_dp = Some(padding_dp);
        self
    }

    /// Overrides the checkmark colour (`checkmarkColor`).
    #[must_use]
    pub const fn checkmark_color(mut self, color: Color) -> Self {
        self.checkmark_color = Some(color);
        self
    }

    /// Overrides the delete icon colour (`deleteIconColor`).
    #[must_use]
    pub const fn delete_icon_color(mut self, color: Color) -> Self {
        self.delete_icon_color = Some(color);
        self
    }

    /// Sets the hover/long-press tooltip (`RawChip.tooltip`).
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Overrides the delete affordance tooltip text, replacing the
    /// localized `Remove {label}` default (`deleteButtonTooltipMessage`).
    #[must_use]
    pub fn delete_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.delete_tooltip = Some(tooltip.into());
        self
    }

    /// Sets the tap-target footprint mode (`MaterialTapTargetSize`),
    /// overriding the theme's `materialTapTargetSize` for this chip.
    /// Unset, the theme value resolves at spawn (`chip.dart:1490`).
    #[must_use]
    pub const fn tap_target_size(
        mut self,
        tap_target_size: crate::components::actions::buttons::Md3TapTargetSize,
    ) -> Self {
        self.tap_target_size = Some(tap_target_size);
        self
    }

    /// Overrides whether a selected toggling chip draws its checkmark
    /// over the leading slot (Flutter `showCheckmark`,
    /// `chip.dart:1363-1364`).
    ///
    /// `false` keeps an avatar or leading icon mounted while selected
    /// (`chip.dart:1808`); unset, the framework default resolution
    /// applies.
    #[must_use]
    pub const fn show_checkmark(mut self, show_checkmark: bool) -> Self {
        self.show_checkmark = Some(show_checkmark);
        self
    }

    /// Overrides the select-controller duration in seconds
    /// (`ChipAnimationStyle.selectAnimation`, Flutter default 195 ms,
    /// `chip.dart:42,1034`).
    #[must_use]
    pub const fn select_duration_secs(mut self, duration_secs: f32) -> Self {
        self.select_duration_secs = Some(duration_secs);
        self
    }

    /// Overrides the enable/disable colour-animation duration in
    /// seconds (`ChipAnimationStyle.enableAnimation`, Flutter default
    /// 75 ms, `chip.dart:47,1053`).
    #[must_use]
    pub const fn enable_duration_secs(mut self, duration_secs: f32) -> Self {
        self.enable_duration_secs = Some(duration_secs);
        self
    }

    /// Sets the painted background per interaction state
    /// (`Chip.backgroundColor` as a `WidgetStateProperty`).
    ///
    /// Wins over [`Self::theme_data`]'s background; disabled chips keep
    /// the M3 disabled tint unless the theme's concrete `disabled_color`/
    /// `selected_color` says otherwise.
    #[must_use]
    pub const fn background_color(
        mut self,
        background_color: Md3StateProperty<SemanticToken>,
    ) -> Self {
        self.background_color = Some(background_color);
        self
    }

    /// Overrides the resting elevation (`ChipThemeData.elevation`).
    ///
    /// Wins over [`Self::theme_data`]'s elevation; unset, an elevated
    /// chip rests at level 1 and a flat chip at level 0.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Overrides the painted corner geometry (`ChipThemeData.shape`).
    ///
    /// Wins over [`Self::theme_data`]'s shape; unset, the chip keeps
    /// its 8 dp radius.
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Overrides the label type scale (`ChipThemeData.labelStyle`); only
    /// the scale token is portable here.
    ///
    /// Wins over [`Self::theme_data`]'s label style; unset, the label
    /// keeps its 14 dp size scaled by the theme text scale.
    #[must_use]
    pub const fn label_style(mut self, style: TypeScaleToken) -> Self {
        self.label_style = Some(style);
        self
    }

    /// Sets the explicit mouse cursor (`RawChip.mouseCursor`,
    /// `chip.dart:772,1426`); unset keeps the adaptive clickable default.
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: bevy_ui_foundation::MouseCursor) -> Self {
        self.mouse_cursor = Some(Md3StateProperty::constant(cursor));
        self
    }

    /// Sets the component-theme overrides (`ChipThemeData`,
    /// `chip_theme.dart:288-457` simplified) resolved under every
    /// explicit builder parameter (`widget > theme > M3 defaults`,
    /// WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3ChipThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub fn state(&self) -> Md3ChipState {
        Md3ChipState {
            kind: self.kind,
            elevated: self.elevated,
            selected: self.selected,
            disabled: self.disabled,
            leading: self.leading.clone(),
            trailing_remove: self.trailing_remove,
            label: self.label.clone(),
            show_checkmark: self.show_checkmark,
            select_duration_secs: self.select_duration_secs.unwrap_or(CHIP_SELECT_SECS),
            enable_duration_secs: self.enable_duration_secs.unwrap_or(CHIP_ENABLE_SECS),
            mouse_cursor: self.mouse_cursor,
        }
    }
}

/// Reports a chip's trailing remove affordance through [`Md3ChipDeleted`],
/// guarded against double delivery.
///
/// Both entry paths (pointer [`bevy::picking::events::PointerClick`] and
/// keyboard [`Activate`] from the native button widget) funnel here; the
/// first delivery marks the delete button with [`Md3ChipDeleteFired`] and
/// any later delivery for the same interaction is dropped.
fn emit_chip_deleted(
    delete_entity: Entity,
    chip: Entity,
    chips: &Query<&Md3ChipState>,
    fired: &Query<(), With<Md3ChipDeleteFired>>,
    commands: &mut Commands,
) {
    if fired.contains(delete_entity) {
        return;
    }
    let Ok(state) = chips.get(chip) else {
        return;
    };
    if state.disabled || !state.trailing_remove {
        return;
    }
    commands.entity(delete_entity).insert(Md3ChipDeleteFired);
    commands.trigger(Md3ChipDeleted { entity: chip });
}

/// Activation path of the chip delete affordance (click and keyboard).
///
/// The delete affordance is a Bevy button, so pointer clicks and
/// `Enter`/`Space` both arrive as the native `Activate` event (the shared
/// traversal system does not emit `Activate` for Bevy-widget entities);
/// a single observer therefore covers both paths exactly once. `Activate`
/// is entity-triggered, so the enclosing chip button never treats a delete
/// activation as a chip activation (Flutter's delete icon is a separate
/// gesture target).
pub(super) fn on_chip_delete_activated(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    chips: Query<&Md3ChipState>,
    fired: Query<(), With<Md3ChipDeleteFired>>,
    mut commands: Commands,
) {
    // The delete button lives under the paint child: walk
    // delete → paint → chip root.
    let Ok(paint_parent) = parents.get(activate.entity) else {
        return;
    };
    let paint = paint_parent.parent();
    let Ok(root_parent) = parents.get(paint) else {
        return;
    };
    emit_chip_deleted(
        activate.entity,
        root_parent.parent(),
        &chips,
        &fired,
        &mut commands,
    );
}

/// Widget/theme background and checkmark properties carried on a chip
/// root (WP-20-1/F03) so every repaint resolves the same
/// `widget > theme > M3 defaults` order the spawn applied, instead of
/// falling back to the framework token row alone.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct Md3ChipThemeOverrides {
    /// Widget-supplied background property (`Chip.backgroundColor`).
    pub(super) widget_background: Option<Md3StateProperty<SemanticToken>>,
    /// Theme background property (`ChipThemeData.backgroundColor`).
    pub(super) theme_background: Option<Md3StateProperty<SemanticToken>>,
    /// Theme checkmark property (`ChipThemeData.checkmarkColor`).
    pub(super) theme_checkmark: Option<Md3StateProperty<SemanticToken>>,
    /// Theme selected container colour (`ChipThemeData.selectedColor`).
    pub(super) theme_selected_color: Option<Color>,
    /// Theme disabled container colour (`ChipThemeData.disabledColor`).
    pub(super) theme_disabled_color: Option<Color>,
}

/// Synchronises the directional-navigation marker of one chip tab
/// stop (the chip root or its delete button) with its tabbability
/// (WP-25-5/B25).
///
/// The marker rides the same enabled branch as the tab stop at spawn
/// (`chip/spawn.rs`, Flutter `canRequestFocus: widget.isEnabled`,
/// `chip.dart:1417`); a runtime `disabled` flip must drop it because
/// the foundation directional feed collects marked entities by
/// geometry alone, and re-enabling must restore it. Kept chip-local
/// (instead of inside the shared `sync_tab_stop`) so checkbox
/// and switch tab stops keep their existing marker-less contract.
fn sync_chip_directional_marker(commands: &mut Commands, entity: Entity, tabbable: bool) {
    if tabbable {
        commands
            .entity(entity)
            .insert(bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default());
    } else {
        commands
            .entity(entity)
            .remove::<bevy::ui::auto_directional_navigation::AutoDirectionalNavigation>();
    }
}

/// Child queries used to repaint a chip for its current [`Md3ChipState`].
///
/// The chip root state is passed in by callers (activation observer or the
/// `Changed` sync system) so no system declares conflicting accesses.
#[derive(SystemParam)]
pub(in crate::components::selection) struct ChipVisuals<'w, 's> {
    pub(super) visuals: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut TextColor,
            Option<&'static mut ThemeTextColor>,
            &'static mut TextFont,
            Option<&'static mut Node>,
            Has<Md3ChipCheckmark>,
            Has<Md3ChipSlotIcon>,
        ),
        (Without<Md3ChipLeadingSlot>, Without<Md3ChipDelete>),
    >,
    pub(super) leading_containers: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3ChipLeadingSlot>,
            Without<Text>,
            Without<Md3ChipAvatar>,
        ),
    >,
    pub(super) children_of: Query<'w, 's, &'static Children>,
    pub(super) paints: Query<'w, 's, (), With<Md3ChipPaint>>,
    pub(super) border_overlays: Query<'w, 's, (), With<Md3ChipBorderOverlay>>,
    pub(super) labels: Query<'w, 's, (), With<Md3ChipLabel>>,
    pub(super) backgrounds: Query<'w, 's, &'static mut BackgroundColor>,
    pub(super) borders: Query<'w, 's, &'static mut BorderColor>,
    pub(super) shadow_overrides: Query<'w, 's, &'static ThemeShadowColor>,
    pub(super) delete_icons: Query<
        'w,
        's,
        (&'static mut TextColor, &'static mut ThemeTextColor),
        (With<Md3ChipDelete>, Without<Md3ChipCheckmark>),
    >,
    pub(super) delete_buttons: Query<'w, 's, (), (With<Md3ChipDelete>, With<UiWidgetButton>)>,
    pub(super) avatar_nodes: Query<'w, 's, &'static mut Node, (With<Md3ChipAvatar>, Without<Text>)>,
    pub(super) transitions: Query<'w, 's, &'static mut Md3SelectionTransition>,
    pub(super) chip_animations: Query<'w, 's, &'static mut Md3ChipSelectionAnimation>,
    pub(super) checkmarks: Query<'w, 's, &'static mut Md3ChipCheckmark>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) tabs: Query<'w, 's, (), With<TabIndex>>,
    pub(super) overrides: Query<'w, 's, &'static Md3ChipThemeOverrides>,
}

impl ChipVisuals<'_, '_> {
    /// Repaints `entity` for `state` and synchronises every state mirror.
    ///
    /// Shared by the activation observer and the programmatic `Changed`
    /// sync; never emits [`Md3Toggled`] (the observer owns the event) and
    /// stays idempotent when the sync replays an observer write. A disabled
    /// repaint paints the M3 disabled palette, drops the chip's (and the
    /// delete button's) tab stops, and blocks the delete affordance.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive widget visual synchronisation step"
    )]
    pub(super) fn apply_visuals(
        &mut self,
        entity: Entity,
        state: &Md3ChipState,
        interaction: &mut Md3InteractionState,
        scheme: Option<&crate::foundations::color::Md3ColorScheme>,
        reduced_motion: bool,
        commands: &mut Commands,
    ) {
        let selected = state.selected;
        // Single source of truth: the state flag (markers are derived).
        let disabled = state.disabled;
        if let Some(cursor) = state.mouse_cursor {
            commands.entity(entity).insert(
                crate::core::interaction::Md3MouseCursor::from_property(cursor),
            );
        }
        // Previous disabled mirror decides the palette duration below:
        // an enabled↔disabled flip runs the 75 ms enable animation
        // (`chip.dart:47,1053`), every other repaint the select run.
        let was_disabled = interaction.disabled;
        interaction.selected = selected;
        interaction.disabled = disabled;
        if let Ok(mut a11y) = self.a11ys.get_mut(entity) {
            a11y.selected = selected;
            // WP-5/Z-12: chips publish `selected` only (Flutter `RawChip`
            // semantics, `chip.dart:1503-1515`); `toggled`/`checked` is
            // reserved for toggle buttons, checkboxes, radios, and
            // switches, so a stale value is cleared explicitly.
            a11y.toggled = None;
            a11y.disabled = disabled;
        }
        if selected {
            commands.entity(entity).insert(Md3Selected);
        } else {
            commands.entity(entity).remove::<Md3Selected>();
        }
        sync_tab_stop(commands, entity, !disabled, self.tabs.contains(entity));
        sync_chip_directional_marker(commands, entity, !disabled);
        // A deselect replayed with no reverse run in flight is settled
        // hidden: the checkmark sync below must then keep the slot
        // `Display::None` instead of remounting the glyph on every sync
        // (issue #7) — only a still-running reverse keeps it mounted so
        // the transition system can fade it out and hide it at settle.
        if let Ok(mut transition) = self.transitions.get_mut(entity) {
            // Both directions run the full select controller (default
            // 195 ms, `chip.dart:42`); the checkmark's 50 ms reverse tail
            // and the avatar drawer stay proportional interval curves
            // inside it, never shorter controllers (WP-5).
            transition.retarget(
                f32::from(u8::from(selected)),
                state.effective_select_duration_secs(),
            );
        }
        // The chip-local controllers (`chip/transition.rs`) mirror
        // Flutter's separate select and avatar-drawer controllers
        // (`chip.dart:1034-1081`): the drawer runs forward while the
        // chip is selected or carries an avatar, and the checkmark
        // reverse keeps the glyph mounted until the select run settles.
        let checkmark_reverse_running =
            self.chip_animations
                .get_mut(entity)
                .is_ok_and(|mut animation| {
                    animation.retarget(
                        selected,
                        selected
                            || matches!(
                                state.leading,
                                ChipLeading::Avatar | ChipLeading::Entity(_)
                            ),
                        state.effective_select_duration_secs(),
                    );
                    animation.select_reverse_running()
                });

        // The same framework row the builder applies at spawn
        // (`chip_visual_tokens`): transparent paints carry no theme binding,
        // token paints bind so a later theme change follows the role.
        let mut tokens = chip_visual_tokens(state.kind, state.elevated, selected, disabled);
        let content_token = tokens.content;
        let mut checkmark_token = tokens.checkmark;
        // WP-20-1/F03 + WP-28-1/B02: carried widget/theme properties and
        // the concrete disabled/selected theme colours win over the
        // framework row, exactly as at spawn.
        if let Ok(overrides) = self.overrides.get(entity) {
            tokens.background = resolve_chip_background(
                tokens.background,
                overrides.widget_background.as_ref(),
                overrides.theme_background.as_ref(),
                overrides.theme_selected_color,
                overrides.theme_disabled_color,
                *interaction,
            );
            if !disabled
                && let Some(token) =
                    resolve_state_property(None, overrides.theme_checkmark.as_ref(), *interaction)
            {
                checkmark_token = *token;
            }
        }
        let show_checkmark = chip_show_checkmark(
            state.kind,
            state.leading.is_checkmark(),
            selected,
            state.show_checkmark,
        );
        // Carried widget/theme colour overrides are the only case where
        // Flutter's background tween endpoints can differ (see the
        // palette snap below); their absence marks a framework-default
        // chip.
        let has_theme_overrides = self.overrides.get(entity).is_ok();
        let slot_capable = chip_checkmark_slot_capable(
            state.kind,
            state.leading.is_checkmark(),
            matches!(state.leading, ChipLeading::None | ChipLeading::Checkmark),
            state.show_checkmark,
        );

        // The painted surface is the root's chip-paint child; resolve it
        // and its content children for every repaint below.
        let paint = self.children_of.get(entity).ok().and_then(|children| {
            children
                .iter()
                .copied()
                .find(|child| self.paints.contains(*child))
        });
        let paint_children: Vec<Entity> = paint
            .and_then(|paint| self.children_of.get(paint).ok())
            .map_or_else(Vec::default, |children| children.iter().copied().collect());
        let label_entity = paint_children
            .iter()
            .copied()
            .find(|child| self.labels.contains(*child));
        // The border rides the foreground overlay child, not the paint
        // node (`Md3ChipBorderOverlay`): locate it among the paint
        // children the same way `paint` itself was resolved above.
        let border_overlay = paint_children
            .iter()
            .copied()
            .find(|child| self.border_overlays.contains(*child));

        let mut border_transitioning = false;
        if let (Some(paint), Some(scheme)) = (paint, scheme) {
            // Capture the visible palette before repainting so the 195 ms
            // selection blend (`chip.dart:1435`) starts from it.
            let from_container = self
                .backgrounds
                .get(paint)
                .map_or(Color::NONE, |background| background.0);
            let to_container = chip_background_color(tokens.background, scheme, disabled);
            let from_content = label_entity
                .and_then(|label| self.visuals.get_mut(label).ok())
                .map_or_else(|| scheme.color(content_token), |(_, color, ..)| color.0);
            let to_content = scheme.color(content_token);
            if disabled {
                // WP-30-1/B30: a disabled repaint writes the disabled palette
                // directly; a transition still running from an earlier
                // selection/enable flip must stop, or the ripple runtime would
                // keep painting the old enabled blend over the disabled tints.
                commands
                    .entity(entity)
                    .remove::<crate::effects::state_layer::Md3ActionPaletteTransition>();
            } else {
                let mut palette = crate::effects::state_layer::Md3ActionPaletteTransition::new(
                    from_container,
                    to_container,
                    from_content,
                    to_content,
                    0.0,
                    0.0,
                )
                // Flutter's chip background tween
                // (`chip.dart:1189-1194`) evaluates between the
                // background and selected colours, but both endpoints
                // resolve through the same state-dependent default
                // colour property (`_IndividualOverrides`,
                // `chip.dart:1519-1542` against the M3 defaults), so for
                // a framework-default chip both endpoints are already
                // the new state's colour and the background snaps at
                // the toggle. Only carried widget/theme colour
                // overrides make the endpoints differ and animate.
                .with_duration(if reduced_motion || !has_theme_overrides {
                    0.0
                } else if was_disabled != disabled {
                    // Enable flip: Flutter's `enableAnimation` (75 ms
                    // default, `chip.dart:1053`) drives the colour repaint.
                    state.effective_enable_duration_secs()
                } else {
                    state.effective_select_duration_secs()
                });
                palette.container_entities = vec![paint];
                palette.content_entities = label_entity.into_iter().collect();
                if palette.is_active() {
                    commands.entity(entity).insert(palette);
                } else {
                    // Also clear a stale transition when this repaint snaps
                    // (reduced motion or a no-op colour change).
                    commands
                        .entity(entity)
                        .remove::<crate::effects::state_layer::Md3ActionPaletteTransition>();
                }
            }
            let painted_background = if disabled && selected {
                // Disabled selected keeps the 12 % tint row.
                chip_background_color(tokens.background, scheme, disabled)
            } else {
                to_container
            };
            if let Ok(mut background) = self.backgrounds.get_mut(paint) {
                background.0 = painted_background;
            }
            // The shape side animates over the chip `Material`'s 75 ms
            // shape tween (`chip.dart:999,1408`): a selection flip that
            // changes the resolved border colour starts the straight
            // sRGB side lerp instead of snapping (reduced motion and
            // the disabled palette snap, as before).
            let to_border = chip_paint_color(tokens.border, scheme);
            let border_from = border_overlay
                .and_then(|overlay| self.borders.get(overlay).ok())
                .map(|border| border.top);
            let start_border_transition = !disabled
                && !reduced_motion
                && border_overlay.is_some()
                && border_from.is_some_and(|from| from != to_border);
            // Where the frame border is transparent, the paint ring
            // itself carries the container colour (Bevy's background
            // fills only the padding box, so the ring would otherwise
            // show the backdrop 1 dp inside the painted edge); where a
            // side is drawn settled, the paint border stays transparent
            // and the foreground overlay is the only border painter, so
            // the ring blends exactly once. While the side lerps it is
            // translucent mid-flight and must blend over the fill (as
            // Flutter's shape fill extends under its side), not over
            // the page/shadow beneath the chip, so the ring carries
            // the fill for the duration of the transition too.
            if let Ok(mut paint_border) = self.borders.get_mut(paint) {
                *paint_border = BorderColor::all(
                    if matches!(tokens.border, ChipPaint::Transparent) || start_border_transition {
                        painted_background
                    } else {
                        Color::NONE
                    },
                );
            }
            if start_border_transition
                && let Some(overlay) = border_overlay
                && let Some(from_border) = border_from
            {
                border_transitioning = true;
                commands.entity(entity).insert(Md3ChipBorderTransition::new(
                    from_border,
                    to_border,
                    overlay,
                    painted_background,
                    chip_paint_token(tokens.border),
                ));
            } else if let Some(overlay) = border_overlay
                && let Ok(mut border) = self.borders.get_mut(overlay)
            {
                *border = BorderColor::all(to_border);
            }
            // Shadow casting follows the selection (see the spawn-side
            // resolution): a selected flat filter/choice chip casts the
            // default shadow while it press-elevates, an unselected one
            // resolves `shadowColor` to transparent. Losing cast status
            // defers the suppression until the elevation transition has
            // run back to 0 (`Md3ChipShadowPendingSuppression`): Flutter
            // lerps both elevation and shadow colour over the same
            // 75 ms, so the shadow fades out instead of vanishing in
            // one frame at the toggle.
            let casts_shadow = (state.elevated
                && matches!(
                    state.kind,
                    Md3ChipKind::Assist
                        | Md3ChipKind::Filter
                        | Md3ChipKind::Choice
                        | Md3ChipKind::Suggestion
                ))
                || (selected && matches!(state.kind, Md3ChipKind::Filter | Md3ChipKind::Choice));
            if casts_shadow {
                commands
                    .entity(paint)
                    .remove::<ThemeShadowColor>()
                    .remove::<Md3ChipShadowPendingSuppression>();
            } else if self
                .shadow_overrides
                .get(paint)
                .is_ok_and(|over| over.0 == Color::NONE)
            {
                commands
                    .entity(paint)
                    .remove::<Md3ChipShadowPendingSuppression>();
            } else {
                commands
                    .entity(paint)
                    .insert(Md3ChipShadowPendingSuppression {
                        shadow: scheme.color(SemanticToken::Shadow),
                    });
            }
        }
        if disabled {
            commands.entity(entity).remove::<Md3ChipBorderTransition>();
            if let Some(paint) = paint {
                commands
                    .entity(paint)
                    .remove::<ThemeBackgroundColor>()
                    .remove::<ThemeBorderColor>();
            }
            if let Some(overlay) = border_overlay {
                commands.entity(overlay).remove::<ThemeBorderColor>();
            }
        } else if let Some(paint) = paint {
            // Background binds on the paint node; the border binds on
            // the foreground overlay (`Md3ChipBorderOverlay`).
            let border_target = border_overlay.unwrap_or(paint);
            match (
                chip_background_token(tokens.background, disabled),
                chip_paint_token(tokens.border),
            ) {
                (Some(bg), Some(bd)) => {
                    commands.entity(paint).insert(ThemeBackgroundColor::new(bg));
                    commands
                        .entity(border_target)
                        .insert(ThemeBorderColor::new(bd));
                }
                (Some(bg), None) => {
                    commands.entity(paint).insert(ThemeBackgroundColor::new(bg));
                    commands.entity(border_target).remove::<ThemeBorderColor>();
                }
                (None, Some(bd)) => {
                    commands.entity(paint).remove::<ThemeBackgroundColor>();
                    commands
                        .entity(border_target)
                        .insert(ThemeBorderColor::new(bd));
                }
                (None, None) => {
                    commands.entity(paint).remove::<ThemeBackgroundColor>();
                    commands.entity(border_target).remove::<ThemeBorderColor>();
                }
            }
            // A transparent frame border paints the container colour
            // into the paint ring, so the ring binds the background
            // role; drawn sides bind only on the overlay above.
            if matches!(tokens.border, ChipPaint::Transparent)
                && let Some(bg) = chip_background_token(tokens.background, disabled)
            {
                commands.entity(paint).insert(ThemeBorderColor::new(bg));
            } else {
                commands.entity(paint).remove::<ThemeBorderColor>();
            }
            // While the shape-side lerp above runs, the overlay's theme
            // binding stays off so the theme sync cannot overwrite the
            // blended colour mid-flight; the transition restores it at
            // settle.
            if border_transitioning {
                commands.entity(border_target).remove::<ThemeBorderColor>();
            }
        }

        let delete_token = if selected {
            SemanticToken::OnSecondaryContainer
        } else {
            SemanticToken::OnSurfaceVariant
        };
        for child in paint_children {
            if self.delete_buttons.contains(child) {
                // The delete button owns its tab stop only while the chip is
                // enabled and deletable; a disabled chip blocks it entirely.
                let delete_tabbable = !disabled && state.trailing_remove;
                sync_tab_stop(commands, child, delete_tabbable, self.tabs.contains(child));
                sync_chip_directional_marker(commands, child, delete_tabbable);
                sync_toggle_disabled_marker(commands, child, disabled);
            }
            if let Ok((mut color, mut theme_color)) = self.delete_icons.get_mut(child) {
                if disabled {
                    if let Some(scheme) = scheme {
                        color.0 = disabled_content_color(scheme);
                    }
                    commands.entity(child).remove::<ThemeTextColor>();
                } else {
                    if let Some(scheme) = scheme {
                        color.0 = scheme.color(delete_token);
                    }
                    theme_color.0 = delete_token;
                }
            }
            if let Ok(mut node) = self.leading_containers.get_mut(child) {
                node.display = if show_checkmark {
                    Display::None
                } else {
                    Display::Flex
                };
            }
            if !show_checkmark && let Ok(mut node) = self.avatar_nodes.get_mut(child) {
                // No checkmark replaces the avatar (deselected, or
                // `showCheckmark=false`): keep the drawer fully open so a
                // settled selected chip shows its avatar again instead of
                // inheriting the drawn-out width of the select run.
                node.width = Val::Px(CHIP_AVATAR_DP);
                node.display = Display::Flex;
            }
            let Ok((mut text, mut color, theme_color, mut font, node, is_checkmark, is_slot_icon)) =
                self.visuals.get_mut(child)
            else {
                continue;
            };
            // Avatars and delete icons keep their own roles; only the label and the
            // checkmark follow the selected-content role.
            if is_slot_icon {
                continue;
            }
            let child_token = if is_checkmark {
                checkmark_token
            } else {
                content_token
            };
            if disabled {
                if let Some(scheme) = scheme {
                    color.0 = disabled_content_color(scheme);
                }
                commands.entity(child).remove::<ThemeTextColor>();
            } else {
                if let Some(scheme) = scheme {
                    color.0 = scheme.color(child_token);
                }
                // The binding is optional in the query: a chip that
                // was disabled (binding removed) and re-enables — or
                // simply survives a theme change while disabled above
                // — must still be reached here.
                match theme_color {
                    Some(mut theme_color) => theme_color.0 = child_token,
                    None => {
                        commands
                            .entity(child)
                            .insert(ThemeTextColor::new(child_token));
                    }
                }
            }
            if is_checkmark {
                // The glyph text stays mounted in both directions so the reveal
                // can fade/scale out; the transition system hides the node only
                // once the reverse run settles. The font keeps its 18 dp size —
                // Flutter animates transform and opacity, not the font
                // (`chip.dart:1067-1070`). WP-5: with `showCheckmark=false`
                // the glyph never mounts (the transition gate keeps it
                // hidden mid-run as well). Issue #7: a settled unselected
                // chip (no reverse run in flight) keeps the slot hidden and
                // the glyph unmounted so it reserves no layout space.
                font.font_size = FontSize::Px(CHIP_ICON_DP);
                let show_glyph =
                    state.show_checkmark.unwrap_or(true) && (selected || checkmark_reverse_running);
                let slot_width_dp = self
                    .checkmarks
                    .get(child)
                    .map_or(0.0, |mark| mark.slot_width_dp);
                if show_glyph {
                    CHECK_GLYPH.clone_into(&mut text.0);
                    if let Some(mut node) = node {
                        node.display = Display::Flex;
                        node.width = Val::Px(slot_width_dp);
                    }
                } else {
                    text.0.clear();
                    if let Some(mut node) = node {
                        if slot_capable {
                            // Stay mounted at width 0: the selection
                            // transition animates this width, and the
                            // column gap after the empty slot reproduces
                            // Flutter's dismissed-drawer label inset
                            // without reserving glyph space.
                            node.display = Display::Flex;
                            node.width = Val::Px(0.0);
                        } else {
                            node.display = Display::None;
                        }
                    }
                }
                if let Ok(mut mark) = self.checkmarks.get_mut(child) {
                    mark.base_alpha = color.0.alpha();
                }
            }
        }
    }
}

/// Toggles a filter, choice, or input chip, refreshes its colours and
/// checkmark, and emits [`Md3Toggled`].
pub(super) fn on_chip_activated(
    activate: On<Activate>,
    mut chips: Query<(&mut Md3ChipState, &mut Md3InteractionState)>,
    mut visuals: ChipVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok((mut state, mut interaction)) = chips.get_mut(entity) else {
        return;
    };
    if state.disabled || !state.kind.is_toggling() {
        return;
    }

    state.selected.toggle();
    let selected = state.selected;
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    visuals.apply_visuals(
        entity,
        &state,
        &mut interaction,
        scheme.as_ref(),
        reduced_motion,
        &mut commands,
    );

    commands.trigger(Md3Toggled { entity, selected });
}

/// Repaints chips whose [`Md3ChipState`] was mutated directly.
///
/// Registered by `Md3SelectionPlugin`; observer writes land
/// here too, so the repaint stays idempotent and event-free (the activation
/// observer owns [`Md3Toggled`]).
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export in the private toggles module (toggles/mod.rs); pub(crate) on the definition keeps the effective ceiling at that re-export, pub would expose the system in the public API"
)]
pub(crate) fn sync_chip_state_system(
    mut visuals: ChipVisuals,
    mut changed: Query<(Entity, Ref<Md3ChipState>, &mut Md3InteractionState)>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    for (entity, state, mut interaction) in &mut changed {
        if !state.is_changed() && !theme_dirty {
            continue;
        }
        visuals.apply_visuals(
            entity,
            &state,
            &mut interaction,
            scheme.as_ref(),
            reduced_motion,
            &mut commands,
        );
    }
}

/// Pressed-elevation level held back while a keyboard activation owns
/// the chip's pressed flag (see
/// [`sync_chip_keyboard_elevation_system`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(in crate::components::selection) struct Md3ChipKeyboardElevationHold(
    pub(in crate::components::selection) ElevationLevel,
);

/// Keeps a chip's press elevation pointer-driven, like Flutter's
/// `RawChip._isTapping` (`chip.dart:1022,1099-1125,1405`): the elevation
/// rises only while a pointer is down, never for the 100 ms keyboard
/// pressed highlight (whose `WidgetState.pressed` the `InkWell` sets
/// without any tap-down). While a [`Md3KeyboardPress`] timer runs with
/// no pointer down, the pressed-elevation level is held at the resting
/// level and restored when the timer ends or a pointer press lands.
/// Visits only chips carrying the timer or the hold.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export, like sync_chip_state_system"
)]
pub(crate) fn sync_chip_keyboard_elevation_system(
    mut commands: Commands,
    mut chips: Query<
        (
            Entity,
            &mut Md3BaseElevation,
            Option<&Md3ChipKeyboardElevationHold>,
            Has<Md3KeyboardPress>,
            Has<Pressed>,
            Option<&PickingInteraction>,
        ),
        Or<(With<Md3KeyboardPress>, With<Md3ChipKeyboardElevationHold>)>,
    >,
) {
    for (entity, mut base, hold, keyboard_timer, pointer_marker, picking) in &mut chips {
        let pointer_down = pointer_marker
            || picking.is_some_and(|picking| *picking == PickingInteraction::Pressed);
        if let Some(hold) = hold {
            if !keyboard_timer || pointer_down {
                if base.pressed != Some(hold.0) {
                    base.pressed = Some(hold.0);
                }
                commands
                    .entity(entity)
                    .remove::<Md3ChipKeyboardElevationHold>();
            }
        } else if keyboard_timer
            && !pointer_down
            && let Some(level) = base.pressed
        {
            commands
                .entity(entity)
                .insert(Md3ChipKeyboardElevationHold(level));
            base.pressed = None;
        }
    }
}

/// Spawns a chip and returns its entity.
#[must_use]
pub fn md_chip(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
    kind: Md3ChipKind,
) -> Entity {
    Md3Chip::new(label, kind).spawn(commands, parent, theme)
}
