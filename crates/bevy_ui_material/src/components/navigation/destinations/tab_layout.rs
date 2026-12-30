//! Measured tab layout and indicator geometry helpers.

use super::animation::{elastic_accelerate, elastic_decelerate};
use super::model::{
    Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3TabsStyle, Md3TabsVariant, TAB_ICON_SIZE_DP,
    TAB_MIN_WIDTH_DP, TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP,
};
use super::tabs::{Md3TabItem, Md3TabLabel};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::ThemeBackgroundColor;
use crate::{f32_to_usize, usize_to_f32};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query};
use bevy::math::Affine2;
use bevy::ui::{ComputedNode, Node, UiGlobalTransform, Val};
use bevy_ui_foundation::numeric::positive_or;

/// One measured tab rectangle in strip coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TabLayoutRect {
    /// Zero-based tab index.
    pub(super) index: usize,
    /// Physical left edge inside the strip (mirrored for RTL).
    pub(super) left: f32,
    /// Measured (or unified-fallback) tab width.
    pub(super) width: f32,
    /// Measured label text width in dp (`0.0` when unmeasured, WP-7 N-16).
    pub(super) label_width: f32,
}

/// Measured layout of every tab in a strip, in physical strip coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TabLayout {
    /// Tab rectangles sorted by index.
    pub(super) rects: Vec<TabLayoutRect>,
    /// Total content width the rectangles live in.
    pub(super) content_width: f32,
    /// Leading inset of the first tab inside the content: the measured
    /// distance from the content's leading edge to tab 0's leading
    /// edge (scroll padding plus any start-offset spacer), or `0.0`
    /// for the unmeasured fallback whose rectangles accumulate from
    /// the content origin.
    pub(super) leading_offset_dp: f32,
}

impl TabLayout {
    /// Returns the rect of tab `index`, if present.
    pub(super) fn rect_for(&self, index: usize) -> Option<&TabLayoutRect> {
        self.rects.iter().find(|rect| rect.index == index)
    }

    /// Returns the resting indicator `(left, width)` of tab `index`.
    ///
    /// `label_padding_dp` only shapes the placeholder of a secondary label
    /// indicator that has not been measured yet; `indicator_padding_x_dp`
    /// deflates the resulting rect on both sides like Flutter's
    /// `indicatorPadding` (`material/tabs.dart:619-629`).
    pub(super) fn indicator_rect_for(
        &self,
        index: usize,
        variant: Md3TabsVariant,
        size: Option<Md3TabIndicatorSize>,
        label_padding_dp: f32,
        indicator_padding_x_dp: f32,
    ) -> Option<(f32, f32)> {
        let rect = self.rect_for(index)?;
        let width = indicator_width_dp(
            rect,
            variant,
            size,
            label_padding_dp,
            indicator_padding_x_dp,
        );
        Some(((rect.width - width).mul_add(0.5, rect.left), width))
    }
}

/// Returns the resting indicator width for `rect` (WP-7, N-16;
/// md-nav WP-1, NAV-01).
///
/// The effective size follows the variant default when `size` is unset
/// (primary → label, secondary → tab; Flutter's
/// `_TabsPrimaryDefaultsM3`/`_TabsSecondaryDefaultsM3` defaults,
/// `material/tabs.dart:2798` and `:2877`).
///
/// Label size trims to the measured label width; only an unmeasured label
/// (`label_width == 0`) falls back to the tab geometry. Tab size always
/// uses the tab geometry: Flutter's `indicatorRect` only adjusts the rect
/// in its label branch (`material/tabs.dart:610-618`); the tab branch
/// keeps the whole tab slot (`tabLeft..tabRight` from the tab offsets,
/// `:606-607`), for primary and secondary strips alike, deflated only by
/// `indicatorPadding` (`:619-629`). The secondary default is tab size
/// (`_TabsSecondaryDefaultsM3`, `:2877`), so its line spans the slot —
/// the label padding does not inset it.
pub(super) const fn indicator_width_dp(
    rect: &TabLayoutRect,
    variant: Md3TabsVariant,
    size: Option<Md3TabIndicatorSize>,
    label_padding_dp: f32,
    indicator_padding_x_dp: f32,
) -> f32 {
    let tab_width = rect.width;
    let label_sized = match size {
        Some(Md3TabIndicatorSize::Label) => true,
        Some(Md3TabIndicatorSize::Tab) => false,
        None => matches!(variant, Md3TabsVariant::Primary),
    };
    let pad = positive_or(indicator_padding_x_dp, 0.0);
    let base = if label_sized && rect.label_width > 0.0 {
        rect.label_width.min(tab_width).max(0.0)
    } else if label_sized {
        // Unmeasured label: keep the pre-layout placeholder (Flutter
        // always has a laid-out `Tab` width, so this only covers the
        // frames before the first measurement lands).
        match variant {
            Md3TabsVariant::Primary => tab_width.min(TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP),
            Md3TabsVariant::Secondary => {
                let label_pad = positive_or(label_padding_dp, 0.0);
                2.0f32.mul_add(-label_pad, tab_width).max(0.0)
            }
        }
    } else {
        tab_width.max(0.0)
    };
    // Flutter deflates the indicator rect by `indicatorPadding` on both
    // sides (`material/tabs.dart:619-629`; md-nav WP-12, NAV-14).
    2.0f32.mul_add(-pad, base).max(0.0)
}

/// Leading inset of tab 0 inside the content (see
/// [`TabLayout::leading_offset_dp`]): in RTL the rectangles are
/// mirrored, so the inset is measured back from the content's end edge.
fn leading_offset_dp(rects: &[TabLayoutRect], content_width: f32, rtl: bool) -> f32 {
    rects.first().map_or(0.0, |first| {
        let raw = if rtl {
            content_width - (first.left + first.width)
        } else {
            first.left
        };
        raw.max(0.0)
    })
}

/// Builds the measured tab layout of `strip`.
///
/// Left edges come from measured `UiGlobalTransform` offsets relative to the
/// strip when every tab reports one and the offsets are monotonic in index
/// order; otherwise they are summed widths in index order.
///
/// Unmeasured tabs share one unified fallback between the slide and the
/// scroll: the declared content width is distributed over them when the host
/// declares one, and the 90 dp Material minimum otherwise (headless hosts).
///
/// RTL rectangles always live in logical (from-start) coordinates:
/// measured globals are physical, so in RTL they are mirrored
/// inside the content width after the leading inset is read from
/// the physical rects.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive measured-layout pass: globals measure, unmeasured fallback, and logical mirroring"
)]
pub(super) fn build_tab_layout(
    strip: Entity,
    strip_node: &ComputedNode,
    children: &Query<&Children>,
    tab_nodes: &Query<(&Md3TabItem, &ComputedNode)>,
    globals: &Query<&UiGlobalTransform>,
    label_nodes: &Query<(Entity, &ComputedNode), bevy::ecs::query::With<Md3TabLabel>>,
    rtl: bool,
    content_hint: f32,
) -> Option<TabLayout> {
    // The start of the content. The translation of a node is its center.
    let strip_global_x = globals.get(strip).ok().map(|global| {
        Affine2::from(*global).translation.x
            - strip_node.size().x / 2.0
            - strip_node.scroll_position.x
    });
    let mut slot_entities = Vec::new();
    for child in children.get(strip).ok()?.iter().copied() {
        if tab_nodes.get(child).is_ok() {
            slot_entities.push(child);
        } else if let Ok(grandchildren) = children.get(child) {
            slot_entities.extend(
                grandchildren
                    .iter()
                    .copied()
                    .filter(|grandchild| tab_nodes.get(*grandchild).is_ok()),
            );
        }
    }
    let mut tabs: Vec<(usize, f32, Option<f32>, f32)> = slot_entities
        .into_iter()
        .filter_map(|child| {
            let (item, computed) = tab_nodes.get(child).ok()?;
            let inverse = computed.inverse_scale_factor;
            let width = (computed.size() * inverse).x;
            let global_left = match (strip_global_x, globals.get(child).ok()) {
                (Some(strip_x), Some(global)) => {
                    let left = Affine2::from(*global).translation.x - computed.size().x / 2.0;
                    Some((left - strip_x) * inverse)
                }
                _ => None,
            };
            // WP-7 (N-16): measured label width via the content child.
            // An icon-only tab has no text node to measure, but Flutter's
            // label-size rect is the `Tab` widget itself
            // (`material/tabs.dart:610-618`), i.e. its 24 dp icon, so the
            // icon width stands in as the label width (primary's fallback
            // already assumed 24 dp; secondary label size needs it too).
            let mut label_width = if item.icon.is_some() {
                TAB_ICON_SIZE_DP
            } else {
                0.0f32
            };
            if let Ok(content_children) = children.get(child) {
                for content in content_children.iter().copied() {
                    if let Ok(text_children) = children.get(content) {
                        for text in text_children.iter().copied() {
                            if let Ok((_, label_computed)) = label_nodes.get(text) {
                                label_width =
                                    (label_computed.size() * label_computed.inverse_scale_factor).x;
                            }
                        }
                    }
                }
            }
            Some((item.index, width, global_left, label_width))
        })
        .collect();
    if tabs.is_empty() {
        return None;
    }
    tabs.sort_by_key(|(index, _, _, _)| *index);
    let measured: f32 = tabs.iter().map(|(_, width, _, _)| width.max(0.0)).sum();
    let unmeasured = tabs.iter().filter(|(_, width, _, _)| *width <= 0.0).count();
    let declared = content_hint.max(0.0);
    let fallback = if unmeasured == 0 {
        0.0
    } else if declared > measured {
        (declared - measured) / usize_to_f32(unmeasured)
    } else {
        TAB_MIN_WIDTH_DP
    };
    let widths: Vec<f32> = Vec::from_fn(tabs.len(), |index| {
        if tabs[index].1 > 0.0 {
            tabs[index].1
        } else {
            fallback
        }
    });
    let content_width = if declared > 0.0 {
        declared
    } else {
        widths.iter().sum()
    };
    let use_globals = tabs.len() > 1
        && tabs.iter().all(|(_, _, global, _)| global.is_some())
        && tabs.windows(2).all(|pair| {
            let a = pair[0].2.unwrap_or(0.0);
            let b = pair[1].2.unwrap_or(0.0);
            if rtl { a > b + 0.01 } else { b > a + 0.01 }
        });
    let mut accumulated = 0.0;
    let rects: Vec<TabLayoutRect> = Vec::from_fn(tabs.len(), |position| {
        let (index, _, global_left, label_width) = tabs[position];
        let width = widths[position];
        let left = if use_globals {
            global_left.unwrap_or(0.0)
        } else {
            accumulated
        };
        accumulated += width;
        TabLayoutRect {
            index,
            left,
            width,
            label_width,
        }
    });
    // Rects always live in logical (from-start) coordinates: the
    // fallback accumulation above builds them directly, and
    // measured globals are mirrored into the same frame below. The
    // leading inset is read from the physical rects first (in RTL
    // it is the space beyond tab 0 at the content's end edge); the
    // unmeasured fallback has no inset to read.
    let leading_offset_dp = if rtl && !use_globals {
        0.0
    } else {
        leading_offset_dp(&rects, content_width, rtl)
    };
    let rects = if rtl && use_globals {
        rects
            .into_iter()
            .map(|rect| TabLayoutRect {
                left: content_width - (rect.left + rect.width),
                ..rect
            })
            .collect()
    } else {
        rects
    };
    Some(TabLayout {
        rects,
        content_width,
        leading_offset_dp,
    })
}

/// Returns the indicator rect at fractional tab position `value`, lerping
/// piecewise between the adjacent tabs around it (Flutter's linear effect),
/// or stretching the edges asymmetrically in elastic mode.
pub(super) fn indicator_rect_at_value(
    layout: &TabLayout,
    value: f32,
    target: f32,
    variant: Md3TabsVariant,
    mode: Md3TabIndicatorAnimation,
    size: Option<Md3TabIndicatorSize>,
    label_padding_dp: f32,
    indicator_padding_x_dp: f32,
) -> Option<(f32, f32)> {
    let min_index = layout.rects.iter().map(|rect| rect.index).min()?;
    let max_index = layout.rects.iter().map(|rect| rect.index).max()?;
    if min_index == max_index {
        return layout.indicator_rect_for(
            min_index,
            variant,
            size,
            label_padding_dp,
            indicator_padding_x_dp,
        );
    }
    let value = value.clamp(usize_to_f32(min_index), usize_to_f32(max_index));
    let forward = target >= value;
    let (from_index, to_index, fraction) = if forward {
        let lo = f32_to_usize(value.floor());
        if lo >= max_index {
            (max_index, max_index, 0.0)
        } else {
            (lo, lo + 1, value - usize_to_f32(lo))
        }
    } else {
        let hi = f32_to_usize(value.ceil());
        if hi <= min_index {
            (min_index, min_index, 0.0)
        } else {
            (hi, hi - 1, usize_to_f32(hi) - value)
        }
    };
    let (a_left, a_width) = layout.indicator_rect_for(
        from_index,
        variant,
        size,
        label_padding_dp,
        indicator_padding_x_dp,
    )?;
    let (b_left, b_width) = layout.indicator_rect_for(
        to_index,
        variant,
        size,
        label_padding_dp,
        indicator_padding_x_dp,
    )?;
    match mode {
        Md3TabIndicatorAnimation::Linear => {
            let left = f32::mul_add(b_left - a_left, fraction, a_left);
            let width = f32::mul_add(b_width - a_width, fraction, a_width);
            Some((left, width.max(0.0)))
        }
        Md3TabIndicatorAnimation::Elastic => {
            // Rects are logical (from-start), so movement direction
            // is the index direction itself; the leading edge
            // accelerates while the trailing edge decelerates
            // (`tabs.dart:732-762`, indexIsChanging branch). The
            // physical mirror happens at paint time in the slot.
            let moving_right = forward;
            let (left_fraction, right_fraction) = if moving_right {
                (elastic_accelerate(fraction), elastic_decelerate(fraction))
            } else {
                (elastic_decelerate(fraction), elastic_accelerate(fraction))
            };
            let left = f32::mul_add(b_left - a_left, left_fraction, a_left);
            let a_right = a_left + a_width;
            let b_right = b_left + b_width;
            let right = f32::mul_add(b_right - a_right, right_fraction, a_right);
            Some((left, (right - left).max(0.0)))
        }
    }
}

/// Returns the indicator rect of a tap-initiated elastic slide at
/// fractional controller `value` between integer tabs `from_index`
/// (`TabController.previousIndex`) and `to_index` (`TabController.index`).
///
/// This is Flutter's `indexIsChanging` branch of
/// `_IndicatorPainter._applyElasticEffect` (`material/tabs.dart`): the
/// rect lerps directly between the two endpoint rects — across however
/// many tabs the jump spans — with the overall change progress
/// `1 − |to − value| / |to − from|` feeding the decelerating trailing
/// edge and the accelerating leading edge. A two-tab jump therefore
/// stretches across the whole distance instead of passing piecewise
/// through the intermediate tab the way the linear effect (and a pager
/// drag) does.
pub(super) fn indicator_rect_elastic_tap(
    layout: &TabLayout,
    from_index: usize,
    to_index: usize,
    value: f32,
    variant: Md3TabsVariant,
    size: Option<Md3TabIndicatorSize>,
    label_padding_dp: f32,
    indicator_padding_x_dp: f32,
) -> Option<(f32, f32)> {
    let (a_left, a_width) = layout.indicator_rect_for(
        from_index,
        variant,
        size,
        label_padding_dp,
        indicator_padding_x_dp,
    )?;
    let (b_left, b_width) = layout.indicator_rect_for(
        to_index,
        variant,
        size,
        label_padding_dp,
        indicator_padding_x_dp,
    )?;
    if from_index == to_index {
        return Some((a_left, a_width));
    }
    let delta = (usize_to_f32(to_index) - usize_to_f32(from_index)).abs();
    let progress_left = if delta > 0.0 {
        ((usize_to_f32(to_index) - value).abs() / delta).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let tab_change_progress = 1.0 - progress_left;
    // Logical rects: increasing indices move right in the logical
    // frame, like the piecewise elastic branch above.
    let moving_right = usize_to_f32(to_index) >= value;
    let (left_fraction, right_fraction) = if moving_right {
        (
            elastic_accelerate(tab_change_progress),
            elastic_decelerate(tab_change_progress),
        )
    } else {
        (
            elastic_decelerate(tab_change_progress),
            elastic_accelerate(tab_change_progress),
        )
    };
    let left = f32::mul_add(b_left - a_left, left_fraction, a_left);
    let a_right = a_left + a_width;
    let b_right = b_left + b_width;
    let right = f32::mul_add(b_right - a_right, right_fraction, a_right);
    Some((left, (right - left).max(0.0)))
}

/// Writes an in-flight indicator rect into `node`.
///
/// `center` is relative to the host slot's logical (from-start)
/// left edge; in RTL the slot's physical left edge is its logical
/// right edge, so the centre mirrors within the host width.
pub(super) fn set_tab_indicator_slide_geometry(
    node: &mut Node,
    variant: Md3TabsVariant,
    center: f32,
    width: f32,
    host_width: f32,
    rtl: bool,
) {
    let center = if rtl { host_width - center } else { center };
    let width = width.max(0.0);
    node.width = Val::Px(width);
    node.margin.left = Val::Px(0.0);
    node.right = Val::Auto;
    match variant {
        Md3TabsVariant::Primary => {
            node.left = Val::Px(center);
            node.margin.left = Val::Px(-width * 0.5);
        }
        Md3TabsVariant::Secondary => {
            node.left = Val::Px(width.mul_add(-0.5, center));
        }
    }
}

/// Restores the resting indicator geometry of `variant` (WP-7, N-16):
/// label-size indicators rest at their measured label width when the
/// host tab `rect` is known.
pub(super) fn reset_tab_indicator_node(
    node: &mut Node,
    variant: Md3TabsVariant,
    size: Option<Md3TabIndicatorSize>,
    rect: Option<&TabLayoutRect>,
    label_padding_dp: f32,
    indicator_padding_x_dp: f32,
) {
    node.margin.left = Val::Px(0.0);
    node.right = Val::Auto;
    let label_pad = positive_or(label_padding_dp, 0.0);
    let pad = positive_or(indicator_padding_x_dp, 0.0);
    match variant {
        Md3TabsVariant::Primary => {
            node.left = Val::Percent(50.0);
            let width = rect.map_or_else(
                || {
                    2.0f32
                        .mul_add(-pad, TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP)
                        .max(0.0)
                },
                |rect| indicator_width_dp(rect, variant, size, label_pad, pad),
            );
            node.width = Val::Px(width);
            node.margin.left = Val::Px(-width * 0.5);
        }
        Md3TabsVariant::Secondary => {
            if matches!(size, Some(Md3TabIndicatorSize::Label))
                && let Some(rect) = rect
                && rect.label_width > 0.0
            {
                let width = indicator_width_dp(rect, variant, size, label_pad, pad);
                node.left = Val::Px((rect.width - width) * 0.5);
                node.width = Val::Px(width);
            } else {
                // Tab size: the whole slot, deflated only by
                // `indicatorPadding` (Flutter `indicatorRect` tab branch,
                // `material/tabs.dart:606-629`).
                node.left = Val::Px(pad);
                node.right = Val::Px(pad);
                node.width = Val::Auto;
            }
        }
    }
}

/// Resolves the state-layer overlay roles of a tab as
/// `(hover/focus, pressed)` (`_TabsPrimaryDefaultsM3` /
/// `_TabsSecondaryDefaultsM3.overlayColor`, `material/tabs.dart`):
/// a primary tab presses with `primary` on every tab and hovers or
/// focuses with `primary` only while selected (`onSurface`
/// otherwise); a secondary tab always uses `onSurface`.
pub(super) const fn tab_overlay_tokens(
    variant: Md3TabsVariant,
    selected: bool,
) -> (SemanticToken, SemanticToken) {
    match variant {
        Md3TabsVariant::Primary => (
            if selected {
                SemanticToken::Primary
            } else {
                SemanticToken::OnSurface
            },
            SemanticToken::Primary,
        ),
        Md3TabsVariant::Secondary => (SemanticToken::OnSurface, SemanticToken::OnSurface),
    }
}

/// Resolves the label role of a tab, honouring per-instance overrides.
pub(super) const fn tab_label_token(
    variant: Md3TabsVariant,
    style: Md3TabsStyle,
    selected: bool,
) -> SemanticToken {
    if selected {
        match style.label_color {
            Some(token) => token,
            None => variant.label_token(true),
        }
    } else {
        match style.unselected_label_color {
            Some(token) => token,
            None => variant.label_token(false),
        }
    }
}

/// Fingerprint of every input [`build_tab_layout`] reads for `strip`.
///
/// The tab advance system caches the built layout per strip and rebuilds
/// only when this fingerprint moves: tab identities/indices, measured tab
/// sizes, global translations, the strip's own global offset, the declared
/// content hint, and the direction flag.
///
/// Hashing the inputs directly (no allocation) keeps steady-state frames
/// cache-only while any real layout change — resize, reorder, direction
/// flip — still rebuilds.
pub(super) fn tab_layout_fingerprint(
    strip: Entity,
    strip_node: &ComputedNode,
    children: &Query<&Children>,
    tab_nodes: &Query<(&Md3TabItem, &ComputedNode)>,
    globals: &Query<&UiGlobalTransform>,
    label_nodes: &Query<(Entity, &ComputedNode), bevy::ecs::query::With<Md3TabLabel>>,
    rtl: bool,
    content_hint: f32,
) -> Option<u64> {
    /// Mixes one input value into the running hash.
    const fn mix(hash: &mut u64, value: u64) {
        *hash ^= value;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    mix(&mut hash, strip.to_bits());
    mix(&mut hash, u64::from(rtl));
    mix(&mut hash, u64::from(content_hint.to_bits()));
    let strip_global_x = globals
        .get(strip)
        .ok()
        .map(|global| Affine2::from(*global).translation.x);
    mix(
        &mut hash,
        strip_global_x.map_or(u64::MAX, |value| u64::from(value.to_bits())),
    );
    mix(&mut hash, u64::from(strip_node.size().x.to_bits()));
    mix(&mut hash, u64::from(strip_node.scroll_position.x.to_bits()));
    if children.get(strip).is_err() {
        return None;
    }
    // Runs every frame: iterate slots inline (direct children, or
    // grandchildren under the scrollable content wrapper) with no
    // allocation.
    let mut measured = 0_usize;
    let mut mix_slot = |child: Entity| {
        let Ok((item, computed)) = tab_nodes.get(child) else {
            return;
        };
        measured += 1;
        mix(&mut hash, child.to_bits());
        mix(&mut hash, item.index as u64);
        mix(&mut hash, u64::from(computed.size().x.to_bits()));
        mix(&mut hash, u64::from(computed.size().y.to_bits()));
        mix(
            &mut hash,
            u64::from(computed.inverse_scale_factor.to_bits()),
        );
        let global_x = globals
            .get(child)
            .ok()
            .map(|global| Affine2::from(*global).translation.x);
        mix(
            &mut hash,
            global_x.map_or(u64::MAX, |value| u64::from(value.to_bits())),
        );
    };
    for child in children.get(strip).ok()?.iter().copied() {
        if tab_nodes.get(child).is_ok() {
            mix_slot(child);
        } else if let Ok(grandchildren) = children.get(child) {
            for grandchild in grandchildren.iter().copied() {
                if tab_nodes.get(grandchild).is_ok() {
                    mix_slot(grandchild);
                }
            }
        }
    }
    // WP-7: label sizes feed the layout too (label-size indicators).
    for (entity, computed) in label_nodes.iter() {
        mix(&mut hash, entity.to_bits());
        mix(&mut hash, u64::from(computed.size().x.to_bits()));
    }
    (measured > 0).then_some(hash)
}

/// Centres `selected` inside the viewport given a prebuilt [`TabLayout`].
///
/// Flutter only has scroll metrics once the strip is laid out
/// (`TabBarScrollController.applyContentDimensions`), so the caller passes
/// the explicit `Md3ScrollViewport` extents and the strip's measured width,
/// and the tab geometry comes from the same unified [`build_tab_layout`] the
/// indicator slide uses (measured offsets/widths with the shared unmeasured
/// fallback, mirrored for RTL).
///
/// This keeps the value deterministic for hosts (and tests) that drive the
/// viewport explicitly. It takes a prebuilt layout so cached-layout callers
/// skip the rebuild.
pub(super) fn centered_tab_offset_for_layout(
    layout: &TabLayout,
    selected: usize,
    declared_viewport: f32,
    strip_width: f32,
    padding_start_dp: f32,
) -> Option<f32> {
    let viewport_width = if declared_viewport > 0.0 {
        declared_viewport
    } else {
        strip_width
    };
    if viewport_width <= 0.0 || layout.content_width <= viewport_width {
        return None;
    }
    let rect = layout.rect_for(selected)?;
    // Flutter's `_tabScrollOffset` (`material/tabs.dart:1802-1818`) centres
    // on `centerOf(tab) + paddingStart`, where `centerOf` is measured
    // inside the tab strip and `paddingStart` is only `TabBar.padding`'s
    // start inset. The measured centre here lives in scroll-content
    // coordinates, which additionally carry the strip's whole leading
    // inset (`layout.leading_offset_dp`: the `TabBar.padding` inset plus
    // the `_kStartOffset` 52 dp of a `startOffset` strip,
    // `tabs.dart:32,2141-2144`). Only the part of that inset beyond
    // `paddingStart` is therefore subtracted again; without this the
    // strip scrolls exactly 52 dp further than Flutter on every
    // selection of a start-offset strip. The unmeasured fallback layout
    // accumulates from the content origin (`leading_offset_dp == 0`),
    // so it keeps the plain centre.
    let padding_start = if padding_start_dp.is_finite() && padding_start_dp > 0.0 {
        padding_start_dp
    } else {
        0.0
    };
    let leading_excess = (layout.leading_offset_dp - padding_start).max(0.0);
    let center = f32::mul_add(rect.width, 0.5, rect.left) - leading_excess;
    Some((center - viewport_width / 2.0).clamp(0.0, layout.content_width - viewport_width))
}

/// Restores or removes the theme token of a settled tab indicator.
pub(super) fn sync_tab_indicator_token(
    commands: &mut Commands,
    entity: Entity,
    token: SemanticToken,
    selected: bool,
) {
    if selected {
        commands
            .entity(entity)
            .try_insert(ThemeBackgroundColor::new(token));
    } else {
        commands.entity(entity).try_remove::<ThemeBackgroundColor>();
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "unit-test fixture rect must exist; failure is a test failure"
)]
mod tests {
    use super::{
        Md3TabIndicatorSize, Md3TabsVariant, TabLayout, TabLayoutRect,
        centered_tab_offset_for_layout, indicator_rect_elastic_tap,
    };

    /// Three 120 dp tabs with 40 dp labels: resting label rects are
    /// `[40, 80]`, `[160, 200]` and `[280, 320]`.
    fn layout() -> TabLayout {
        TabLayout {
            rects: (0..3)
                .map(|index| TabLayoutRect {
                    index,
                    left: crate::usize_to_f32(index) * 120.0,
                    width: 120.0,
                    label_width: 40.0,
                })
                .collect(),
            content_width: 360.0,
            leading_offset_dp: 0.0,
        }
    }

    fn rect(layout: &TabLayout, from: usize, to: usize, value: f32) -> (f32, f32) {
        indicator_rect_elastic_tap(
            layout,
            from,
            to,
            value,
            Md3TabsVariant::Primary,
            Some(Md3TabIndicatorSize::Label),
            16.0,
            0.0,
        )
        .expect("rect")
    }

    #[test]
    fn elastic_tap_stretches_directly_between_the_endpoint_tabs() {
        // Flutter at 100 ms of the 300 ms `Curves.ease`: ease(1/3) =
        // 0.5759, so the fractional value of a 0 -> 2 jump is 1.1518 and
        // `tabChangeProgress` is the same 0.5759 (tabsDelta = 2).
        // accelerate(0.5759) = 0.382, decelerate(0.5759) = 0.786.
        let layout = layout();
        let (left, width) = rect(&layout, 0, 2, 1.1518);
        let expected_left = 240.0f32.mul_add(0.382, 40.0);
        let expected_right = 240.0f32.mul_add(0.786, 80.0);
        assert!(
            (left - expected_left).abs() < 0.5,
            "left {left} vs {expected_left}"
        );
        assert!(
            (width - (expected_right - expected_left)).abs() < 1.0,
            "width {width} spans both tabs instead of following the middle one"
        );

        // Backward over two tabs mirrors the edges.
        let (left, width) = rect(&layout, 2, 0, 0.8482);
        let expected_left = 240.0f32.mul_add(-0.786, 280.0);
        let expected_right = 240.0f32.mul_add(-0.382, 320.0);
        assert!((left - expected_left).abs() < 0.5, "left {left}");
        assert!(
            (width - (expected_right - expected_left)).abs() < 1.0,
            "width {width}"
        );

        // Ends coincide with the resting rects, and a one-tab jump at
        // the same progress is the direct lerp's narrower stretch.
        assert_eq!(rect(&layout, 0, 2, 0.0), (40.0, 40.0));
        assert_eq!(rect(&layout, 0, 2, 2.0), (280.0, 40.0));
        let (left, width) = rect(&layout, 0, 1, 0.5759);
        assert!(
            (left - 120.0f32.mul_add(0.382, 40.0)).abs() < 0.5,
            "left {left}"
        );
        assert!((width - 120.0f32.mul_add(0.786 - 0.382, 40.0)).abs() < 1.0);
    }

    #[test]
    fn centered_offset_excludes_the_start_offset_inset() {
        // Flutter `_tabScrollOffset` (`material/tabs.dart:1802-1818`): the
        // 52 dp `_kStartOffset` inset (`tabs.dart:32,2141-2144`) is scroll
        // content, not part of the target, so the measured centre loses
        // the leading inset beyond `TabBar.padding` again. Five 100 dp
        // tabs behind a 52 dp leading inset, 312 dp viewport: tab 2's
        // measured centre is 52 + 250 = 302, Flutter's target is
        // 302 - 52 - 156 = 94, not 146.
        let layout = TabLayout {
            rects: (0..5)
                .map(|index| TabLayoutRect {
                    index,
                    left: crate::usize_to_f32(index).mul_add(100.0, 52.0),
                    width: 100.0,
                    label_width: 0.0,
                })
                .collect(),
            content_width: 552.0,
            leading_offset_dp: 52.0,
        };
        assert_eq!(
            centered_tab_offset_for_layout(&layout, 2, 312.0, 312.0, 0.0),
            Some(94.0),
            "startOffset strips must not scroll the extra 52 dp"
        );
        // When the whole leading inset is `TabBar.padding`, Flutter adds
        // it back (`paddingStart`), so the same geometry centres on the
        // plain centre.
        assert_eq!(
            centered_tab_offset_for_layout(&layout, 2, 312.0, 312.0, 52.0),
            Some(146.0)
        );
        // Tab 1 clamps to the leading edge like Flutter's first-tab target.
        assert_eq!(
            centered_tab_offset_for_layout(&layout, 1, 312.0, 312.0, 0.0),
            Some(0.0)
        );
    }
}
