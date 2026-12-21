//! The shared action surface: [`ActionSurface`] spawn (root, label, and icon
//! children), glyph resolution, and shape-morph retargeting used by common
//! buttons, icon buttons, and FABs.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::color::Alpha;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::{Add, Remove};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec4;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Color, JustifyContent, Node, Text,
    TextColor, Val,
};
use bevy::text::{FontSize, FontVariationTag, FontVariations, TextFont, TextLayout};
use bevy::ui::{CornerRadius, InteractionDisabled, Pressed};
use bevy::ui_widgets::Button as UiWidgetButton;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::Md3IconId;
use crate::core::interaction::{
    Md3InteractionState, Md3LongPress, Md3MouseCursor, Md3PointerCursor, Md3TouchGestureState,
    track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_foundation::{tap_target_inner_node, tap_target_outer_node};

use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::{Md3RipplePaintTarget, Md3RipplePhase, Md3RippleState};
use crate::effects::shape_morph::Md3ShapeMorphState;
use crate::effects::state_layer::{Md3BaseElevation, Md3StateLayerFade};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::shape::{MorphShapeId, ShapeToken, ThemeShape};
use crate::foundations::state_layer::{DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY};
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeIconColor, ThemeTextColor,
};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};

use super::footprint::painted_min_extent;
use super::palette::on_action_keyboard_activated;
use super::systems::ensure_action_sync_runtime;
use super::types::{Md3ActionShape, Md3HoverElevation, Md3IconAlignment};

/// Shared semantic colours for every action surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ActionColors {
    /// Opaque container role, if the surface is filled.
    pub container: Option<SemanticToken>,
    /// Label and icon role.
    pub content: SemanticToken,
    /// Outline role, if the surface has a visible border.
    pub border: Option<SemanticToken>,
    /// State-layer and ripple role.
    pub state_layer: SemanticToken,
    /// Per-state state-layer role while hovered, when it differs from
    /// [`Self::state_layer`] (Flutter resolves the overlay colour per state,
    /// `icon_button.dart:1498-1520`). `None` falls back to `state_layer`.
    pub state_layer_hover: Option<SemanticToken>,
    /// Per-state state-layer role while pressed, when it differs from
    /// [`Self::state_layer`]. `None` falls back to `state_layer`.
    pub state_layer_pressed: Option<SemanticToken>,
    /// Per-state state-layer role while focused, when it differs from
    /// [`Self::state_layer`]. `None` falls back to `state_layer`.
    pub state_layer_focus: Option<SemanticToken>,
    /// Settled focus state-layer alpha when it differs from the `0.10`
    /// token (outlined icon buttons wash focus at `0.08` in every
    /// selection state, `icon_button.dart` ›
    /// `_OutlinedIconButtonDefaultsM3.overlayColor`). `None` keeps the
    /// token.
    pub state_layer_focus_alpha: Option<f32>,
    /// Resting elevation.
    pub elevation: ElevationLevel,
}

/// Description of a single action surface consumed by [`spawn_action_parts`].
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "internal spawn description; flags mirror independent surface properties"
)]
pub(crate) struct ActionSurface {
    /// Layout node for the *painted* surface (the centred inner child of
    /// the pressable root — see [`Md3ActionPaintedSurface`]); its
    /// minima/padding/border/radii paint exactly the Flutter `Material`
    /// box, and it must not carry tap-target margin.
    pub node: Node,
    /// Tap-target footprint in logical pixels (`48` padded standard,
    /// `40` compact, `0` shrink-wrap; see
    /// [`super::footprint::tap_footprint_dp`]). The pressable root's
    /// outer node floors at `max(footprint, painted minimum)` and centres
    /// the painted surface inside that floored box (Flutter's
    /// `_RenderInputPadding` centres its child), so the pickable border
    /// box spans the full footprint.
    pub tap_footprint_dp: f32,
    /// Semantic colour roles.
    pub colors: ActionColors,
    /// Per-corner radii in logical pixels.
    pub corner_radii: [f32; 4],
    /// Expressive resting shape.
    pub morph: MorphShapeId,
    /// Accessibility metadata.
    pub a11y: Md3A11yMeta,
    /// Whether the surface starts disabled.
    pub disabled: bool,
    /// Whether the surface starts selected.
    pub selected: bool,
    /// Visible label, if any.
    pub label: Option<String>,
    /// Leading icon, if any.
    pub icon: Option<Md3IconId>,
    /// Whether the leading icon paints in its filled Material Symbols design
    /// (`FILL` axis at `1.0`). Set only by [`Md3IconButton`] when the glyph on
    /// show is the explicit `selectedIcon` (see
    /// [`IconButton::shows_filled_selected_icon`]); every other surface keeps
    /// the outline (`FILL` at `0.0`) design.
    pub filled_icon: bool,
    /// Typography token for the label.
    pub label_token: TypeScaleToken,
    /// Icon edge length in logical pixels.
    pub icon_size_dp: f32,
    /// Icon placement relative to the label.
    pub icon_alignment: Md3IconAlignment,
    /// Gap between icon and label in logical pixels.
    pub content_gap_dp: f32,
    /// Direct container colour override, replacing the semantic fill.
    pub container_color: Option<Color>,
    /// Direct content colour override, replacing the semantic foreground.
    pub content_color: Option<Color>,
    /// Expressive per-state corner radii, when the surface morphs.
    pub shape: Option<Md3ActionShape>,
    /// Hover elevation override for flat-by-default contained surfaces.
    pub hover_elevation: Option<Md3HoverElevation>,
    /// Paints the enabled colours and elevation while disabled.
    ///
    /// Flutter's FAB is optically unchanged while disabled — only ink and
    /// focus disappear (`floating_action_button.dart:518-522,779-813`) — so
    /// FAB surfaces set this flag to bypass the generic disabled tints.
    pub paint_enabled_colors_when_disabled: bool,
    /// Disabled foreground override (`Md3ButtonStyle.disabled_foreground_color`),
    /// replacing the `onSurface` 38 % tint for label and icon.
    pub disabled_foreground_color: Option<Color>,
    /// Glyph-only colour override (`Md3ButtonStyle.icon_color`); beats
    /// `content_color` for the icon child only.
    pub icon_color: Option<Color>,
    /// Direct border colour override (`Md3ButtonStyle.side_color`),
    /// painted without a theme binding.
    pub border_color_override: Option<Color>,
    /// State-layer overlay tint override (`Md3ButtonStyle.overlay_color`).
    pub state_layer_tint: Option<Color>,
    /// Per-state overlay tint while hovered (a FAB's `hoverColor`); beats
    /// the variant's hover role and [`Self::state_layer_tint`] for the
    /// hover layer only.
    pub state_layer_hover_tint: Option<Color>,
    /// Per-state overlay tint while pressed (a FAB's `splashColor`); beats
    /// the variant's pressed role for the pressed layer (and therefore
    /// the splash disc, whose painted RGB is the state-layer colour).
    /// The splash *alpha* snapshot stays the pressed token.
    pub state_layer_pressed_tint: Option<Color>,
    /// Per-state overlay tint while focused (a FAB's `focusColor`).
    pub state_layer_focus_tint: Option<Color>,
    /// State-layer alpha multiplier (`Md3ButtonStyle.overlay_alpha`).
    pub state_layer_alpha_scale: Option<f32>,
    /// Shadow colour override (`Md3ButtonStyle.shadow_color`),
    /// painted through the painted surface's `ThemeShadowColor`.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`Md3ButtonStyle.surface_tint_color`),
    /// blended over the container token colour at spawn.
    pub surface_tint_color: Option<Color>,
    /// Per-state elevation binding override
    /// (`Md3ButtonStyle.pressed/focused/disabled_elevation` slots);
    /// when set, it replaces the hover/base default binding.
    pub base_elevation: Option<Md3BaseElevation>,
    /// Feedback gate (`ButtonStyle.enableFeedback`): `Some(false)`
    /// suppresses the foundation `FeedbackRequested` trigger.
    pub enable_feedback: Option<bool>,
    /// Per-state cursor property (`ButtonStyle.mouseCursor`), published as an
    /// [`Md3MouseCursor`] component on the action root.
    pub mouse_cursor: Option<Md3StateProperty<bevy_ui_foundation::MouseCursor>>,
}

impl ActionSurface {
    /// Creates a surface with the standard button alignment and no content.
    #[must_use]
    pub(crate) const fn new(node: Node, colors: ActionColors) -> Self {
        Self {
            node,
            tap_footprint_dp: 0.0,
            colors,
            corner_radii: [0.0; 4],
            morph: MorphShapeId::Square,
            a11y: Md3A11yMeta::new(Md3A11yRole::Button),
            disabled: false,
            selected: false,
            label: None,
            icon: None,
            filled_icon: false,
            label_token: TypeScaleToken::LabelLarge,
            icon_size_dp: 24.0,
            icon_alignment: Md3IconAlignment::Start,
            content_gap_dp: 8.0,
            container_color: None,
            content_color: None,
            shape: None,
            hover_elevation: None,
            paint_enabled_colors_when_disabled: false,
            disabled_foreground_color: None,
            icon_color: None,
            border_color_override: None,
            state_layer_tint: None,
            state_layer_hover_tint: None,
            state_layer_pressed_tint: None,
            state_layer_focus_tint: None,
            state_layer_alpha_scale: None,
            shadow_color: None,
            surface_tint_color: None,
            base_elevation: None,
            enable_feedback: None,
            mouse_cursor: None,
        }
    }
}

/// Glyph returned by [`crate::core::material_symbol_glyph`] for unknown icons.
const UNRESOLVED_ICON_GLYPH: &str = "\u{2022}";

/// Neutral info mark used when an icon has no known Material Symbols codepoint.
///
/// Rendering a checkmark for an unregistered custom icon would falsely read as
/// a confirmation, so unknown icons fall back to a neutral `info` glyph.
const FALLBACK_ICON_GLYPH: &str = "\u{E88E}";

/// Resolves the visible Material Symbols glyph of `icon`.
///
/// Every built-in [`Md3IconId`] maps onto its official Material Symbols
/// codepoint. Custom identifiers resolve through the shared
/// [`crate::core::material_symbol_glyph`] table and fall back to a neutral
/// info mark when they are unknown, so an unregistered custom icon never
/// renders as a checkmark.
#[must_use]
pub(crate) fn md3_icon_glyph(icon: &Md3IconId) -> &'static str {
    match icon {
        Md3IconId::Menu => "\u{E5D2}",
        Md3IconId::Close => "\u{E5CD}",
        Md3IconId::Check => "\u{E5CA}",
        Md3IconId::Remove => "\u{E15B}",
        Md3IconId::Add => "\u{E145}",
        Md3IconId::Delete => "\u{E872}",
        Md3IconId::Edit => "\u{E3C9}",
        Md3IconId::Search => "\u{E8B6}",
        Md3IconId::ArrowBack => "\u{E5C4}",
        Md3IconId::ArrowForward => "\u{E5C8}",
        Md3IconId::ArrowDropDown => "\u{E5C5}",
        Md3IconId::ChevronLeft => "\u{E5CB}",
        Md3IconId::ChevronRight => "\u{E5CC}",
        Md3IconId::ExpandMore => "\u{E5CF}",
        Md3IconId::ExpandLess => "\u{E5CE}",
        Md3IconId::MoreVert => "\u{E5D4}",
        Md3IconId::MoreHoriz => "\u{E5D3}",
        Md3IconId::Home => "\u{E88A}",
        Md3IconId::Settings => "\u{E8B8}",
        Md3IconId::Person => "\u{E7FD}",
        Md3IconId::Favorite => "\u{E87D}",
        Md3IconId::Star => "\u{E838}",
        Md3IconId::Info => "\u{E88E}",
        Md3IconId::Warning => "\u{E002}",
        Md3IconId::Error => "\u{E000}",
        Md3IconId::Visibility => "\u{E8F4}",
        Md3IconId::VisibilityOff => "\u{E8F5}",
        Md3IconId::RadioButtonChecked => "\u{E837}",
        Md3IconId::RadioButtonUnchecked => "\u{E836}",
        Md3IconId::CheckBox => "\u{E834}",
        Md3IconId::CheckBoxOutlineBlank => "\u{E835}",
        Md3IconId::IndeterminateCheckBox => "\u{E909}",
        Md3IconId::CalendarToday => "\u{E935}",
        Md3IconId::Schedule => "\u{E8B5}",
        Md3IconId::PlayArrow => "\u{E037}",
        Md3IconId::Pause => "\u{E034}",
        Md3IconId::Refresh => "\u{E5D5}",
        Md3IconId::Download => "\u{F090}",
        Md3IconId::Upload => "\u{F09B}",
        Md3IconId::Share => "\u{E80D}",
        Md3IconId::FilterList => "\u{E152}",
        Md3IconId::Sort => "\u{E164}",
        Md3IconId::Clear => "\u{E14C}",
        Md3IconId::Done => "\u{E876}",
        Md3IconId::NavigateBefore => "\u{E408}",
        Md3IconId::NavigateNext => "\u{E409}",
        Md3IconId::Custom(_) => {
            let resolved = crate::material_symbol_glyph(icon);
            if resolved == UNRESOLVED_ICON_GLYPH {
                FALLBACK_ICON_GLYPH
            } else {
                resolved
            }
        }
    }
}

/// Marker on an action root naming its painted surface entity.
///
/// The root is the pickable tap-target footprint node (at least the
/// 48 dp `kMinInteractiveDimension` of Flutter's `_InputPadding`,
/// `button_style_button.dart:578-613`); [`Self::painted`] is its single
/// centred `Pickable::IGNORE` child carrying everything visual —
/// background, border, elevation shadow, corner radius, and the
/// label/icon/custom content. Every visual mirror (palette transitions,
/// elevation systems, shape retargets, content syncs) resolves the
/// painted entity through this marker instead of assuming the root
/// paints, while interaction state, ripple state, a11y, and the focus
/// ring stay on the root.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ActionPaintedSurface {
    /// The painted (inner) surface entity.
    pub painted: Entity,
}

/// Feedback gate of one action root (`ButtonStyle.enableFeedback`,
/// WP-24-6): stamped at spawn from the resolved style/spec value so
/// the `Activate` observer below can read it without a spec query
/// (the three action specs carry different fields). `false`
/// suppresses the foundation [`FeedbackRequested`] trigger; an
/// absent component means feedback is enabled (Flutter's default).
/// Segmented cells stamp the same gate from their group style
/// (`Md3SegmentedStyle.enable_feedback`, WP-25-5) for their
/// long-press observer; toggle cells stamp nothing (Flutter pins
/// their feedback on, `toggle_buttons.dart:817`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3EnableFeedback(pub bool);

/// Requests platform feedback for one gesture on `entity` unless the
/// surface is disabled or its [`Md3EnableFeedback`] gate disables it.
///
/// Mirrors Flutter's `InkWell` guards: `Feedback.forTap` fires only for
/// an enabled widget whose style enables feedback
/// (`ink_well.dart:1220-1222`, `button_style_button.dart:451-452,560`),
/// and `Feedback.forLongPress` likewise (`ink_well.dart:1245-1247`).
/// An absent gate means feedback is enabled (Flutter's default).
fn trigger_feedback_if_enabled(
    entity: Entity,
    gates: &Query<Option<&Md3EnableFeedback>>,
    disabled: &Query<(), With<Md3Disabled>>,
    commands: &mut Commands,
) {
    if disabled.contains(entity) {
        return;
    }
    let enabled = gates.get(entity).ok().flatten().is_none_or(|gate| gate.0);
    if enabled {
        commands.trigger(bevy_ui_foundation::FeedbackRequested { entity });
    }
}

/// Observer: requests platform feedback for one activation unless
/// the root's [`Md3EnableFeedback`] gate disables it (Flutter
/// `Feedback.forTap`, `button_style_button.dart:560`). Attached by
/// [`spawn_action_parts`] next to the other activation observers;
/// hosts observe the foundation event to run haptics/sound.
fn on_action_feedback_requested(
    activate: On<crate::core::events::Activate>,
    gates: Query<Option<&Md3EnableFeedback>>,
    disabled: Query<(), With<Md3Disabled>>,
    mut commands: Commands,
) {
    trigger_feedback_if_enabled(activate.entity, &gates, &disabled, &mut commands);
}

/// Observer: requests platform feedback for one long press unless the
/// root's [`Md3EnableFeedback`] gate disables it (Flutter
/// `Feedback.forLongPress`, `ink_well.dart:1245-1247`; WP-25-5/B16).
/// Attached by [`spawn_action_parts`] and by the segmented/toggle cell
/// spawns next to their other gesture observers; hosts observe the
/// foundation event to run haptics/sound. The gesture model raises
/// [`Md3LongPress`] instead of (never alongside) `Activate` for a held
/// contact, so one gesture requests feedback at most once.
pub(crate) fn on_action_long_press_feedback_requested(
    press: On<Md3LongPress>,
    gates: Query<Option<&Md3EnableFeedback>>,
    disabled: Query<(), With<Md3Disabled>>,
    mut commands: Commands,
) {
    trigger_feedback_if_enabled(press.entity, &gates, &disabled, &mut commands);
}

/// The entities produced by [`spawn_action_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpawnedAction {
    /// The pressable root (outer tap-target footprint).
    pub root: Entity,
    /// The painted inner surface (see [`Md3ActionPaintedSurface`]).
    pub painted: Entity,
    /// The label child, when the surface has one.
    pub label: Option<Entity>,
    /// The icon child, when the surface has one.
    pub icon: Option<Entity>,
}

/// Spawns the pressable root, its painted inner surface, and the label and
/// icon children under the painted surface, and returns all of them.
///
/// The root is the outer tap-target footprint node (pickable, at least
/// `surface.tap_footprint_dp`); the painted surface is its centred,
/// `Pickable::IGNORE` child carrying the former root node geometry
/// (painted minima, content padding, border, gap, radius) and every
/// visual binding. Interaction, ripple state, a11y, elevation bindings,
/// and the focus ring stay on the root; the ripple material paints on
/// the inner surface via [`Md3RipplePaintTarget`], and
/// [`Md3ActionPaintedSurface`] on the root names it for every visual
/// mirror.
///
/// The function only performs Layer-1/2/3 wiring; the caller inserts the
/// component that describes the concrete widget and attaches any observers.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
pub(crate) fn spawn_action_parts(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    surface: ActionSurface,
) -> SpawnedAction {
    let colors = surface.colors;
    let corner_radii = surface.corner_radii;
    let morph = surface.morph;
    let label_token = surface.label_token;
    let icon_size_dp = surface.icon_size_dp;
    let icon_alignment = surface.icon_alignment;
    let content_gap_dp = surface.content_gap_dp;
    let shape = surface.shape;
    let hover_elevation = surface.hover_elevation;
    let icon = surface.icon;
    let filled_icon = surface.filled_icon;
    let label = surface.label;
    let container_color = surface.container_color;
    let content_color = surface.content_color;
    let disabled = surface.disabled;
    let scheme = theme.color_scheme();
    // Direct spec mutation repaints through the lazily registered `Changed`
    // sync systems (see `buttons::systems`).
    ensure_action_sync_runtime(commands);
    let mut interaction = Md3InteractionState::new();
    interaction.disabled = disabled;
    interaction.selected = surface.selected;

    // Material Design 3 renders disabled surfaces with `onSurface` tints:
    // containers at 12 %, content at 38 %, and outlines at 12 %
    // (`filled_button.dart` › `_FilledButtonDefaultsM3` background/foreground,
    // `icon_button.dart` › `_IconButtonDefaultsM3`, `text_button.dart` and
    // `outlined_button.dart` for the borderless/1 dp-outline variants;
    // m3.material.io/components/buttons/specs › Disabled).
    let disabled_content = surface
        .disabled_foreground_color
        .unwrap_or_else(|| scheme.on_surface.with_alpha(DISABLED_CONTENT_OPACITY));
    let disabled_container = scheme.on_surface.with_alpha(DISABLED_CONTAINER_OPACITY);
    let icon_color_override = surface.icon_color;
    let border_color_override = surface.border_color_override;
    let state_layer_tint = surface.state_layer_tint;
    let state_layer_hover_tint = surface.state_layer_hover_tint;
    let state_layer_pressed_tint = surface.state_layer_pressed_tint;
    let state_layer_focus_tint = surface.state_layer_focus_tint;
    let state_layer_alpha_scale = surface.state_layer_alpha_scale;
    let shadow_color = surface.shadow_color;
    let surface_tint_color = surface.surface_tint_color;
    let base_elevation_override = surface.base_elevation;
    let enable_feedback = surface.enable_feedback;
    // FABs paint their enabled colours while disabled (see the field doc);
    // every other surface keeps the generic disabled tints below.
    let tint_disabled = disabled && !surface.paint_enabled_colors_when_disabled;

    let ripple = Md3RippleState {
        base_token: if tint_disabled {
            SemanticToken::OnSurface
        } else {
            colors.container.unwrap_or(SemanticToken::Surface)
        },
        // The disabled container tint (and any explicit container override) is
        // painted by `BackgroundColor` below; keeping the material base
        // transparent avoids compositing the same colour twice (both the node
        // background and the material add to the transparent UI pass).
        base_alpha: if tint_disabled || container_color.is_some() {
            0.0
        } else if colors.container.is_some() {
            1.0
        } else {
            0.0
        },
        state_layer_token: colors.state_layer,
        state_alpha: 0.0,
        ripple_origin: bevy::math::Vec2::splat(0.5),
        ripple_progress: 1.0,
        phase: Md3RipplePhase::Idle,
        press_elapsed_secs: 0.0,
        fade_elapsed_secs: 0.0,
        fade_start_progress: 1.0,
        confirmed: false,
        cancelled: false,
        corner_radii_px: Vec4::new(
            corner_radii[0],
            corner_radii[1],
            corner_radii[2],
            corner_radii[3],
        ),
    };

    // The painted template carries the Flutter `Material` geometry; the
    // outer footprint node (foundation helper) floors at the tap target
    // and centres the painted surface inside its floored border box —
    // never margin on the painted node, which Bevy picking would leave
    // outside the hit box, and never a padding inset derived from the
    // painted minimum, which would inflate the footprint when the
    // content outgrows that minimum (re-audit B01).
    let (painted_min_width_dp, painted_min_height_dp) = painted_min_extent(&surface.node);
    let mut painted_node = tap_target_inner_node(surface.node);
    painted_node.column_gap = Val::Px(content_gap_dp);
    painted_node.border_radius = BorderRadius::px(
        corner_radii[0],
        corner_radii[1],
        corner_radii[2],
        corner_radii[3],
    );
    let mut outer_node = tap_target_outer_node(
        surface.tap_footprint_dp,
        painted_min_width_dp,
        painted_min_height_dp,
    );
    // Action roots never shrink below their intrinsic width: a wrapping
    // row must wrap whole buttons instead of crushing the painted
    // surface (and wrapping its label) mid-button.
    outer_node.flex_shrink = 0.0;

    let entity = commands.spawn((
        UiWidgetButton,
        // Generic cursor marker: `spawn_action_parts` backs common buttons,
        // icon buttons, and FABs, so every action root resolves the pointer
        // cursor through the backend's generic path as well as its widget
        // marker.
        Md3PointerCursor,
        PickingInteraction::default(),
        outer_node,
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
        interaction,
        surface.a11y,
        ThemeTypography::new(label_token),
        ThemeShape::from_token(shape_token_for(morph)),
        ripple,
        Md3ShapeMorphState::resting(morph),
        ChildOf(parent),
    ));
    let root = entity.id();
    if let Some(cursor) = surface.mouse_cursor {
        commands
            .entity(root)
            .insert(Md3MouseCursor::from_property(cursor));
    }

    // The painted inner surface: centred by the outer node's alignment,
    // carrying the painted geometry and every visual binding. It is not
    // pickable — pointer input belongs to the footprint root, exactly
    // like Flutter's hit-test redirect onto the painted child
    // (`button_style_button.dart:736-748`).
    let painted = commands.spawn((
        painted_node,
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
        ThemeElevation::new(colors.elevation),
        Pickable::IGNORE,
        ChildOf(root),
    ));
    let painted_entity = painted.id();
    commands.entity(root).insert((
        Md3ActionPaintedSurface {
            painted: painted_entity,
        },
        Md3RipplePaintTarget(painted_entity),
    ));

    // Disabled controls are not tab stops: Flutter's `Focus` widget is not
    // focusable while the button is disabled, so the crate attaches neither a
    // `TabIndex` nor a focus ring (matching every other disabled Md3 control).
    // The `AutoDirectionalNavigation` marker rides the same enabled
    // branch (WP-22-9/F-08): a disabled root must not become an
    // arrow-navigation target of the foundation feed/navigator.
    // Automatic geometric arrow-key navigation between action roots
    // (manual segment edges registered at segmented spawn take
    // precedence over this fallback).
    if !disabled {
        commands.entity(root).insert((
            TabIndex(0),
            Md3FocusRing::new(),
            bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
        ));
    }
    if let Some(color) = content_color {
        commands.entity(root).insert(TextColor(color));
    } else {
        commands
            .entity(root)
            .insert(ThemeTextColor::new(colors.content));
    }

    // Per-state overlay roles/tints (Flutter resolves the overlay colour
    // from its single state, `ink_well.dart:1352-1372`): the variant's
    // per-state tokens ride `ActionColors`, explicit spec colours (a
    // FAB's hover/focus/splash colours) ride the surface tint fields.
    // Both the single-layer fade (the fallback when a host removes the
    // stack, and the splash snapshot) and the stacked highlights carry
    // the same resolution so neither paint path can drift.
    let mut state_layer_fade = Md3StateLayerFade {
        tint: state_layer_tint,
        hover_token: colors.state_layer_hover,
        pressed_token: colors.state_layer_pressed,
        focus_token: colors.state_layer_focus,
        hover_tint: state_layer_hover_tint,
        pressed_tint: state_layer_pressed_tint,
        focus_tint: state_layer_focus_tint,
        ..Md3StateLayerFade::default()
    };
    if let Some(focus_alpha) = colors.state_layer_focus_alpha {
        state_layer_fade = state_layer_fade.with_focus_alpha(focus_alpha);
    }
    if let Some(scale) = state_layer_alpha_scale {
        state_layer_fade = state_layer_fade
            .with_hover_alpha(state_layer_fade.hover_alpha * scale)
            .with_pressed_alpha(state_layer_fade.pressed_alpha * scale)
            .with_focus_alpha(state_layer_fade.focus_alpha * scale);
    }
    // Flutter stacks one `InkHighlight` per state type, each resolved from
    // its single state (`ink_well.dart:1352-1372`): a hovered press paints
    // hover `0.08` under pressed `0.10` (composed `0.172`), not one layer
    // by precedence (re-audit A02). The stacked component therefore
    // carries this surface's own fade alphas (including any style alpha
    // scale) and overlay tint; the single-layer fade stays attached for
    // the splash snapshot and as the fallback for hosts that remove the
    // stack. Builders that need the historical single layer can remove
    // `Md3StackedHighlights` from the root.
    let mut stacked_highlights = Md3StackedHighlights::default()
        .with_hover_alpha(state_layer_fade.hover_alpha)
        .with_pressed_alpha(state_layer_fade.pressed_alpha)
        .with_focus_alpha(state_layer_fade.focus_alpha);
    stacked_highlights.hover_token = colors.state_layer_hover;
    stacked_highlights.pressed_token = colors.state_layer_pressed;
    stacked_highlights.focus_token = colors.state_layer_focus;
    stacked_highlights.hover_tint = state_layer_hover_tint;
    stacked_highlights.pressed_tint = state_layer_pressed_tint;
    stacked_highlights.focus_tint = state_layer_focus_tint;
    if let Some(tint) = state_layer_tint {
        stacked_highlights = stacked_highlights.with_tint(tint);
    }
    commands.entity(root).insert((
        Md3TouchGestureState::default(),
        state_layer_fade,
        stacked_highlights,
    ));

    // A contained-by-default surface may still be flat at rest and rise on
    // hover (filled/tonal buttons). `Md3BaseElevation` intentionally never
    // raises level 0, so those variants carry an explicit hover target that
    // `sync_action_hover_elevations_system` advances.
    if let Some(base) = base_elevation_override {
        commands.entity(root).insert(base);
    } else {
        match hover_elevation {
            Some(hover) => {
                commands.entity(root).insert(hover);
            }
            None => {
                commands
                    .entity(root)
                    .insert(Md3BaseElevation::new(colors.elevation));
            }
        }
    }
    if let Some(shadow) = shadow_color {
        commands
            .entity(painted_entity)
            .insert(ThemeShadowColor::new(shadow));
    }
    if let Some(enabled) = enable_feedback {
        commands.entity(root).insert(Md3EnableFeedback(enabled));
    }

    if let Some(shape) = shape {
        commands.entity(root).insert(shape);
        commands.entity(root).observe(on_action_shape_pressed);
        commands.entity(root).observe(on_action_shape_released);
    }

    // Feed real pointer contacts into the backend-neutral gesture model: the
    // effects runtime advances their duration and raises `Md3LongPress` once
    // the threshold is crossed.
    commands.entity(root).observe(track_md3_pointer_press);
    commands.entity(root).observe(track_md3_pointer_move);
    // `Enter`/`Space` reach the button through
    // `handle_md3_keyboard_traversal_system`; paint the same centered ripple
    // the pointer path starts so keyboard activation has visual feedback.
    commands.entity(root).observe(on_action_keyboard_activated);
    // Feedback request (WP-24-6): one `FeedbackRequested` per
    // `Activate` (pointer and keyboard paths both funnel through
    // `Activate`) unless the style/spec gate disables it. A long
    // hold raises `Md3LongPress` instead of `Activate`, so the
    // long-press observer requests the same feedback there
    // (WP-25-5/B16, Flutter `Feedback.forLongPress`).
    commands.entity(root).observe(on_action_feedback_requested);
    commands
        .entity(root)
        .observe(on_action_long_press_feedback_requested);

    if let Some(color) = container_color {
        // An explicit per-instance colour wins over the semantic role and is
        // painted directly so the theme sync cannot overwrite it.
        commands
            .entity(painted_entity)
            .insert(BackgroundColor(color));
    } else if let Some(token) = colors.container {
        if tint_disabled {
            // `onSurface` at 12 % is the M3 disabled container tint; a
            // `ThemeBackgroundColor` would be reset to the opaque role by the
            // theme sync, so the resolved colour is inserted directly.
            commands
                .entity(painted_entity)
                .insert(BackgroundColor(disabled_container));
        } else if let Some(tint) = surface_tint_color {
            // `ButtonStyle.surfaceTintColor` (WP-24-6): blend the tint
            // over the container role at the resting elevation's M3
            // opacity and paint it directly (snapshot semantics like
            // every explicit container colour in this crate).
            commands
                .entity(painted_entity)
                .insert(BackgroundColor(apply_surface_tint(
                    scheme.color(token),
                    Some(tint),
                    colors.elevation.dp(),
                )));
        } else {
            commands
                .entity(painted_entity)
                .insert(ThemeBackgroundColor::new(token));
        }
    }
    if let Some(border_color) = border_color_override {
        commands
            .entity(painted_entity)
            .insert(BorderColor::all(border_color));
    } else if let Some(token) = colors.border {
        if tint_disabled {
            // A disabled outline is `onSurface` at 12 %; keep it off the theme
            // token path so `sync_theme_colors_system` cannot restore the
            // opaque enabled outline.
            commands.entity(painted_entity).insert(BorderColor::all(
                scheme.on_surface.with_alpha(DISABLED_CONTAINER_OPACITY),
            ));
        } else {
            commands
                .entity(painted_entity)
                .insert(ThemeBorderColor::new(token));
        }
    }
    if disabled {
        commands
            .entity(root)
            .insert((Md3Disabled, InteractionDisabled));
    }

    // Flutter places the icon before or after the label depending on
    // `iconAlignment` (`button_style_button.dart` › `_ButtonStyleButton`).
    // Child order is insertion order in Bevy, so the two children are spawned
    // in the requested order instead of being reordered afterwards.
    let (label_entity, icon_entity) = match (label, icon) {
        (Some(label), Some(icon)) if icon_alignment.is_end() => {
            let label_entity = spawn_action_label(
                commands,
                theme,
                colors,
                tint_disabled,
                disabled_content,
                content_color,
                label,
                label_token,
            );
            commands.entity(painted_entity).add_child(label_entity);
            let icon_entity = spawn_action_icon(
                commands,
                &scheme,
                colors,
                tint_disabled,
                disabled_content,
                content_color,
                icon_color_override,
                icon,
                icon_size_dp,
                filled_icon,
            );
            commands.entity(painted_entity).add_child(icon_entity);
            (Some(label_entity), Some(icon_entity))
        }
        (label, icon) => {
            let icon_entity = icon.map(|icon| {
                let icon_entity = spawn_action_icon(
                    commands,
                    &scheme,
                    colors,
                    tint_disabled,
                    disabled_content,
                    content_color,
                    icon_color_override,
                    icon,
                    icon_size_dp,
                    filled_icon,
                );
                commands.entity(painted_entity).add_child(icon_entity);
                icon_entity
            });
            let label_entity = label.map(|label| {
                let label_entity = spawn_action_label(
                    commands,
                    theme,
                    colors,
                    tint_disabled,
                    disabled_content,
                    content_color,
                    label,
                    label_token,
                );
                commands.entity(painted_entity).add_child(label_entity);
                label_entity
            });
            (label_entity, icon_entity)
        }
    };

    SpawnedAction {
        root,
        painted: painted_entity,
        label: label_entity,
        icon: icon_entity,
    }
}

/// Returns the Material Symbols variation coordinates for an icon glyph:
/// `FILL` at `1.0` selects the filled design (a solid `check_box` square whose
/// check is a cut-out, a solid `star`), `FILL` at `0.0` the outline design.
///
/// Flutter's Material Icons font has no `FILL` axis: the filled and outline
/// designs are separate codepoints (`Icons.check_box` vs
/// `Icons.check_box_outline_blank`, `Icons.star` vs `Icons.star_border`), so a
/// selected toggle that shows its `selectedIcon` paints the filled codepoint
/// (gallery `actions.dart` › "Icon buttons – Selected icon"). Material Symbols
/// unifies both designs under one codepoint plus the axis, so
/// [`IconButton`] requests `FILL 1.0` exactly while its `selected_icon` is on
/// show; swapping only the codepoint (at the default `FILL 0.0`) left the
/// selected square transparent with the check stroked in the foreground
/// colour — the inverse of Flutter's filled square with the check showing
/// the container colour through its cut-out.
pub(super) fn icon_font_variations(filled: bool) -> FontVariations {
    FontVariations::builder()
        .set(
            FontVariationTag::new(b"FILL"),
            if filled { 1.0 } else { 0.0 },
        )
        .build()
}

/// Spawns a detached icon child of an action surface.
///
/// The caller parents the returned entity: the spawn path appends it with
/// `add_child`, the runtime content sync inserts it at the alignment index
/// with `insert_children`.
pub(crate) fn spawn_action_icon(
    commands: &mut Commands<'_, '_>,
    scheme: &crate::foundations::color::Md3ColorScheme,
    colors: ActionColors,
    disabled: bool,
    disabled_content: Color,
    content_color: Option<Color>,
    icon_color: Option<Color>,
    icon: Md3IconId,
    icon_size_dp: f32,
    filled_icon: bool,
) -> Entity {
    let glyph = md3_icon_glyph(&icon);
    // The glyph-only override beats the content colour for this subtree
    // (`ButtonStyle.iconColor` vs `foregroundColor`).
    let resolved = if disabled {
        disabled_content
    } else {
        icon_color
            .or(content_color)
            .unwrap_or_else(|| scheme.color(colors.content))
    };
    let mut child = commands.spawn((
        Md3ButtonIcon { icon },
        Text::new(glyph),
        TextFont {
            font_size: FontSize::Px(icon_size_dp),
            font_variations: icon_font_variations(filled_icon),
            ..TextFont::default()
        },
        TextColor(resolved),
        TextLayout::justify(bevy::text::Justify::Center),
        Node {
            width: Val::Px(icon_size_dp),
            height: Val::Px(icon_size_dp),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    if icon_color.is_none() && content_color.is_none() {
        child.insert(ThemeIconColor::new(colors.content));
        if !disabled {
            child.insert(ThemeTextColor::new(colors.content));
        }
    }
    child.id()
}

/// Refreshes an existing icon glyph in place: marker, codepoint, and the
/// filled/outline `FILL` variation ([`icon_font_variations`]).
///
/// Shared by the icon-button `selectedIcon` toggle observer and the
/// `Changed` content syncs, so a programmatic icon/selection mutation
/// swaps the glyph exactly like activation does (including the filled
/// `selected_icon` design).
pub(super) fn refresh_action_icon_glyph(
    marker: &mut Md3ButtonIcon,
    text: &mut Text,
    font: Option<&mut TextFont>,
    icon: &Md3IconId,
    filled: bool,
) {
    marker.icon = icon.clone();
    md3_icon_glyph(icon).clone_into(&mut text.0);
    if let Some(font) = font {
        font.font_variations = icon_font_variations(filled);
    }
}

/// Spawns a detached label child of an action surface.
///
/// The caller parents the returned entity (see [`spawn_action_icon`]).
pub(crate) fn spawn_action_label(
    commands: &mut Commands<'_, '_>,
    theme: &Md3Theme,
    colors: ActionColors,
    disabled: bool,
    disabled_content: Color,
    content_color: Option<Color>,
    label: String,
    label_token: TypeScaleToken,
) -> Entity {
    let resolved = if disabled {
        disabled_content
    } else {
        content_color.unwrap_or_else(|| theme.color_scheme().color(colors.content))
    };
    let mut child = commands.spawn((
        Text::new(label),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(label_token.style().size_sp)),
            ..TextFont::default()
        },
        TextColor(resolved),
        // Labels keep their intrinsic (max-content) width: wrapping rows
        // wrap whole buttons (the action root opts out of shrinking in
        // `spawn_action_parts`) instead of crushing multi-word labels
        // onto two lines.
        Node {
            flex_shrink: 0.0,
            ..Node::default()
        },
        Pickable::IGNORE,
    ));
    if content_color.is_none() && !disabled {
        child.insert(ThemeTextColor::new(colors.content));
    }
    child.id()
}

/// Returns the shape token that matches an expressive morph target.
const fn shape_token_for(morph: MorphShapeId) -> ShapeToken {
    match morph {
        MorphShapeId::Pill | MorphShapeId::Circle | MorphShapeId::Oval => ShapeToken::Full,
        _ => ShapeToken::Medium,
    }
}

/// Copies target radii while keeping flattened corners flat.
///
/// Connected button groups zero the inner corners of their children; a pressed
/// or selected morph must not round those corners again.
pub(super) const fn masked_radii(target: [f32; 4], resting: [f32; 4]) -> [f32; 4] {
    [
        if resting[0] == 0.0 { 0.0 } else { target[0] },
        if resting[1] == 0.0 { 0.0 } else { target[1] },
        if resting[2] == 0.0 { 0.0 } else { target[2] },
        if resting[3] == 0.0 { 0.0 } else { target[3] },
    ]
}

/// Writes a per-corner radius set to the node and the ripple material.
const fn write_action_radii(
    node: Option<&mut Node>,
    ripple: Option<&mut Md3RippleState>,
    radii: [f32; 4],
) {
    if let Some(node) = node {
        node.border_radius = BorderRadius::px(radii[0], radii[1], radii[2], radii[3]);
    }
    if let Some(ripple) = ripple {
        ripple.corner_radii_px = Vec4::new(radii[0], radii[1], radii[2], radii[3]);
    }
}

/// Reads the pixel corner radii of a node border radius (`0` for non-px).
fn node_radii(radii: &BorderRadius) -> [f32; 4] {
    let corner_px = |corner: CornerRadius| match corner.x {
        Val::Px(px) => px,
        _ => 0.0,
    };
    [
        corner_px(radii.top_left),
        corner_px(radii.top_right),
        corner_px(radii.bottom_right),
        corner_px(radii.bottom_left),
    ]
}

/// Approximates the expressive SDF shape for a radius set.
///
/// The radii themselves are authoritative for the visible outline; the SDF
/// shape only keeps the (material-less) morph state coherent. Stadium-like
/// radii map to `Pill`, everything else to the rounded `Square` family.
fn morph_shape_for_radii(radii: [f32; 4]) -> MorphShapeId {
    let widest = radii.iter().copied().fold(0.0_f32, f32::max);
    if widest >= 20.0 {
        MorphShapeId::Pill
    } else {
        MorphShapeId::Square
    }
}

/// Starts a timed corner morph towards `target` on `entity`.
///
/// Flutter's `Material` animates shape changes over `200 ms`
/// (`Curves.fastOutSlowIn`); the shape-morph update system interpolates the
/// node border radius and the ripple corner radii from the current values.
/// Surfaces without a morph state keep the historical instant write.
///
/// `entity` is the interaction root (ripple/morph state live there);
/// `painted` is the inner painted surface whose [`Node::border_radius`]
/// actually paints (see [`Md3ActionPaintedSurface`]). The morph system
/// resolves the painted node through its `Md3RipplePaintTarget` redirect,
/// so the instant write and the animated write land on the same node.
pub(super) fn retarget_action_shape(
    entity: Entity,
    painted: Entity,
    target: [f32; 4],
    resting: [f32; 4],
    nodes: &mut Query<&mut Node>,
    ripples: &mut Query<&mut Md3RippleState>,
    morphs: &mut Query<&mut Md3ShapeMorphState>,
) {
    let current = ripples
        .get(entity)
        .ok()
        .map(|ripple| (*ripple).corner_radii_array())
        .or_else(|| {
            nodes
                .get(painted)
                .ok()
                .map(|node| node_radii(&node.border_radius))
        })
        .unwrap_or(resting);
    if current.map(f32::to_bits) == target.map(f32::to_bits) {
        return;
    }
    if let Ok(mut morph) = morphs.get_mut(entity) {
        morph.retarget(morph_shape_for_radii(target));
        morph.retarget_radii(current, target);
        return;
    }
    write_action_radii(
        nodes.get_mut(painted).ok().as_deref_mut(),
        ripples.get_mut(entity).ok().as_deref_mut(),
        target,
    );
}

/// Observer: keeps the outline stable while a button is held.
///
/// Flutter's `ButtonStyle.shape` does not resolve against
/// `WidgetState.pressed`, so a round button must not snap to a square radius.
/// Selected toggles keep their selected radius while pressed; selection wins
/// over the press state. A custom pressed outline morphs over `200 ms`.
fn on_action_shape_pressed(
    pressed: On<Add<Pressed>>,
    shapes: Query<&Md3ActionShape>,
    selected: Query<(), With<Md3Selected>>,
    painteds: Query<&Md3ActionPaintedSurface>,
    mut nodes: Query<&mut Node>,
    mut ripples: Query<&mut Md3RippleState>,
    mut morphs: Query<&mut Md3ShapeMorphState>,
) {
    let Ok(shape) = shapes.get(pressed.entity) else {
        return;
    };
    let radii = shape.radii(true, selected.get(pressed.entity).is_ok());
    let painted = painteds
        .get(pressed.entity)
        .map_or(pressed.entity, |marker| marker.painted);
    retarget_action_shape(
        pressed.entity,
        painted,
        radii,
        shape.resting,
        &mut nodes,
        &mut ripples,
        &mut morphs,
    );
}

/// Observer: restores the resting or selected outline after a release
/// (morphing over `200 ms` when the outline actually changes).
fn on_action_shape_released(
    released: On<Remove<Pressed>>,
    shapes: Query<&Md3ActionShape>,
    selected: Query<(), With<Md3Selected>>,
    painteds: Query<&Md3ActionPaintedSurface>,
    mut nodes: Query<&mut Node>,
    mut ripples: Query<&mut Md3RippleState>,
    mut morphs: Query<&mut Md3ShapeMorphState>,
) {
    let Ok(shape) = shapes.get(released.entity) else {
        return;
    };
    let radii = shape.radii(false, selected.get(released.entity).is_ok());
    let painted = painteds
        .get(released.entity)
        .map_or(released.entity, |marker| marker.painted);
    retarget_action_shape(
        released.entity,
        painted,
        radii,
        shape.resting,
        &mut nodes,
        &mut ripples,
        &mut morphs,
    );
}

/// Marker for an action's rendered icon slot.
///
/// The canonical definition lives in [`crate::core::assets`] so the
/// typography and backend systems can match icon nodes without importing
/// the components layer; this re-export keeps the historical
/// `components::actions::Md3ButtonIcon` path working as the same type.
pub use crate::core::assets::Md3ButtonIcon;

/// Marker on every MD3 common-button root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ButtonMarker;
