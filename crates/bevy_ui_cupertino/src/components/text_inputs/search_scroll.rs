//! Scroll-driven fade of a search field's prefix/suffix icons and
//! placeholder (WP-14/C50, re-audit C-41).
//!
//! Flutter's `CupertinoSearchTextField` listens for
//! `ScrollUpdateNotification`s and fades its chrome as the field's
//! own height shrinks inside the collapsible sliver
//! (`cupertino/search_field.dart:466-501`): `_fadeExtent` is 0 at
//! full height and 1 once the height drops to
//! `_kMinHeightBeforeTotalTransparency` (4/5 of the icon height,
//! line 22) or below; prefix/suffix opacity is `1 - _fadeExtent`
//! (lines 541-560), the placeholder alpha scales by the same
//! factor (511-517), and the top inset lerps to half (493-501).
//!
//! Bevy has no sliver protocol, so the collapsed height derives
//! from the bound scroll view's offset (visible height = full
//! height − clamped offset, the WP-12 bar model) when the host
//! binds one via `CupertinoSearchTextField::scroll_entity` (the
//! sheet/refresh pattern); otherwise the field root's own
//! laid-out height drives the fade when a collapsing container
//! shrinks it. Unbound, unshrunk fields keep `_fadeExtent = 0`.

use super::text_field_stack::CupertinoTextFieldStackPadding;
use super::{
    Commands, Component, CupertinoSearchTextFieldIcon, CupertinoTextFieldPlaceholderText,
    CupertinoTextFieldStack, CupertinoTextFieldValueText, CupertinoThemeData, Entity, Node, Query,
    Res, Val,
};
use bevy::ecs::query::Without;
use bevy::ui::ComputedNode;
use bevy_ui_foundation::{ScrollViewState, UiOpacity};

/// Height fraction at (and below) which the search chrome is fully
/// transparent: `_kMinHeightBeforeTotalTransparency = 4 / 5`
/// (`cupertino/search_field.dart:22`).
pub const SEARCH_SCROLL_FADE_THRESHOLD: f32 = 4.0 / 5.0;

/// Scroll coupling of a search field root (WP-14/C50), inserted at
/// spawn; hosts bind the page scroll through the builder's
/// `scroll_entity` rather than writing this directly.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoSearchScrollLink {
    /// Bound scroll view whose vertical offset collapses the
    /// field, if any.
    pub scroll: Option<Entity>,
    /// Current fade extent `0.0..=1.0` (Flutter `_fadeExtent`).
    pub fade_extent: f32,
    /// Full (uncollapsed) field height in logical px, recorded at
    /// spawn from the scaled icon/line height plus padding.
    pub full_height_dp: f32,
    /// Base top value inset in logical px (halved at full fade).
    pub value_top_inset_dp: f32,
}

/// Flutter's `_calculateScrollOpacity` (`cupertino/search_field.dart:478-489`).
///
/// No fade at or above `max_height_dp`, full fade at or below the
/// 4/5 threshold, linear in between. Non-finite input reads as
/// fully visible.
#[must_use]
pub fn search_scroll_fade_extent(current_height_dp: f32, max_height_dp: f32) -> f32 {
    if !current_height_dp.is_finite() || !max_height_dp.is_finite() || max_height_dp <= 0.0 {
        return 0.0;
    }
    let threshold = max_height_dp * SEARCH_SCROLL_FADE_THRESHOLD;
    if current_height_dp >= max_height_dp {
        0.0
    } else if current_height_dp <= threshold {
        1.0
    } else {
        1.0 - (current_height_dp - threshold) / (max_height_dp - threshold)
    }
}

/// Laid-out height of an unbound field root, in logical px
/// (the computed size is in physical pixels, hence the inverse
/// scale factor); `full` when no layout has happened yet.
fn unbound_height(computed: Option<&ComputedNode>, full: f32) -> f32 {
    computed.map_or(full, |computed| {
        let inverse = computed.inverse_scale_factor;
        let inverse = if inverse.is_finite() && inverse > 0.0 {
            inverse
        } else {
            1.0
        };
        let height = computed.size().y * inverse;
        if height.is_finite() && height > 0.0 {
            height
        } else {
            full
        }
    })
}

#[allow(
    private_interfaces,
    reason = "the stack-padding snapshot type is a text-inputs-private detail of this registered system"
)]
/// Advances every search field's fade extent and paints the chrome.
///
/// Derives the extent from the bound scroll offset (or the
/// laid-out height when unbound): icon/placeholder opacity
/// `1 - fade`, top inset lerped toward half. Registered before
/// the caret-scroll pass so caret math sees the animated inset in
/// the same frame.
pub fn sync_search_scroll_fade_system(
    theme: Res<CupertinoThemeData>,
    mut commands: Commands,
    mut links: Query<(
        Entity,
        &mut CupertinoSearchScrollLink,
        Option<&ComputedNode>,
    )>,
    scrolls: Query<&ScrollViewState>,
    mut icons: Query<
        (
            Entity,
            &CupertinoSearchTextFieldIcon,
            Option<&mut UiOpacity>,
        ),
        Without<CupertinoTextFieldPlaceholderText>,
    >,
    mut placeholders: Query<
        (
            Entity,
            &CupertinoTextFieldPlaceholderText,
            Option<&mut UiOpacity>,
        ),
        Without<CupertinoSearchTextFieldIcon>,
    >,
    mut values: Query<(&CupertinoTextFieldValueText, &mut Node)>,
    mut stacks: Query<(
        &CupertinoTextFieldStack,
        &mut CupertinoTextFieldStackPadding,
    )>,
) {
    let mut changed: Vec<(Entity, f32, f32)> = Vec::new();
    for (root, mut link, computed) in &mut links {
        let full = link.full_height_dp;
        let current = link
            .scroll
            .and_then(|scroll| scrolls.get(scroll).ok())
            .map_or_else(
                || unbound_height(computed, full),
                |state| {
                    let offset = state.offset.y;
                    let sunk = if offset.is_finite() && offset > 0.0 {
                        offset
                    } else {
                        0.0
                    };
                    (full - sunk.min(full.max(0.0))).max(0.0)
                },
            );
        // The fade's max height is the scaled icon size: Flutter
        // passes `_scaledIconSize + max(prefix/suffix vertical
        // insets)` and this crate's insets are horizontal-only.
        let scaled = icons
            .iter()
            .find(|(_, icon, _)| icon.owner == root && icon.prefix)
            .map_or(0.0, |(_, icon, _)| {
                theme.scaled_font_size(icon.item_size_dp)
            });
        let fade = search_scroll_fade_extent(current, scaled).clamp(0.0, 1.0);
        if (fade - link.fade_extent).abs() > f32::EPSILON {
            link.fade_extent = fade;
            changed.push((root, fade, link.value_top_inset_dp));
        }
    }
    if changed.is_empty() {
        return;
    }
    let faded = |owner: Entity| {
        changed
            .iter()
            .find(|(candidate, _, _)| *candidate == owner)
            .map(|(_, fade, base_top)| (*fade, *base_top))
    };
    for (icon_entity, icon, mut opacity) in &mut icons {
        if let Some((fade, _)) = faded(icon.owner) {
            match opacity.as_deref_mut() {
                Some(opacity) => opacity.0 = 1.0 - fade,
                None => {
                    commands.entity(icon_entity).insert(UiOpacity(1.0 - fade));
                }
            }
        }
    }
    for (placeholder_entity, marker, mut opacity) in &mut placeholders {
        if let Some((fade, _)) = faded(marker.owner) {
            match opacity.as_deref_mut() {
                Some(opacity) => opacity.0 = 1.0 - fade,
                None => {
                    commands
                        .entity(placeholder_entity)
                        .insert(UiOpacity(1.0 - fade));
                }
            }
        }
    }
    for (marker, mut node) in &mut values {
        if let Some((fade, base_top)) = faded(marker.owner) {
            let top = Val::Px(base_top * fade.mul_add(-0.5, 1.0));
            if node.padding.top != top {
                node.padding.top = top;
            }
        }
    }
    for (stack, mut padding) in &mut stacks {
        if let Some((fade, base_top)) = faded(stack.owner) {
            let halved = base_top * fade.mul_add(-0.5, 1.0);
            if (padding.top - halved).abs() > f32::EPSILON {
                padding.top = halved;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_extent_matches_flutter_calculate_scroll_opacity() {
        // `search_field.dart:478-489`, maxHeight 20 (the icon):
        // visible at >= 20, transparent at <= 16 (4/5), linear between.
        assert_eq!(search_scroll_fade_extent(36.0, 20.0), 0.0);
        assert_eq!(search_scroll_fade_extent(20.0, 20.0), 0.0);
        assert_eq!(search_scroll_fade_extent(18.0, 20.0), 0.5);
        assert_eq!(search_scroll_fade_extent(16.0, 20.0), 1.0);
        assert_eq!(search_scroll_fade_extent(0.0, 20.0), 1.0);
        assert_eq!(search_scroll_fade_extent(f32::NAN, 20.0), 0.0);
        assert_eq!(search_scroll_fade_extent(10.0, 0.0), 0.0);
    }
}
