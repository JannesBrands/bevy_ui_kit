//! Slider builder and spawning.

mod theme_methods;

use super::slider_indicator::{bubble_width, clamped_bubble_center_fraction, track_inset};
use super::slider_keyboard::{on_md3_slider_focused_key, on_md3_slider_upper_focused_key};
use super::slider_press::{
    on_md3_slider_primary_thumb_press, on_md3_slider_upper_thumb_drag_start,
    on_md3_slider_upper_thumb_press,
};
use super::slider_semantics::{
    on_md3_slider_semantics_decrement, on_md3_slider_semantics_increment,
    on_md3_slider_semantics_set_value,
};
use super::slider_state::{
    Md3SliderActiveTrack, Md3SliderEnableTransition, Md3SliderInactiveTrack, Md3SliderOrientation,
    Md3SliderOverlayState, Md3SliderPrimaryThumb, Md3SliderSecondaryTrack, Md3SliderState,
    Md3SliderStyleProperties, Md3SliderTapAnimation, Md3SliderTrailingTrack, Md3SliderUpperThumb,
    Md3SliderValueBubble, Md3SliderValueBubbleText, SLIDER_DEFAULT_LENGTH_DP,
    SLIDER_SECONDARY_ALPHA, SLIDER_TOUCH_TARGET_DP, SLIDER_VALUE_BUBBLE_BOTTOM_DP,
    SLIDER_VALUE_BUBBLE_HEIGHT_DP, SLIDER_VALUE_BUBBLE_PADDING_DP, clamped_text_scale,
    display_fraction, display_span_start, normalize, slider_active_span, slider_percent,
    slider_secondary_span, slider_value_text,
};
use super::slider_state_ext::tick_layout_for_generation;
use super::slider_stop::{slider_effective_track_gap_dp, slider_track_segments, spawn_stop_dot};
use super::slider_systems::{
    on_md3_slider_drag_started, on_md3_slider_pointer_cancel, on_md3_slider_pointer_press,
    on_md3_slider_pointer_release, on_md3_slider_upper_drag, on_md3_slider_value_changed,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation, ThemeElevationBoxShadowTable};
use crate::foundations::state_layer::{
    StateLayerTokens, disabled_color_for, srgb_blended_color, srgb_matched_color_to,
};
use crate::foundations::state_property::{Md3SliderThemeData, Md3StateProperty};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use bevy::color::Alpha;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, Display, FlexDirection, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::{
    Slider as UiSlider, SliderOrientation as UiSliderOrientation, SliderRange, SliderStep,
    SliderThumb, SliderValue,
};
use bevy_ui_foundation::{ControlledSync, KeyboardScrollExempt};

/// Creates the bridge consensus marker adopted with the spawn-time value.
const fn adopted_slider_sync(value: f32) -> ControlledSync<f32> {
    ControlledSync::adopted(value)
}

/// Spawn bundle of a slider root entity.
///
/// A named `Bundle` struct lifts the 15-component tuple-bundle limit that
/// previously forced a separate `TabIndex` insert after spawning.
#[derive(Bundle)]
struct Md3SliderRootBundle {
    state: Md3SliderState,
    sync: ControlledSync<f32>,
    tap_animation: Md3SliderTapAnimation,
    enable_transition: Md3SliderEnableTransition,
    overlay_state: Md3SliderOverlayState,
    slider: UiSlider,
    value: SliderValue,
    range: SliderRange,
    step: SliderStep,
    picking: PickingInteraction,
    focus_ring: Md3FocusRing,
    interaction: Md3InteractionState,
    a11y: Md3A11yMeta,
    tab_index: TabIndex,
    // WP-7 follow-up: slider arrow keys stay with the slider (and its
    // range upper-thumb descendant) while focus is inside it.
    keyboard_scroll_exempt: KeyboardScrollExempt,
    style: Md3SliderStyleProperties,
    child_of: ChildOf,
    node: Node,
}

/// Builder for a Material Design 3 slider.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Md3Slider {
    state: Md3SliderState,
    label: Option<String>,
    length_dp: Option<f32>,
    padding: Option<UiRect>,
    theme_data: Option<Md3SliderThemeData>,
    active_track_color: Option<Md3StateProperty<SemanticToken>>,
    inactive_track_color: Option<Md3StateProperty<SemanticToken>>,
    secondary_active_track_color: Option<Md3StateProperty<SemanticToken>>,
    disabled_active_track_color: Option<Md3StateProperty<SemanticToken>>,
    disabled_inactive_track_color: Option<Md3StateProperty<SemanticToken>>,
    thumb_color: Option<Md3StateProperty<SemanticToken>>,
    disabled_thumb_color: Option<Md3StateProperty<SemanticToken>>,
    value_indicator_color: Option<Md3StateProperty<SemanticToken>>,
    track_height_dp: Option<f32>,
    min_thumb_separation_dp: Option<f32>,
    track_gap_dp: Option<f32>,
    thumb_shape: Option<crate::foundations::shape::ShapeSpec>,
    track_shape: Option<crate::foundations::shape::ShapeSpec>,
    overlay_shape: Option<crate::foundations::shape::ShapeSpec>,
    tick_mark_shape: Option<crate::foundations::shape::ShapeSpec>,
    value_indicator_shape: Option<crate::foundations::shape::ShapeSpec>,
    range_thumb_shape: Option<crate::foundations::shape::ShapeSpec>,
    range_track_shape: Option<crate::foundations::shape::ShapeSpec>,
    range_tick_mark_shape: Option<crate::foundations::shape::ShapeSpec>,
    range_value_indicator_shape: Option<crate::foundations::shape::ShapeSpec>,
}

impl Md3Slider {
    /// Creates a standard continuous slider over `0.0..=1.0`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Md3SliderState::new(),
            label: None,
            length_dp: None,
            padding: None,
            theme_data: None,
            active_track_color: None,
            inactive_track_color: None,
            secondary_active_track_color: None,
            disabled_active_track_color: None,
            disabled_inactive_track_color: None,
            thumb_color: None,
            disabled_thumb_color: None,
            value_indicator_color: None,
            track_height_dp: None,
            min_thumb_separation_dp: None,
            track_gap_dp: None,
            thumb_shape: None,
            track_shape: None,
            overlay_shape: None,
            tick_mark_shape: None,
            value_indicator_shape: None,
            range_thumb_shape: None,
            range_track_shape: None,
            range_tick_mark_shape: None,
            range_value_indicator_shape: None,
        }
    }

    /// Creates a centered slider.
    #[must_use]
    pub fn centered() -> Self {
        Self {
            state: Md3SliderState::centered(),
            label: None,
            length_dp: None,
            padding: None,
            theme_data: None,
            active_track_color: None,
            inactive_track_color: None,
            secondary_active_track_color: None,
            disabled_active_track_color: None,
            disabled_inactive_track_color: None,
            thumb_color: None,
            disabled_thumb_color: None,
            value_indicator_color: None,
            track_height_dp: None,
            min_thumb_separation_dp: None,
            track_gap_dp: None,
            thumb_shape: None,
            track_shape: None,
            overlay_shape: None,
            tick_mark_shape: None,
            value_indicator_shape: None,
            range_thumb_shape: None,
            range_track_shape: None,
            range_tick_mark_shape: None,
            range_value_indicator_shape: None,
        }
    }

    /// Creates a range slider.
    #[must_use]
    pub fn range() -> Self {
        Self {
            state: Md3SliderState::range(),
            label: None,
            length_dp: None,
            padding: None,
            theme_data: None,
            active_track_color: None,
            inactive_track_color: None,
            secondary_active_track_color: None,
            disabled_active_track_color: None,
            disabled_inactive_track_color: None,
            thumb_color: None,
            disabled_thumb_color: None,
            value_indicator_color: None,
            track_height_dp: None,
            min_thumb_separation_dp: None,
            track_gap_dp: None,
            thumb_shape: None,
            track_shape: None,
            overlay_shape: None,
            tick_mark_shape: None,
            value_indicator_shape: None,
            range_thumb_shape: None,
            range_track_shape: None,
            range_tick_mark_shape: None,
            range_value_indicator_shape: None,
        }
    }

    /// Returns the state that [`Self::spawn`] attaches.
    #[must_use]
    pub fn state(&self) -> Md3SliderState {
        self.state.clone()
    }

    /// Spawns the slider as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let mut state = self.state.clone();
        // WP-6/SL5: a degenerate range spawns disabled (Flutter asserts
        // min <= max and disables min == max sliders).
        if state.min >= state.max {
            state.disabled = true;
        }
        let scheme = theme.color_scheme();
        // WP-24-5: effective slider theme resolution lives in
        // `slider::theme_methods` (line-limit split).
        let resolved_tokens = self.resolve_theme_tokens(theme, state.disabled);
        let theme_methods::Md3SliderThemeTokens {
            theme_data,
            active_track: active_token_opt,
            inactive_track: inactive_token_opt,
            secondary_track: secondary_token_opt,
            disabled_active_track: disabled_active_token_opt,
            disabled_inactive_track: disabled_inactive_token_opt,
            thumb: thumb_token_opt,
            disabled_thumb: disabled_thumb_token_opt,
            value_indicator: value_indicator_token_opt,
            track_height_dp,
            min_thumb_separation_dp,
            thumb_shape,
            track_shape,
            overlay_shape,
            tick_mark_shape,
            value_indicator_shape,
        } = resolved_tokens;
        // WP-27-1/MAT-31-Rest: resolved geometry slots ride on the
        // state (the painter reads them at spawn and on repaints).
        state.track_height_dp = track_height_dp;
        state.min_thumb_separation_dp = min_thumb_separation_dp;
        state.track_gap_dp = theme_data.track_gap_dp;
        state.thumb_size_dp = theme_data.thumb_size_dp;
        if state.kind.is_range() {
            state.thumb_shape = theme_data.range_thumb_shape.or(thumb_shape);
            state.track_shape = theme_data.range_track_shape.or(track_shape);
            state.tick_mark_shape = theme_data.range_tick_mark_shape.or(tick_mark_shape);
            state.value_indicator_shape = theme_data
                .range_value_indicator_shape
                .or(value_indicator_shape);
        } else {
            state.thumb_shape = thumb_shape;
            state.track_shape = track_shape;
            state.tick_mark_shape = tick_mark_shape;
            state.value_indicator_shape = value_indicator_shape;
        }
        state.overlay_shape = overlay_shape;
        // WP-26-2/MAT-31: the whole effective properties ride on the
        // root so the advance loop can re-resolve hovered/pressed/
        // focused variants against the living interaction.
        let style_properties = self.style_properties(&theme_data);
        // WP-27-1: themed geometry lands on the state.
        theme_methods::stamp_geometry_overrides(&mut state, &theme_data);
        // The value-indicator bubble is advanced by
        // `advance_slider_value_indicators_system` in `PostUpdate`.

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Slider).with_numeric_range(
            f64::from(state.value),
            f64::from(state.min),
            f64::from(state.max),
        );
        state.write_semantic_value(&mut a11y, state.value);
        if state.disabled {
            a11y = a11y.with_disabled();
        }
        if let Some(label) = self.label {
            a11y = a11y.with_label(label);
        }

        let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
        // WP-13/X3: horizontal spawn paint mirrors under RTL.
        let rtl = theme.direction.is_rtl() && !vertical;
        // WP-6/SL2 (+T28): without an explicit length the root takes the
        // parent's full cross-track length (Percent 100) with the
        // 192 dp default as its minimum fallback.
        let nominal_length = self.length_dp.unwrap_or(SLIDER_DEFAULT_LENGTH_DP);
        // Flutter insets the track rect by the overlay radius at both
        // ends unless an explicit padding replaces it
        // (`BaseSliderTrackShape.getPreferredRect`, `slider_parts.dart`).
        // The spawn paints at the nominal length; the per-frame sync
        // repaints at the measured length.
        let resolved_padding = self.padding.or(theme_data.padding);
        let inset = track_inset(
            resolved_padding.unwrap_or(UiRect::ZERO),
            vertical,
            nominal_length,
        );
        let (width, height, direction, min_width, min_height) = if vertical {
            (
                Val::Px(SLIDER_TOUCH_TARGET_DP),
                self.length_dp.map_or(Val::Percent(100.0), Val::Px),
                FlexDirection::Column,
                Val::Auto,
                if self.length_dp.is_some() {
                    Val::Auto
                } else {
                    Val::Px(SLIDER_DEFAULT_LENGTH_DP)
                },
            )
        } else {
            (
                self.length_dp.map_or(Val::Percent(100.0), Val::Px),
                Val::Px(SLIDER_TOUCH_TARGET_DP),
                FlexDirection::Row,
                if self.length_dp.is_some() {
                    Val::Auto
                } else {
                    Val::Px(SLIDER_DEFAULT_LENGTH_DP)
                },
                Val::Auto,
            )
        };

        // WP-7/SL3 spike outcome: the native step is zeroed so Bevy's
        // keyboard handler cannot fight the Md3 observer (both orders
        // reconcile correctly: a same-value native payload is stale).
        // Drag payloads stay correct because the Md3 reconciler snaps
        // them in `on_md3_slider_value_changed`.
        let step = 0.0_f32;
        let slider_orientation = if vertical {
            UiSliderOrientation::Vertical
        } else {
            UiSliderOrientation::Horizontal
        };

        let entity = commands
            .spawn(Md3SliderRootBundle {
                state: state.clone(),
                sync: adopted_slider_sync(state.value),
                tap_animation: Md3SliderTapAnimation {
                    displayed_fraction: normalize(state.snapped_value(), state.min, state.max),
                    from_fraction: normalize(state.snapped_value(), state.min, state.max),
                    to_fraction: normalize(state.snapped_value(), state.min, state.max),
                    elapsed: 0.0,
                    duration_secs: 0.0,
                    active: false,
                },
                enable_transition: Md3SliderEnableTransition {
                    progress: f32::from(u8::from(!state.disabled)),
                    from: f32::from(u8::from(!state.disabled)),
                    target: f32::from(u8::from(!state.disabled)),
                    elapsed: 0.0,
                    active: false,
                },
                overlay_state: Md3SliderOverlayState {
                    progress: 0.0,
                    from: 0.0,
                    target: 0.0,
                    elapsed: 0.0,
                    active: false,
                    overlay_suppressed: false,
                    was_engaged: false,
                    was_focused: false,
                    was_hovered: false,
                    thumb_hovered: false,
                    hovering_start: false,
                    hovering_end: false,
                    was_upper_focused: false,
                    last_upper: None,
                },
                slider: UiSlider {
                    orientation: slider_orientation,
                    // WP-10/T30: tap modes snap on press; slide modes
                    // use the native relative-drag pipeline (see
                    // `Md3SliderAllowedInteraction::track_click`).
                    track_click: state.allowed_interaction.track_click(),
                },
                value: SliderValue(state.value),
                range: SliderRange::new(state.min, state.max),
                step: SliderStep(step),
                picking: PickingInteraction::default(),
                focus_ring: Md3FocusRing::new(),
                interaction: Md3InteractionState {
                    disabled: state.disabled,
                    selected: false,
                    ..Md3InteractionState::new()
                },
                a11y,
                tab_index: TabIndex(0),
                keyboard_scroll_exempt: KeyboardScrollExempt,
                style: style_properties,
                child_of: ChildOf(parent),
                node: Node {
                    width,
                    height,
                    min_width,
                    min_height,
                    padding: resolved_padding.unwrap_or(UiRect::ZERO),
                    position_type: PositionType::Relative,
                    flex_direction: direction,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
            })
            .id();

        commands
            .entity(entity)
            // F-13 (Cupertino pattern): the Material reconciler is the sole
            // `ValueChange` observer and the only writer of the native
            // `SliderValue` mirror for native-originated payloads — Bevy's
            // raw `slider_self_update` mirror is deliberately not registered
            // (it would race the snapped write-back), and the root carries
            // no dead `Button` (the `Slider` widget's observers gate on
            // `With<Slider>` alone).
            .observe(on_md3_slider_value_changed)
            .observe(on_md3_slider_pointer_press)
            .observe(on_md3_slider_pointer_release)
            .observe(on_md3_slider_pointer_cancel)
            .observe(on_md3_slider_drag_started)
            .observe(on_md3_slider_focused_key)
            // WP-10/T05: assistive-technology ranged actions.
            .observe(on_md3_slider_semantics_increment)
            .observe(on_md3_slider_semantics_decrement)
            .observe(on_md3_slider_semantics_set_value);

        if state.disabled {
            // Disabled sliders are not tab stops and carry no focus ring.
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled))
                .remove::<(TabIndex, Md3FocusRing)>();
        }

        // WP-6/SL5: paint from the snapped value; state stays raw.
        let fraction = normalize(state.snapped_value(), state.min, state.max);
        let track_thickness = state.track_thickness_dp();
        // WP-27-1: themed component shapes (resolved in
        // `theme_methods`, split for the line limit).
        let (track_radius, thumb_shape) =
            theme_methods::spawn_shapes(&theme_data, state.kind.is_range(), track_thickness);
        // Flutter's M3 defaults resolve the enabled inactive track
        // generation-dependently (T15): `surfaceContainerHighest` for
        // 2023 (`slider.dart:2191`), `secondaryContainer` for 2024
        // (`slider.dart:2281`); only the disabled halves fall back to
        // `onSurface` at 38 %/12 % and the disabled thumb to
        // `onSurface` at 38 %.
        let inactive_token = state.generation.inactive_track_token();
        // WP-24-5: themed roles (widget > builder theme > Md3Theme
        // field) paint through the same token bindings; disabled
        // themed roles keep the M3 disabled alphas.
        let (active_track_color, inactive_track_color, handle_color) = if state.disabled {
            // Each disabled role re-solves its nominal alpha against
            // the scheme surface (themed tokens included): Bevy's
            // linear blend of the nominal 38 %/12 % paints paler than
            // Flutter's sRGB blend (disabled active track measured
            // (194,190,196) against Flutter's (168,163,170)).
            let disabled_role = |token: SemanticToken, alpha: f32| {
                disabled_color_for(&scheme, scheme.color(token), alpha)
            };
            // The active segment paints over the inactive track node,
            // not over the scheme surface, so its tint solves to
            // Flutter's surface blend (168,163,170) over the painted
            // disabled inactive colour (Flutter paints the two spans
            // disjointly over the surface; solving the nominal alpha
            // against `surface` here would composite twice and land
            // at (150,146,151)).
            let inactive_painted = srgb_blended_color(
                scheme.color(disabled_inactive_token_opt.unwrap_or(SemanticToken::OnSurface)),
                scheme.surface,
                StateLayerTokens::DISABLED_CONTAINER,
            );
            let active_fg =
                scheme.color(disabled_active_token_opt.unwrap_or(SemanticToken::OnSurface));
            let active_color = srgb_matched_color_to(
                active_fg,
                inactive_painted,
                srgb_blended_color(
                    active_fg,
                    scheme.surface,
                    StateLayerTokens::DISABLED_CONTENT,
                ),
                StateLayerTokens::DISABLED_CONTENT,
            );
            (
                active_color,
                disabled_role(
                    disabled_inactive_token_opt.unwrap_or(SemanticToken::OnSurface),
                    StateLayerTokens::DISABLED_CONTAINER,
                ),
                // The 2023 default thumb is Flutter's pre-blended
                // opaque `alphaBlend(onSurface@38%, surface)`
                // (`slider.dart:2222`): uniform over the track, unlike
                // a translucent tint. The 2024 default and themed
                // tokens stay translucent tints (solved alpha).
                disabled_thumb_token_opt.map_or_else(
                    || {
                        if state.generation.is_2024() {
                            disabled_role(
                                SemanticToken::OnSurface,
                                StateLayerTokens::DISABLED_CONTENT,
                            )
                        } else {
                            srgb_blended_color(
                                scheme.on_surface,
                                scheme.surface,
                                StateLayerTokens::DISABLED_CONTENT,
                            )
                        }
                    },
                    |token| disabled_role(token, StateLayerTokens::DISABLED_CONTENT),
                ),
            )
        } else {
            // Range 2023 inactive: Flutter's M2 range defaults paint
            // `primary.withOpacity(0.24)` over the surface (direct
            // sRGB blend here, no token binding — see the advance
            // loop's live paint).
            let range2023_default_inactive = state.kind.is_range()
                && !state.generation.is_2024()
                && inactive_token_opt.is_none();
            (
                scheme.color(active_token_opt.unwrap_or(SemanticToken::Primary)),
                if range2023_default_inactive {
                    srgb_blended_color(scheme.color(SemanticToken::Primary), scheme.surface, 0.24)
                } else {
                    scheme.color(inactive_token_opt.unwrap_or(inactive_token))
                },
                scheme.color(thumb_token_opt.unwrap_or(SemanticToken::Primary)),
            )
        };
        let active_track_token =
            (!state.disabled).then_some(active_token_opt.unwrap_or(SemanticToken::Primary));
        let range2023_default_inactive =
            state.kind.is_range() && !state.generation.is_2024() && inactive_token_opt.is_none();
        let inactive_track_token = (!state.disabled && !range2023_default_inactive)
            .then_some(inactive_token_opt.unwrap_or(inactive_token));
        let cross_offset = Val::Px(-track_thickness / 2.0);
        let track_margin = if vertical {
            UiRect {
                left: cross_offset,
                ..UiRect::ZERO
            }
        } else {
            UiRect {
                top: cross_offset,
                ..UiRect::ZERO
            }
        };
        // 2023: the active segment paints `additionalActiveTrackHeight`
        // (2 dp) taller than the inactive rail, centred on the track
        // (`slider_parts.dart:478,516-518`); 2024 paints both segments
        // at the track height. A themed track shape keeps the themed
        // radius for both segments.
        let active_thickness = state.active_track_thickness_dp();
        let active_cross_offset = Val::Px(-active_thickness / 2.0);
        let active_margin = if vertical {
            UiRect {
                left: active_cross_offset,
                ..UiRect::ZERO
            }
        } else {
            UiRect {
                top: active_cross_offset,
                ..UiRect::ZERO
            }
        };
        let active_radius = if state.track_shape.is_none() {
            BorderRadius::all(Val::Px(active_thickness / 2.0))
        } else {
            track_radius
        };
        // MAT-01: the 2024 gapped track splits the active/inactive spans
        // around each handle (and the pressed-state gap reduction); 2023
        // keeps the full inactive rail behind the active segment.
        let segments = slider_track_segments(
            &state,
            false,
            fraction,
            inset.content_length(nominal_length),
        );
        let segment_node =
            |vertical: bool, segment: Option<(f32, f32)>, thickness: f32, margin: UiRect| {
                let (start, span, visible) =
                    segment.map_or((0.0, 0.0, false), |(start, span)| (start, span, true));
                let position = slider_percent(inset.position(display_span_start(start, span, rtl)));
                let mut node = Node {
                    position_type: PositionType::Absolute,
                    margin,
                    display: if visible {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    ..Node::default()
                };
                if vertical {
                    node.width = Val::Px(thickness);
                    node.height = slider_percent(inset.span(span));
                    node.left = Val::Percent(50.0);
                    node.bottom = position;
                } else {
                    node.width = slider_percent(inset.span(span));
                    node.height = Val::Px(thickness);
                    node.top = Val::Percent(50.0);
                    node.left = position;
                }
                node
            };
        let mut inactive_node = segment_node(
            vertical,
            segments.inactive_first,
            track_thickness,
            track_margin,
        );
        inactive_node.border_radius = track_radius;
        let inactive_track = commands
            .spawn((
                Md3SliderInactiveTrack,
                inactive_node,
                BackgroundColor(inactive_track_color),
                // Pure decoration: the hit lands on the root so its
                // hover mirror follows the pointer over the track
                // (the handles stay pickable for their press observers).
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();
        if let Some(token) = inactive_track_token {
            commands
                .entity(inactive_track)
                .insert(ThemeBackgroundColor::new(token));
        }

        // Range sliders paint the selected span between the two handles,
        // centered sliders from the zero point, and standard sliders from the
        // track origin to the handle.
        let (active_start, active_span) = slider_active_span(&state);
        let mut active_node =
            segment_node(vertical, segments.active, active_thickness, active_margin);
        active_node.border_radius = active_radius;
        let active_track = commands
            .spawn((
                active_node,
                BackgroundColor(active_track_color),
                Md3SliderActiveTrack,
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();
        if let Some(token) = active_track_token {
            commands
                .entity(active_track)
                .insert(ThemeBackgroundColor::new(token));
        }
        if slider_effective_track_gap_dp(&state, false) > 0.0 && state.kind.is_range() {
            let mut trailing_node = segment_node(
                vertical,
                segments.inactive_second,
                track_thickness,
                track_margin,
            );
            trailing_node.border_radius = track_radius;
            let trailing = commands
                .spawn((
                    Md3SliderTrailingTrack,
                    trailing_node,
                    BackgroundColor(inactive_track_color),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            if let Some(token) = inactive_track_token {
                commands
                    .entity(trailing)
                    .insert(ThemeBackgroundColor::new(token));
            }
        }

        if state.steps.is_some() {
            // WP-6/SL2: tick radius/division density from the layout fn
            // (nominal length until real layout exists at spawn).
            let (tick_radius, ticks_visible) = tick_layout_for_generation(
                nominal_length,
                state.steps.unwrap_or(0),
                track_thickness,
                state.generation,
            );
            let tick_dot = tick_radius * 2.0;
            for stop in state.stops() {
                if ticks_visible {
                    theme_methods::spawn_themed_tick(
                        commands,
                        entity,
                        &theme_data,
                        &scheme,
                        &state,
                        normalize(stop, state.min, state.max),
                        active_start,
                        active_span,
                        tick_dot,
                        vertical,
                        rtl,
                        inset,
                    );
                }
            }
        }

        let track_left = Val::Percent(50.0);
        let track_top = Val::Percent(50.0);
        // Secondary track segment (value -> secondary value, T14): the
        // node spawns whenever a secondary value is set so the repaint
        // paths can show/hide it as the value crosses it, but it only
        // paints while the secondary value sits logically past the
        // thumb (`secondary > value`, `slider_parts.dart:372-393`).
        // Its colour is `primary` at 54 % enabled (generation-dependent
        // `onSurface` alphas when disabled), so it carries no
        // `ThemeBackgroundColor` token — a token would repaint it
        // opaque on theme changes.
        if state.secondary_track_value.is_some() {
            let secondary_span = slider_secondary_span(&state, fraction);
            let (sec_start, sec_span) = secondary_span.unwrap_or((fraction, 0.0));
            let (sec_width, sec_height, sec_left, sec_top, sec_bottom) = if vertical {
                (
                    Val::Px(track_thickness),
                    slider_percent(inset.span(sec_span)),
                    track_left,
                    Val::Auto,
                    slider_percent(inset.position(sec_start)),
                )
            } else {
                (
                    slider_percent(inset.span(sec_span)),
                    Val::Px(track_thickness),
                    slider_percent(inset.position(display_span_start(sec_start, sec_span, rtl))),
                    track_top,
                    Val::Auto,
                )
            };
            // MAT-10: enabled secondary segment is primary at 54 %
            // (`secondaryActiveTrackColor`, slider.dart:2194); the
            // disabled role stays generation-driven (WP-9/T14) unless
            // the WP-27-1 disabled secondary theme colour is set.
            let sec_token = secondary_token_opt.unwrap_or(SemanticToken::Primary);
            let secondary_entity = commands
                .spawn((
                    Md3SliderSecondaryTrack,
                    Node {
                        position_type: PositionType::Absolute,
                        width: sec_width,
                        height: sec_height,
                        left: sec_left,
                        top: sec_top,
                        bottom: sec_bottom,
                        margin: track_margin,
                        border_radius: track_radius,
                        display: if secondary_span.is_some() {
                            Display::Flex
                        } else {
                            Display::None
                        },
                        ..Node::default()
                    },
                    BackgroundColor(if state.disabled {
                        theme_methods::disabled_secondary_color(
                            &theme_data,
                            &scheme,
                            state.generation,
                        )
                    } else {
                        scheme.color(sec_token).with_alpha(SLIDER_SECONDARY_ALPHA)
                    }),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            if !state.disabled {
                commands.entity(secondary_entity).insert(
                    ThemeBackgroundColor::new(sec_token).with_alpha(SLIDER_SECONDARY_ALPHA),
                );
            }
        }

        // WP-30-2/MAT-02 (Flutter `GappedSliderTrackShape.paint`,
        // `slider_parts.dart:1218-1235`, `range_slider_parts.dart:1136-1163`):
        // 2024 continuous sliders paint 4 dp active-colored stop indicators
        // near the track ends. Range sliders get both a leading dot tied to
        // the lower thumb and a trailing dot tied to the upper thumb.
        if state.generation.is_2024() && state.steps.is_none() {
            let radius = 2.0_f32;
            let trailing_space = track_thickness / 2.0;
            let offset = (trailing_space - radius).max(0.0);
            spawn_stop_dot(
                commands,
                entity,
                vertical,
                rtl,
                false,
                radius,
                offset + inset.end_dp,
                segments.end_stop_visible,
                active_track_color,
                active_track_token,
            );
            if state.kind.is_range() {
                spawn_stop_dot(
                    commands,
                    entity,
                    vertical,
                    rtl,
                    true,
                    radius,
                    offset + inset.start_dp,
                    segments.start_stop_visible,
                    active_track_color,
                    active_track_token,
                );
            }
        }

        // WP-6/SL2: inset icon dot at the minimum when requested.
        if state.inset_icon {
            let dot = 12.0_f32;
            let half = Val::Px(-dot / 2.0);
            let (icon_left, icon_top, icon_bottom, icon_margin) = if vertical {
                (
                    Val::Percent(50.0),
                    Val::Auto,
                    Val::ZERO,
                    UiRect {
                        left: half,
                        bottom: Val::Px(inset.start_dp - dot / 2.0),
                        ..UiRect::ZERO
                    },
                )
            } else {
                (
                    Val::ZERO,
                    Val::Percent(50.0),
                    Val::Auto,
                    UiRect {
                        left: Val::Px(inset.start_dp + 4.0),
                        top: half,
                        ..UiRect::ZERO
                    },
                )
            };
            commands.spawn((
                super::slider_state::Md3SliderInsetIcon,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(dot),
                    height: Val::Px(dot),
                    left: icon_left,
                    top: icon_top,
                    bottom: icon_bottom,
                    margin: icon_margin,
                    border_radius: BorderRadius::all(Val::Px(dot / 2.0)),
                    ..Node::default()
                },
                BackgroundColor(scheme.color(SemanticToken::OnSurfaceVariant)),
                Pickable::IGNORE,
                ChildOf(entity),
            ));
        }

        theme_methods::spawn_overlay_discs(
            commands,
            entity,
            vertical,
            rtl,
            fraction,
            state
                .kind
                .is_range()
                .then_some(state.normalized_range_end()),
            inset,
            &theme_data,
        );

        theme_methods::spawn_measure_thumb(commands, entity, vertical, fraction, inset);

        let (handle_along, handle_cross) = state.handle_size_dp();
        let thumb_radius =
            theme_methods::themed_thumb_radius(thumb_shape, handle_along, handle_cross);
        let handle_width = if vertical { handle_cross } else { handle_along };
        let handle_height = if vertical { handle_along } else { handle_cross };
        let handle_offset_along = Val::Px(-handle_along / 2.0);
        let handle_offset_cross = Val::Px(-handle_cross / 2.0);
        let range_end_fraction = state
            .kind
            .is_range()
            .then_some(state.normalized_range_end());
        for (index, position) in core::iter::once(fraction)
            .chain(range_end_fraction)
            .enumerate()
        {
            let (handle_left, handle_top, handle_bottom, handle_margin) = if vertical {
                (
                    Val::Percent(50.0),
                    Val::Auto,
                    slider_percent(inset.position(position)),
                    UiRect {
                        left: handle_offset_cross,
                        bottom: handle_offset_along,
                        ..UiRect::ZERO
                    },
                )
            } else {
                (
                    slider_percent(inset.position(display_fraction(position, rtl))),
                    Val::Percent(50.0),
                    Val::Auto,
                    UiRect {
                        left: handle_offset_along,
                        top: handle_offset_cross,
                        ..UiRect::ZERO
                    },
                )
            };
            let handle = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(handle_width),
                        height: Val::Px(handle_height),
                        left: handle_left,
                        top: handle_top,
                        bottom: handle_bottom,
                        margin: handle_margin,
                        border_radius: thumb_radius,
                        ..Node::default()
                    },
                    BackgroundColor(handle_color),
                    ChildOf(entity),
                ))
                .id();
            if !state.disabled {
                commands.entity(handle).insert(ThemeBackgroundColor::new(
                    thumb_token_opt.unwrap_or(SemanticToken::Primary),
                ));
            }
            // 2023 round thumb shadow (`RoundSliderThumbShape`
            // elevation 1, pressed 6, `slider_parts.dart:693-694`):
            // the resting elevation binds here; the advance loop
            // tweens it with the overlay reaction. 2024 casts none.
            let thumb_elevation_dp = state.thumb_elevation_dp(0.0);
            if thumb_elevation_dp > 0.0 {
                commands.entity(handle).insert((
                    ThemeElevation::at_dp(thumb_elevation_dp),
                    ThemeElevationBoxShadowTable,
                    ElevationLevel::box_shadow_table_at_dp(
                        thumb_elevation_dp,
                        scheme.color(SemanticToken::Shadow),
                    ),
                ));
            }
            if index == 0 {
                // Only a range slider presents its primary handle as the
                // native `SliderThumb` (its press stops the native track
                // click). The native press/drag *mapping* measures the
                // first `SliderThumb` descendant — the invisible
                // `Md3SliderMeasureThumb` spawned above — whose
                // `2 * inset` size makes the mapping inset by the overlay
                // radius at both ends (`getPreferredRect`,
                // `slider_parts.dart` / `range_slider_parts.dart`), for
                // standard and range sliders alike.
                if state.kind.is_range() {
                    commands
                        .entity(handle)
                        .insert((SliderThumb, Md3SliderPrimaryThumb));
                } else {
                    commands.entity(handle).insert(Md3SliderPrimaryThumb);
                }
                // WP-10/T30: the thumb-registered press observer
                // records thumb-origin gestures for the
                // interaction-mode gate (pointer traversal hides the
                // thumb from the root press observer).
                commands
                    .entity(handle)
                    .observe(on_md3_slider_primary_thumb_press);
            } else {
                // The upper handle carries its own slider accessibility node
                // so assistive technology reports both range ends separately
                // instead of the root node's value being overwritten with
                // the upper end during upper-thumb drags.
                let mut upper_a11y = Md3A11yMeta::new(Md3A11yRole::Slider).with_numeric_range(
                    f64::from(state.range_end),
                    f64::from(state.min),
                    f64::from(state.max),
                );
                state.write_semantic_value(&mut upper_a11y, state.range_end);
                commands
                    .entity(handle)
                    .insert((Md3SliderUpperThumb, upper_a11y))
                    .observe(on_md3_slider_upper_drag)
                    .observe(on_md3_slider_upper_thumb_press)
                    .observe(on_md3_slider_upper_thumb_drag_start)
                    .observe(on_md3_slider_upper_focused_key)
                    // WP-10/T05: AT actions targeted at the upper
                    // thumb adjust `range_end`.
                    .observe(on_md3_slider_semantics_increment)
                    .observe(on_md3_slider_semantics_decrement)
                    .observe(on_md3_slider_semantics_set_value);
                // WP-7/RS1: the upper thumb is its own tab stop so
                // keyboard users can reach the range end directly.
                if !state.disabled {
                    commands
                        .entity(handle)
                        .insert((TabIndex(0), Md3FocusRing::new()));
                }
            }
        }

        if state.value_label {
            for (bubble_fraction, bubble_upper) in core::iter::once((fraction, false)).chain(
                state
                    .kind
                    .is_range()
                    .then_some((state.normalized_range_end(), true)),
            ) {
                let label = if bubble_upper {
                    state
                        .label_end
                        .as_deref()
                        .map_or_else(|| slider_value_text(state.range_end), String::from)
                } else {
                    state
                        .label_start
                        .as_deref()
                        .or(state.label_text.as_deref())
                        .map_or_else(|| slider_value_text(state.value), String::from)
                };
                // WP-6/SL4: generation-consistent bubble (2023 primary,
                // 2024 inverse surface) with the 1.3-clamped label font.
                let bubble_font = 14.0 * clamped_text_scale(theme, 1.3);
                let width = bubble_width(&label, state.generation, bubble_font);
                let (bubble_token, bubble_text_token) = if state.generation.is_2024() {
                    (
                        state.generation.value_indicator_token(),
                        SemanticToken::InverseOnSurface,
                    )
                } else {
                    (
                        state.generation.value_indicator_token(),
                        SemanticToken::OnPrimary,
                    )
                };
                let bubble_token = value_indicator_token_opt.unwrap_or(bubble_token);
                let clamped_fraction = clamped_bubble_center_fraction(
                    display_fraction(bubble_fraction, rtl),
                    inset.content_length(nominal_length),
                    width,
                );
                let bubble_bottom_dp = SLIDER_VALUE_BUBBLE_BOTTOM_DP
                    + if vertical {
                        inset.start_dp
                    } else {
                        match resolved_padding.unwrap_or(UiRect::ZERO).bottom {
                            Val::Px(px) if px > 0.0 && px.is_finite() => px,
                            _ => 0.0,
                        }
                    };
                // `AlwaysVisible` seeds the indicator at its settled state; every
                // other policy starts hidden and is revealed by a drag.
                let initial_visible = state
                    .show_value_indicator
                    .shows(state.steps.is_some(), false);
                let initial_progress = f32::from(u8::from(initial_visible));
                // WP-27-1: themed bubble shape + stroke colour.
                let (bubble_stroke_token, bubble_radius) =
                    theme_methods::themed_bubble(&theme_data, state.value_indicator_shape);
                let bubble = commands
                    .spawn((
                        Md3SliderValueBubble {
                            slider: entity,
                            visible: initial_visible,
                            progress: initial_progress,
                            from_progress: initial_progress,
                            target_progress: initial_progress,
                            elapsed: 0.0,
                            hold_remaining: None,
                            upper: bubble_upper,
                        },
                        // Flutter scales the indicator in (`slider.dart:2064`):
                        // the node scales by the eased progress while the label
                        // keeps its 14 dp font.
                        UiTransform {
                            scale: Vec2::splat(initial_progress),
                            ..UiTransform::default()
                        },
                        Node {
                            position_type: PositionType::Absolute,
                            left: slider_percent(inset.position(clamped_fraction)),
                            bottom: Val::Px(bubble_bottom_dp),
                            width: Val::Px(width),
                            height: Val::Px(SLIDER_VALUE_BUBBLE_HEIGHT_DP),
                            margin: UiRect {
                                left: Val::Px(-width / 2.0),
                                ..UiRect::ZERO
                            },
                            padding: UiRect::horizontal(Val::Px(SLIDER_VALUE_BUBBLE_PADDING_DP)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: theme_methods::bubble_border(bubble_stroke_token),
                            border_radius: bubble_radius,
                            display: if initial_visible {
                                Display::Flex
                            } else {
                                Display::None
                            },
                            ..Node::default()
                        },
                        BackgroundColor(scheme.color(bubble_token)),
                        ThemeBackgroundColor::new(bubble_token),
                        Pickable::IGNORE,
                        ChildOf(entity),
                    ))
                    .id();
                theme_methods::stamp_bubble_stroke(commands, bubble, &scheme, bubble_stroke_token);
                commands.spawn((
                    Md3SliderValueBubbleText,
                    Text::new(label),
                    TextFont {
                        font_size: FontSize::Px(bubble_font),
                        ..TextFont::default()
                    },
                    TextColor(scheme.color(bubble_text_token)),
                    ThemeTextColor::new(bubble_text_token),
                    Pickable::IGNORE,
                    ChildOf(bubble),
                ));
            }
        }

        entity
    }
}

/// Spawns a slider and returns its entity.
#[must_use]
pub fn md_slider(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    min: f32,
    max: f32,
    value: f32,
) -> Entity {
    Md3Slider::new()
        .bounds(min, max)
        .value(value)
        .spawn(commands, parent, theme)
}
