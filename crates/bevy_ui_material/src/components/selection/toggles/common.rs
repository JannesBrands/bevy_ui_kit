//! Shared constants and helpers for the selection toggles.

use super::transition::Md3SelectionTransition;
use crate::core::a11y::{Md3A11yMeta, Md3A11yToggled, Md3FocusRing};
use crate::core::events::Md3CheckboxValue;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::Md3RippleState;
use crate::effects::state_layer::Md3StateLayerFade;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::{StateLayerTokens, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};
use bevy::color::Color;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, FlexDirection, InlineDirection, Node, PositionType, UiRect, Val,
    ZIndex,
};
use bevy_ui_foundation::numeric::fraction_or;

/// Interactive target size of a checkbox, radio button, or switch in logical
/// pixels.
pub const SELECTION_TOUCH_TARGET_DP: f32 = 48.0;

/// Visual size of a checkbox indicator in logical pixels.
///
/// Flutter's `Checkbox.width` is 18 dp (`checkbox.dart:438`).
pub const SELECTION_INDICATOR_DP: f32 = 18.0;

/// Outer diameter of a radio button indicator in logical pixels (WP-3/R1).
///
/// Flutter paints a 16 dp rect (`_kOuterRadius = 8`, `radio.dart:31`) with a
/// centred 2 dp stroke, so the effective outside measure is 18 dp and the
/// dot is Ø9 (`_kInnerRadius = 4.5`). Bevy lays out border-box, so the node
/// is 18 dp wide including the stroke, leaving a 14 dp inner face.
pub const RADIO_OUTER_DP: f32 = 18.0;

/// Stroke width of the radio button ring in logical pixels.
pub const RADIO_BORDER_DP: f32 = 2.0;

/// Inner face of the radio ring in logical pixels.
///
/// `(18 outer - 2 * 2 stroke) = 14 dp` inside the border-box ring.
pub const RADIO_INNER_DP: f32 = 2.0f32.mul_add(-RADIO_BORDER_DP, RADIO_OUTER_DP);

/// Diameter of the filled dot inside a selected radio button in logical pixels.
///
/// Flutter's dot is Ø9 (`2 * _kInnerRadius`, `radio.dart:32`); inside the
/// 14 dp inner face that leaves 2.5 dp of ring space on every side.
pub const RADIO_DOT_DP: f32 = 9.0;

/// Ring space that remains around the selected dot on each side.
///
/// `(14 inner - 9 dot) / 2 = 2.5 dp`.
pub const RADIO_DOT_GAP_DP: f32 = (RADIO_INNER_DP - RADIO_DOT_DP) / 2.0;

/// Radius of a toggle's radial hover/press reaction disc in logical pixels.
///
/// Flutter's `ToggleableStateMixin.paintRadialReaction` draws a filled
/// circle of `splashRadius` centred on the control (`toggleable.dart`);
/// the M3 defaults resolve it to 20 dp for the checkbox and switch
/// (`40.0 / 2` in `checkbox_defaults_m3.g.dart` /
/// `switch_defaults_m3.g.dart`) and the radio falls back to
/// `kRadialReactionRadius = 20` (`constants.dart:42`).
pub(super) const TOGGLE_REACTION_RADIUS_DP: f32 = 20.0;

/// Marker for a toggle's radial reaction disc node.
///
/// The disc is the paint target of the root's [`Md3RippleState`]: the
/// ripple material (state layer plus splash) masks to the disc node's
/// rounded box, so a Ø40 dp node with 20 dp corner radii paints exactly
/// Flutter's radial reaction circle instead of washing the whole tap
/// target. The node is `Pickable::IGNORE` and sits behind the indicator
/// (checkbox/radio) or between track and thumb (switch, which moves it
/// with the thumb centre).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::components::selection) struct Md3ToggleReactionDisc;

/// Spawns the radial reaction disc of a toggle under `root` and returns it.
///
/// `radius_dp` is the disc radius (the themed splash radius for radios,
/// [`TOGGLE_REACTION_RADIUS_DP`] otherwise); `left`/`top`/`margin` place
/// it (centred on the root for checkbox/radio, re-anchored at the thumb
/// centre for the switch); `z_index` orders it among the root's children
/// (`-1` behind the indicator for checkbox/radio, `0` between track and
/// thumb for the switch). The caller routes the root's ripple paint with
/// `Md3RipplePaintTarget(disc)` so the state layer and splash mask to
/// the disc instead of the root box.
pub(super) fn spawn_toggle_reaction_disc(
    commands: &mut Commands,
    root: Entity,
    radius_dp: f32,
    left: Val,
    top: Val,
    margin: UiRect,
    z_index: i32,
) -> Entity {
    let edge = (radius_dp * 2.0).max(0.0);
    commands
        .spawn((
            Md3ToggleReactionDisc,
            ZIndex(z_index),
            Node {
                position_type: PositionType::Absolute,
                left,
                top,
                width: Val::Px(edge),
                height: Val::Px(edge),
                margin,
                border_radius: bevy::ui::BorderRadius::all(Val::Px(radius_dp.max(0.0))),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
            ChildOf(root),
        ))
        .id()
}

/// Tap-target size of a selection toggle (WP-3/X2).
///
/// Mirrors Flutter's `MaterialTapTargetSize` (`theme_data.dart`): `padded`
/// keeps the 48 dp minimum interactive dimension (`constants.dart:27`
/// `kMinInteractiveDimension`), `shrinkWrap` collapses it to 40 dp, which
/// is what a list-tile slot provides.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TapTargetSize {
    /// 48 dp touch target (Flutter default).
    #[default]
    Padded,
    /// 40 dp touch target for dense slots such as list tiles.
    ShrinkWrap,
}

/// Returns the touch-target edge for `size` under `density` in logical
/// pixels (md-inputs WP-3/T11).
///
/// Flutter computes the toggle size as the tap-target base (48 dp padded,
/// 40 dp shrink-wrap) plus the visual-density adjustment
/// (`checkbox.dart:514-526`, `radio.dart:736-748`:
/// `size += effectiveVisualDensity.baseSizeAdjustment`, with
/// `baseSizeAdjustment = density * 4` per axis,
/// `theme_data.dart:3307-3312`).
///
/// The theme density therefore lowers the padded target from 48 dp to 40 dp
/// under [`Md3VisualDensity::COMPACT`], and the shrink-wrap target from 40 dp
/// to 32 dp, exactly like the button tap-target footprint in
/// `buttons/footprint.rs`.
#[must_use]
pub(super) const fn tap_target_dp(size: Md3TapTargetSize, density: Md3VisualDensity) -> f32 {
    match size {
        Md3TapTargetSize::Padded => density.tap_target_dp(),
        Md3TapTargetSize::ShrinkWrap => {
            let shrunk = 40.0 + density.min_size_delta_y_dp();
            if shrunk < 0.0 { 0.0 } else { shrunk }
        }
    }
}

/// Resolves the effective tap-target mode of one toggle spawn
/// (md-inputs WP-27-1/MAT-14).
///
/// The builder override wins; otherwise the theme's `materialTapTargetSize`
/// applies. This mirrors Flutter's
/// `widget tapTargetSize ?? theme.materialTapTargetSize`
/// (`checkbox.dart:510-525`, `radio.dart`, `switch.dart`) and the button
/// resolution in `actions/buttons/footprint.rs`.
///
/// On desktop the theme default is `shrinkWrap`, so a toggle without an
/// explicit builder size spawns at the 40 dp (density-adjusted) target instead
/// of the padded 48 dp.
#[must_use]
pub(super) const fn resolve_tap_target_size(
    builder: Option<Md3TapTargetSize>,
    theme: &Md3Theme,
) -> Md3TapTargetSize {
    match builder {
        Some(size) => size,
        None => match theme.material_tap_target_size {
            Md3MaterialTapTargetSize::Padded => Md3TapTargetSize::Padded,
            Md3MaterialTapTargetSize::ShrinkWrap => Md3TapTargetSize::ShrinkWrap,
        },
    }
}

/// Returns the density-adjusted tap-target edge a toggle spawn
/// reserves: [`resolve_tap_target_size`] against `theme`, then
/// [`tap_target_dp`] under the theme density (MAT-14).
#[must_use]
pub(super) const fn effective_tap_target_dp(
    builder: Option<Md3TapTargetSize>,
    theme: &Md3Theme,
) -> f32 {
    tap_target_dp(
        resolve_tap_target_size(builder, theme),
        theme.visual_density,
    )
}

/// Returns `+1.0` for LTR and `-1.0` for RTL (WP-13 helper, pulled
/// forward into WP-3 for the switch drag sign).
///
/// `LayoutDirection::mirror_factor` in `theme.rs` is the same factor;
/// this free function matches the `direction_sign(theme)` call shape
/// the toggle drag/keyboard code uses.
#[must_use]
pub(super) const fn direction_sign(theme: &Md3Theme) -> f32 {
    theme.direction_sign()
}

/// Links a toggle control entity back to its selection list-tile row,
/// so toggle observers can refresh the row's a11y meta (WP-3/SE1).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3ListTileControlRow(pub(super) Entity);

/// Glyph shown inside a checked checkbox.
pub(super) const CHECK_GLYPH: &str = "\u{E5CA}";

/// Glyph shown inside an off-state switch thumb when `show_icons` is set.
///
/// Flutter resolves `Icons.close` for the inactive thumb
/// (`switch.dart:982-984`).
pub(super) const CLOSE_GLYPH: &str = "\u{E5CD}";

/// Glyph shown inside an on-state switch thumb when `show_icons` is set.
pub(super) const SWITCH_CHECK_GLYPH: &str = CHECK_GLYPH;

/// Returns the disabled content colour, `onSurface` at 38 %.
///
/// Material 3 renders disabled content with the `onSurface` role at 38 %
/// opacity (`checkbox_defaults_m3.g.dart:20-54`,
/// `switch_defaults_m3.g.dart:18-57`, `radio_defaults_m3.g.dart:20-40`).
pub(super) fn disabled_content_color(scheme: &Md3ColorScheme) -> Color {
    // Re-solved against the scheme surface (`disabled_color`): the nominal
    // 38 % would paint paler than Flutter's sRGB blend in the light scheme.
    disabled_color(scheme, StateLayerTokens::DISABLED_CONTENT)
}

/// Returns the disabled container/outline colour, `onSurface` at 12 %.
///
/// Disabled containers and outlines use the `onSurface` role at 12 % opacity
/// (`switch_defaults_m3.g.dart:58-79`, `chip_defaults_m3.g.dart:42-47`).
pub(super) fn disabled_container_color(scheme: &Md3ColorScheme) -> Color {
    disabled_color(scheme, StateLayerTokens::DISABLED_CONTAINER)
}

/// Horizontal gap between a selection control and its visible label,
/// applied as the flex row's `column_gap` (md-inputs WP-3/T31).
pub(super) const SIDE_LABEL_GAP_DP: f32 = 8.0;

/// Leading/trailing slot a selection list tile reserves for a checkbox or
/// radio button.
///
/// Flutter's `ListTile.minLeadingWidth` is 40 dp (`list_tile.dart:1769`) and
/// `CheckboxListTile`/`RadioListTile` default their control to
/// `MaterialTapTargetSize.shrinkWrap`, so the 40 dp minimum wins.
pub(super) const LIST_TILE_CONTROL_SLOT_DP: f32 = 40.0;

/// Leading/trailing slot a selection list tile reserves for a switch.
///
/// Flutter's M3 `Switch` is 52 dp wide inside a 60 dp box
/// (`switch.dart:2361-2367`), and `SwitchListTile` keeps that full width
/// (`switch_list_tile.dart:645-660`).
pub(super) const LIST_TILE_SWITCH_SLOT_DP: f32 = 60.0;

/// Font size of a visible selection label in logical pixels.
pub(super) const SIDE_LABEL_FONT_DP: f32 = 14.0;

/// Stroke width of the checkbox outline and its active-side path in
/// logical pixels (Flutter `_kStrokeWidth = 2.0`,
/// `checkbox.dart:687`).
pub(super) const CHECKBOX_STROKE_DP: f32 = 2.0;

/// Eased checkbox progress at which the drawing swaps from the outline
/// morph to the fill + growing mark (`checkbox.dart:885-895`).
const CHECKBOX_MID_PROGRESS: f32 = 0.5;

/// Which stroke of the checkbox mark a [`Md3CheckboxStroke`] node draws.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::components::selection) struct Md3CheckboxStroke(
    /// The segment this node draws.
    pub(super) Md3CheckboxStrokeKind,
);

/// Segment identity of a [`Md3CheckboxStroke`] node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::components::selection) enum Md3CheckboxStrokeKind {
    /// Short check stroke (`_drawCheck` first leg, `checkbox.dart:834-838`).
    CheckShort,
    /// Long check stroke (`_drawCheck` second leg, `checkbox.dart:839-844`).
    CheckLong,
    /// Indeterminate dash (`_drawDash`, `checkbox.dart:849-866`).
    Dash,
}

/// Marker for the fixed 18 dp plate carrying a checkbox's mark strokes.
///
/// The plate is centred in the toggle root like the indicator but does
/// not morph with it: Flutter draws the mark inside the full 18 dp
/// `_markSquare` (`checkbox.dart:792-805`) even while the box shrinks
/// at the midpoint (`_outerRectAt`, `checkbox.dart:765-770`).
#[derive(Component)]
pub(in crate::components::selection) struct Md3CheckboxMarkPlate;

/// One stroke node's placement inside the mark plate: unrotated
/// `left`/`top`/`width` in dp plus the rotation (radians) about the
/// node's centre.
pub(in crate::components::selection) type CheckboxStrokePlacement = (f32, f32, f32, f32);

/// Placements of the three mark strokes at painter progress `t`
/// (`_CheckboxPainter.paint`, `checkbox.dart:868-919`), in plate
/// coordinates (the 18 dp `_markSquare` at `markInsets` zero).
///
/// The check (`dash == false`) is drawn only past the midpoint: the
/// short stroke grows over the first half of `tShrink = (t - 0.5) * 2`
/// and the long stroke over the second half (`_drawCheck`,
/// `checkbox.dart:818-847`). The dash (`dash == true`) grows from the
/// square centre over the whole `tShrink` (`_drawDash`). Each check
/// leg extends 1 dp past the joint once both legs show, covering the
/// butt-cap wedge the miter join fills in Flutter. Returned as
/// `[short, long, dash]`; unused kinds get width 0.
#[must_use]
pub(super) fn checkbox_mark_placements(t: f32, dash: bool) -> [CheckboxStrokePlacement; 3] {
    let t = fraction_or(t, 0.0);
    let t_shrink = ((t - CHECKBOX_MID_PROGRESS) * 2.0).clamp(0.0, 1.0);
    let square = SELECTION_INDICATOR_DP;
    let start = (square * 0.15, square * 0.45);
    let mid = (square * 0.40, square * 0.70);
    let end = (square * 0.85, square * 0.25);
    let half_stroke = CHECKBOX_STROKE_DP / 2.0;
    let empty = (0.0, 0.0, 0.0, 0.0);
    if dash {
        let width = square * 0.6 * t_shrink;
        let centre = square / 2.0;
        return [
            empty,
            empty,
            (centre - width / 2.0, centre - half_stroke, width, 0.0),
        ];
    }
    let short_frac = (t_shrink * 2.0).min(1.0);
    let long_frac = t_shrink.mul_add(2.0, -1.0).max(0.0);
    let joint_extend = if long_frac > 0.0 { half_stroke } else { 0.0 };
    let short_dir = (mid.0 - start.0, mid.1 - start.1);
    let short_len = short_dir.0.hypot(short_dir.1);
    let short_unit = (short_dir.0 / short_len, short_dir.1 / short_len);
    let short_drawn = short_len * short_frac;
    let short_width = short_drawn + joint_extend;
    let short_centre = (
        short_unit.0.mul_add(short_width / 2.0, start.0),
        short_unit.1.mul_add(short_width / 2.0, start.1),
    );
    let long_dir = (end.0 - mid.0, end.1 - mid.1);
    let long_len = long_dir.0.hypot(long_dir.1);
    let long_unit = (long_dir.0 / long_len, long_dir.1 / long_len);
    let long_drawn = long_len * long_frac;
    let long_width = long_drawn + joint_extend;
    let long_centre = (
        long_unit
            .0
            .mul_add((long_drawn - joint_extend) / 2.0, mid.0),
        long_unit
            .1
            .mul_add((long_drawn - joint_extend) / 2.0, mid.1),
    );
    let angle = |unit: (f32, f32)| unit.1.atan2(unit.0);
    [
        (
            short_centre.0 - short_width / 2.0,
            short_centre.1 - half_stroke,
            short_width,
            angle(short_unit),
        ),
        (
            long_centre.0 - long_width / 2.0,
            long_centre.1 - half_stroke,
            long_width,
            angle(long_unit),
        ),
        empty,
    ]
}

/// Indicator box size in logical pixels at `progress`: Flutter's
/// `_outerRectAt` shrinks the square by one stroke width on each side
/// at the midpoint (`inset = 1 - |t - 0.5| * 2`, `size = 18 - inset *
/// 2`, `checkbox.dart:756-761`) and expands it back to 18 dp.
#[must_use]
pub(super) fn checkbox_morph_extent_dp(progress: f32) -> f32 {
    let t = fraction_or(progress, 0.0);
    let inset = ((t - CHECKBOX_MID_PROGRESS).abs() * 2.0).mul_add(-1.0, 1.0);
    CHECKBOX_STROKE_DP.mul_add(-inset, SELECTION_INDICATOR_DP)
}

/// Marker for the indicator entity of a rendered checkbox.
///
/// Visual sync and transition lookup find the indicator through this marker
/// instead of assuming it is the root's first child, so a label or slot
/// sibling can never be mistaken for the indicator geometry.
#[derive(Component)]
pub(in crate::components::selection) struct Md3CheckboxIndicator;

/// Synchronises the derived disabled markers of a toggle entity.
///
/// The widget state component's `disabled` flag is the single source of
/// truth. [`Md3Disabled`] and Bevy's `InteractionDisabled` are derived output
/// for core systems (picking, tab navigation, theme sync) and are written only
/// here, from the repaint paths.
///
/// Observers guard on the state flag, never on these markers, so a runtime
/// `disabled` flip blocks activation in the same frame it lands, before any
/// `PostUpdate` repaint could propagate the marker.
pub(super) fn sync_toggle_disabled_marker(commands: &mut Commands, entity: Entity, disabled: bool) {
    if disabled {
        commands
            .entity(entity)
            .insert((bevy::ui::InteractionDisabled, Md3Disabled));
    } else {
        commands
            .entity(entity)
            .remove::<(bevy::ui::InteractionDisabled, Md3Disabled)>();
    }
}

/// Closes one toggle activation: adopts the consensus value and emits the
/// activation event when the value actually moved.
///
/// This is the shared tail of the checkbox/switch/radio activation observers;
/// the tri-state stale-payload logic and the radio three-way reconcile stay
/// widget-specific in their callers.
///
/// After the repaint mirrored the new value into the native `Checked`
/// projection, the value becomes the agreed consensus, and `emit` runs only
/// on a real change.
pub(super) fn finish_toggle_activation<T>(
    sync: Option<&mut bevy_ui_foundation::ControlledSync<T>>,
    consensus: T,
    changed: bool,
    commands: &mut Commands,
    emit: impl FnOnce(&mut Commands),
) {
    if let Some(sync) = sync {
        sync.adopt(consensus);
    }
    if changed {
        emit(commands);
    }
}

/// Shared root components of a selection toggle (`Md3Checkbox`, `Md3Switch`,
/// `Md3RadioButton`): the touch-target node, interaction and accessibility
/// state, the eased transition, and the hover state layer.
pub(super) struct ToggleRootSpec {
    /// Layout node of the toggle root.
    pub(super) node: Node,
    /// Interaction flags mirroring the toggle state.
    pub(super) interaction: Md3InteractionState,
    /// Eased selection transition settled at the initial value.
    pub(super) transition: Md3SelectionTransition,
    /// Hover/press state-layer material base.
    pub(super) ripple: Md3RippleState,
    /// Accessibility metadata.
    pub(super) a11y: Md3A11yMeta,
    /// Whether the root starts as a tab stop (enabled, and for radios the
    /// roving-tabindex holder). Disabled controls are never tab stops.
    pub(super) tabbable: bool,
}

/// Spawns the shared root of a selection toggle plus its widget-specific
/// `extra` bundle (state component, native widget marker, painted colours).
#[must_use]
pub(super) fn spawn_toggle_root(
    commands: &mut Commands,
    parent: Entity,
    spec: ToggleRootSpec,
    extra: impl Bundle,
) -> Entity {
    let mut entity = commands.spawn((
        extra,
        PickingInteraction::default(),
        spec.interaction,
        spec.transition,
        spec.ripple,
        Md3StateLayerFade::default(),
        spec.a11y,
        ChildOf(parent),
        spec.node,
    ));
    if spec.tabbable {
        entity.insert((TabIndex(0), Md3FocusRing::new()));
    }
    entity.id()
}

/// Returns the container role of a checkbox indicator, if it is filled.
///
/// Per M3 (`checkbox_defaults_m3.g.dart:20-54`) an *unchecked* checkbox has a
/// transparent fill even when `error` is set: it shows only the error outline.
/// The error role therefore belongs to the filled checked/indeterminate states.
pub(super) const fn checkbox_fill_token(
    value: Md3CheckboxValue,
    error: bool,
) -> Option<SemanticToken> {
    if value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate) {
        if error {
            Some(SemanticToken::Error)
        } else {
            Some(SemanticToken::Primary)
        }
    } else {
        None
    }
}

/// Returns the outline role of a checkbox indicator.
pub(super) const fn checkbox_border_token(value: Md3CheckboxValue, error: bool) -> SemanticToken {
    if error {
        SemanticToken::Error
    } else if value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate) {
        SemanticToken::Primary
    } else {
        SemanticToken::OnSurfaceVariant
    }
}

/// Returns the glyph role of a checkbox indicator.
///
/// A checked or indeterminate checkbox that carries validation error styling
/// is filled with the error role, so its glyph must contrast against error
/// rather than primary. Flutter uses `onError` for this case.
pub(super) const fn checkbox_glyph_token(value: Md3CheckboxValue, error: bool) -> SemanticToken {
    if error && (value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate)) {
        SemanticToken::OnError
    } else {
        SemanticToken::OnPrimary
    }
}

/// Returns the state-layer (overlay) role painted over a hovered checkbox.
///
/// The M3 `overlayColor` resolver paints the selected box with `primary` at
/// 8 % while hovered and the unselected box with `onSurface` at 8 %
/// (`checkbox.dart` › `_CheckboxDefaultsM3.overlayColor`); an error box uses
/// the `error` role at 8 % in both cases.
///
/// The alpha itself comes from the effects runtime (`Md3StateLayerFade`, 50 ms
/// fade); this helper only picks the tint role, which the toggle observers
/// rewrite whenever the value changes.
pub(super) const fn checkbox_overlay_token(value: Md3CheckboxValue, error: bool) -> SemanticToken {
    checkbox_overlay_token_for_state(value, error, Md3InteractionState::new())
}

/// Returns the overlay role for a concrete interaction state (WP-2/C2).
///
/// Flutter swaps the pressed hue (`checkbox.dart:1011-1030`): a pressed
/// *selected* box reacts with `onSurface`, a pressed *unselected* box
/// with `primary` — the exact inverse of the hovered tint. Error keeps
/// the `error` role in every state.
pub(super) const fn checkbox_overlay_token_for_state(
    value: Md3CheckboxValue,
    error: bool,
    interaction: Md3InteractionState,
) -> SemanticToken {
    let selected = value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate);
    if error {
        SemanticToken::Error
    } else if interaction.pressed {
        if selected {
            SemanticToken::OnSurface
        } else {
            SemanticToken::Primary
        }
    } else if selected {
        SemanticToken::Primary
    } else {
        SemanticToken::OnSurface
    }
}

/// Returns the border role for a concrete interaction state (WP-2/C2).
///
/// An explicit widget/theme [`Md3StateProperty`] wins; otherwise an
/// unselected box reacts to hover/focus/press with `onSurface`
/// (`checkbox.dart:946-955`) instead of the resting `onSurfaceVariant`.
pub(super) fn checkbox_border_token_for_state(
    value: Md3CheckboxValue,
    error: bool,
    interaction: Md3InteractionState,
    widget: Option<&crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
    theme_property: Option<&crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
) -> SemanticToken {
    if let Some(token) = crate::foundations::state_property::resolve_state_property(
        widget,
        theme_property,
        interaction,
    ) {
        return *token;
    }
    let selected = value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate);
    if !selected
        && !error
        && !interaction.disabled
        && (interaction.hovered || interaction.focused || interaction.pressed)
    {
        SemanticToken::OnSurface
    } else {
        checkbox_border_token(value, error)
    }
}

/// Returns the state-layer (overlay) role painted over a hovered radio
/// button or switch: `primary` at 8 % while selected, `onSurface` at 8 %
/// while it is not (`radio.dart` › `_RadioDefaultsM3.overlayColor`,
/// `switch.dart` › `_SwitchDefaultsM3.overlayColor`).
pub(super) const fn selected_overlay_token(selected: bool) -> SemanticToken {
    if selected {
        SemanticToken::Primary
    } else {
        SemanticToken::OnSurface
    }
}

/// Returns the overlay role for a radio button in a concrete interaction
/// state (md-inputs WP-3/T12).
///
/// The M3 radio overlay resolver swaps the pressed hue exactly like the
/// checkbox one (`radio.dart` › `_RadioDefaultsM3.overlayColor`): a
/// pressed *selected* button reacts with `onSurface`, a pressed
/// *unselected* button with `primary` — the inverse of the hovered tint.
pub(super) const fn radio_overlay_token_for_state(
    selected: bool,
    interaction: Md3InteractionState,
) -> SemanticToken {
    if interaction.pressed {
        if selected {
            SemanticToken::OnSurface
        } else {
            SemanticToken::Primary
        }
    } else {
        selected_overlay_token(selected)
    }
}

/// Returns the overlay role for a switch in a concrete interaction state
/// (md-inputs WP-3/T12).
///
/// Unlike checkbox/radio, the M3 switch overlay never swaps hue on press
/// (`switch.dart` › `_SwitchDefaultsM3.overlayColor`): the selected switch
/// always reacts with `primary`, the unselected one with `onSurface`; only
/// the state-layer opacity changes with the interaction.
///
/// The interaction is still taken explicitly so the repaint reads the live
/// root state (custom `trackColor`/`thumbColor` properties resolve against it
/// in the switch repaint).
pub(super) const fn switch_overlay_token_for_state(
    selected: bool,
    _interaction: Md3InteractionState,
) -> SemanticToken {
    selected_overlay_token(selected)
}

/// Returns the ring/dot fill role for a radio button in a concrete
/// interaction state (md-inputs WP-3/T12).
///
/// An explicit widget [`Md3StateProperty`] wins; otherwise the M3 default
/// resolver (`radio.dart` › `_RadioDefaultsM3.fillColor`) applies: a selected
/// button always fills with `primary`, and an unselected button reacts to
/// hover/focus/press with `onSurface` instead of the resting
/// `onSurfaceVariant`.
///
/// Disabled buttons are painted by the caller's disabled branch, so the hover
/// branch stays disabled-guarded.
pub(super) fn radio_fill_token_for_state(
    selected: bool,
    interaction: Md3InteractionState,
    widget: Option<&crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
    theme_property: Option<&crate::foundations::state_property::Md3StateProperty<SemanticToken>>,
) -> SemanticToken {
    if let Some(token) = crate::foundations::state_property::resolve_state_property(
        widget,
        theme_property,
        interaction,
    ) {
        return *token;
    }
    if selected {
        SemanticToken::Primary
    } else if !interaction.disabled
        && (interaction.hovered || interaction.focused || interaction.pressed)
    {
        SemanticToken::OnSurface
    } else {
        SemanticToken::OnSurfaceVariant
    }
}

/// Returns the accessibility toggle state of a tri-state checkbox.
///
/// `Indeterminate` maps to the mixed state so assistive technology announces
/// "partially checked" rather than "unchecked".
pub(super) const fn checkbox_toggled(value: Md3CheckboxValue) -> Md3A11yToggled {
    match value {
        Md3CheckboxValue::Checked => Md3A11yToggled::True,
        Md3CheckboxValue::Unchecked => Md3A11yToggled::False,
        Md3CheckboxValue::Indeterminate => Md3A11yToggled::Mixed,
    }
}

/// Returns the accessibility toggle state of a boolean control.
pub(super) const fn bool_toggled(checked: bool) -> Md3A11yToggled {
    if checked {
        Md3A11yToggled::True
    } else {
        Md3A11yToggled::False
    }
}

/// Marker for the flex row wrapping a labelled selection toggle
/// (md-inputs WP-3/T31).
#[derive(Component)]
pub(super) struct Md3SelectionLabelRow;

/// Returns the parent under which a toggle spawn should run
/// (md-inputs WP-3/T31).
///
/// With a visible label the row is a fresh flex row (spawned under `parent`)
/// whose inline direction follows the theme, so the label sits after the
/// control in LTR and before it in RTL (`checkbox_list_tile.dart:593-621`
/// affinity mirrored through `Directionality`). Taffy then measures the label
/// text itself: no estimated advance width, no absolute positioning.
///
/// Without a label the toggle spawns directly under `parent`, keeping its
/// exact previous geometry (including radio-group direct-child placement).
///
/// The row is `Pickable::IGNORE`: only the control root itself takes pointer
/// hits.
pub(super) fn spawn_labelled_toggle_row(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    has_label: bool,
) -> Entity {
    if !has_label {
        return parent;
    }
    commands
        .spawn((
            Md3SelectionLabelRow,
            Node {
                flex_direction: FlexDirection::Row,
                direction: if theme.direction.is_rtl() {
                    InlineDirection::Rtl
                } else {
                    InlineDirection::Ltr
                },
                column_gap: Val::Px(SIDE_LABEL_GAP_DP),
                align_items: AlignItems::Center,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns the visible label of a selection toggle as a flex child of its
/// label row (md-inputs WP-3/T31): the row lays the text out after the
/// control (before it under RTL) with the measured text width.
pub(super) fn spawn_selection_label(
    commands: &mut Commands,
    row: Entity,
    theme: &Md3Theme,
    label: &str,
    disabled: bool,
) {
    let scheme = theme.color_scheme();
    // Disabled labels keep the `onSurface` role at 38 % opacity
    // (`checkbox_defaults_m3.g.dart:20-54`).
    let color = if disabled {
        disabled_content_color(&scheme)
    } else {
        scheme.color(SemanticToken::OnSurface)
    };
    let text = commands
        .spawn((
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(SIDE_LABEL_FONT_DP)),
                ..TextFont::default()
            },
            TextColor(color),
            Pickable::IGNORE,
            ChildOf(row),
        ))
        .id();
    if !disabled {
        commands
            .entity(text)
            .insert(ThemeTextColor::new(SemanticToken::OnSurface));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3TapTargetSize, checkbox_border_token_for_state, checkbox_mark_placements,
        checkbox_overlay_token_for_state, effective_tap_target_dp, radio_fill_token_for_state,
        radio_overlay_token_for_state, resolve_tap_target_size, switch_overlay_token_for_state,
        tap_target_dp,
    };

    #[test]
    fn checkbox_check_grows_as_two_stroke_legs_after_the_midpoint() {
        // `_drawCheck` (`checkbox.dart:818-847`): nothing before the
        // midpoint, the short leg over the first half of tShrink,
        // the long leg over the second half.
        let at_mid = checkbox_mark_placements(0.5, false);
        assert_eq!(at_mid[0].2, 0.0);
        assert_eq!(at_mid[1].2, 0.0);
        // t = 0.75 -> tShrink 0.5: short leg full, long leg not started.
        let three_quarter = checkbox_mark_placements(0.75, false);
        let short_full = (4.5_f32.powi(2) * 2.0).sqrt();
        assert!((three_quarter[0].2 - short_full).abs() < 1e-4);
        assert_eq!(three_quarter[1].2, 0.0);
        // t = 1: both legs full (long leg 8.1*sqrt2), short leg extended.
        let full = checkbox_mark_placements(1.0, false);
        assert!((full[0].2 - (short_full + 1.0)).abs() < 1e-4);
        assert!((full[1].2 - 8.1_f32.mul_add(std::f32::consts::SQRT_2, 1.0)).abs() < 1e-4);
        assert!((full[0].3 - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        assert!((full[1].3 + std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        // The long leg's unrotated box is centred on its drawn span.
        assert!(full[1].0 > 0.0 && full[1].1 > 0.0);
    }

    #[test]
    fn checkbox_dash_grows_from_the_centre() {
        // `_drawDash` (`checkbox.dart:849-866`): at tShrink 0.5 the
        // dash spans half its 10.8 dp, centred in the square.
        let half = checkbox_mark_placements(0.75, true);
        assert_eq!(half[0].2, 0.0);
        assert!((half[2].2 - 5.4).abs() < 1e-4);
        assert!((half[2].0 + half[2].2 / 2.0 - 9.0).abs() < 1e-6);
        assert!((half[2].1 - 8.0).abs() < 1e-6);
        let full = checkbox_mark_placements(1.0, true);
        assert!((full[2].2 - 10.8).abs() < 1e-4);
    }
    use crate::core::events::Md3CheckboxValue;
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::state_property::Md3StateProperty;
    use crate::foundations::theme::Md3Theme;
    use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

    #[test]
    fn pressed_overlay_hue_swaps_by_selection() {
        // WP-2/C2 (`checkbox.dart` overlay resolver): pressed selected
        // reacts onSurface, pressed unselected reacts primary.
        let pressed = Md3InteractionState {
            pressed: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            checkbox_overlay_token_for_state(Md3CheckboxValue::Checked, false, pressed),
            SemanticToken::OnSurface
        );
        assert_eq!(
            checkbox_overlay_token_for_state(Md3CheckboxValue::Unchecked, false, pressed),
            SemanticToken::Primary
        );
        assert_eq!(
            checkbox_overlay_token_for_state(Md3CheckboxValue::Checked, true, pressed),
            SemanticToken::Error,
            "error keeps the error overlay in every state"
        );
    }

    #[test]
    fn border_token_reacts_to_hover_and_widget_property_wins() {
        let hovered = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            checkbox_border_token_for_state(
                Md3CheckboxValue::Unchecked,
                false,
                hovered,
                None,
                None,
            ),
            SemanticToken::OnSurface
        );
        let widget = Md3StateProperty::constant(SemanticToken::Tertiary);
        assert_eq!(
            checkbox_border_token_for_state(
                Md3CheckboxValue::Unchecked,
                false,
                hovered,
                Some(&widget),
                None,
            ),
            SemanticToken::Tertiary,
            "widget property beats the state-reactive default"
        );
    }

    #[test]
    fn tap_target_dp_applies_visual_density_like_flutter() {
        // md-inputs WP-3/T11 (`checkbox.dart:514-526`,
        // `radio.dart:736-748`): base size (48 padded / 40 shrink-wrap)
        // plus `VisualDensity.baseSizeAdjustment` (density * 4 dp);
        // Compact is density -2/-2 (`theme_data.dart:3307-3312`).
        assert_eq!(
            tap_target_dp(Md3TapTargetSize::Padded, Md3VisualDensity::STANDARD),
            48.0
        );
        assert_eq!(
            tap_target_dp(Md3TapTargetSize::ShrinkWrap, Md3VisualDensity::STANDARD),
            40.0
        );
        assert_eq!(
            tap_target_dp(Md3TapTargetSize::Padded, Md3VisualDensity::COMPACT),
            40.0,
            "compact padded target drops by 8 dp like the buttons"
        );
        assert_eq!(
            tap_target_dp(Md3TapTargetSize::ShrinkWrap, Md3VisualDensity::COMPACT),
            32.0,
            "compact shrink-wrap target is 40 - 8 dp"
        );
    }

    #[test]
    fn tap_target_resolution_falls_back_to_theme_like_flutter() {
        // WP-27-1/MAT-14 (`checkbox.dart:510-525`): widget
        // `tapTargetSize ?? theme.materialTapTargetSize`; on desktop
        // the theme default is shrink-wrap (40 dp standard, 32 dp
        // compact), while a padded theme keeps 48/40 dp. The builder
        // override always wins.
        let desktop = Md3Theme {
            material_tap_target_size: Md3MaterialTapTargetSize::ShrinkWrap,
            visual_density: Md3VisualDensity::STANDARD,
            ..Default::default()
        };
        assert_eq!(
            resolve_tap_target_size(None, &desktop),
            Md3TapTargetSize::ShrinkWrap
        );
        assert_eq!(effective_tap_target_dp(None, &desktop), 40.0);
        assert_eq!(
            effective_tap_target_dp(Some(Md3TapTargetSize::Padded), &desktop),
            48.0,
            "builder override beats the theme policy"
        );
        let compact_desktop = Md3Theme {
            visual_density: Md3VisualDensity::COMPACT,
            ..desktop
        };
        assert_eq!(
            effective_tap_target_dp(None, &compact_desktop),
            32.0,
            "desktop default theme (shrink-wrap + compact) yields 32 dp"
        );
        let mobile = Md3Theme {
            material_tap_target_size: Md3MaterialTapTargetSize::Padded,
            visual_density: Md3VisualDensity::STANDARD,
            ..Default::default()
        };
        assert_eq!(effective_tap_target_dp(None, &mobile), 48.0);
        assert_eq!(
            effective_tap_target_dp(Some(Md3TapTargetSize::ShrinkWrap), &mobile),
            40.0
        );
    }

    #[test]
    fn radio_overlay_and_fill_react_to_live_interaction() {
        // md-inputs WP-3/T12 (`radio.dart` › `_RadioDefaultsM3`): the
        // pressed overlay hue swaps by selection, and an unselected ring
        // reacts to hover/focus/press with onSurface.
        let pressed = Md3InteractionState {
            pressed: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            radio_overlay_token_for_state(true, pressed),
            SemanticToken::OnSurface
        );
        assert_eq!(
            radio_overlay_token_for_state(false, pressed),
            SemanticToken::Primary
        );
        let hovered = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            radio_fill_token_for_state(false, hovered, None, None),
            SemanticToken::OnSurface
        );
        assert_eq!(
            radio_fill_token_for_state(true, hovered, None, None),
            SemanticToken::Primary
        );
        assert_eq!(
            radio_fill_token_for_state(false, Md3InteractionState::new(), None, None),
            SemanticToken::OnSurfaceVariant,
            "resting unselected ring keeps the variant outline"
        );
        let widget = Md3StateProperty::new().with_hovered(SemanticToken::Tertiary);
        assert_eq!(
            radio_fill_token_for_state(false, hovered, Some(&widget), None),
            SemanticToken::Tertiary,
            "custom hovered fill becomes reachable through the live state"
        );
        // WP-24-5: the theme property sits under the widget property
        // per state (Flutter `Radio.fillColor` resolution order).
        let theme_property =
            Md3StateProperty::constant(SemanticToken::Error).with_hovered(SemanticToken::Surface);
        assert_eq!(
            radio_fill_token_for_state(
                false,
                Md3InteractionState::new(),
                None,
                Some(&theme_property)
            ),
            SemanticToken::Error,
            "theme fill applies when the widget property does not resolve"
        );
        assert_eq!(
            radio_fill_token_for_state(false, hovered, Some(&widget), Some(&theme_property)),
            SemanticToken::Tertiary,
            "widget hovered fill beats the theme hovered fill"
        );
        assert_eq!(
            radio_fill_token_for_state(
                false,
                Md3InteractionState::new(),
                Some(&widget),
                Some(&theme_property)
            ),
            SemanticToken::Error,
            "unresolved widget state falls through to the theme default"
        );
    }

    #[test]
    fn switch_overlay_hue_never_swaps_on_press() {
        // md-inputs WP-3/T12 (`switch.dart` › `_SwitchDefaultsM3.overlayColor`):
        // selected always reacts primary, unselected always onSurface.
        let pressed = Md3InteractionState {
            pressed: true,
            ..Md3InteractionState::new()
        };
        assert_eq!(
            switch_overlay_token_for_state(true, pressed),
            SemanticToken::Primary
        );
        assert_eq!(
            switch_overlay_token_for_state(false, pressed),
            SemanticToken::OnSurface
        );
    }
}
