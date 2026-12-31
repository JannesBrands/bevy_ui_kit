//! Surface, edge-strip, and item state-layer sync systems for navigation destinations.

use super::animation::{
    Md3DestinationSelectionAnimation, Md3NavigationDrawerTransition,
    Md3NavigationSurfaceTransition, Md3TabIndicatorFill, Md3TabTextAnimation, curves_ease_in_out,
    drawer_reveal_transform, drawer_reveal_width_dp, pill_token_active_after,
};
use super::model::{
    Md3NavigationBarMarker, Md3NavigationBarStyle, Md3NavigationDrawerEdgeStrip,
    Md3NavigationDrawerMarker, Md3NavigationDrawerRevealMode, Md3NavigationDrawerVariant,
    Md3NavigationIcon, Md3NavigationIndicator, Md3NavigationIndicatorStyle, Md3NavigationItem,
    Md3NavigationLabel, Md3NavigationLabelBehavior, Md3NavigationRailIndicator,
    Md3NavigationRailLabelType, Md3NavigationRailMarker, Md3NavigationRailMode,
    Md3NavigationRailStyle, Md3NavigationScrim, Md3NavigationState, Md3TabsVariant,
    NAVIGATION_DRAWER_SCRIM_OPACITY, NAVIGATION_DRAWER_WIDTH_DP,
    NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP, NAVIGATION_RAIL_DESTINATION_HEIGHT_DP,
    NAVIGATION_SCRIM_OPACITY,
};
use super::spawn::{
    Md3DestinationOverlayKind, Md3DestinationOverlayStyle, Md3TabVariant, spawn_scrim_commands,
};
use super::tabs::Md3TabItem;
use super::visuals::{apply_bar_group_shift, apply_destination_pill_visual, bar_group_shift_dp};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRingPolicy, Md3KeyboardDismissed};
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::Md3RippleState;
use crate::foundations::color::SemanticToken;
use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;
use crate::foundations::state_layer::srgb_matched_alpha;
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, resolve_scheme,
};
use bevy::color::{Alpha, Color, Mix};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, Or, With, Without};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::picking::Pickable;
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, ComputedNode, Display, FlexDirection, InteractionDisabled,
    JustifyContent, Node, UiRect, UiTransform, Val,
};
use bevy_ui_foundation::{TickerGate, numeric::interval_progress};

/// Collects every descendant of `entity` into the caller's retained
/// buffer (cleared per call), for surfaces whose items may nest below a
/// scroll wrapper (WP-4, N-13). The traversal order differs from the
/// former depth-first walk; both callers paint per-item state and are
/// order-insensitive.
fn collect_descendants(children: &Query<&Children>, entity: Entity, out: &mut Vec<Entity>) {
    out.clear();
    if let Ok(own_children) = children.get(entity) {
        out.extend(own_children.iter().copied());
    }
    let mut index = 0;
    while index < out.len() {
        let current = out[index];
        index += 1;
        if let Ok(grandchildren) = children.get(current) {
            out.extend(grandchildren.iter().copied());
        }
    }
}

/// Mirrors `drawer_open` and `rail_expanded` into the rendered surface.
///
/// The builder writes the flags into [`Node`] once at spawn time; applications
/// replace [`Md3NavigationState`] at runtime, so the display, rail width, and
/// alignment have to follow the component every frame. This is the missing
/// runtime half of `the parity notes` Rust point 1 ("drawer opens/closes
/// through the state").
///
/// Modal surfaces receive their scrim on demand: a modal drawer or rail that
/// is opened after spawning gets a new [`Md3NavigationScrim`], while the
/// initially closed state keeps the pristine "no scrim" tree.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub(crate) fn sync_navigation_surface_state_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    scrims: Query<&Md3NavigationScrim>,
    children: Query<&Children>,
    mut transitions: Query<&mut Md3NavigationSurfaceTransition>,
    mut drawer_transitions: Query<&mut Md3NavigationDrawerTransition>,
    mut transforms: Query<&mut UiTransform>,
    mut rail_items: Query<
        (&mut Node, Option<&Children>, Has<Md3Selected>),
        (
            With<Md3NavigationItem>,
            Without<Md3NavigationState>,
            Without<Md3NavigationLabel>,
            Without<Md3NavigationDrawerEdgeStrip>,
        ),
    >,
    mut labels: Query<
        (
            &mut Node,
            Option<&mut ThemeColorAlpha>,
            Option<&ComputedNode>,
        ),
        (
            With<Md3NavigationLabel>,
            Without<Md3NavigationItem>,
            Without<Md3NavigationState>,
            Without<Md3NavigationDrawerEdgeStrip>,
        ),
    >,
    mut selection_anims: Query<(&Md3NavigationItem, &mut Md3DestinationSelectionAnimation)>,
    mut pills: Query<
        (
            Entity,
            &mut BackgroundColor,
            &mut Node,
            Option<&Md3NavigationIndicatorStyle>,
        ),
        (
            Or<(
                With<Md3NavigationIndicator>,
                With<Md3NavigationRailIndicator>,
            )>,
            Without<Md3NavigationItem>,
            Without<Md3NavigationLabel>,
            Without<Md3NavigationState>,
            Without<Md3NavigationDrawerEdgeStrip>,
        ),
    >,
    icons: Query<(), With<Md3NavigationIcon>>,
    mut surfaces: Query<
        (
            Entity,
            &Md3NavigationState,
            &mut Node,
            Has<Md3NavigationRailMarker>,
            Has<Md3NavigationDrawerMarker>,
            Has<Md3NavigationBarMarker>,
            Option<&Md3NavigationRailMode>,
            Option<&Md3NavigationDrawerVariant>,
            Option<&Md3NavigationRailStyle>,
            Option<&Md3NavigationLabelBehavior>,
            Option<&Md3NavigationBarStyle>,
            Option<&super::model::Md3NavigationDrawerPlacement>,
            Option<&super::model::Md3NavigationDrawerScrimStyle>,
            Option<&mut Md3A11yMeta>,
        ),
        (
            Without<Md3NavigationItem>,
            Without<Md3NavigationLabel>,
            Without<Md3NavigationDrawerEdgeStrip>,
        ),
    >,
) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let is_rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let mut descendant_buf: Vec<Entity> = Vec::new();
    // (The per-bar label height is computed in the bar branch below from
    // the label token, clamped to a 1.3 text scale like the spawned
    // labels' `TextScaler::clamped_max(1.3)`.)
    for (
        entity,
        state,
        mut node,
        is_rail,
        is_drawer,
        is_bar,
        rail_mode,
        drawer_variant,
        rail_style,
        label_behavior,
        bar_style,
        drawer_placement,
        drawer_scrim_style,
        mut a11y_meta,
    ) in &mut surfaces
    {
        let show_scrim = if is_rail {
            let style = rail_style.copied().unwrap_or_default();
            let expanded = state.rail_expanded;
            // Flutter lerps the extended width over
            // `kThemeAnimationDuration = 200 ms` (`navigation_rail.dart:618-635`).
            let progress = transitions
                .get_mut(entity)
                .map_or(if expanded { 1.0 } else { 0.0 }, |mut transition| {
                    transition.advance(dt_secs, reduced_motion, expanded)
                });
            // `CurvedAnimation(parent: _extendedController, curve: Curves.easeInOut)`.
            let curved = curves_ease_in_out(progress);
            let width_dp = if progress <= 0.0 {
                style.min_width_dp
            } else if progress >= 1.0 {
                style.min_extended_width_dp
            } else {
                f32::mul_add(
                    style.min_extended_width_dp - style.min_width_dp,
                    curved,
                    style.min_width_dp,
                )
            };
            // The width rides `min_width`: the root itself is
            // cross-axis-stretched (`align_self` at spawn), so a bounded
            // loose parent widens the rail past the minimum and centres
            // the group, while a row parent (unbounded main axis) leaves
            // it at this width — Flutter's `Flexible`+`Align` sizing
            // (`navigation_rail.dart:593-595`).
            let width = Val::Px(width_dp);
            if node.min_width != width {
                node.min_width = width;
            }
            // WP-10 (N-14): item geometry lerps by the curved progress
            // instead of snapping at progress > 0; only the discrete
            // direction/justify switch remains, at the midpoint. The
            // root clips while the transition is in flight so labels
            // never paint past the rail edge mid-expansion.
            let reveal_row = curved >= 0.5;
            let reveal = progress > 0.0;
            // The root cross axis stays centred at every expansion
            // progress (Flutter's `Column` centres the leading slot and
            // a bottom trailing widget in the rail width,
            // `navigation_rail.dart:559-571`); only the destination rows
            // inside the group switch to the start edge at the midpoint
            // (the `reveal_row` item geometry below).
            if node.align_items != AlignItems::Center {
                node.align_items = AlignItems::Center;
            }
            let overflow = if progress > 0.0 && progress < 1.0 {
                bevy::ui::Overflow::clip()
            } else {
                bevy::ui::Overflow::visible()
            };
            if node.overflow != overflow {
                node.overflow = overflow;
            }
            // Flutter fades the extended label over the first quarter of the
            // *curved* expansion value (`Interval(0.0, 0.25)` driven by the
            // `Curves.easeInOut` animation, `navigation_rail.dart:762-772`),
            // not over the raw controller progress.
            let reveal_alpha = interval_progress(curved, 0.0, 0.25);
            // Destination rows follow the same expansion state: collapsed
            // items stack icon over a hidden label, expanded items place the
            // label beside the icon. Items are resolved by descendant
            // search (WP-4): a scrollable rail nests them in its wrapper.
            {
                collect_descendants(&children, entity, &mut descendant_buf);
                for child in descendant_buf.iter().copied() {
                    let Ok((mut item_node, item_children, selected_marker)) =
                        rail_items.get_mut(child)
                    else {
                        continue;
                    };
                    // The 200 ms destination controller advances from its
                    // current value towards the (possibly just replaced)
                    // selection, like `_destinationControllers[i]`. Advance
                    // a copy and write back only on a difference, so a
                    // settled destination is not marked changed each frame.
                    let anim_snapshot =
                        selection_anims.get_mut(child).ok().map(|(item, mut anim)| {
                            let selected = item.index == state.selected_index;
                            let mut next = *anim;
                            next.advance(dt_secs, reduced_motion, selected);
                            anim.set_if_neq(next);
                            (selected, *anim)
                        });
                    let selected = anim_snapshot.map_or(selected_marker, |(selected, _)| selected);
                    let dest_progress = anim_snapshot
                        .map_or(if selected { 1.0 } else { 0.0 }, |(_, anim)| anim.progress);
                    let show_collapsed_label = style.label_type.shows_label(selected);
                    // Guarded writes: the rail layout only changes while
                    // the expansion transition moves, so steady-state
                    // frames must not dirty every item node.
                    // WP-10 (N-14): width/gaps/padding/min-height lerp by
                    // `curved`; settled ends keep their exact geometry.
                    // Flutter `_RailDestination` (`navigation_rail.dart):
                    // the icon-only destination pitches 44 dp (6 + 32 + 6),
                    // a labelled one the icon + gap + label + bottom
                    // spacing stack (64 dp at the default label size).
                    let collapsed_min_height = if show_collapsed_label {
                        NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP
                    } else {
                        NAVIGATION_RAIL_DESTINATION_HEIGHT_DP
                    };
                    let expanded_direction = if is_rtl {
                        FlexDirection::RowReverse
                    } else {
                        FlexDirection::Row
                    };
                    let (width, direction, justify, column_gap, row_gap, padding, min_height) =
                        if progress >= 1.0 {
                            (
                                Val::Percent(100.0),
                                expanded_direction,
                                JustifyContent::FlexStart,
                                Val::Px(12.0),
                                Val::ZERO,
                                UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                                Val::Px(NAVIGATION_RAIL_DESTINATION_HEIGHT_DP),
                            )
                        } else if progress <= 0.0 {
                            (
                                Val::Px(style.min_width_dp),
                                FlexDirection::Column,
                                JustifyContent::Center,
                                Val::ZERO,
                                Val::Px(4.0),
                                UiRect::ZERO,
                                Val::Px(collapsed_min_height),
                            )
                        } else {
                            let item_width = f32::mul_add(
                                width_dp - style.min_width_dp,
                                curved,
                                style.min_width_dp,
                            );
                            let item_height = f32::mul_add(
                                NAVIGATION_RAIL_DESTINATION_HEIGHT_DP - collapsed_min_height,
                                curved,
                                collapsed_min_height,
                            );
                            (
                                Val::Px(item_width),
                                if reveal_row {
                                    expanded_direction
                                } else {
                                    FlexDirection::Column
                                },
                                if reveal_row {
                                    JustifyContent::FlexStart
                                } else {
                                    JustifyContent::Center
                                },
                                Val::Px(12.0 * curved),
                                Val::Px(4.0 * (1.0 - curved)),
                                UiRect::axes(Val::Px(12.0 * curved), Val::Px(4.0 * curved)),
                                Val::Px(item_height),
                            )
                        };
                    if item_node.width != width {
                        item_node.width = width;
                    }
                    if item_node.flex_direction != direction {
                        item_node.flex_direction = direction;
                    }
                    if item_node.align_items != AlignItems::Center {
                        item_node.align_items = AlignItems::Center;
                    }
                    if item_node.justify_content != justify {
                        item_node.justify_content = justify;
                    }
                    if item_node.column_gap != column_gap {
                        item_node.column_gap = column_gap;
                    }
                    if item_node.row_gap != row_gap {
                        item_node.row_gap = row_gap;
                    }
                    if item_node.padding != padding {
                        item_node.padding = padding;
                    }
                    if item_node.min_height != min_height {
                        item_node.min_height = min_height;
                    }
                    // Collapsed `labelType.selected` labels fade through the
                    // destination controller intervals (`navigation_rail.dart:829`):
                    // the incoming label fades in over `Interval(0.25, 0.75)`,
                    // the outgoing one out over `Interval(0.75, 1.0)` of its
                    // reversing controller. Both stay laid out while fading.
                    let collapsed_alpha = match style.label_type {
                        Md3NavigationRailLabelType::None => 0.0,
                        Md3NavigationRailLabelType::All => 1.0,
                        Md3NavigationRailLabelType::Selected if selected => {
                            interval_progress(dest_progress, 0.25, 0.75)
                        }
                        Md3NavigationRailLabelType::Selected => {
                            interval_progress(dest_progress, 0.75, 1.0)
                        }
                    };
                    let label_alpha = (if reveal {
                        reveal_alpha
                    } else {
                        collapsed_alpha
                    }) * if anim_snapshot.is_some_and(|(_, a)| a.disabled) {
                        // The rail disabled label role is `onSurface`
                        // over the scheme surface: solve its 38 % per
                        // frame so a runtime theme switch re-solves too.
                        scheme.as_ref().map_or(0.38, |scheme| {
                            srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)
                        })
                    } else {
                        1.0
                    };
                    let label_display = if reveal
                        || show_collapsed_label
                        || (style.label_type == Md3NavigationRailLabelType::Selected
                            && dest_progress > 0.0)
                    {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    for item_child in item_children.into_iter().flatten().copied() {
                        if let Ok((mut label_node, alpha, _)) = labels.get_mut(item_child) {
                            if label_node.display != label_display {
                                label_node.display = label_display;
                            }
                            if label_display == Display::Flex {
                                if let Some(mut alpha) = alpha {
                                    if alpha.0.to_bits() != label_alpha.to_bits() {
                                        alpha.0 = label_alpha;
                                    }
                                } else {
                                    commands
                                        .entity(item_child)
                                        .insert(ThemeColorAlpha::new(label_alpha));
                                }
                            }
                        }
                        if let Ok((pill_entity, mut pill_bg, mut pill_node, pill_style)) =
                            pills.get_mut(item_child)
                            && let Some((_, anim)) = anim_snapshot
                            && !anim.disabled
                        {
                            let token = pill_style
                                .copied()
                                .map_or(SemanticToken::SecondaryContainer, |style| style.token);
                            apply_destination_pill_visual(
                                pill_entity,
                                &mut pill_bg,
                                &mut pill_node,
                                token,
                                scheme.as_ref(),
                                &anim,
                                &mut commands,
                            );
                        }
                    }
                    if let Some((_, anim)) = anim_snapshot
                        && let Ok((_, mut real_anim)) = selection_anims.get_mut(child)
                    {
                        let token_active = pill_token_active_after(&anim);
                        if real_anim.pill_token_active != token_active {
                            real_anim.pill_token_active = token_active;
                        }
                    }
                }
            }
            let modal = rail_mode.is_some_and(|mode| mode.is_modal());
            // A modal rail stays mounted for the whole collapse animation
            // and is hidden only once the expansion progress reaches zero
            // (a reopen mounts it again from the first frame).
            let display = if modal && progress <= 0.0 && !expanded {
                Display::None
            } else {
                Display::Flex
            };
            if node.display != display {
                node.display = display;
            }
            modal && (progress > 0.0 || expanded)
        } else if is_drawer {
            let open = state.drawer_open;
            // Flutter settles the drawer over `_kBaseSettleDuration = 246 ms`
            // (`drawer.dart:68`). The slide offset follows the configured
            // width (md-nav WP-3, NAV-F6), read off the same transition
            // the advance writes.
            let (progress, drawer_width_dp, reveal_mode) =
                drawer_transitions.get_mut(entity).map_or(
                    (
                        if open { 1.0 } else { 0.0 },
                        NAVIGATION_DRAWER_WIDTH_DP,
                        Md3NavigationDrawerRevealMode::WidthFactor,
                    ),
                    |mut transition| {
                        let progress = transition.advance(dt_secs, reduced_motion, open);
                        (progress, transition.width_dp(), transition.reveal_mode())
                    },
                );
            // The panel (and its scrim) stay mounted while the settle runs
            // in either direction; hiding happens only at progress zero
            // with the target closed, so a close animation is actually
            // visible and a reopen mid-close continues from the current
            // progress.
            let display = if progress > 0.0 || open {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            // Flutter reveals the panel through `Align(widthFactor)`
            // (`drawer.dart:694-713`). The default WidthFactor mode
            // (md-nav WP-21-1, NAV-01) allocates `progress × width` on
            // the panel `Node` itself, so Taffy re-lays the content out
            // in the factored width from the host's docked edge; the
            // transform mapping below is the identity for it. The
            // opt-in modes keep constant allocation: Translation
            // slides the panel by its remaining width, Squeeze scales
            // it by the progress (md-nav WP-15, NAV-13). Writing the
            // width every frame also restores full allocation if a
            // host swaps the transition in with constant allocation.
            // All mappings follow the settle progress even while the
            // panel is hidden, so reopening it starts from the current
            // edge; drags paint through the same progress, so the
            // edge-drag geometry is mode-agnostic.
            let reveal_width = Val::Px(drawer_reveal_width_dp(
                progress,
                drawer_width_dp,
                reveal_mode,
            ));
            if node.width != reveal_width {
                node.width = reveal_width;
            }
            if node.max_width != reveal_width {
                node.max_width = reveal_width;
            }
            if let Ok(mut transform) = transforms.get_mut(entity) {
                // WP-10 (F-09): dock at the placement edge (RTL flips).
                let from_left = drawer_placement
                    .copied()
                    .unwrap_or_default()
                    .docks_left(is_rtl);
                let reveal =
                    drawer_reveal_transform(progress, drawer_width_dp, from_left, reveal_mode);
                if transform.translation.x != reveal.translation.x {
                    transform.translation.x = reveal.translation.x;
                }
                if transform.scale.x.to_bits() != reveal.scale.x.to_bits() {
                    transform.scale.x = reveal.scale.x;
                }
            }
            // WP-10 (N-22): advance each drawer destination's 500 ms
            // selection controller and paint its scaled pill child
            // (Flutter's `NavigationIndicator`: scale 0.4 -> 1.0 along
            // the emphasized curve, fill on the 100 ms fade).
            collect_descendants(&children, entity, &mut descendant_buf);
            for child in descendant_buf.iter().copied() {
                let Some(scheme) = scheme.as_ref() else {
                    break;
                };
                let anim_snapshot = selection_anims.get_mut(child).ok().map(|(item, mut anim)| {
                    let selected = item.index == state.selected_index;
                    let mut next = *anim;
                    next.advance(dt_secs, reduced_motion, selected);
                    anim.set_if_neq(next);
                    (selected, *anim)
                });
                let Some((_, anim)) = anim_snapshot else {
                    continue;
                };
                if anim.disabled {
                    continue;
                }
                let pill_entity = children.get(child).ok().and_then(|item_children| {
                    // The pill sits behind a clip wrapper (grandchild);
                    // accept a direct pill child too for robustness.
                    item_children.iter().copied().find_map(|direct| {
                        if pills.get(direct).is_ok() {
                            return Some(direct);
                        }
                        children.get(direct).ok().and_then(|grandchildren| {
                            grandchildren
                                .iter()
                                .copied()
                                .find(|grandchild| pills.get(*grandchild).is_ok())
                        })
                    })
                });
                let Some(pill_entity) = pill_entity else {
                    continue;
                };
                let token = pills
                    .get(pill_entity)
                    .ok()
                    .and_then(|(_, _, _, style)| style.map(|style| style.token))
                    .unwrap_or(SemanticToken::SecondaryContainer);
                if let Ok((_, mut background, _, _)) = pills.get_mut(pill_entity) {
                    let base = scheme.color(token);
                    let desired = if anim.is_settled_unselected() {
                        Color::NONE
                    } else if anim.is_settled_selected() {
                        base
                    } else {
                        base.with_alpha(base.alpha() * anim.fade)
                    };
                    if background.0 != desired {
                        background.0 = desired;
                    }
                }
                let desired_scale = anim.scale();
                if let Ok(mut transform) = transforms.get_mut(pill_entity)
                    && transform.scale.x.to_bits() != desired_scale.to_bits()
                {
                    transform.scale.x = desired_scale;
                }
                if anim.is_settled_selected() && !anim.pill_token_active {
                    commands
                        .entity(pill_entity)
                        .insert(ThemeBackgroundColor::new(token));
                } else if !anim.is_settled_selected() && anim.pill_token_active {
                    commands
                        .entity(pill_entity)
                        .remove::<ThemeBackgroundColor>();
                }
                if let Ok((_, mut real_anim)) = selection_anims.get_mut(child) {
                    let token_active = pill_token_active_after(&anim);
                    if real_anim.pill_token_active != token_active {
                        real_anim.pill_token_active = token_active;
                    }
                }
            }
            drawer_variant.is_some_and(|variant| variant.is_modal()) && (progress > 0.0 || open)
        } else if is_bar {
            // Each destination's 500 ms controller advances from its current
            // value; the label value follows the behaviour (always shown,
            // always hidden, or the emphasized selection curve for
            // `onlyShowSelected`) and drives both the label fade and the
            // group shift.
            let behavior = label_behavior.copied().unwrap_or_default();
            // Flutter's delegate measures the label box (`navigation_bar.dart
            // :1129-1137`): the rendered label height plus its top
            // `labelPadding`. The crate keeps the 4 dp separation on the item
            // column, so the label extent is that gap plus the label node's
            // laid-out height. Before the first layout (or in a layout-less
            // host) fall back to the label token's line height, which is what
            // the rendered text measures.
            let token_label_height_dp = theme.as_deref().map_or(16.0, |theme| {
                // Label scaling clamps at 1.3 (Flutter
                // `navigation_bar.dart:31`), matching the
                // `TextScaler::clamped_max(1.3)` on spawned labels.
                bar_style
                    .map_or(
                        crate::foundations::typography::TypeScaleToken::LabelMedium,
                        |style| style.label_style,
                    )
                    .style()
                    .line_height_sp
                    * theme.effective_text_scale().min(1.3)
            });
            if let Ok(bar_children) = children.get(entity) {
                for child in bar_children.iter().copied() {
                    let anim_snapshot =
                        selection_anims.get_mut(child).ok().map(|(item, mut anim)| {
                            let selected = item.index == state.selected_index;
                            let mut next = *anim;
                            next.advance(dt_secs, reduced_motion, selected);
                            anim.set_if_neq(next);
                            (selected, *anim)
                        });
                    let Some((_, anim)) = anim_snapshot else {
                        continue;
                    };
                    if anim.disabled {
                        continue;
                    }
                    let label_value = match behavior {
                        Md3NavigationLabelBehavior::AlwaysShow => 1.0,
                        Md3NavigationLabelBehavior::AlwaysHide => 0.0,
                        Md3NavigationLabelBehavior::OnlyShowSelected => anim.label_eased(),
                    };
                    // Flutter centres the icon alone at animation 0 and the
                    // icon+label group at 1 (`navigation_bar.dart:1132-1138`).
                    let label = children.get(child).ok().and_then(|item_children| {
                        item_children
                            .iter()
                            .find(|item_child| labels.contains(**item_child))
                            .copied()
                    });
                    let group_shift_dp =
                        bar_group_shift_dp(label, &labels, label_value, token_label_height_dp);
                    if let Ok(item_children) = children.get(child) {
                        for &item_child in item_children {
                            if let Ok((pill_entity, mut pill_bg, mut pill_node, pill_style)) =
                                pills.get_mut(item_child)
                            {
                                let token = pill_style
                                    .copied()
                                    .map_or(SemanticToken::SecondaryContainer, |style| style.token);
                                apply_destination_pill_visual(
                                    pill_entity,
                                    &mut pill_bg,
                                    &mut pill_node,
                                    token,
                                    scheme.as_ref(),
                                    &anim,
                                    &mut commands,
                                );
                                if let Ok(grandchildren) = children.get(item_child)
                                    && grandchildren
                                        .iter()
                                        .any(|grandchild| icons.contains(*grandchild))
                                {
                                    // The pill hosts the glyph, so the pill
                                    // takes the shift and the glyph stays
                                    // centred inside it (Flutter draws the
                                    // indicator around the icon rect).
                                    apply_bar_group_shift(
                                        item_child,
                                        group_shift_dp,
                                        &mut transforms,
                                        &mut commands,
                                    );
                                }
                                continue;
                            }
                            if icons.contains(item_child) {
                                apply_bar_group_shift(
                                    item_child,
                                    group_shift_dp,
                                    &mut transforms,
                                    &mut commands,
                                );
                                continue;
                            }
                            // WP-13 (NAV-F4): custom destinations spawn
                            // no label node, so this `Ok` guard (like
                            // the icon checks above) simply skips them —
                            // their content stays always visible while
                            // the pill and selection still animate.
                            if behavior == Md3NavigationLabelBehavior::OnlyShowSelected
                                && let Ok((mut label_node, alpha, _)) = labels.get_mut(item_child)
                            {
                                if label_node.display != Display::Flex {
                                    label_node.display = Display::Flex;
                                }
                                if let Some(mut alpha) = alpha {
                                    if alpha.0.to_bits() != label_value.to_bits() {
                                        alpha.0 = label_value;
                                    }
                                } else {
                                    commands
                                        .entity(item_child)
                                        .insert(ThemeColorAlpha::new(label_value));
                                }
                                // The label moves with the pill so their
                                // distance stays Flutter's icon+label block.
                                apply_bar_group_shift(
                                    item_child,
                                    group_shift_dp,
                                    &mut transforms,
                                    &mut commands,
                                );
                            }
                        }
                    }
                    if let Ok((_, mut real_anim)) = selection_anims.get_mut(child) {
                        let token_active = pill_token_active_after(&anim);
                        if real_anim.pill_token_active != token_active {
                            real_anim.pill_token_active = token_active;
                        }
                    }
                }
            }
            false
        } else {
            continue;
        };

        // Md-nav WP-3 (NAV-19): the modal drawer's Dialog role is
        // symmetric — set while the drawer is open (the scrim mounts
        // below) and reset to Navigation as soon as `drawer_open`
        // flips false, mirroring the spawn-time assignment
        // (`is_modal() && open`), so accessibility tools never report
        // a closed drawer as a dialog while its scrim fades out.
        if is_drawer && let Some(meta) = a11y_meta.as_deref_mut() {
            let desired_role =
                if drawer_variant.is_some_and(|variant| variant.is_modal()) && state.drawer_open {
                    Md3A11yRole::Dialog
                } else {
                    Md3A11yRole::Navigation
                };
            if meta.role != desired_role {
                meta.role = desired_role;
            }
        }

        if show_scrim
            && !scrims.iter().any(|scrim| scrim.owner == entity)
            && let Ok(parent) = parents.get(entity)
        {
            // Modal drawers move the Dialog role onto the panel and carry
            // the stock barrier on the scrim; modal rails keep the role on
            // the scrim itself.
            // WP-10 (N-23): runtime scrims reuse the drawer's configured
            // alpha/colour when present. Without a style, drawers fall
            // back to Flutter's `Colors.black54` (0.54, `drawer.dart:694`;
            // md-nav WP-21-1, NAV-02) while modal rails keep the M3
            // scrim token (0.32).
            let (scrim_alpha, scrim_color) = drawer_scrim_style.map_or(
                (
                    if is_drawer {
                        NAVIGATION_DRAWER_SCRIM_OPACITY
                    } else {
                        NAVIGATION_SCRIM_OPACITY
                    },
                    Color::BLACK,
                ),
                |style| (style.alpha, style.color.unwrap_or(Color::BLACK)),
            );
            spawn_scrim_commands(
                &mut commands,
                entity,
                parent.parent(),
                1,
                !is_drawer,
                is_drawer,
                scrim_alpha,
                scrim_color,
                theme.as_deref(),
            );
            if is_drawer || is_rail {
                // Runtime modal open: install the same focus trap the
                // spawn path installs (drawer and, since WP-2, rail).
                // `spawn_scrim_commands` already installs it; repeating
                // the insert is idempotent.
                super::spawn::install_modal_trap_commands(&mut commands, entity);
                if is_drawer {
                    commands.queue(move |world: &mut bevy::ecs::world::World| {
                        if let Some(mut meta) = world.get_mut::<Md3A11yMeta>(entity) {
                            meta.role = Md3A11yRole::Dialog;
                        }
                    });
                }
            }
        }
    }
}

/// Syncs drawer edge-drag strips (see [`Md3NavigationDrawerEdgeStrip`]).
///
/// Visibility follows the owner's open state and transition progress, the
/// anchored edge follows the theme direction, and pickability tracks
/// visibility. Runs after [`sync_navigation_surface_state_system`] so the
/// transition progress it reads is this frame's. It is split out because the
/// surface sync already carries the maximum number of system parameters.
pub(crate) fn sync_navigation_drawer_edge_strips_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut edge_strips: Query<(
        Entity,
        &Md3NavigationDrawerEdgeStrip,
        &mut Node,
        Option<&Pickable>,
        Option<&mut Md3SafeAreaPolicy>,
    )>,
    drawer_states: Query<&Md3NavigationState, With<Md3NavigationDrawerMarker>>,
    mut drawer_transitions: Query<&mut Md3NavigationDrawerTransition>,
    placements: Query<&super::model::Md3NavigationDrawerPlacement>,
) {
    let is_rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    // The closed drawer's edge strip is a sibling of the panel (the panel is
    // `Display::None` at progress zero), so it is synced from its owner link
    // after the surface loop advanced the transition this frame. It stays
    // pickable only while closed — or while its own drag owns the gesture —
    // so a keyboard/programmatic open hides it immediately and it cannot
    // block panel interactions, exactly like Flutter swaps the dismissed
    // edge detector for the panel gesture detector (`drawer.dart:663-683`).
    // The anchored edge follows the theme direction in both placements.
    for (strip_entity, strip, mut node, pickable, safe_area_policy) in &mut edge_strips {
        let visible = drawer_states.get(strip.owner).is_ok_and(|state| {
            let progress = drawer_transitions
                .get_mut(strip.owner)
                .map_or(if state.drawer_open { 1.0 } else { 0.0 }, |transition| {
                    transition.progress()
                });
            strip.enabled && (strip.dragging || (progress <= 0.0 && !state.drawer_open))
        });
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        // WP-10 (F-09): the strip anchors to the placement edge, flipped
        // by RTL for start drawers.
        let strip_on_right = !placements
            .get(strip.owner)
            .copied()
            .unwrap_or_default()
            .docks_left(is_rtl);
        let (left, right) = if strip_on_right {
            (Val::Auto, Val::Px(0.0))
        } else {
            (Val::Px(0.0), Val::Auto)
        };
        if node.left != left {
            node.left = left;
        }
        if node.right != right {
            node.right = right;
        }
        // The strip width folds the start-side safe-area inset in
        // (`material/drawer.dart:653-661`); keeping the policy's
        // start edge aligned with the runtime direction lets the
        // safe-area sync widen from the correct viewport edge
        // (one frame of lag after a direction flip, like the
        // anchor swap above).
        if let Some(mut policy) = safe_area_policy
            && policy.start_on_left == strip_on_right
        {
            policy.start_on_left = !strip_on_right;
        }
        let desired = if visible {
            Pickable::default()
        } else {
            Pickable::IGNORE
        };
        if pickable != Some(&desired) {
            commands.entity(strip_entity).insert(desired);
        }
    }
}

/// Paints the Material state layer of navigation items and tabs on hover and
/// press, and advances the tab label colour blend.
///
/// `sync_bevy_ui_interaction_system` owns the flags
/// (`backend/bevy_ui/sync.rs:126-164`); before this system navigation items
/// only flipped [`Md3InteractionState`] without repainting. The overlay is the
/// M3 8 % hover / 10 % pressed state layer
/// ([`Md3InteractionState::state_layer_alpha`]). Tabs use `primary` on the
/// active tab and `onSurface` on inactive tabs for hover, exactly like
/// Flutter's `_TabBarDefaultsM3.overlayColor` (`material/tabs.dart`).
///
/// The system also runs *after* [`crate::foundations::theme::sync_theme_colors_system`],
/// so it owns the rendered [`TextColor`] of an in-flight tab label blend; the
/// [`ThemeTextColor`] token stays authoritative for theme changes.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive two-pass state-layer sync (items, then their pills)"
)]
pub(crate) fn sync_navigation_item_state_layer_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    time: Option<Res<Time>>,
    ticker_gate: TickerGate,
    policy: Option<Res<Md3FocusRingPolicy>>,
    mut commands: Commands,
    mut items: Query<
        (
            Entity,
            &mut BackgroundColor,
            Option<&Md3InteractionState>,
            Has<InteractionDisabled>,
            Has<Md3Disabled>,
            Option<&ThemeBackgroundColor>,
            Option<&Md3NavigationItem>,
            Option<&Md3TabItem>,
            Option<&Md3TabVariant>,
            Has<Md3Selected>,
            Has<Md3NavigationIndicator>,
            Has<Md3TabIndicatorFill>,
            Option<&Node>,
            Option<&Md3DestinationSelectionAnimation>,
            Option<&Md3DestinationOverlayStyle>,
        ),
        Or<(
            With<Md3NavigationItem>,
            With<Md3TabItem>,
            With<Md3NavigationIndicator>,
        )>,
    >,
    parents: Query<&ChildOf>,
    mut tab_texts: Query<(Entity, &mut Md3TabTextAnimation, &mut TextColor)>,
    ripples: Query<(), With<Md3RippleState>>,
) {
    let Some(theme) = theme else {
        return;
    };
    let scheme = resolve_scheme(&theme, scheme_cache.as_deref_mut());
    let on_surface = scheme.on_surface.to_srgba();
    // Pointer-acquired focus paints no focused layer (Flutter's touch
    // highlight mode), matching the ripple and focus-ring policies.
    let pointer_focus = policy.as_deref().is_some_and(|policy| policy.pointer_focus);
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());

    // WP-3 (N-21): bar and collapsed-rail items paint their state layer on
    // the indicator pill, not the whole item (Flutter restricts the
    // splash/highlight to the indicator rect, `navigation_bar.dart:638-645`).
    // Pass 1 records each such item's overlay and restores its own surface;
    // pass 2 paints it on the pill (legacy blend for items without an
    // overlay style, the overlay node for bar/rail items). Drawer rows
    // keep the item-level blend.
    let mut pill_alphas: std::collections::HashMap<Entity, f32> = std::collections::HashMap::new();
    for (
        entity,
        mut background,
        interaction,
        interaction_disabled,
        disabled,
        token,
        navigation_item,
        tab,
        tab_variant,
        selected,
        is_indicator,
        is_tab_indicator,
        node,
        selection_anim,
        overlay_style,
    ) in &mut items
    {
        let is_pill_only = is_indicator && navigation_item.is_none() && tab.is_none();
        if is_tab_indicator {
            continue;
        }
        // WP-10 (N-22): drawer items are their own pill; while their
        // 500 ms selection animation is in flight the surface sync owns
        // the background — painting the settled token colour here would
        // snap the fade.
        if is_indicator
            && navigation_item.is_some()
            && selection_anim.is_some_and(|anim| {
                !anim.disabled && !anim.is_settled_selected() && !anim.is_settled_unselected()
            })
        {
            continue;
        }
        let alpha = if interaction_disabled || disabled {
            0.0
        } else {
            interaction.map_or(0.0, |state| {
                let mut state = *state;
                if pointer_focus {
                    state.focused = false;
                }
                state.state_layer_alpha()
            })
        };
        if tab.is_some() {
            // A tab slot carrying the ripple runtime paints its state
            // layer and splash through the ripple material — Flutter's
            // `InkWell` highlight plus ink feature, exactly like every
            // other InkWell surface in the crate — so the instant
            // rectangle below must not composite a second layer on
            // top of it. Hand-built slots without the runtime keep
            // the rectangle.
            if ripples.contains(entity) {
                if background.0 != Color::NONE {
                    background.0 = Color::NONE;
                }
                continue;
            }
            // Flutter's primary TabBar resolves the overlay to `primary` for
            // the selected tab and `onSurface` for the others; the secondary
            // TabBar always uses `onSurface` (`_TabsPrimaryDefaultsM3` /
            // `_TabsSecondaryDefaultsM3` in `material/tabs.dart`).
            let pressed = interaction.is_some_and(|state| state.pressed);
            let primary_overlay =
                tab_variant.is_none_or(|variant| variant.0 == Md3TabsVariant::Primary);
            let base = if primary_overlay && (selected || pressed) {
                scheme.primary
            } else {
                scheme.on_surface
            };
            let desired = if alpha > 0.0 {
                base.with_alpha(alpha)
            } else {
                Color::NONE
            };
            if background.0 != desired {
                background.0 = desired;
            }
            continue;
        }
        if navigation_item.is_none() || is_pill_only {
            continue;
        }
        let base = token.map_or(Color::NONE, |token| scheme.color(token.0));
        // Bar and rail destinations paint their Flutter overlay on the
        // pill's overlay node
        // (`sync_navigation_destination_overlay_system`): the item
        // surface itself keeps its base colour, expanded rail rows
        // included (Flutter's rail highlight rect is the 56x32
        // indicator rect, `navigation_rail.dart:1037-1055`).
        if let Some(kind) = overlay_style.map(|style| style.kind)
            && kind != Md3DestinationOverlayKind::Drawer
        {
            if background.0 != base {
                background.0 = base;
            }
            continue;
        }
        let redirect_to_pill =
            node.is_some_and(|node| node.flex_direction == FlexDirection::Column);
        if redirect_to_pill {
            pill_alphas.insert(entity, alpha);
            if background.0 != base {
                background.0 = base;
            }
            continue;
        }
        let desired = if alpha > 0.0 {
            let overlay = Color::srgba(on_surface.red, on_surface.green, on_surface.blue, alpha);
            if base == Color::NONE {
                overlay
            } else {
                // Selected drawer items and expanded rail pills own a
                // `SecondaryContainer` background, so the state layer is
                // blended on top of the active colour instead of replacing it.
                base.mix(&overlay, alpha)
            }
        } else {
            base
        };
        if background.0 != desired {
            background.0 = desired;
        }
    }

    // Pass 2 (WP-3, N-21): blend the recorded overlay onto pill children.
    // The pill's current colour is the surface sync's animated base, so
    // hovering a selected pill tints it instead of replacing it.
    if !pill_alphas.is_empty() {
        for (
            entity,
            mut background,
            _,
            _,
            _,
            _token,
            navigation_item,
            tab,
            _,
            _selected,
            is_indicator,
            is_tab_indicator,
            _,
            _,
            _,
        ) in &mut items
        {
            if !is_indicator || is_tab_indicator || navigation_item.is_some() || tab.is_some() {
                continue;
            }
            let Some(parent) = parents.get(entity).ok().map(ChildOf::parent) else {
                continue;
            };
            let Some(alpha) = pill_alphas.get(&parent).copied() else {
                continue;
            };
            if alpha <= 0.0 {
                // No overlay: leave the pill to the surface sync, which
                // repaints its animated base every frame (restoring the
                // token colour here would override an in-flight fade).
                continue;
            }
            let overlay = Color::srgba(on_surface.red, on_surface.green, on_surface.blue, alpha);
            let base = background.0;
            let desired = if base == Color::NONE {
                overlay
            } else {
                base.mix(&overlay, alpha)
            };
            if background.0 != desired {
                background.0 = desired;
            }
        }
    }

    super::animation::sync_tab_text_animations(
        &mut tab_texts,
        &scheme,
        theme.reduced_motion,
        delta_secs,
        &ticker_gate,
        &mut commands,
    );
}

/// Closes a navigation overlay when `Escape` reaches a destination in it.
///
/// [`Md3KeyboardDismissed`] is emitted on the focused widget
/// (`src/core/a11y.rs`); the owning drawer or rail is the first ancestor that
/// carries [`Md3NavigationState`]. Dismissal releases both surface flags and
/// reports [`DismissReason::Escape`], mirroring the scrim's outside-click path.
///
/// WP-2 (N-28) gating: Escape only closes *modal* surfaces — a modal
/// drawer additionally honours `barrier_dismissible` (like the scrim
/// observers), and a non-modal rail or standard drawer ignores it.
pub(super) fn on_navigation_item_dismissed(
    dismissed: On<Md3KeyboardDismissed>,
    parents: Query<&ChildOf>,
    mut overlays: Query<(
        &mut Md3NavigationState,
        Has<Md3NavigationDrawerMarker>,
        Has<Md3NavigationRailMarker>,
        Option<&Md3NavigationDrawerVariant>,
        Option<&Md3NavigationRailMode>,
        Option<&super::model::Md3NavigationDrawerBarrier>,
    )>,
    mut commands: Commands,
) {
    let mut current = dismissed.entity;
    loop {
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
        let Ok((mut state, is_drawer, is_rail, drawer_variant, rail_mode, barrier)) =
            overlays.get_mut(current)
        else {
            continue;
        };
        let drawer_may_close = is_drawer
            && drawer_variant.is_some_and(|variant| variant.is_modal())
            && barrier.is_none_or(|barrier| barrier.dismissible);
        let rail_may_close = is_rail && rail_mode.is_some_and(|mode| mode.is_modal());
        let changed = (drawer_may_close && state.set_drawer_open(false))
            | (rail_may_close && state.set_rail_expanded(false));
        if changed {
            commands.trigger(Md3Dismissed {
                entity: current,
                reason: DismissReason::Escape,
            });
        }
        return;
    }
}
