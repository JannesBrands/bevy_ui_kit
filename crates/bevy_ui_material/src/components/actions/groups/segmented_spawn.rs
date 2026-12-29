//! Segmented-button spawning and selection repaint: builds each segment's
//! surface, icon, label, and checkmark, and applies selection changes to
//! every segment of the group.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{
    AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, Color, JustifyContent, Node,
    Text, TextColor, UiRect, Val,
};
use bevy::text::{FontSize, Justify, LineBreak, TextFont, TextLayout};
use bevy::ui::InteractionDisabled;
use bevy::ui::PositionType;
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::numeric::non_negative_or;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::Md3IconId;
use crate::core::events::{
    Activate, Md3MultiSelectionChanged, Md3SegmentSelectionChanged, Md3SelectionChanged,
};
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::{Md3RipplePaintTarget, Md3RipplePhase, Md3RippleState};
use crate::effects::shape_morph::Md3ShapeMorphState;
use crate::effects::state_layer::{
    ACTION_PALETTE_TRANSITION_SECS, Md3ActionPaletteTransition, Md3BaseElevation, Md3StateLayerFade,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::shape::MorphShapeId;
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color,
};
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeIconColor, ThemeTextColor,
};
use crate::foundations::typography::ThemeTypography;

use crate::components::actions::buttons::{
    ActionColors, Md3EnableFeedback, md3_icon_glyph, on_action_keyboard_activated,
    on_action_long_press_feedback_requested, sync_disabled_markers,
};

use super::segmented::{
    Md3Segment, Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState,
    SEGMENTED_BUTTON_TOUCH_TARGET_DP, SegmentLayout, SegmentedButton, divider_padding_adjustment,
    resolved_segment_value, segment_slot_shown, segmented_content_padding_dp,
};
use super::segmented_group_spawn::Md3SegmentedGroupSnapshot;
use super::segmented_style::Md3SegmentedStyle;
use super::segmented_sync::SegmentedRepaintLayout;
use super::segmented_visuals::{
    paint_disabled_segment, restyle_segment_surface, segmented_label_justify,
    segmented_label_wrap_compensation,
};

/// Returns the glyph the single leading slot shows for a selection state:
/// the selected icon (checkmark by default) while selected, the segment
/// icon otherwise, and `None` when the slot stays empty
/// (`segmented_button.dart:562-566,584-607`).
pub(super) fn segment_leading_icon(
    segment_icon: Option<&Md3IconId>,
    selected_icon: Option<&Md3IconId>,
    show_checkmark: bool,
    selected: bool,
) -> Option<Md3IconId> {
    if selected && show_checkmark {
        Some(selected_icon.cloned().unwrap_or(Md3IconId::Check))
    } else {
        segment_icon.cloned()
    }
}

/// Spawns one segmented button item with its 40 dp decorative surface.
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "`selected`, `group_disabled`, and `show_checkmark` are independent per-segment spawn options mirrored from `Md3Segment`"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
pub(super) fn spawn_segment(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    index: usize,
    len: usize,
    width_dp: f32,
    segment: &Md3Segment,
    selected: bool,
    group_disabled: bool,
    show_checkmark: bool,
    selected_icon: Option<&Md3IconId>,
    layout: SegmentLayout,
) -> Entity {
    let disabled = group_disabled || segment.disabled;
    let scheme = theme.color_scheme();
    let disabled_content = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
    let disabled_container = disabled_color(&scheme, DISABLED_CONTAINER_OPACITY);
    let first = index == 0;
    let last = index + 1 == len;
    // Inner-surface radii (see `SEGMENTED_SEGMENT_RADIUS_DP`): outer
    // corners only, so the wash rounds with the pill ends and stays
    // square at the dividers. Vertical groups round the top corners of
    // the first segment and the bottom corners of the last.
    let radius = layout.visual_height_dp.mul_add(0.5, -1.0);
    let radii = if len <= 1 {
        [radius; 4]
    } else if layout.vertical {
        if first {
            [radius, radius, 0.0, 0.0]
        } else if last {
            [0.0, 0.0, radius, radius]
        } else {
            [0.0; 4]
        }
    } else if layout.rtl {
        // RTL mirrors the pill: the first segment sits at the right end.
        if first {
            [0.0, radius, radius, 0.0]
        } else if last {
            [radius, 0.0, 0.0, radius]
        } else {
            [0.0; 4]
        }
    } else if first {
        [radius, 0.0, 0.0, radius]
    } else if last {
        [0.0, radius, radius, 0.0]
    } else {
        [0.0; 4]
    };

    let mut interaction = Md3InteractionState::new();
    interaction.disabled = disabled;
    interaction.selected = selected;

    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button);
    if layout.mutually_exclusive {
        a11y = a11y.with_mutually_exclusive();
    }
    if let Some(label) = &segment.label {
        a11y = a11y.with_label(label.clone());
    } else if let Some(tooltip) = &segment.tooltip {
        a11y = a11y.with_label(tooltip.clone());
    } else if let Some(icon) = &segment.icon {
        a11y = a11y.with_label(icon.name());
    }
    if selected {
        a11y = a11y.with_selected();
    }
    // Flutter segments are `selected` + `inMutuallyExclusiveGroup`, with no
    // checked/toggled state (`segmented_button.dart:631-637`); the
    // mutually-exclusive flag lands with WP-8.
    if disabled {
        a11y = a11y.with_disabled();
    }

    // Expanded segments share the parent's tight main-axis size equally
    // (`_calculateHorizontalChildSize`): grow from a zero basis instead of
    // a fixed pixel width, and give up the main-axis minimum so the group
    // clamps like Flutter's `min(childWidth, maxWidth / childCount)` in a
    // narrower parent (below the 48 dp tap target). The cross axis keeps
    // its tap-target minimum (vertical groups: 48 dp width, stretched to
    // the tight parent width; horizontal groups: the segment box height).
    let segment_box_dp = if layout.shrink_wrap {
        layout.visual_height_dp
    } else {
        layout.visual_height_dp + 8.0
    };
    let tap_min_dp = Val::Px(SEGMENTED_BUTTON_TOUCH_TARGET_DP);
    let (
        node_width,
        node_height,
        flex_grow,
        flex_basis,
        flex_shrink,
        node_align_self,
        min_width,
        min_height,
    ) = if layout.expanded {
        if layout.vertical {
            (
                Val::Auto,
                Val::Auto,
                1.0,
                Val::Px(0.0),
                1.0,
                AlignSelf::Stretch,
                tap_min_dp,
                Val::Px(0.0),
            )
        } else {
            (
                Val::Auto,
                Val::Px(segment_box_dp),
                1.0,
                Val::Px(0.0),
                1.0,
                AlignSelf::Auto,
                Val::Px(0.0),
                Val::Auto,
            )
        }
    } else {
        (
            Val::Px(width_dp),
            Val::Px(segment_box_dp),
            0.0,
            Val::Auto,
            // Horizontal segments may shrink below the measured basis when
            // the parent caps the group width: Flutter clamps the uniform
            // child width to `constraints.maxWidth / childCount`
            // (`segmented_button.dart:962`) and the label wraps inside the
            // narrower segment instead of overflowing the group. Vertical
            // groups keep their fixed segment height (the width basis alone
            // already fits the cross axis the same way).
            if layout.vertical { 0.0 } else { 1.0 },
            AlignSelf::Auto,
            tap_min_dp,
            Val::Auto,
        )
    };

    let root = commands
        .spawn((
            UiWidgetButton,
            PickingInteraction::default(),
            Node {
                width: node_width,
                height: node_height,
                flex_grow,
                flex_basis,
                flex_shrink,
                align_self: node_align_self,
                min_width,
                min_height,
                // The 48 dp touch target overflows the 40 dp group pill by
                // 4 dp on each side; the visual surface stays inside the
                // group outline (`segmented_button.dart` ›
                // `tapTargetVerticalPadding`). Shrink-wrap drops the
                // overflow entirely.
                margin: UiRect::vertical(Val::Px(if layout.shrink_wrap { 0.0 } else { -4.0 })),
                padding: UiRect::vertical(Val::Px(if layout.shrink_wrap { 0.0 } else { 4.0 })),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            interaction,
            a11y,
            Md3ShapeMorphState::resting(MorphShapeId::Square),
            ThemeElevation::new(crate::foundations::elevation::ElevationLevel::Level0),
            Md3RippleState {
                base_token: if disabled {
                    SemanticToken::OnSurface
                } else {
                    SemanticToken::SecondaryContainer
                },
                // The decorative 38 dp surface child paints the selection fill
                // (and the `onSurface` 12 % disabled tint) inside the group
                // outline, exactly like Flutter's segment `Material`, so the
                // material base stays transparent (no double fill). This
                // 48 dp node is only the touch target: the ripple material
                // itself is redirected to the surface's inner paint child
                // via `Md3RipplePaintTarget` (inserted below), otherwise
                // the hover/pressed wash would paint the full 48 dp box —
                // 4 dp above and below the pill and straight over the
                // 1 dp outline.
                base_alpha: 0.0,
                state_layer_token: if selected && !disabled {
                    SemanticToken::OnSecondaryContainer
                } else {
                    SemanticToken::OnSurface
                },
                state_alpha: 0.0,
                ripple_origin: bevy::math::Vec2::splat(0.5),
                ripple_progress: 1.0,
                phase: Md3RipplePhase::Idle,
                press_elapsed_secs: 0.0,
                fade_elapsed_secs: 0.0,
                fade_start_progress: 1.0,
                confirmed: false,
                cancelled: false,
                corner_radii_px: bevy::math::Vec4::new(radii[0], radii[1], radii[2], radii[3]),
            },
            ChildOf(parent),
        ))
        .id();
    if let Some(cursor) = layout.style.mouse_cursor {
        commands
            .entity(root)
            .insert(crate::core::interaction::Md3MouseCursor::from_property(
                cursor,
            ));
    }

    // Stacked M3 highlights at the default fade alphas, like every action
    // surface: Flutter paints a hovered pressed segment as hover `0.08`
    // under pressed `0.10` (`ink_well.dart:1352-1372`, re-audit A02).
    commands.entity(root).insert((
        Md3TouchGestureState::default(),
        Md3StateLayerFade::default(),
        Md3StackedHighlights::default(),
        Md3BaseElevation::new(crate::foundations::elevation::ElevationLevel::Level0),
    ));
    commands.entity(root).observe(track_md3_pointer_press);
    commands.entity(root).observe(track_md3_pointer_move);
    commands.entity(root).observe(on_action_keyboard_activated);
    // Long-press feedback (WP-25-5/B16): the shared observer reads the
    // segment's stamped `Md3EnableFeedback` gate (below) and skips
    // disabled segments, mirroring `Feedback.forLongPress`
    // (`ink_well.dart:1245-1247`).
    commands
        .entity(root)
        .observe(on_action_long_press_feedback_requested);

    if !disabled {
        // Segments participate in the same sequential focus ring as common
        // buttons: `Tab` reaches them, the 10 % focus state layer and the
        // 3 dp ring paint on focus, and `Enter`/`Space` activate them through
        // the shared traversal system. The directional marker rides the
        // same enabled branch (WP-22-9/F-08) so a disabled segment is
        // never an arrow target; neighbouring manual edges still win.
        commands.entity(root).insert((
            TabIndex(0),
            Md3FocusRing::new(),
            bevy::ui::auto_directional_navigation::AutoDirectionalNavigation::default(),
        ));
    }

    if selected {
        commands.entity(root).insert(Md3Selected);
    }
    if disabled {
        commands
            .entity(root)
            .insert((Md3Disabled, InteractionDisabled));
    }

    // Flat group-style overrides for this segment's selection state: an
    // explicit colour replaces its theme-token mirror (snapshot semantics,
    // like every explicit colour in this crate).
    let style = layout.style;
    // Feedback gate (WP-25-5/B16): stamped like `spawn_action_parts`
    // stamps it from the resolved style, so the long-press observer
    // above reads it without a group query. A style mutation lands
    // here through the group rebuild (`Md3SegmentedGroupSnapshot`
    // compares the whole style), keeping the stamp current.
    if let Some(enabled) = style.enable_feedback {
        commands.entity(root).insert(Md3EnableFeedback(enabled));
    }
    let content_override = style.content_override(selected);
    let container_override = style.container_override(selected);
    // Style padding (WP-24-6): logical start/end mirror in RTL like
    // the common-button padding; hostile sides clamp at zero. The default
    // padding depends on the slot state at spawn (12/16 dp with the slot
    // shown, 12/12 dp without; `segmented_content_padding_dp`) and the
    // selection repaint re-applies it when the slot appears or vanishes.
    let slot_shown = segment_slot_shown(segment.icon.is_some(), show_checkmark, selected);
    let segment_padding = style.padding_dp.map_or_else(
        || {
            let (start, end) =
                segmented_content_padding_dp(slot_shown, theme.effective_text_scale());
            let (left, right) = if layout.rtl {
                (end, start)
            } else {
                (start, end)
            };
            UiRect::new(Val::Px(left), Val::Px(right), Val::Px(4.0), Val::Px(4.0))
        },
        |padding| {
            let sanitised = padding.map(|side| non_negative_or(side, 8.0));
            let (start, end) = if layout.rtl {
                (sanitised[2], sanitised[0])
            } else {
                (sanitised[0], sanitised[2])
            };
            UiRect::new(
                Val::Px(start),
                Val::Px(sanitised[1]),
                Val::Px(end),
                Val::Px(sanitised[3]),
            )
        },
    );

    // Keep the content box where the old full-width leading divider put
    // it: the centred 0.5 dp divider halves eat into the padding box, so
    // the padding side compensates per boundary (see
    // `divider_padding_adjustment`).
    let padding_adjustments = divider_padding_adjustment(layout.vertical, layout.rtl, first, last);
    let adjust_padding = |value: Val, by: f32| match value {
        Val::Px(px) => Val::Px((px + by).max(0.0)),
        other => other,
    };
    let segment_padding = UiRect::new(
        adjust_padding(segment_padding.left, padding_adjustments[0]),
        adjust_padding(segment_padding.right, padding_adjustments[1]),
        adjust_padding(segment_padding.top, padding_adjustments[2]),
        adjust_padding(segment_padding.bottom, padding_adjustments[3]),
    );
    // A wrapped label grows Flutter's child height past the clamped
    // group height and centres every segment's contents inside the
    // taller child box (`segmented_button.dart:950-971`): move the
    // surface's vertical padding from the bottom side to the top by
    // the shift so the centred row sits the same amount lower inside
    // the fixed pill. Vertical groups keep their centred contents.
    let segment_padding = if layout.content_shift_dp > 0.0 && !layout.vertical {
        let (top_dp, bottom_dp) = match (segment_padding.top, segment_padding.bottom) {
            (Val::Px(top), Val::Px(bottom)) => (top, bottom),
            _ => (4.0, 4.0),
        };
        let shift_dp = layout.content_shift_dp.min(bottom_dp);
        UiRect::new(
            segment_padding.left,
            segment_padding.right,
            Val::Px(top_dp + shift_dp),
            Val::Px((bottom_dp - shift_dp).max(0.0)),
        )
    } else {
        segment_padding
    };

    let leading_divider_color = if layout.divider_enabled && !group_disabled {
        style.enabled_border(&scheme)
    } else {
        disabled_container
    };
    let trailing_divider_color = if layout.trailing_divider_enabled && !group_disabled {
        style.enabled_border(&scheme)
    } else {
        disabled_container
    };

    let surface = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                // The group box is the painted pill; its 1 dp outline is
                // painted inside that box, so the fill child is the inner
                // area deflated by the outline on every edge.
                height: Val::Px(layout.visual_height_dp - 2.0),
                padding: segment_padding,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(crate::components::actions::buttons::scaled_icon_gap_dp(
                    theme.effective_text_scale(),
                )),
                // The group owns the outer outline; a segment only paints
                // its half of each 1 dp divider. Flutter centres the divider
                // stroke on the segment boundary (`strokeAlign: 0.0`,
                // `segmented_button.dart:1119-1125`), so each neighbour
                // carries the 0.5 dp half on its boundary side and the two
                // halves together cover the boundary exactly. `radii` are
                // the inner (19 dp) outer radii, concentric with the
                // group's 20 dp outline.
                border: {
                    let half = Val::Px(0.5);
                    let zero = Val::Px(0.0);
                    if layout.vertical {
                        UiRect::new(
                            zero,
                            zero,
                            if first { zero } else { half },
                            if last { zero } else { half },
                        )
                    } else if layout.rtl {
                        UiRect::new(
                            if last { zero } else { half },
                            if first { zero } else { half },
                            zero,
                            zero,
                        )
                    } else {
                        UiRect::new(
                            if first { zero } else { half },
                            if last { zero } else { half },
                            zero,
                            zero,
                        )
                    }
                },
                border_radius: BorderRadius::px(radii[0], radii[1], radii[2], radii[3]),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            // Each divider half takes the enabled outline while either
            // neighbour of its boundary is enabled and the 12 % disabled
            // tint only when both sides are disabled
            // (`segmented_button.dart:1119-1121`); the leading and trailing
            // boundaries of a middle segment can differ, so the colours
            // are per-side.
            BorderColor {
                top: leading_divider_color,
                right: if layout.vertical || !layout.rtl {
                    trailing_divider_color
                } else {
                    leading_divider_color
                },
                bottom: trailing_divider_color,
                left: if layout.vertical {
                    leading_divider_color
                } else if layout.rtl {
                    trailing_divider_color
                } else {
                    leading_divider_color
                },
            },
            TextColor(if disabled {
                disabled_content
            } else {
                content_override.unwrap_or(Color::WHITE)
            }),
            Pickable::IGNORE,
            ChildOf(root),
        ))
        .id();
    // The theme mirror paints every side with the outline role, so it may
    // only ride on a surface whose painted divider halves all take the
    // enabled role; a mixed leading/trailing boundary keeps its explicit
    // per-side colours above.
    let all_painted_dividers_enabled = !group_disabled
        && (first || layout.divider_enabled)
        && (last || layout.trailing_divider_enabled);
    if all_painted_dividers_enabled && !(first && last) && !style.has_explicit_border() {
        commands
            .entity(surface)
            .insert(ThemeBorderColor::new(SemanticToken::Outline));
    }
    if !disabled && content_override.is_none() {
        commands
            .entity(surface)
            .insert(ThemeTextColor::new(if selected {
                SemanticToken::OnSecondaryContainer
            } else {
                SemanticToken::OnSurface
            }));
    }

    // Flutter's disabled segmented background resolves to `null` for every
    // segment, selected or not (`segmented_button.dart:1201-1209`); the
    // `onSurface` 12 % tint the gallery paints on a disabled selected
    // segment is a gallery override, not the framework default. Disabled
    // content still uses the 38 % tint.
    let colors = if disabled {
        ActionColors {
            container: None,
            content: SemanticToken::OnSurface,
            // The group owns the outline; segments only paint dividers.
            border: None,
            state_layer: SemanticToken::OnSurface,
            state_layer_hover: None,
            state_layer_pressed: None,
            state_layer_focus: None,
            state_layer_focus_alpha: None,
            elevation: crate::foundations::elevation::ElevationLevel::Level0,
        }
    } else {
        ActionColors {
            container: if selected {
                Some(SemanticToken::SecondaryContainer)
            } else {
                None
            },
            content: if selected {
                SemanticToken::OnSecondaryContainer
            } else {
                SemanticToken::OnSurface
            },
            border: None,
            state_layer: SemanticToken::OnSurface,
            state_layer_hover: None,
            state_layer_pressed: None,
            state_layer_focus: None,
            state_layer_focus_alpha: None,
            elevation: crate::foundations::elevation::ElevationLevel::Level0,
        }
    };
    let surface = restyle_segment_surface(commands, surface, colors, disabled, disabled_container);
    if !disabled && let Some(fill) = container_override {
        commands.entity(surface).remove::<ThemeBackgroundColor>();
        commands.entity(surface).insert(BackgroundColor(fill));
    }

    // The ripple paints here, not on the 48 dp touch-target root above:
    // a full-size absolute child of the 38 dp surface, i.e. exactly the
    // surface's padding box (inside the 1 dp group outline and inside
    // this segment's 1 dp leading divider, which therefore stays painted
    // over the fill but under no wash). Flutter clips segment ink to the
    // stadium's inner path the same way (`_RenderSegmentedButton.paint`).
    // Spawning it before the icon/label/checkmark children keeps it under
    // the content; `Md3RipplePaintTarget` routes the root-owned ripple
    // material (radii, state alpha, splash) to this quad.
    let paint_surface = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                border_radius: BorderRadius::px(radii[0], radii[1], radii[2], radii[3]),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
            ChildOf(surface),
        ))
        .id();
    commands
        .entity(root)
        .insert(Md3RipplePaintTarget(paint_surface));

    let content_color = if disabled {
        disabled_content
    } else {
        style.content_color(&scheme, selected)
    };

    // Exactly one leading slot per segment (`segmented_button.dart:562-566`):
    // the selected icon replaces the segment icon, and the slot is hidden
    // when neither applies. `Md3SegmentItem::icon_entity` and
    // `::checkmark` both point at this entity.
    let leading_icon = segment_leading_icon(
        segment.icon.as_ref(),
        selected_icon,
        show_checkmark,
        selected,
    );
    // The slot entity exists whenever either state can occupy it, so a
    // selection change can reveal it; `Display::None` keeps an empty slot
    // out of the layout (no reserved width for label-only segments).
    let slot_possible = segment.icon.is_some() || show_checkmark;
    let resting_icon =
        leading_icon.unwrap_or_else(|| selected_icon.cloned().unwrap_or(Md3IconId::Check));
    let segment_icon_dp = style.icon_size();
    let leading_slot = slot_possible.then_some(resting_icon).map(|icon| {
        let glyph = md3_icon_glyph(&icon);
        let slot = commands
            .spawn((
                crate::core::assets::Md3ButtonIcon { icon },
                Text::new(glyph),
                TextFont {
                    font_size: FontSize::Px(segment_icon_dp),
                    ..TextFont::default()
                },
                TextColor(content_color),
                TextLayout::justify(Justify::Center),
                Node {
                    display: if slot_shown {
                        bevy::ui::Display::Flex
                    } else {
                        bevy::ui::Display::None
                    },
                    width: Val::Px(segment_icon_dp),
                    height: Val::Px(segment_icon_dp),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(surface),
            ))
            .id();
        if !disabled && content_override.is_none() {
            commands.entity(slot).insert((
                ThemeTextColor::new(colors.content),
                ThemeIconColor::new(colors.content),
            ));
        }
        slot
    });

    let label_token = style.label_token();
    let label_entity = segment.label.as_ref().map(|label| {
        let label_entity = commands
            .spawn((
                Text::new(label.clone()),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(label_token.style().size_sp)),
                    ..TextFont::default()
                },
                TextColor(content_color),
                ThemeTypography::new(label_token),
                // Flutter's `Text` soft-wraps inside the `Flexible`
                // (`segmented_button.dart:601-607`): a parent-clamped
                // segment breaks its label onto two lines, long words by
                // character. With the leading slot shown the label sits
                // in the icon row, whose text aligns start inside the
                // flexible box; a label-only segment centres (the
                // button centres its shrink-wrapped paragraph). The
                // selection repaint flips this with the slot state.
                TextLayout::new(
                    segmented_label_justify(slot_shown, layout.rtl),
                    LineBreak::WordOrCharacter,
                ),
                Node {
                    // Definite width: an auto-width flex item measures at
                    // min-content under `WordOrCharacter` (every label
                    // breaks per glyph), while a percentage basis lets
                    // flex shrink the label to the clamped segment width
                    // and wrap there. The margins split the
                    // outline/divider compensation (see
                    // `segmented_label_wrap_compensation`) so the box
                    // wraps at Flutter's full-child-width available
                    // size while row positions stay centred/start
                    // aligned exactly like Flutter's.
                    width: Val::Percent(100.0),
                    flex_shrink: 1.0,
                    min_width: Val::Px(0.0),
                    margin: UiRect::horizontal(Val::Px(
                        -segmented_label_wrap_compensation(layout.vertical, first, last, len) / 2.0,
                    )),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(surface),
            ))
            .id();
        if !disabled && content_override.is_none() {
            commands
                .entity(label_entity)
                .insert(ThemeTextColor::new(colors.content));
        }
        label_entity
    });

    commands.entity(root).insert(Md3SegmentItem {
        index,
        value: resolved_segment_value(segment, index),
        label: segment.label.clone(),
        tooltip: segment.tooltip.clone(),
        icon: segment.icon.clone(),
        selected,
        disabled,
        surface,
        checkmark: leading_slot,
        label_entity,
        icon_entity: leading_slot,
        selected_icon: selected_icon.cloned(),
        show_checkmark,
    });

    root
}

/// Queries used to repaint every segment of a segmented button.
///
/// The group root state is passed in by callers (activation observer or the
/// `Changed` sync system) so no system declares conflicting accesses.
#[derive(SystemParam)]
pub(crate) struct SegmentedVisuals<'w, 's> {
    pub(super) items: Query<'w, 's, &'static mut Md3SegmentItem>,
    pub(super) interactions: Query<'w, 's, &'static mut Md3InteractionState>,
    pub(super) a11ys: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) ripples: Query<'w, 's, &'static mut Md3RippleState>,
    pub(super) nodes: Query<'w, 's, &'static mut Node>,
    pub(super) texts: Query<'w, 's, &'static TextColor>,
    pub(super) label_layouts: Query<'w, 's, &'static mut TextLayout>,
    pub(super) glyph_texts: Query<'w, 's, &'static mut Text>,
    pub(super) button_icons: Query<'w, 's, &'static mut crate::core::assets::Md3ButtonIcon>,
    pub(super) tabs: Query<'w, 's, (), bevy::ecs::query::With<TabIndex>>,
    pub(super) borders: Query<'w, 's, &'static mut BorderColor>,
}

/// Repaints every segment for `selected` and synchronises each mirror.
///
/// Shared by the activation observer and the programmatic `Changed` sync;
/// never emits selection events (the observer owns them). A segment is
/// effectively disabled when the group is disabled or its own seed flag is;
/// effective-disabled segments lose their tab stop and keep their disabled
/// tints.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub(super) fn apply_segmented_selection(
    visuals: &mut SegmentedVisuals,
    group_items: &[Entity],
    selected: &[usize],
    group_disabled: bool,
    style: Md3SegmentedStyle,
    scheme: &crate::foundations::color::Md3ColorScheme,
    reduced_motion: bool,
    layout: &SegmentedRepaintLayout,
    commands: &mut Commands,
) {
    // Flutter re-lays-out on every selection change (the segment gaining
    // the checkmark grows its intrinsic width): resize the group root and
    // every segment node in place, keeping every item entity stable. The
    // parent-width clamp (`maxWidth / childCount`) is left to layout.
    if let Some((root_entity, segment_width_dp, group_width_dp)) = layout.resize {
        if let Ok(mut node) = visuals.nodes.get_mut(root_entity) {
            node.width = Val::Px(group_width_dp);
        }
        for child in group_items {
            if let Ok(mut node) = visuals.nodes.get_mut(*child) {
                node.width = Val::Px(segment_width_dp);
            }
        }
    }
    let disabled_container = disabled_color(scheme, DISABLED_CONTAINER_OPACITY);
    let mut previous_disabled = true;
    for child in group_items {
        let Ok(entry) = visuals.items.get(*child) else {
            continue;
        };
        let entry_index = entry.index;
        let surface = entry.surface;
        let checkmark = entry.checkmark;
        let label_entity = entry.label_entity;
        let icon_entity = entry.icon_entity;
        let seg_icon = entry.icon.clone();
        let seg_selected_icon = entry.selected_icon.clone();
        let seg_show_checkmark = entry.show_checkmark;
        let entry_disabled = group_disabled || entry.disabled;
        let selected_now = selected.contains(&entry_index);
        // The divider border is a concrete colour (enabled outline or
        // the solved disabled tint, mirroring the spawn paint in
        // `spawn_segment`): repaint it here so a theme change — whose
        // solved alpha differs per scheme — reaches it too. A divider
        // is enabled while either neighbour is
        // (`segmented_button.dart:1119-1121`).
        let divider_enabled = !previous_disabled || !entry_disabled;
        previous_disabled = entry_disabled;
        let divider_color = if divider_enabled && !group_disabled {
            style.enabled_border(scheme)
        } else {
            disabled_container
        };
        if let Ok(mut border) = visuals.borders.get_mut(surface)
            && border.top != divider_color
        {
            *border = BorderColor::all(divider_color);
        }

        // The segment padding follows its slot state: a segment gaining
        // (or losing) the checkmark switches between the 12/16 dp icon
        // padding and the 12/12 dp label padding (a style-pinned padding
        // already matches in both states and stays untouched).
        let slot_shown_now =
            segment_slot_shown(seg_icon.is_some(), seg_show_checkmark, selected_now);
        // Label justification follows the slot state (see the spawn
        // side): start-aligned inside the icon row's flexible label
        // box, centred when label-only.
        if let Some(label) = label_entity
            && let Ok(mut text_layout) = visuals.label_layouts.get_mut(label)
        {
            let justify = segmented_label_justify(slot_shown_now, layout.rtl);
            if text_layout.justify != justify {
                text_layout.justify = justify;
            }
        }
        if style.padding_dp.is_none()
            && let Ok(mut node) = visuals.nodes.get_mut(surface)
        {
            let (start, end) = segmented_content_padding_dp(slot_shown_now, layout.text_scale);
            let (left, right) = if layout.rtl {
                (end, start)
            } else {
                (start, end)
            };
            // Same divider-half compensation as at spawn, so the repaint
            // keeps the content box in place.
            let adjustments = divider_padding_adjustment(
                layout.vertical,
                layout.rtl,
                entry_index == 0,
                entry_index + 1 == group_items.len(),
            );
            node.padding.left = Val::Px((left + adjustments[0]).max(0.0));
            node.padding.right = Val::Px((right + adjustments[1]).max(0.0));
        }
        // Wrapped-label content shift (see the spawn side in
        // `spawn_segment`): absolute top/bottom padding from the style
        // base, moved by the shift, so losing the wrap on a later
        // selection restores the centred contents exactly.
        if !layout.vertical
            && let Ok(mut node) = visuals.nodes.get_mut(surface)
        {
            let (base_top_dp, base_bottom_dp) = style.padding_dp.map_or((4.0, 4.0), |padding| {
                (
                    non_negative_or(padding[1], 8.0),
                    non_negative_or(padding[3], 8.0),
                )
            });
            let shift_dp = layout.content_shift_dp.min(base_bottom_dp);
            node.padding.top = Val::Px(base_top_dp + shift_dp);
            node.padding.bottom = Val::Px((base_bottom_dp - shift_dp).max(0.0));
        }

        if let Ok(mut entry) = visuals.items.get_mut(*child) {
            entry.selected = selected_now;
        }
        if let Ok(mut interaction) = visuals.interactions.get_mut(*child) {
            interaction.selected = selected_now;
            interaction.disabled = entry_disabled;
        }
        if let Ok(mut a11y) = visuals.a11ys.get_mut(*child) {
            a11y.selected = selected_now;
            a11y.toggled = None;
            a11y.disabled = entry_disabled;
        }
        sync_disabled_markers(
            commands,
            *child,
            entry_disabled,
            visuals.tabs.contains(*child),
        );
        if selected_now {
            commands.entity(*child).insert(Md3Selected);
        } else {
            commands.entity(*child).remove::<Md3Selected>();
        }
        // Disabled segments keep their transparent fill and `onSurface`
        // 38 % content tint; repainting them with the enabled
        // secondary-container role here would undo the disabled contract.
        // A transition still running from an earlier selection change must
        // stop (WP-30-1/B30): the ripple runtime would otherwise keep
        // painting the old blend over the disabled colours.
        if entry_disabled {
            let mut ripple = visuals.ripples.get_mut(*child).ok();
            paint_disabled_segment(
                commands,
                scheme,
                *child,
                surface,
                label_entity,
                icon_entity.or(checkmark),
                ripple.as_deref_mut(),
            );
        } else {
            let content = if selected_now {
                SemanticToken::OnSecondaryContainer
            } else {
                SemanticToken::OnSurface
            };
            // Flat style overrides replace the token colour (and its theme
            // mirror below) for the state being painted.
            let content_override = style.content_override(selected_now);
            let container_override = style.container_override(selected_now);
            let content_color = style.content_color(scheme, selected_now);
            // Flutter switches the segment background instantly —
            // "Material implicitly animates its elevation but not its
            // color" (`button_style_button.dart:507-510`) — while the
            // foreground (label/icon colour) lerps linearly over the
            // 200 ms `kThemeChangeDuration` through `AnimatedTheme`
            // (measured on the parity references: at 30 ms the deselected
            // segment already paints the surface colour and its label
            // sits 15 % of the way to the unselected role; at 100 ms
            // exactly halfway). The paint below therefore snaps the
            // container to its target and lets only the content lerp,
            // linearly, onto the surface's text/icon/checkmark children.
            // Theme token mirrors move to the target immediately.
            let from_content = visuals
                .texts
                .get(surface)
                .ok()
                .map_or(content_color, |text| text.0);
            let to_container = if selected_now {
                style.selected_container(scheme)
            } else {
                style.unselected_container_color.unwrap_or(Color::NONE)
            };
            let mut palette_transition = Md3ActionPaletteTransition::new(
                to_container,
                to_container,
                from_content,
                content_color,
                0.0,
                0.0,
            )
            .with_duration(if reduced_motion {
                0.0
            } else {
                ACTION_PALETTE_TRANSITION_SECS
            })
            .with_linear_progress(true);
            palette_transition.container_entities = vec![surface];
            let mut content_entities = vec![surface];
            // `icon_entity` and `checkmark` are the same leading-slot entity.
            for extra in [label_entity, icon_entity].into_iter().flatten() {
                content_entities.push(extra);
            }
            palette_transition.content_entities = content_entities;
            let transition_active = palette_transition.is_active();
            if transition_active || reduced_motion {
                commands.entity(*child).insert(palette_transition);
            } else {
                // WP-29-1/B27: a settled repaint clears any running blend.
                commands
                    .entity(*child)
                    .remove::<Md3ActionPaletteTransition>();
            }
            // The container never lerps (see above): paint the target
            // directly. With an explicit content override there is no
            // theme mirror to snap to the target either, so an inactive
            // transition (reduced motion, or the colours already match)
            // paints the target content colour directly; an active one
            // starts from the blended-from colour and the effects runtime
            // paints the lerp.
            let start_container = to_container;
            let start_content = if content_override.is_some() && !transition_active {
                content_color
            } else {
                from_content
            };
            if selected_now && container_override.is_none() {
                commands.entity(surface).insert((
                    ThemeBackgroundColor::new(SemanticToken::SecondaryContainer),
                    BackgroundColor(start_container),
                ));
            } else {
                commands.entity(surface).remove::<ThemeBackgroundColor>();
                commands
                    .entity(surface)
                    .insert(BackgroundColor(start_container));
            }
            if content_override.is_some() {
                commands.entity(surface).insert(TextColor(start_content));
                commands.entity(surface).remove::<ThemeTextColor>();
                if let Some(label) = label_entity {
                    commands.entity(label).insert(TextColor(start_content));
                    commands.entity(label).remove::<ThemeTextColor>();
                }
                for extra in [icon_entity, checkmark].into_iter().flatten() {
                    commands.entity(extra).insert(TextColor(start_content));
                    commands.entity(extra).remove::<ThemeTextColor>();
                    commands.entity(extra).remove::<ThemeIconColor>();
                }
            } else {
                commands
                    .entity(surface)
                    .insert((TextColor(start_content), ThemeTextColor::new(content)));
                if let Some(label) = label_entity {
                    commands
                        .entity(label)
                        .insert((TextColor(start_content), ThemeTextColor::new(content)));
                }
                if let Some(icon) = icon_entity {
                    commands.entity(icon).insert((
                        TextColor(start_content),
                        ThemeTextColor::new(content),
                        ThemeIconColor::new(content),
                    ));
                }
                if let Some(checkmark) = checkmark {
                    commands.entity(checkmark).insert((
                        TextColor(start_content),
                        ThemeTextColor::new(content),
                        ThemeIconColor::new(content),
                    ));
                }
            }
            if let Ok(mut ripple) = visuals.ripples.get_mut(*child) {
                ripple.base_token = SemanticToken::SecondaryContainer;
                // The fill lives on the segment's 38 dp surface child, not on
                // the 48 dp touch target, so the material base stays clear;
                // the wash itself paints on the surface's paint child via
                // `Md3RipplePaintTarget`.
                ripple.base_alpha = 0.0;
                ripple.state_layer_token = if selected_now {
                    SemanticToken::OnSecondaryContainer
                } else {
                    SemanticToken::OnSurface
                };
            }
        }
        // The single leading slot swaps its glyph with the selection state
        // (`segmented_button.dart:562-566`) and hides when neither the
        // segment icon nor the selected checkmark applies.
        if let Some(slot) = icon_entity.or(checkmark) {
            let shown = segment_slot_shown(seg_icon.is_some(), seg_show_checkmark, selected_now);
            if let Ok(mut node) = visuals.nodes.get_mut(slot) {
                node.display = if shown {
                    bevy::ui::Display::Flex
                } else {
                    bevy::ui::Display::None
                };
            }
            if shown
                && let Some(glyph_icon) = segment_leading_icon(
                    seg_icon.as_ref(),
                    seg_selected_icon.as_ref(),
                    seg_show_checkmark,
                    selected_now,
                )
            {
                if let Ok(mut icon) = visuals.button_icons.get_mut(slot) {
                    icon.icon = glyph_icon.clone();
                }
                if let Ok(mut text) = visuals.glyph_texts.get_mut(slot) {
                    md3_icon_glyph(&glyph_icon).clone_into(&mut text.0);
                }
            }
        }
    }
}

/// Entity-scoped observer that updates the owning segmented button.
pub(super) fn on_segmented_button_activate(
    activate: On<Activate>,
    theme: Res<Md3Theme>,
    mut visuals: SegmentedVisuals,
    parents: Query<&ChildOf>,
    mut roots: Query<&mut SegmentedButton>,
    snapshots: Query<&Md3SegmentedGroupSnapshot>,
    mut commands: Commands,
) {
    let item_entity = activate.entity;
    let Ok(item) = visuals.items.get(item_entity) else {
        return;
    };
    if item.disabled {
        return;
    }
    let index = item.index;
    let Ok(parent) = parents.get(item_entity) else {
        return;
    };
    let root_entity = parent.parent();
    let Ok(mut root) = roots.get_mut(root_entity) else {
        return;
    };
    if root.disabled {
        return;
    }

    let changed = if root.mode.is_multi() {
        if let Some(position) = root.selected.iter().position(|entry| *entry == index) {
            let _ = root.selected.remove(position);
        } else {
            root.selected.push(index);
            root.selected.sort_unstable();
        }
        true
    } else if root.selected == [index] {
        if root.empty_selection_allowed {
            root.selected.clear();
            true
        } else {
            false
        }
    } else {
        root.selected = vec![index];
        true
    };

    let mode = root.mode;
    let selected = root.selected.clone();
    let group_items = root.items.clone();
    let group_disabled = root.disabled;
    let style = root.style;
    // Stable host values of the new selection, resolved from the spawned
    // items (index order, matching `selected` ascending).
    let mut values = Vec::with_capacity(selected.len());
    for child in &group_items {
        if let Ok(entry) = visuals.items.get(*child)
            && selected.contains(&entry.index)
        {
            values.push(entry.value);
        }
    }

    let scheme = theme.color_scheme();
    let repaint_layout = SegmentedRepaintLayout::for_spec(
        &theme,
        &root,
        root_entity,
        snapshots.get(root_entity).ok(),
    );
    apply_segmented_selection(
        &mut visuals,
        &group_items,
        &selected,
        group_disabled,
        style,
        &scheme,
        theme.reduced_motion,
        &repaint_layout,
        &mut commands,
    );

    // Feedback (WP-25-5/B16): one foundation `FeedbackRequested` per
    // activation unless the group style disables it — Flutter carries
    // `enableFeedback` into every segment (`segmented_button.dart:546`)
    // and `InkWell` fires `Feedback.forTap` before `onTap`
    // (`ink_well.dart:1220-1222`), so the request fires even when the
    // selection is unchanged (re-tap of the only selected segment),
    // but never for a disabled segment or group (both guarded above).
    if style.enable_feedback.is_none_or(|enabled| enabled) {
        commands.trigger(bevy_ui_foundation::FeedbackRequested {
            entity: item_entity,
        });
    }

    if !changed {
        return;
    }
    // The legacy index events fire unchanged; the additive value event
    // carries the full `(indices, values)` set in both modes.
    let indices = selected.clone();
    match mode {
        Md3SegmentedButtonState::Single => {
            commands.trigger(Md3SelectionChanged {
                entity: root_entity,
                index,
            });
        }
        Md3SegmentedButtonState::Multi => {
            commands.trigger(Md3MultiSelectionChanged {
                entity: root_entity,
                indices: selected,
            });
        }
    }
    commands.trigger(Md3SegmentSelectionChanged {
        entity: root_entity,
        indices,
        values,
    });
}

/// Spawns a single-select segmented button from text labels.
#[must_use]
pub fn md_segmented_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    labels: impl IntoIterator<Item = String>,
) -> Entity {
    let mut builder = Md3SegmentedButton::new(Md3SegmentedButtonState::Single);
    for label in labels {
        builder = builder.segment(label);
    }
    builder.spawn(commands, parent, theme)
}
