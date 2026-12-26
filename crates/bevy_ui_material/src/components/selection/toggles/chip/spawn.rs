//! Chip spawning: root tap target, paint surface, and content subtree.

use super::super::common::{
    CHECK_GLYPH, CLOSE_GLYPH, disabled_container_color, disabled_content_color,
};
use super::super::transition::{Md3SelectionTransition, Md3SelectionTransitionKind};
use super::tokens::{
    chip_label_padding_dp, chip_paint_color, chip_paint_token, chip_show_checkmark,
    chip_visual_tokens, resolve_chip_background,
};
use super::{
    CHIP_AVATAR_DP, CHIP_ICON_DP, ChipLeading, Md3Chip, Md3ChipAvatar, Md3ChipBorderOverlay,
    Md3ChipCheckmark, Md3ChipDelete, Md3ChipKind, Md3ChipLabel, Md3ChipLeadingSlot, Md3ChipPaint,
    Md3ChipSlotIcon, Md3ChipThemeOverrides, on_chip_activated, on_chip_delete_activated,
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
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use crate::foundations::theme_geometry_sync::{Md3ThemeGeometryBinding, Md3ThemeGeometryHints};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, Display, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::{UiTextLimits, UiTextOverflow};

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
        let background_token = chip_paint_token(tokens.background);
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
        let checkmark_token = if !state.disabled
            && let Some(token) =
                resolve_state_property(None, theme_data.checkmark_color.as_ref(), spawn_interaction)
        {
            *token
        } else {
            tokens.checkmark
        };
        let leading_icon = state.leading.icon_name().map(ToOwned::to_owned);
        let trailing_remove = state.trailing_remove;
        // `RawChip` gives the checkmark priority over the avatar and the
        // leading icon; the delete icon is independent of the selection.
        let avatar_host = match &state.leading {
            ChipLeading::Entity(host) => Some(*host),
            _ => None,
        };
        let show_avatar = (state.leading.is_avatar() || avatar_host.is_some()) && !show_checkmark;
        let show_leading_icon = leading_icon.is_some() && !show_checkmark && !show_avatar;
        // `chip_defaults_m3.g.dart:49-50`: enabled leading icons use
        // `primary`; delete icons follow the selected content role.
        let icon_token = SemanticToken::Primary;

        // Disabled chip defaults: container and outline use `onSurface` at
        // 12 %, label and trailing icon `onSurface` at 38 %
        // (`chip_defaults_m3.g.dart:42-47`, `filter_chip_defaults_m3.g.dart:44-52`).
        let background_color = chip_paint_color(tokens.background, &scheme);
        let border_color = chip_paint_color(tokens.border, &scheme);
        let (content_color, checkmark_color) = if disabled {
            (
                disabled_content_color(&scheme),
                disabled_content_color(&scheme),
            )
        } else {
            (
                scheme.color(content_token),
                self.checkmark_color
                    .unwrap_or_else(|| scheme.color(checkmark_token)),
            )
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
        let root_height_dp = tap_footprint.max(32.0);
        let label_padding = self
            .label_padding_dp
            .unwrap_or_else(|| chip_label_padding_dp(theme.effective_text_scale()));
        // B02/WP-5 (re-audit P1): Flutter insets the label by `padding`
        // (all 8, `chip.dart:2543`) plus `labelPadding` (horizontal 8 → 4
        // with text scale, `chip.dart:2554-2562`), so the label starts
        // 16 dp from the outer edge at scale 1 (`chip.dart:2084` label
        // offset = padding + labelPadding) and a chip is label + 32 dp
        // wide. A visible leading slot (avatar, leading icon, checkmark)
        // starts at the 8 dp padding instead, with `labelPadding` as the
        // slot-to-label gap via `column_gap` below. Node padding sits
        // inside the 1 dp border, so each Flutter inset loses 1 dp here.
        // Padding is a spawn-time snapshot: a slot that only appears on a
        // later selection inherits the no-slot inset (pre-existing
        // compromise, repaint never rewrites paint padding).
        let slot_visible_at_spawn = show_avatar || show_leading_icon || show_checkmark;
        let (pad_left, pad_right) = self.padding_dp.map_or_else(
            || {
                let (left, right) = if slot_visible_at_spawn {
                    (7.0, 7.0 + label_padding)
                } else {
                    (7.0 + label_padding, 7.0 + label_padding)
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
                Md3SelectionTransition::settled(
                    Md3SelectionTransitionKind::Chip,
                    f32::from(u8::from(selected)),
                ),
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
                },
                Md3StateLayerFade::default(),
                // Stacked M3 highlights (Flutter paints hover under
                // pressed on a hovered press, `ink_well.dart:1352-1372`,
                // re-audit A02) at the default fade alphas.
                Md3StackedHighlights::default(),
            ))
            .id();
        if let Some(cursor) = mouse_cursor {
            commands
                .entity(entity)
                .insert(Md3MouseCursor::from_property(cursor));
        }
        // WP-29-1/B18: chips follow the effective theme's density and
        // tap-target policy at runtime (`chip.dart:1488-1499`), with the
        // 32 dp visual height fixed and the footprint controlling the
        // rest (the explicit root height must be rewritten alongside the
        // minimum).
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
                fixed_min_height_dp: Some(32.0),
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
            commands
                .entity(entity)
                .insert(Md3BaseElevation::new(resting_elevation).with_pressed_level(pressed));
        }

        // The 32 dp painted surface centred in the tap target: background,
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
                    // 32 dp painted height (`_kChipHeight`, `chip.dart:36`):
                    // the Flutter vertical padding (8 top/bottom,
                    // `chip.dart:2543`) is accounted by this floor plus
                    // centering; a taller scaled label grows the node past
                    // the minimum through its content (`chip.dart:1837-1841`).
                    min_height: Val::Px(32.0),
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
                    justify_content: JustifyContent::Center,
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
                // inset, but it never paints: the foreground overlay is
                // the only border painter, so the ring's anti-aliased
                // edge blends exactly once (as it did when the paint
                // node carried the border alone).
                BorderColor::all(Color::NONE),
                // The shadow paints on this surface, not on the taller
                // square tap-target root, so it follows the chip corners.
                ThemeElevation::new(resting_elevation),
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();
        commands.entity(entity).insert(Md3RipplePaintTarget(paint));
        // WP-20-1/F03: carry the resolved properties so repaints keep
        // the widget > theme order (see `Md3ChipThemeOverrides`).
        if self.background_color.is_some()
            || theme_data.background_color.is_some()
            || theme_data.checkmark_color.is_some()
            || theme_data.selected_color.is_some()
            || theme_data.disabled_color.is_some()
        {
            commands.entity(entity).insert(Md3ChipThemeOverrides {
                widget_background: self.background_color,
                theme_background: theme_data.background_color,
                theme_checkmark: theme_data.checkmark_color,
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
            // The border token lands only on the foreground overlay
            // spawned last below (`Md3ChipBorderOverlay`); the paint
            // node's border colour stays transparent so the ring
            // blends exactly once.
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

        let chip_checkmark = commands
            .spawn((
                Md3ButtonIcon {
                    icon: Md3IconId::Check,
                },
                Md3ChipCheckmark {
                    base_alpha: checkmark_color.alpha(),
                },
                Text::new(if show_checkmark { CHECK_GLYPH } else { "" }),
                TextFont {
                    font_size: FontSize::Px(CHIP_ICON_DP),
                    ..TextFont::default()
                },
                TextColor(checkmark_color),
                TextLayout::justify(bevy::text::Justify::Center),
                Node {
                    display: if show_checkmark {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                // Flutter scales the checkmark in with the reveal
                // (`chip.dart:1067-1070`); the glyph keeps its 18 dp font and
                // the transition system drives this transform instead.
                UiTransform {
                    scale: Vec2::splat(f32::from(u8::from(show_checkmark))),
                    ..UiTransform::default()
                },
                Pickable::IGNORE,
                ChildOf(paint),
            ))
            .id();
        if !disabled {
            commands
                .entity(chip_checkmark)
                .insert(ThemeTextColor::new(checkmark_token));
        }

        if show_avatar {
            // `RawChip` clips a 24 dp avatar into the leading slot.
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
                        width: Val::Px(CHIP_AVATAR_DP),
                        height: Val::Px(CHIP_AVATAR_DP),
                        border_radius: BorderRadius::all(Val::Px(CHIP_AVATAR_DP / 2.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        overflow: if avatar_host.is_some() {
                            bevy::ui::Overflow::clip()
                        } else {
                            bevy::ui::Overflow::visible()
                        },
                        ..Node::default()
                    },
                    BackgroundColor(avatar_background),
                    Pickable::IGNORE,
                    ChildOf(paint),
                ))
                .id();
            if !disabled {
                commands
                    .entity(avatar_entity)
                    .insert(ThemeBackgroundColor::new(
                        SemanticToken::SurfaceContainerHighest,
                    ));
            }
            if let Some(host) = avatar_host {
                // Host-provided avatar widget clipped into the 24 dp slot;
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
        }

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

        // WP-20-1/F03: an explicit widget/theme label style replaces
        // the flat 14 dp label size (scaled by the theme text scale).
        let label_style_token: Option<TypeScaleToken> = self.label_style.or(theme_data.label_style);
        let label_font_size = label_style_token.map_or_else(
            || theme.scaled_sp(14.0),
            |token| token.style().size_sp * theme.effective_text_scale(),
        );
        let chip_label = commands
            .spawn((
                Md3ChipLabel,
                Text::new(label.clone()),
                TextFont {
                    font_size: FontSize::Px(label_font_size),
                    ..TextFont::default()
                },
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
        if let Some(token) = label_style_token {
            commands
                .entity(chip_label)
                .insert(ThemeTypography::new(token));
        }

        if trailing_remove {
            // `RawChip` paints an 18 dp `Icons.cancel` affordance that reports
            // through `onDeleted` without toggling the chip itself. Its hit
            // rect spans the full 32 dp chip height by icon-plus-padding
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
                    },
                    Md3StateLayerFade::default(),
                    Md3StackedHighlights::default(),
                    Node {
                        width: Val::Px(CHIP_ICON_DP + 6.0),
                        height: Val::Px(32.0),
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
