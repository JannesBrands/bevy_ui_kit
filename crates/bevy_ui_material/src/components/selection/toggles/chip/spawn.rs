//! Chip spawning: root tap target, paint surface, and content subtree.

use super::super::common::{CLOSE_GLYPH, disabled_container_color, disabled_content_color};
use super::super::transition::{Md3SelectionTransition, Md3SelectionTransitionKind};
use super::tokens::{
    ChipPaint, chip_background_color, chip_background_token, chip_checkmark_slot_capable,
    chip_fallback_checkmark_color, chip_label_padding_dp, chip_paint_color, chip_paint_token,
    chip_painted_height_dp, chip_show_checkmark, chip_visual_tokens, resolve_chip_background,
};
use super::transition::{
    chip_check_backdrop, chip_checkmark_placements, chip_checkmark_stroke_dp, chip_scrim_color,
    chip_stroke_color,
};
use super::{
    CHIP_ICON_DP, ChipLeading, Md3Chip, Md3ChipAvatar, Md3ChipBorderOverlay, Md3ChipCheckParts,
    Md3ChipCheckPlate, Md3ChipCheckScrim, Md3ChipCheckStroke, Md3ChipCheckStrokeKind,
    Md3ChipCheckmark, Md3ChipDelete, Md3ChipKind, Md3ChipLabel, Md3ChipLeadingSlot, Md3ChipPaint,
    Md3ChipSelectionAnimation, Md3ChipSlotIcon, Md3ChipThemeOverrides, on_chip_activated,
    on_chip_delete_activated,
};
use crate::components::containment::shape_to_border_radius;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::Md3ButtonIcon;
use crate::core::assets::{Md3IconId, material_symbol_glyph};
use crate::core::interaction::{
    Md3InteractionState, Md3MouseCursor, Md3TouchGestureState, track_md3_pointer_move,
    track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::{Md3RipplePaintTarget, Md3RipplePhase, Md3RippleState};
use crate::effects::state_layer::{Md3BaseElevation, Md3StateLayerFade};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation, ThemeShadowColor};
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use crate::foundations::theme_geometry_sync::{Md3ThemeGeometryBinding, Md3ThemeGeometryHints};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::{Rot2, Vec2};
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, LineHeight, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Display, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::{TapSlopGuard, TapSlopTracker, UiTextLimits, UiTextOverflow};

impl Md3Chip {
    /// Spawns the chip as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let state = self.state();
        let scheme = theme.color_scheme();

        // WP-20-1/F03 + WP-24-5: widget > builder theme >
        // `Md3Theme.chip_theme` > framework row, resolved once at
        // spawn and carried on the root for repaints; disabled chips
        // keep the M3 disabled tint.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.chip_theme.as_ref());
        let spawn_interaction = Md3InteractionState {
            disabled: state.disabled,
            selected: state.selected,
            ..Md3InteractionState::new()
        };
        let mut tokens =
            chip_visual_tokens(state.kind, state.elevated, state.selected, state.disabled);
        tokens.background = resolve_chip_background(
            tokens.background,
            self.background_color.as_ref(),
            theme_data.background_color.as_ref(),
            theme_data.selected_color,
            theme_data.disabled_color,
            spawn_interaction,
        );
        let background_token = chip_background_token(tokens.background, state.disabled);
        let border_token = chip_paint_token(tokens.border);

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(state.label.clone());
        if state.selected {
            a11y = a11y.with_selected();
        }
        if state.disabled {
            a11y = a11y.with_disabled();
        }
        // WP-5/Z-12: chips publish `selected` only (Flutter `RawChip`
        // semantics, `chip.dart:1503-1515`); never `toggled`/`checked`.
        let is_toggling = state.kind.is_toggling();
        let selected = state.selected;
        let disabled = state.disabled;
        let mouse_cursor = state.mouse_cursor;
        let elevated = state.elevated;
        let chip_kind = state.kind;
        let label = state.label.clone();
        let content_token = tokens.content;
        let show_checkmark = chip_show_checkmark(
            state.kind,
            state.leading.is_checkmark(),
            selected,
            state.show_checkmark,
        );
        let theme_checkmark_token = (!state.disabled)
            .then(|| {
                resolve_state_property(None, theme_data.checkmark_color.as_ref(), spawn_interaction)
            })
            .flatten()
            .copied();
        let checkmark_token = theme_checkmark_token.unwrap_or(tokens.checkmark);
        let leading_icon = state.leading.icon_name().map(ToOwned::to_owned);
        let trailing_remove = state.trailing_remove;
        // `RawChip` gives the checkmark priority over the avatar and the
        // leading icon; the delete icon is independent of the selection.
        let avatar_host = match &state.leading {
            ChipLeading::Entity(host) => Some(*host),
            _ => None,
        };
        // An avatar stays mounted when selected: Flutter paints the
        // checkmark path over it with the selection scrim
        // (`chip.dart:2209-2228`), so the avatar box is spawned in both
        // selection states and the stroke plate layers over it.
        let show_avatar = state.leading.is_avatar() || avatar_host.is_some();
        let over_avatar = show_avatar;
        let show_leading_icon = leading_icon.is_some() && !show_checkmark && !show_avatar;
        // Chips whose leading slot is the checkmark slot in both selection
        // states keep the slot inset from spawn and animate the checkmark
        // node width (see `chip_checkmark_slot_capable`); avatar/icon
        // slots keep the spawn snapshot.
        let chip_animation = Md3ChipSelectionAnimation::settled(
            selected,
            selected || matches!(state.leading, ChipLeading::Avatar | ChipLeading::Entity(_)),
            state.effective_select_duration_secs(),
        );
        let slot_capable = !show_avatar
            && !show_leading_icon
            && chip_checkmark_slot_capable(
                state.kind,
                state.leading.is_checkmark(),
                matches!(state.leading, ChipLeading::None | ChipLeading::Checkmark),
                state.show_checkmark,
            );
        // `chip_defaults_m3.g.dart:49-50`: enabled leading icons use
        // `primary`; delete icons follow the selected content role.
        let icon_token = SemanticToken::Primary;

        // Disabled chip defaults: container and outline use `onSurface` at
        // 12 %, label and trailing icon `onSurface` at 38 %
        // (`chip_defaults_m3.g.dart:42-47`, `filter_chip_defaults_m3.g.dart:44-52`).
        let background_color = chip_background_color(tokens.background, &scheme, state.disabled);
        let border_color = chip_paint_color(tokens.border, &scheme);
        let (content_color, checkmark_color) = if disabled {
            (
                disabled_content_color(&scheme),
                disabled_content_color(&scheme),
            )
        } else if let Some(widget_color) = self.checkmark_color {
            (scheme.color(content_token), widget_color)
        } else if theme_checkmark_token.is_some() {
            (scheme.color(content_token), scheme.color(checkmark_token))
        } else if matches!(chip_kind, Md3ChipKind::Assist | Md3ChipKind::Plain) {
            // Those kinds' framework defaults carry no checkmark colour
            // (`action_chip_defaults_m3.g.dart:53`,
            // `chip_defaults_m3.g.dart:38`): `_paintCheck` falls back by
            // brightness and avatar presence (`chip.dart:2161-2168`).
            (
                scheme.color(content_token),
                chip_fallback_checkmark_color(scheme.is_dark, over_avatar),
            )
        } else {
            (scheme.color(content_token), scheme.color(checkmark_token))
        };
        // The colour under the checkmark at spawn: the avatar fill over
        // an avatar, else the painted chip background (the surface
        // canvas where the row is transparent).
        let checkmark_backdrop = if over_avatar {
            if disabled {
                disabled_container_color(&scheme)
            } else {
                scheme.color(SemanticToken::SurfaceContainerHighest)
            }
        } else {
            background_color
        };
        let delete_token = if selected {
            SemanticToken::OnSecondaryContainer
        } else {
            SemanticToken::OnSurfaceVariant
        };

        // Tap target (`chip.dart:1491-1502`): the padded target is a
        // 48x48 layout box (40 dp at compact density) centring the visual
        // 32 dp chip; shrink-wrap drops the padding entirely.
        let tap_footprint = crate::components::actions::buttons::tap_footprint_dp(
            theme,
            crate::components::actions::buttons::resolve_tap_target_size(
                theme,
                self.tap_target_size,
            ),
        );
        let root_height_dp = tap_footprint;
        let label_padding = self
            .label_padding_dp
            .unwrap_or_else(|| chip_label_padding_dp(theme.effective_text_scale()));
        // The label style defaults to `labelLarge` (`chip.dart:1367,2506`:
        // theme label style merged with the widget's, framework default
        // `labelLarge`); an explicit widget/theme token replaces it.
        let label_style_token: Option<TypeScaleToken> = self.label_style.or(theme_data.label_style);
        let effective_label_token = label_style_token.unwrap_or(TypeScaleToken::LabelLarge);
        let label_type_style = effective_label_token.style();
        let label_height_dp = label_type_style.line_height_sp * theme.effective_text_scale();
        let padding_vertical_dp = self.padding_dp.map_or(16.0, |padding| 2.0 * padding);
        // Painted height: Flutter's `_RenderChip` height plus the ink
        // decoration's 1 dp frame (`chip.dart:1837-1841,1946-1975,1432`);
        // see `chip_painted_height_dp`. The padded tap target floors only
        // the layout box (`chip.dart:1490-1498`), so the root height is
        // the tap footprint floored at the painted height (shrink-wrap
        // chips lay out at exactly the painted height).
        let painted_height_dp =
            chip_painted_height_dp(label_height_dp, padding_vertical_dp, theme.visual_density);
        // Checkmark slot width: Flutter lays the avatar/checkmark box out
        // at `contentSize` (`chip.dart:1880-1888,1950-1953`).
        let checkmark_slot_dp = (32.0 - padding_vertical_dp).max(label_height_dp).max(0.0);
        let root_height_dp = root_height_dp.max(painted_height_dp);
        // B02/WP-5 (re-audit P1): Flutter insets the label by `padding`
        // (all 8, `chip.dart:2543`) plus `labelPadding` (horizontal 8 → 4
        // with text scale, `chip.dart:2554-2562`), so the label text
        // starts 17 dp from the painted edge at scale 1 (the ink
        // decoration's 1 dp frame around the 16 dp `chip.dart:2084`
        // label offset) and a chip is label + 34 dp wide. A visible
        // leading slot (avatar, leading icon, checkmark) starts at the
        // 8 dp padding instead, with `labelPadding` as the slot-to-label
        // gap via `column_gap` below.
        // Padding is a spawn-time snapshot for avatar/icon slots. A
        // checkmark slot (`slot_capable`) instead keeps the slot inset
        // from spawn: its node width animates with the selection (0 when
        // dismissed), so the label inset it adds through the column gap
        // matches Flutter's drawer in both states.
        let slot_visible_at_spawn =
            show_avatar || show_leading_icon || show_checkmark || slot_capable;
        let (pad_left, pad_right) = self.padding_dp.map_or_else(
            || {
                // Node padding sits inside the 1 dp border, while
                // Flutter's insets count from the ink decoration's
                // outer edge (1 dp frame + 8 dp padding + label
                // padding), so each side nets 8 dp of Node padding
                // where Flutter insets a plain 8.
                let (left, right) = if slot_visible_at_spawn {
                    (8.0, 8.0 + label_padding)
                } else {
                    (8.0 + label_padding, 8.0 + label_padding)
                };
                if theme.direction.is_rtl() {
                    (right, left)
                } else {
                    (left, right)
                }
            },
            |padding| (padding, padding),
        );
        // M3 `FilterChip.elevated` rests at 1 dp (`chip_defaults_m3.g.dart`
        // elevated variant). Disabled chips collapse to level 0.
        // WP-20-1/F03: an explicit widget/theme elevation wins over the
        // elevated-derived resting level.
        let resting_elevation = self.elevation.or(theme_data.elevation).unwrap_or({
            if elevated && !disabled {
                ElevationLevel::Level1
            } else {
                ElevationLevel::Level0
            }
        });
        // WP-20-1/F03: an explicit widget/theme shape replaces the
        // 8 dp chip radius on the paint node and the ripple mask.
        let effective_shape = self.shape.or(theme_data.shape);
        let paint_border_radius = effective_shape.map_or_else(
            || BorderRadius::all(Val::Px(8.0)),
            |shape| shape_to_border_radius(shape.resolve(theme.direction)),
        );
        let ripple_radii = effective_shape.map_or_else(
            || bevy::math::Vec4::splat(8.0),
            |shape| {
                let radii = shape.clamped_to(32.0).radii();
                bevy::math::Vec4::new(radii[0], radii[1], radii[2], radii[3])
            },
        );

        let entity = commands
            .spawn((
                state,
                UiWidgetButton,
                PickingInteraction::default(),
                Md3TouchGestureState::default(),
                TapSlopGuard,
                TapSlopTracker::default(),
                Md3SelectionTransition::settled(
                    Md3SelectionTransitionKind::Chip,
                    f32::from(u8::from(selected)),
                ),
                chip_animation,
                Md3InteractionState {
                    disabled,
                    selected,
                    ..Md3InteractionState::new()
                },
                a11y,
                ChildOf(parent),
                Node {
                    height: Val::Px(root_height_dp),
                    min_height: Val::Px(root_height_dp),
                    min_width: Val::Px(tap_footprint),
                    max_width: Val::Percent(100.0),
                    // Issue #11: in a narrower-than-label parent the chip
                    // shrinks (down to the tap-target floor) so the label
                    // can truncate instead of overflowing the parent.
                    flex_shrink: 1.0,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                Md3RippleState {
                    base_token: if disabled {
                        SemanticToken::OnSurface
                    } else {
                        background_token.unwrap_or(SemanticToken::Surface)
                    },
                    base_alpha: 0.0,
                    state_layer_token: if disabled {
                        SemanticToken::OnSurface
                    } else {
                        content_token
                    },
                    state_alpha: 0.0,
                    ripple_origin: Vec2::splat(0.5),
                    ripple_progress: 1.0,
                    phase: Md3RipplePhase::Idle,
                    press_elapsed_secs: 0.0,
                    fade_elapsed_secs: 0.0,
                    fade_start_progress: 1.0,
                    confirmed: false,
                    cancelled: false,
                    corner_radii_px: ripple_radii,
                    press_point: None,
                },
                Md3StateLayerFade::default(),
                // Plain `InkWell` highlights: `RawChip`'s `InkWell` sets
                // no `overlayColor` (`chip.dart:1411-1428`), so hover,
                // focus, pressed, and splash resolve from the theme ink
                // colours (black 4 %, grey highlight/splash at 40 %,
                // `theme_data.dart:467-468,500-502`) through
                // `ink_well.dart:1033-1040,1093-1096` — not the M3 `on*`
                // state-layer tokens button styles use. Hover still
                // stacks under pressed on a hovered press
                // (`ink_well.dart:1352-1372`).
                Md3StackedHighlights::plain(),
            ))
            .id();
        if let Some(cursor) = mouse_cursor {
            commands
                .entity(entity)
                .insert(Md3MouseCursor::from_property(cursor));
        }
        // WP-29-1/B18: chips follow the effective theme's density and
        // tap-target policy at runtime (`chip.dart:1488-1499`): the
        // painted height resolved at spawn above floors the root, and
        // the tap footprint controls the rest (the explicit root height
        // must be rewritten alongside the minimum).
        let resolved_tap = crate::components::actions::buttons::tap_target_material(
            crate::components::actions::buttons::resolve_tap_target_size(
                theme,
                self.tap_target_size,
            ),
        );
        let mut geometry_binding = Md3ThemeGeometryBinding::new(0.0, 32.0, [0.0; 4])
            .with_applied_geometry(theme.visual_density.sanitised(), resolved_tap)
            .adopting_baseline_on_first_sync();
        geometry_binding.tap_target_size = self
            .tap_target_size
            .map(crate::components::actions::buttons::tap_target_material);
        commands.entity(entity).insert((
            geometry_binding,
            Md3ThemeGeometryHints {
                fixed_min_height_dp: Some(painted_height_dp),
                write_explicit_height: true,
                ..Md3ThemeGeometryHints::default()
            },
        ));
        // Elevated chips keep their 1 dp press elevation
        // (`pressElevation`, `filter_chip.dart:329`); flat chips rise to
        // 1 dp while pressed. Input/plain chips have no default press
        // elevation, but an explicit theme `pressElevation` applies to
        // every enabled chip (Flutter `RawChip` reads it for all kinds).
        if !disabled
            && (theme_data.press_elevation.is_some()
                || !matches!(chip_kind, Md3ChipKind::Input | Md3ChipKind::Plain))
        {
            let pressed = theme_data.press_elevation.unwrap_or(ElevationLevel::Level1);
            commands.entity(entity).insert(
                Md3BaseElevation::new(resting_elevation)
                    .with_pressed_level(pressed)
                    // The chip `Material` animates elevation over
                    // `pressedAnimationDuration` (75 ms, `chip.dart:999,1408`),
                    // not the shared 200 ms theme-change duration.
                    .with_transition_secs(0.075),
            );
        }

        // The painted surface centred in the tap target: background,
        // border, padding, and every content child live here (the
        // segmented-button pattern), while interaction/ripple stay on the
        // root and paint through `Md3RipplePaintTarget`. A foreground
        // overlay child spawned last repaints the same 1 dp border over
        // the ink (`Md3ChipBorderOverlay`): Flutter's chip `Material`
        // paints its shape border over the ink (`borderOnForeground`
        // defaults to true). The paint node's own border stays in place
        // (layout, fill inset, and the under-ink ring all keep the
        // pre-overlay geometry); the overlay only expands over it.
        let paint = commands
            .spawn((
                Md3ChipPaint,
                Node {
                    // RTL mirrors the chip slots (`chip.dart:2016-2045`):
                    // the leading slot moves to the right edge and the
                    // delete affordance to the left.
                    flex_direction: if theme.direction.is_rtl() {
                        bevy::prelude::FlexDirection::RowReverse
                    } else {
                        bevy::prelude::FlexDirection::Row
                    },
                    // Painted height from Flutter's `_RenderChip` sizing
                    // (`chip.dart:1837-1841,1946-1975`): the 32 dp floor
                    // (`_kChipHeight`) under padding (8 top/bottom,
                    // `chip.dart:2543`) plus the label's line height,
                    // density-adjusted — see `chip_painted_height_dp`.
                    // Taller content (a scaled avatar) can still grow the
                    // node past this minimum.
                    min_height: Val::Px(painted_height_dp),
                    // B02: content insets are Flutter `padding` (8) plus
                    // `labelPadding` (horizontal 8 → 4 at text scale 2,
                    // `chip.dart:2554-2562`), minus the 1 dp border the
                    // Node padding sits inside of — see `pad_left` above.
                    padding: UiRect {
                        left: Val::Px(pad_left),
                        right: Val::Px(pad_right),
                        ..UiRect::ZERO
                    },
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: paint_border_radius,
                    // B02: `labelPadding` is the gap between every pair of
                    // visible slots (avatar/leading icon/checkmark →
                    // label → delete icon), `chip.dart:2084` label offset.
                    column_gap: Val::Px(label_padding),
                    // Content starts at the padding edge (Flutter lays
                    // the avatar box at `padding.left`, `chip.dart:2085-2088`);
                    // centring would shift the leading slot whenever
                    // the drawer width animates under a wider paint box.
                    justify_content: JustifyContent::FlexStart,
                    align_items: AlignItems::Center,
                    // Issue #11: the paint surface shrinks with the root
                    // so the label's ellipsis truncation can engage in a
                    // narrow parent.
                    flex_shrink: 1.0,
                    min_width: Val::Px(0.0),
                    max_width: Val::Percent(100.0),
                    ..Node::default()
                },
                BackgroundColor(background_color),
                // The paint border's width keeps the layout and the fill
                // inset. Where the frame border is transparent (selected
                // and elevated rows), the border ring itself paints the
                // container colour: Bevy fills only the padding box with
                // the background, so a transparent ring would show the
                // backdrop 1 dp inside the painted edge where Flutter
                // fills the whole shape under its border. Where the
                // frame draws a side, the paint border stays transparent
                // and the foreground overlay is the only border painter,
                // so the ring blends exactly once.
                BorderColor::all(if matches!(tokens.border, ChipPaint::Transparent) {
                    background_color
                } else {
                    Color::NONE
                }),
                // The shadow paints on this surface, not on the taller
                // square tap-target root, so it follows the chip corners.
                ThemeElevation::new(resting_elevation),
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();
        commands.entity(entity).insert(Md3RipplePaintTarget(paint));
        // Shadow colour: a flat chip's `shadowColor` defaults resolve to
        // transparent (`action_chip.dart:309-311`,
        // `filter_chip.dart:364-366`, `choice_chip.dart:331-333`), but
        // `RawChip` paints `selectedShadowColor` while selected
        // (`chip.dart:1406`), which no M3 defaults class overrides, so a
        // selected flat filter/choice chip casts the `Material` default
        // shadow while it press-elevates to 1 dp (`pressElevation`,
        // `filter_chip.dart:329`). Elevated variants cast at rest.
        // `InputChip` and plain `Chip` have no default press elevation
        // and never cast. Selection flips re-evaluate this in the
        // visuals sync (`apply_visuals`).
        let casts_shadow = (elevated
            && matches!(
                chip_kind,
                Md3ChipKind::Assist
                    | Md3ChipKind::Filter
                    | Md3ChipKind::Choice
                    | Md3ChipKind::Suggestion
            ))
            || (selected && matches!(chip_kind, Md3ChipKind::Filter | Md3ChipKind::Choice));
        if !casts_shadow {
            commands
                .entity(paint)
                .insert(ThemeShadowColor::new(Color::NONE));
        }
        // WP-20-1/F03: carry the resolved properties so repaints keep
        // the widget > theme order (see `Md3ChipThemeOverrides`).
        if self.background_color.is_some()
            || self.checkmark_color.is_some()
            || theme_data.background_color.is_some()
            || theme_data.checkmark_color.is_some()
            || theme_data.selected_color.is_some()
            || theme_data.disabled_color.is_some()
        {
            commands.entity(entity).insert(Md3ChipThemeOverrides {
                widget_background: self.background_color,
                theme_background: theme_data.background_color,
                theme_checkmark: theme_data.checkmark_color,
                widget_checkmark: self.checkmark_color,
                theme_selected_color: theme_data.selected_color,
                theme_disabled_color: theme_data.disabled_color,
            });
        }

        if !disabled {
            // WP-25-5/B25: the directional marker rides the enabled
            // branch like every other tabbable action root. Flutter's
            // chip `InkWell` is focusable while enabled
            // (`canRequestFocus: widget.isEnabled`, `chip.dart:1417`),
            // so an enabled chip is an arrow-navigation target; the
            // runtime `disabled` flip syncs the marker in
            // `apply_visuals` (`chip/mod.rs`).
            commands.entity(entity).insert((
                TabIndex(0),
                Md3FocusRing::new(),
                bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
            ));
            if let Some(token) = background_token {
                commands
                    .entity(paint)
                    .insert(ThemeBackgroundColor::new(token));
            }
            // A transparent frame border paints the container colour into
            // the paint ring (see the spawn bundle above), so it binds the
            // background role; a drawn side binds only on the foreground
            // overlay spawned last below (`Md3ChipBorderOverlay`).
            if matches!(tokens.border, ChipPaint::Transparent)
                && let Some(token) = background_token
            {
                commands.entity(paint).insert(ThemeBorderColor::new(token));
            }
        }
        // Long-press tracking, like every other action surface: the gesture
        // state must exist for the track observers to record into it.
        commands.entity(entity).observe(track_md3_pointer_press);
        commands.entity(entity).observe(track_md3_pointer_move);

        if selected {
            commands.entity(entity).insert(Md3Selected);
        }
        if disabled {
            commands
                .entity(entity)
                .insert((InteractionDisabled, Md3Disabled));
        }
        if is_toggling {
            commands.entity(entity).observe(on_chip_activated);
        }

        // The checkmark slot node only reserves layout width (the
        // stroke plate below paints the path). Over an avatar it never
        // mounts: the avatar box is the slot and the plate layers over
        // it (`chip.dart:2209-2228`). Slot-capable chips keep the node
        // mounted at width 0 while dismissed so the selection
        // transition can animate the drawer width through it (Flutter
        // `chip.dart:1876-1888`); other chips unmount it.
        let chip_checkmark = commands
            .spawn((
                Md3ChipCheckmark {
                    paint_color: checkmark_color,
                    backdrop: checkmark_backdrop,
                    over_avatar,
                    paint_pre_solved: disabled,
                    slot_width_dp: checkmark_slot_dp,
                    avatar_height_dp: checkmark_slot_dp,
                },
                Node {
                    display: if over_avatar {
                        Display::None
                    } else if show_checkmark || slot_capable {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    width: Val::Px(if show_checkmark && !over_avatar {
                        checkmark_slot_dp
                    } else {
                        0.0
                    }),
                    height: Val::Px(checkmark_slot_dp),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(paint),
            ))
            .id();
        let mut avatar_entity_id: Option<Entity> = None;

        let scrim_id = if show_avatar {
            // `RawChip` clips the avatar into the content-size leading slot.
            let avatar_background = if disabled {
                disabled_container_color(&scheme)
            } else {
                scheme.color(SemanticToken::SurfaceContainerHighest)
            };
            let avatar_color = if disabled {
                disabled_content_color(&scheme)
            } else {
                scheme.color(SemanticToken::OnSurfaceVariant)
            };
            let avatar_entity = commands
                .spawn((
                    Md3ChipSlotIcon,
                    Md3ChipLeadingSlot,
                    Md3ChipAvatar,
                    Node {
                        width: Val::Px(checkmark_slot_dp),
                        height: Val::Px(checkmark_slot_dp),
                        border_radius: BorderRadius::all(Val::Px(checkmark_slot_dp / 2.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        overflow: if avatar_host.is_some() {
                            bevy::ui::Overflow::clip()
                        } else {
                            bevy::ui::Overflow::visible()
                        },
                        ..Node::default()
                    },
                    // A host-provided avatar paints itself (Flutter
                    // paints no disc behind the avatar widget); the
                    // built-in person glyph needs the container fill.
                    BackgroundColor(if avatar_host.is_some() {
                        Color::NONE
                    } else {
                        avatar_background
                    }),
                    Pickable::IGNORE,
                    ChildOf(paint),
                ))
                .id();
            avatar_entity_id = Some(avatar_entity);
            if !disabled && avatar_host.is_none() {
                commands
                    .entity(avatar_entity)
                    .insert(ThemeBackgroundColor::new(
                        SemanticToken::SurfaceContainerHighest,
                    ));
            }
            if let Some(host) = avatar_host {
                // Host-provided avatar widget clipped into the content-size slot;
                // the selection transition animates the drawer width.
                commands.entity(avatar_entity).add_child(host);
            } else {
                let glyph = material_symbol_glyph(&Md3IconId::Person);
                let icon_entity = commands
                    .spawn((
                        Md3ChipSlotIcon,
                        Md3ChipLeadingSlot,
                        Md3ButtonIcon {
                            icon: Md3IconId::Person,
                        },
                        Text::new(glyph),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..TextFont::default()
                        },
                        TextColor(avatar_color),
                        TextLayout::justify(bevy::text::Justify::Center),
                        Pickable::IGNORE,
                        ChildOf(avatar_entity),
                    ))
                    .id();
                if !disabled {
                    commands
                        .entity(icon_entity)
                        .insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
                }
            }
            // The selection scrim over the avatar (`chip.dart:2211-2222`):
            // a circle node solved against the avatar fill, transparent
            // until the checkmark value rises.
            let scrim = commands
                .spawn((
                    Md3ChipCheckScrim,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(checkmark_slot_dp),
                        height: Val::Px(checkmark_slot_dp),
                        border_radius: BorderRadius::all(Val::Px(checkmark_slot_dp / 2.0)),
                        ..Node::default()
                    },
                    BackgroundColor(if show_checkmark {
                        chip_scrim_color(avatar_background, 1.0)
                    } else {
                        Color::NONE
                    }),
                    Pickable::IGNORE,
                    ChildOf(avatar_entity),
                ))
                .id();
            Some(scrim)
        } else {
            None
        };

        // The stroked checkmark path on its plate (the checkbox mark
        // construction): two rotated stroke rectangles inside the
        // avatar-height square, over the avatar when there is one and
        // inside the slot otherwise. `overflow` stays visible so the
        // path paints at its fixed slot offset while the drawer width
        // is still growing (Flutter `chip.dart:2188-2206`).
        let settled_t = f32::from(u8::from(show_checkmark));
        let spawn_mark = Md3ChipCheckmark {
            paint_color: checkmark_color,
            backdrop: checkmark_backdrop,
            over_avatar,
            paint_pre_solved: disabled,
            slot_width_dp: checkmark_slot_dp,
            avatar_height_dp: checkmark_slot_dp,
        };
        let stroke_colour = if show_checkmark {
            chip_stroke_color(
                checkmark_color,
                chip_check_backdrop(&spawn_mark, 1.0),
                false,
                1.0,
                disabled,
            )
        } else {
            Color::NONE
        };
        let placements = chip_checkmark_placements(checkmark_slot_dp, settled_t);
        let plate_parent = if over_avatar {
            avatar_entity_id.unwrap_or(chip_checkmark)
        } else {
            chip_checkmark
        };
        let plate = commands
            .spawn((
                Md3ChipCheckPlate,
                Node {
                    position_type: PositionType::Absolute,
                    // Over an avatar the plate sits at the avatar box's
                    // left edge (Flutter's box starts at the slot edge,
                    // `chip.dart:2087`), centred vertically in the
                    // taller kit avatar container.
                    left: Val::Px(0.0),
                    top: if over_avatar {
                        Val::Percent(50.0)
                    } else {
                        Val::Px(0.0)
                    },
                    width: Val::Px(checkmark_slot_dp),
                    height: Val::Px(checkmark_slot_dp),
                    margin: if over_avatar {
                        UiRect {
                            top: Val::Px(-checkmark_slot_dp / 2.0),
                            bottom: Val::Px(-checkmark_slot_dp / 2.0),
                            ..UiRect::ZERO
                        }
                    } else {
                        UiRect::ZERO
                    },
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(plate_parent),
            ))
            .id();
        let mut stroke_ids = [chip_checkmark, chip_checkmark];
        for (index, (kind, (left, top, width, angle))) in
            [Md3ChipCheckStrokeKind::Short, Md3ChipCheckStrokeKind::Long]
                .into_iter()
                .zip(placements)
                .enumerate()
        {
            let stroke = commands
                .spawn((
                    Md3ChipCheckStroke(kind),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(left),
                        top: Val::Px(top),
                        width: Val::Px(width),
                        height: Val::Px(chip_checkmark_stroke_dp(checkmark_slot_dp)),
                        ..Node::default()
                    },
                    UiTransform {
                        rotation: Rot2::radians(angle),
                        ..UiTransform::default()
                    },
                    BackgroundColor(stroke_colour),
                    Pickable::IGNORE,
                    ChildOf(plate),
                ))
                .id();
            stroke_ids[index] = stroke;
        }
        commands.entity(entity).insert(Md3ChipCheckParts {
            short: stroke_ids[0],
            long: stroke_ids[1],
            scrim: scrim_id,
            plate,
        });

        if show_leading_icon && let Some(name) = leading_icon.as_deref() {
            let icon = Md3IconId::Custom(name.to_owned());
            let glyph = material_symbol_glyph(&icon);
            let icon_color = if disabled {
                disabled_content_color(&scheme)
            } else {
                scheme.color(icon_token)
            };
            let slot = commands
                .spawn((
                    Md3ChipLeadingSlot,
                    Node {
                        width: Val::Px(CHIP_ICON_DP),
                        height: Val::Px(CHIP_ICON_DP),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(paint),
                ))
                .id();
            let icon_entity = commands
                .spawn((
                    Md3ChipSlotIcon,
                    Md3ChipLeadingSlot,
                    Md3ButtonIcon { icon },
                    Text::new(glyph),
                    TextFont {
                        font_size: FontSize::Px(CHIP_ICON_DP),
                        ..TextFont::default()
                    },
                    TextColor(icon_color),
                    TextLayout::justify(bevy::text::Justify::Center),
                    Pickable::IGNORE,
                    ChildOf(slot),
                ))
                .id();
            if !disabled {
                commands
                    .entity(icon_entity)
                    .insert(ThemeTextColor::new(icon_token));
            }
        }

        // The label carries the effective `labelLarge` style (weight 500,
        // 0.1 dp tracking, 20 dp line height at scale 1); the typography
        // binding below keeps it in step with theme typography edits.
        let label_font_size = label_type_style.size_sp * theme.effective_text_scale();
        let chip_label = commands
            .spawn((
                Md3ChipLabel,
                Text::new(label.clone()),
                TextFont {
                    font_size: FontSize::Px(label_font_size),
                    weight: label_type_style.font_weight(),
                    ..TextFont::default()
                },
                label_type_style.letter_spacing(theme.effective_text_scale()),
                LineHeight::RelativeToFont(label_type_style.line_height_ratio()),
                TextColor(content_color),
                // Chip labels never wrap (`chip.dart:1445-1451` maxLines 1,
                // softWrap false) and shrink to the available width; the
                // limits record ends an over-wide label in an ellipsis
                // inside the chip instead of painting past its edge
                // (issue #11).
                TextLayout::no_wrap(),
                UiTextLimits {
                    max_lines: Some(1),
                    overflow: UiTextOverflow::Ellipsis,
                },
                Node {
                    flex_shrink: 1.0,
                    min_width: Val::Px(0.0),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(paint),
            ))
            .id();
        if !disabled {
            commands
                .entity(chip_label)
                .insert(ThemeTextColor::new(content_token));
        }
        commands
            .entity(chip_label)
            .insert(ThemeTypography::new(effective_label_token));

        if trailing_remove {
            // `RawChip` paints an 18 dp `Icons.cancel` affordance that reports
            // through `onDeleted` without toggling the chip itself. Its hit
            // rect spans the full painted chip height by icon-plus-padding
            // width (`chip.dart:2025-2031`), with its own ripple.
            let delete_color = if disabled {
                disabled_content_color(&scheme)
            } else {
                self.delete_icon_color
                    .unwrap_or_else(|| scheme.color(delete_token))
            };
            let delete_label = self.delete_tooltip.clone().unwrap_or_else(|| {
                md3_builtin_label(&theme.locale, Md3BuiltInLabel::RemoveChip).replace("{}", &label)
            });
            let mut delete_a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(delete_label);
            if disabled {
                delete_a11y = delete_a11y.with_disabled();
            }
            let delete_radii = if theme.direction.is_rtl() {
                bevy::math::Vec4::new(8.0, 0.0, 0.0, 8.0)
            } else {
                bevy::math::Vec4::new(0.0, 8.0, 8.0, 0.0)
            };
            let delete = commands
                .spawn((
                    UiWidgetButton,
                    Md3ChipDelete,
                    PickingInteraction::default(),
                    delete_a11y,
                    Md3RippleState {
                        base_token: SemanticToken::Surface,
                        base_alpha: 0.0,
                        state_layer_token: delete_token,
                        state_alpha: 0.0,
                        ripple_origin: Vec2::splat(0.5),
                        ripple_progress: 1.0,
                        phase: Md3RipplePhase::Idle,
                        press_elapsed_secs: 0.0,
                        fade_elapsed_secs: 0.0,
                        fade_start_progress: 1.0,
                        confirmed: false,
                        cancelled: false,
                        corner_radii_px: delete_radii,
                        press_point: None,
                    },
                    Md3StateLayerFade::default(),
                    Md3StackedHighlights::plain(),
                    Node {
                        width: Val::Px(CHIP_ICON_DP + 6.0),
                        height: Val::Px(painted_height_dp),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    ChildOf(paint),
                ))
                .id();
            let glyph_entity = commands
                .spawn((
                    Md3ChipSlotIcon,
                    Md3ChipDelete,
                    Md3ButtonIcon {
                        icon: Md3IconId::Close,
                    },
                    Text::new(CLOSE_GLYPH),
                    TextFont {
                        font_size: FontSize::Px(CHIP_ICON_DP),
                        ..TextFont::default()
                    },
                    TextColor(delete_color),
                    TextLayout::justify(bevy::text::Justify::Center),
                    Pickable::IGNORE,
                    ChildOf(delete),
                ))
                .id();
            if disabled {
                commands
                    .entity(delete)
                    .insert((InteractionDisabled, Md3Disabled));
            } else {
                // The delete affordance is its own tab stop (Flutter's
                // `InputChip` delete icon is focusable): keyboard users tab
                // to it and activate with Enter/Space, pointer users click.
                // WP-25-5/B25: the enabled delete button carries the
                // directional marker like the chip root, and the runtime
                // sync in `apply_visuals` keeps it in step with its tab
                // stop (Flutter's delete `InkWell` defaults
                // `canRequestFocus: true`, `ink_well.dart:335`).
                commands
                    .entity(delete)
                    .insert((
                        TabIndex(0),
                        Md3FocusRing::new(),
                        bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
                        ThemeTextColor::new(delete_token),
                    ))
                    .observe(on_chip_delete_activated);
                if self.delete_icon_color.is_none() {
                    commands
                        .entity(glyph_entity)
                        .insert(ThemeTextColor::new(delete_token));
                }
            }
        }

        // Foreground border overlay (`Md3ChipBorderOverlay`): spawned
        // last so it stacks over the ripple material and the content,
        // exactly like Flutter's foreground border painter. Its
        // containing block is the paint node's padding box, so the
        // −1 dp offsets grow it back over the node's own 1 dp border
        // box: the ring lands pixel-identical to the paint border it
        // repaints, for bordered and borderless (transparent-side)
        // chips alike — the paint geometry below never changed.
        let border_overlay = commands
            .spawn((
                Md3ChipBorderOverlay,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-1.0),
                    top: Val::Px(-1.0),
                    right: Val::Px(-1.0),
                    bottom: Val::Px(-1.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: paint_border_radius,
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(border_color),
                Pickable::IGNORE,
                ChildOf(paint),
            ))
            .id();
        if !disabled && let Some(token) = border_token {
            commands
                .entity(border_overlay)
                .insert(ThemeBorderColor::new(token));
        }

        if let Some(tooltip) = &self.tooltip {
            crate::components::actions::buttons::attach_action_tooltip(
                commands, entity, tooltip, theme,
            );
        }

        entity
    }
}
