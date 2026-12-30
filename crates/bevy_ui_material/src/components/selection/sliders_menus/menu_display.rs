//! Menu open/close display sync (WP-12/WP-29-1).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu_portal::popup_panel_position;
use super::menu_state::{
    Md3MenuAnchor, Md3MenuItemFade, Md3MenuItemIndex, Md3MenuKind, Md3MenuState, Md3MenuTransition,
    Md3PopupMenuPosition, initial_menu_scroll_offset_dp, menu_height_fraction, menu_item_opacity,
    menu_opacity_fraction, menu_panel_width_constraints_dp, menu_popup_width_fraction,
    menu_stepped_width_dp,
};
use super::menu_submenu::Md3SubmenuPanel;
use crate::core::events::Md3MenuOpened;
use crate::core::layout::Md3ScrollViewport;
use crate::foundations::breakpoints::Md3ViewportContext;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{StateLayerTokens, srgb_matched_color};
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::InputFocus;
use bevy::prelude::TextColor;
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, BorderColor, BoxShadow, ComputedNode, Display, Node, Overflow, ScrollPosition,
    UiGlobalTransform, Val,
};
use bevy::ui_widgets::MenuFocusState;
use bevy_ui_foundation::{OverlayPortal, ScrollViewState, TickerGate};

/// Advances menu open/close transitions and mirrors them into the popup.
///
/// The spawn snapshot is a one-shot `display` write, so direct state
/// mutations (application code, [`Md3MenuState::close`] called from a host)
/// never repainted the surface.
///
/// This system keeps the popup in lockstep: opening runs the kind's opening
/// controller (300 ms for popup menus, 500 ms for anchors/dropdowns,
/// instant for a `DropdownMenu` panel) with the panel height curve
/// `Cubic(.3, 0, 0, 1)`, the `Interval(0, 0.1)` opacity leg, and
/// staggered per-item fades; closing runs the kind's reverse (150 ms
/// for anchored menus, the popup route's 300 ms, instant for a
/// `DropdownMenu`) with the flipped emphasized-accelerate height
/// tween. Popup panels follow the popup route's own interval curves
/// instead (see `menu_height_fraction`).
///
/// The surface stays mounted (`Display::Flex`) for the whole closing run
/// and only unmounts when the controller settles at `0.0`.
///
/// Reduced Motion snaps the controller to its target.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive sync pass over transition, portal, and row fades"
)]
pub(crate) fn sync_menu_display_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    viewport_context: Option<Res<Md3ViewportContext>>,
    focus: Option<Res<InputFocus>>,
    mut menus: Query<(
        Entity,
        &mut Md3MenuState,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Md3MenuTransition,
        &Children,
        Option<&mut OverlayPortal>,
        Option<&mut MenuFocusState>,
        Option<&mut ScrollPosition>,
        Option<&mut ScrollViewState>,
        Option<&mut Md3ScrollViewport>,
        Option<&mut BoxShadow>,
    )>,
    mut rows: Query<(&Md3MenuItemIndex, &mut Md3MenuItemFade, &Children)>,
    mut texts: Query<&mut TextColor>,
    parents: Query<&ChildOf>,
    anchors: Query<(&ComputedNode, &UiGlobalTransform)>,
    submenu_panels: Query<(Entity, &Md3SubmenuPanel)>,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let theme_changed = theme
        .as_ref()
        .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);

    for (
        entity,
        mut state,
        mut node,
        mut background,
        mut border,
        mut transition,
        children,
        mut portal,
        mut menu_focus,
        mut scroll_position,
        mut scroll_view,
        mut md3_viewport,
        mut shadow,
    ) in &mut menus
    {
        // `TickerMode` gate (WP-27-3/C-L16, WP-29-1/ANIM-15): a muted
        // menu accrues its clock without writing the panel display,
        // height, opacity, row fades, portal, or `Md3MenuOpened`; the
        // resume step paints the wall-clock position in one frame.
        if !ticker_gate.allows(entity) {
            if dt_secs.is_finite() && dt_secs > 0.0 {
                transition.muted_elapsed_secs += dt_secs;
            }
            continue;
        }
        let dt_secs = if transition.muted_elapsed_secs > 0.0 {
            let accrued = std::mem::take(&mut transition.muted_elapsed_secs);
            if dt_secs.is_finite() {
                dt_secs + accrued
            } else {
                dt_secs
            }
        } else {
            dt_secs
        };
        // Issue #263: resolve and apply the effective height cap every
        // frame. A plain menu carries only its explicit cap; a
        // dropdown panel additionally carries the viewport-derived
        // margin its builder recorded before spawn (96 dp for a
        // `DropdownButton`, 0 dp for a `DropdownMenu`), so the cap
        // re-resolves when the window is resized after spawn. A host
        // write to `state.max_height` that differs from the last
        // applied value is adopted as a new explicit cap first.
        {
            if state.max_height != transition.applied_max_height_dp {
                state.explicit_max_height =
                    Md3MenuState::sanitized_explicit_max_height(state.max_height);
            }
            let viewport_height_dp = viewport_context
                .as_deref()
                .map_or(0.0, |context| context.height_dp);
            let effective_cap = state.resolved_max_height_dp(viewport_height_dp);
            state.max_height = effective_cap;
            transition.applied_max_height_dp = effective_cap;
            let capped_full_height = effective_cap.map_or(transition.uncapped_height_dp, |cap| {
                cap.min(transition.uncapped_height_dp)
            });
            if (transition.full_height_dp - capped_full_height).abs() > f32::EPSILON {
                transition.full_height_dp = capped_full_height;
            }
            let desired_max_height = effective_cap.map_or(Val::Auto, Val::Px);
            if node.max_height != desired_max_height {
                node.max_height = desired_max_height;
            }
            // Keep the foundation scroll extents (and the Md3 viewport
            // mirror) in step with the cap, following the spawn
            // convention (viewport = cap bounded by the content
            // extent), and clamp a now-out-of-range offset into the
            // shrunken range instead of leaving it past the end.
            let mut clamped_offset_y: Option<f32> = None;
            if let Some(scroll) = scroll_view.as_deref_mut() {
                let content_extent_y = scroll.content_extent.y;
                let viewport_extent_y = effective_cap
                    .map_or(content_extent_y, |cap| cap.min(content_extent_y).max(0.0));
                if (scroll.viewport_extent.y - viewport_extent_y).abs() > f32::EPSILON {
                    scroll.viewport_extent.y = viewport_extent_y;
                }
                let max_offset_y = (content_extent_y - viewport_extent_y).max(0.0);
                let clamped = scroll.offset.y.clamp(0.0, max_offset_y);
                if (scroll.offset.y - clamped).abs() > f32::EPSILON {
                    scroll.offset.y = clamped;
                    clamped_offset_y = Some(clamped);
                }
            }
            if let Some(viewport) = md3_viewport.as_deref_mut() {
                let content_extent_y = viewport.content_size.y;
                let viewport_extent_y = effective_cap
                    .map_or(content_extent_y, |cap| cap.min(content_extent_y).max(0.0));
                if (viewport.viewport_size.y - viewport_extent_y).abs() > f32::EPSILON {
                    viewport.viewport_size.y = viewport_extent_y;
                    // The viewport-component change re-projects its
                    // (host-input) offset into `ScrollPosition` this
                    // frame; seed it with the clamped live offset so
                    // the projection cannot reset the panel to the top.
                    if let Some(clamped) = clamped_offset_y {
                        viewport.offset.y = clamped;
                    }
                }
            }
            if let Some(clamped) = clamped_offset_y
                && let Some(scroll_position) = scroll_position.as_deref_mut()
                && scroll_position.0.y > clamped
            {
                scroll_position.0.y = clamped;
            }
        }

        // WP-A01: mirror the open state into the native focus lifecycle
        // (see `menu_focus::mirror_menu_focus_state`).
        super::menu_focus::mirror_menu_focus_state(
            entity,
            &mut state,
            &mut transition,
            menu_focus.as_deref_mut(),
            focus.as_deref().and_then(InputFocus::get),
            &submenu_panels,
            &parents,
            &mut commands,
        );

        // WP-12: announce the closed→open edge exactly once
        // (`Md3MenuOpened`, Flutter `onOpened`/`onOpen`) and scroll the
        // `initialValue` row into view (`Scrollable.ensureVisible`,
        // `popup_menu.dart:992-995,1026-1028`). The latch clears on
        // close so every later open announces (and re-scrolls) again;
        // menus spawned open start latched and stay silent.
        if state.is_open() {
            if !transition.announced_open {
                transition.announced_open = true;
                commands.trigger(Md3MenuOpened { entity });
                if let Some(selected) = state.initial_selected_index {
                    let pad_px = |value: Val| match value {
                        Val::Px(px) => px,
                        _ => 0.0,
                    };
                    let inner_height = (transition.full_height_dp
                        - pad_px(node.padding.top)
                        - pad_px(node.padding.bottom))
                    .max(0.0);
                    let offset = initial_menu_scroll_offset_dp(
                        &state.items,
                        selected,
                        state.gap_dp,
                        inner_height,
                        state.resolved_item_height_dp(),
                    );
                    if offset > 0.0
                        && let Some(scroll) = scroll_position.as_mut()
                    {
                        scroll.0.y = offset;
                    }
                }
            }
        } else {
            transition.announced_open = false;
        }

        let opening = state.is_open();
        let target = f32::from(u8::from(opening));
        let was_settled = (transition.raw - target).abs() <= f32::EPSILON;
        // F34: durations follow the surface kind (PopupMenu 300 ms both
        // ways, MenuAnchor/Dropdown 500 ms open / 150 ms close,
        // DropdownMenu instant); stored on the transition at spawn. A
        // zero duration snaps to the target in one frame, like Flutter's
        // `Duration.zero` controller for an unanimated anchor.
        let open_duration = transition.open_duration_secs;
        let close_duration = transition.close_duration_secs;
        if reduced_motion || !dt_secs.is_finite() {
            transition.raw = target;
        } else if opening {
            if open_duration > 0.0 && open_duration.is_finite() {
                transition.raw = (transition.raw + dt_secs.max(0.0) / open_duration).min(1.0);
            } else {
                transition.raw = target;
            }
        } else if close_duration > 0.0 && close_duration.is_finite() {
            transition.raw = (transition.raw - dt_secs.max(0.0) / close_duration).max(0.0);
        } else {
            transition.raw = target;
        }
        // Entity-anchored panels carry a foundation `OverlayPortal` for
        // positioning; its `open` mirrors *mounted* (animating or open) so
        // the portal display sync never collapses the closing animation,
        // and its placement offset follows the runtime state offset.
        let direction = theme
            .as_deref()
            .map_or(LayoutDirection::Ltr, |theme| theme.direction);
        if let Some(portal) = portal.as_mut() {
            let mounted = transition.raw > 0.0 || opening;
            if portal.open != mounted {
                portal.open = mounted;
            }
            if let Some(placement) = portal.anchor_placement {
                let desired = if submenu_panels.get(entity).is_ok() {
                    super::menu_submenu::submenu_node_portal_placement(direction, &node)
                } else {
                    let mut desired = state.portal_placement(direction);
                    // WP-12/M8: PopupMenu surfaces open *over* their button
                    // by default (`popup_menu_theme.dart:102-106`): the
                    // panel's top edge aligns with the anchor's top edge
                    // (`popup_menu.dart:1656-1667`), so the below-anchor
                    // placement shifts up by the anchor height (known only
                    // after layout, hence resolved here per frame).
                    // `Under` keeps the below-anchor placement unchanged.
                    if transition.kind == Md3MenuKind::PopupMenu
                        && state.popup_position == Md3PopupMenuPosition::Over
                        && let Md3MenuAnchor::Entity(anchor_entity) = state.anchor
                        && let Ok((anchor_computed, _)) = anchors.get(anchor_entity)
                    {
                        desired.offset.y = f32::mul_add(
                            anchor_computed.size().y,
                            -anchor_computed.inverse_scale_factor,
                            desired.offset.y,
                        );
                    }
                    desired
                };
                if placement != desired {
                    portal.anchor_placement = Some(desired);
                }
            }
        }
        let settled = (transition.raw - target).abs() <= f32::EPSILON;
        let active = !was_settled || !settled;

        let display = if transition.raw > 0.0 || target > 0.0 {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        // Positioning (F32): entity-anchored panels are placed by their
        // foundation `OverlayPortal` (below the anchor + flip-to-fit
        // clamp), so this sync only contributes the width constraints —
        // the anchor-width floor, capped at the anchor width when
        // `cross_axis_unconstrained` is false (WP-11/M16). Cursor panels
        // keep the crate's parent-relative cursor coordinates (portal
        // explicit positions are global, `OverlayOpenPosition`),
        // clamped into the parent rect by `popup_panel_position`.
        if let Some((left, top, anchor_width)) = popup_panel_position(
            state.anchor,
            state.effective_offset(direction),
            entity,
            &parents,
            &anchors,
        ) {
            if matches!(state.anchor, Md3MenuAnchor::Cursor(_)) {
                let next_left = Val::Px(left);
                if node.left != next_left {
                    node.left = next_left;
                }
                let next_top = Val::Px(top);
                if node.top != next_top {
                    node.top = next_top;
                }
            }
            if let Some(anchor_width) = anchor_width {
                let (min_width, max_width) = menu_panel_width_constraints_dp(
                    transition.kind,
                    anchor_width,
                    state.cross_axis_unconstrained,
                );
                let next_min = Val::Px(min_width);
                if node.min_width != next_min {
                    node.min_width = next_min;
                }
                let next_max = max_width.map_or(Val::Auto, Val::Px);
                if node.max_width != next_max {
                    node.max_width = next_max;
                }
            }
        }
        // WP-27-2/F29: `PopupMenu` panels snap their laid-out width up
        // to the 56 dp step grid (`IntrinsicWidth(stepWidth: 56)`,
        // `popup_menu.dart:759-763`) inside the 112–280 dp clamp.
        // The previous layout's measured width feeds the next 168/
        // 224/280 dp floor, converging on the stepped width in one
        // extra frame; constrained (anchor-tight) panels keep their
        // exact cap instead.
        if transition.kind.clamps_width()
            && state.cross_axis_unconstrained
            && settled
            && let Ok((computed, _)) = anchors.get(entity)
        {
            // Settled-only: mid-animation the computed width is the
            // width-factored box, which must not feed the step grid.
            let measured_dp = computed.size().x * computed.inverse_scale_factor;
            if measured_dp > 0.0 {
                transition.measured_width_dp = measured_dp;
                let next_min = Val::Px(menu_stepped_width_dp(measured_dp));
                if node.min_width != next_min {
                    node.min_width = next_min;
                }
            }
        }
        if settled && node.height != Val::Auto {
            node.height = Val::Auto;
            node.width = Val::Auto;
            // WP-13/SCROLL-17: a settled panel scrolls its (possibly
            // `max_height`-capped) content through the foundation root
            // instead of painting rows past the panel box. Uncapped
            // panels size to their content, so nothing scrolls.
            node.overflow = Overflow::scroll_y();
        }
        // The transition snapshot colours were resolved at spawn; on a
        // theme change re-resolve them (and the disabled-row backdrop
        // below) so the panel does not keep the old scheme's palette.
        // Gated on the theme change itself, and placed before the
        // settled-menu gate below: a settled panel is inactive, so
        // the fade loop never runs for it again.
        let disabled_row_color = if theme_changed {
            theme.as_deref().map(|theme| {
                let scheme = theme.color_scheme();
                transition.surface_color = crate::foundations::elevation::apply_surface_tint(
                    scheme.color(transition.background_token),
                    transition.surface_tint_color,
                    transition.elevation_dp,
                );
                transition.border_color = transition.side_color.unwrap_or_else(|| {
                    transition
                        .border_token
                        .map_or(bevy::prelude::Color::NONE, |token| scheme.color(token))
                });
                let (highlight, hover, pressed, focused) = super::menu_state::menu_row_colors(
                    transition.kind,
                    scheme.color(SemanticToken::OnSurface),
                    transition.surface_color,
                );
                transition.highlight_color = highlight;
                transition.hover_color = hover;
                transition.pressed_color = pressed;
                transition.focused_color = focused;
                let backdrop = transition
                    .background_override
                    .unwrap_or_else(|| scheme.color(transition.background_token));
                srgb_matched_color(
                    scheme.color(SemanticToken::OnSurface),
                    backdrop,
                    StateLayerTokens::DISABLED_CONTENT,
                )
            })
        } else {
            None
        };
        if let Some(disabled_color) = disabled_row_color {
            for row_child in children.iter().copied() {
                let Ok((_, mut fade, row_children)) = rows.get_mut(row_child) else {
                    continue;
                };
                if fade.base_alpha < 1.0 {
                    fade.base_alpha = disabled_color.alpha();
                    for grandchild in row_children.iter().copied() {
                        if let Ok(mut color) = texts.get_mut(grandchild) {
                            color.0 = disabled_color;
                        }
                    }
                }
            }
        }
        if !active {
            continue;
        }

        let count = state.items.len();
        if settled {
            background.0 = transition.surface_color;
            *border = BorderColor::all(transition.border_color);
            if node.width != Val::Auto {
                node.width = Val::Auto;
            }
            // Restore the elevation shadow's base alphas (the fade
            // scaled them while animating), capturing them on the
            // first settled frame.
            if let Some(shadow) = shadow.as_deref_mut() {
                if transition.shadow_count > 0 {
                    for (index, style) in shadow.0.iter_mut().enumerate().take(4) {
                        if index < usize::from(transition.shadow_count) {
                            style.color =
                                style.color.with_alpha(transition.shadow_base_alpha[index]);
                        }
                    }
                } else {
                    transition.shadow_count = u8::try_from(shadow.0.len().min(4)).unwrap_or(4);
                    for (index, style) in shadow.0.iter().take(4).enumerate() {
                        transition.shadow_base_alpha[index] = style.color.alpha();
                    }
                }
            }
        } else {
            let height_fraction =
                menu_height_fraction(transition.raw, opening, transition.kind, count);
            node.height = Val::Px((transition.full_height_dp * height_fraction).max(0.0));
            node.overflow = Overflow::clip();
            // Popup panels also animate their width factor
            // (`popup_menu.dart:772`): the visible box grows from the
            // panel's left edge at the stepped full width. The full
            // width is captured from the settled layout (or the first
            // laid-out frame while `width` is still `Auto`).
            if transition.kind == Md3MenuKind::PopupMenu {
                if transition.measured_width_dp <= 0.0
                    && node.width == Val::Auto
                    && let Ok((computed, _)) = anchors.get(entity)
                {
                    let measured = computed.size().x * computed.inverse_scale_factor;
                    if measured > 0.0 {
                        transition.measured_width_dp = measured;
                    }
                }
                if transition.measured_width_dp > 0.0 {
                    let width_fraction = menu_popup_width_fraction(transition.raw, opening, count);
                    let animated_width = (transition.measured_width_dp * width_fraction).max(0.0);
                    node.width = Val::Px(animated_width);
                    // The 112 dp minimum would clamp the factored box
                    // back to full width; Flutter's widthFactor box
                    // shrinks below the child's minimum.
                    node.min_width = Val::Px(animated_width);
                }
            }
            let opacity = menu_opacity_fraction(transition.raw, opening, transition.kind);
            background.0 = transition
                .surface_color
                .with_alpha(transition.surface_color.alpha() * opacity);
            // Flutter fades the whole Material as one composited layer
            // (shadow included), so the panel surface is opaque inside
            // that layer and the shadow never darkens the interior.
            // Bevy paints the shadow behind the translucent panel
            // background, where it would show through at half strength
            // (measured interior (207,202,209) against Flutter
            // (247,241,249) at 50 ms into the popup opening with the
            // shadow at full alpha, (223,218,225) with it scaled by the
            // opacity once). Scaling it by opacity squared (the fade
            // applied twice, once for the layer and once for the
            // surface showing through it) keeps the exterior shadow
            // close while the interior stays light; the button under
            // the translucent panel still shows through, as in Flutter.
            if transition.shadow_count == 0
                && let Some(shadow) = shadow.as_deref()
            {
                transition.shadow_count = u8::try_from(shadow.0.len().min(4)).unwrap_or(4);
                for (index, style) in shadow.0.iter().take(4).enumerate() {
                    transition.shadow_base_alpha[index] = style.color.alpha();
                }
            }
            if transition.shadow_count > 0
                && let Some(shadow) = shadow.as_deref_mut()
            {
                for (index, style) in shadow.0.iter_mut().enumerate().take(4) {
                    if index < usize::from(transition.shadow_count) {
                        style.color = style
                            .color
                            .with_alpha(transition.shadow_base_alpha[index] * opacity * opacity);
                    }
                }
            }
            *border = BorderColor::all(
                transition
                    .border_color
                    .with_alpha(transition.border_color.alpha() * opacity),
            );
        }

        // Per-item stagger: fade every text in the row by the item's slice
        // of the controller run.
        let child_entities: Vec<Entity> = children.iter().copied().collect();
        for child in child_entities {
            let Ok((index_marker, mut fade, row_children)) = rows.get_mut(child) else {
                continue;
            };
            let _ = index_marker;
            let opacity =
                menu_item_opacity(transition.raw, opening, fade.index, count, transition.kind);
            // Disabled rows (base alpha below full opacity) re-solve
            // their tint for the new scheme on the theme-change
            // frame: store the fresh alpha so later fade frames keep
            // it, and paint the fresh RGB through this frame's write.
            let row_disabled = fade.base_alpha < 1.0;
            if row_disabled && let Some(disabled_color) = disabled_row_color {
                fade.base_alpha = disabled_color.alpha();
            }
            let base_alpha = fade.base_alpha;
            let row_children: Vec<Entity> = row_children.iter().copied().collect();
            for grandchild in row_children {
                if let Ok(mut color) = texts.get_mut(grandchild) {
                    color.0 = if row_disabled && let Some(disabled_color) = disabled_row_color {
                        disabled_color.with_alpha(base_alpha * opacity)
                    } else {
                        color.0.with_alpha(base_alpha * opacity)
                    };
                }
            }
        }
    }
}
