//! Spawn and layout helpers shared by the Cupertino navigation widgets.
//!
//! Covers navigation-clamped font scaling, safe-area nodes, scaffold bottom
//! inset padding, and content spawning.

use super::{
    ChildOf, Commands, Component, CupertinoContent, CupertinoContentText, CupertinoTextStyle,
    CupertinoThemeData, Entity, Justify, NAV_BAR_LARGE_TITLE_DAMPING_RATIO,
    NAV_BAR_MIN_SCALE_FACTOR, Node, Query, Res, TextLayout, Val,
};
use crate::components::shared::spawn_text_styled_with_size;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{SafeAreaNode, TextScaler, ViewInsets};

// ── Helpers ────────────────────────────────────────────────────────────────

/// Applies the nav-clamped text scale to a text style size (WP-16, C44).
///
/// Navigation and tab content scale within `1.0..=1.235` only, at spawn and
/// in the live font syncs.
pub(super) const fn scaled_font_size(
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) -> f32 {
    crate::components::shared::nav_scaled_style_size(style, theme)
}

/// Alias under the WP-7 navigation name; same delegation as
/// [`scaled_font_size`].
pub(super) const fn nav_scaled_font_size(
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) -> f32 {
    scaled_font_size(style, theme)
}

/// Flutter's `_dampScaleFactor` (`cupertino/nav_bar.dart:261-266`).
///
/// A scale factor below `1.0` is floored at [`NAV_BAR_MIN_SCALE_FACTOR`]
/// (0.9); a factor above `1.0` grows at a third of the ambient rate.
pub(super) const fn damped_scale_factor(scale: f32) -> f32 {
    if scale < 1.0 {
        if scale.is_finite() {
            scale.max(NAV_BAR_MIN_SCALE_FACTOR)
        } else {
            1.0
        }
    } else {
        1.0 + (scale - 1.0) / NAV_BAR_LARGE_TITLE_DAMPING_RATIO
    }
}

/// Large-title font size from the spawn theme's effective scale.
///
/// Applies the damped scale factor to the authored size (Flutter's
/// large-title `TextScaler.linear(_dampScaleFactor(...))`,
/// `cupertino/nav_bar.dart:2173-2182`).
pub(super) const fn large_title_font_size(
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) -> f32 {
    let scale = damped_scale_factor(theme.effective_text_scale());
    if style.font_size.is_finite() {
        (style.font_size * scale).max(0.0)
    } else {
        0.0
    }
}

/// Theme clone for scaffold-internal spawns (C56).
///
/// Flutter wraps the navigation bar in `MediaQuery.withNoTextScaling`
/// (`cupertino/page_scaffold.dart:220`) and the tab bar likewise
/// (`cupertino/tab_scaffold.dart:358-373`), so scaffold-owned bars paint
/// their authored sizes regardless of the ambient Dynamic Type factor.
///
/// The clone carries `text_scale = 1.0`; the matching foundation
/// [`TextScaler::no_scaling`] component on the bar root keeps the live font
/// syncs at the authored size too.
pub(super) fn no_scaling_theme(theme: &CupertinoThemeData) -> CupertinoThemeData {
    theme
        .clone()
        .with_text_scaler(crate::foundations::theme::CupertinoTextScaler::NoScaling)
}

/// Bottom-inset wiring of a scaffold root (C36/C58).
///
/// `sync_cupertino_scaffold_bottom_inset_system` pads `content` at the bottom
/// by the host-supplied [`ViewInsets`] when the scaffold opted into
/// `resizeToAvoidBottomInset` (Flutter `cupertino/page_scaffold.dart:153-201`,
/// `cupertino/tab_scaffold.dart:314-341`), with `opaque_base_dp` standing in
/// for the obstructing bar height in the opaque branches.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct CupertinoScaffoldBottomInset {
    /// Content entity receiving the bottom padding.
    pub(super) content: Entity,
    /// The scaffold's `resizeToAvoidBottomInset` flag.
    pub(super) resize_to_avoid_bottom_inset: bool,
    /// Bar height padded when the bar fully obstructs and the view inset is
    /// smaller.
    ///
    /// `0.0` for page scaffolds, whose obstruction padding is the top edge's
    /// job, and for translucent tab bars.
    pub(super) opaque_base_dp: f32,
}

/// Mirrors the foundation [`ViewInsets`] bottom into scaffold content paddings
/// (C36/C58).
///
/// Sanitises like the foundation safe-area sync: non-finite or negative
/// insets read as `0.0`. Registered by `CupertinoNavigationPlugin`. Without a
/// `ViewInsets` resource the bottom inset reads as `0.0` (headless hosts
/// without the foundation plugin).
pub(super) fn sync_cupertino_scaffold_bottom_inset_system(
    view_insets: Option<Res<ViewInsets>>,
    targets: Query<&CupertinoScaffoldBottomInset>,
    mut contents: Query<&mut Node>,
) {
    let view_bottom = view_insets
        .as_deref()
        .map_or(0.0, |insets| positive_or(insets.bottom, 0.0));
    for target in &targets {
        let base = positive_or(target.opaque_base_dp, 0.0);
        // Flutter's branch shape (`tab_scaffold.dart:314-341`): with
        // resize, a view inset at least the bar height wins (no double
        // pad); below it the opaque bar height pads instead. Without
        // resize only the opaque base pads. Page scaffolds carry a
        // zero base, so their bottom is the view inset alone.
        let expected = if target.resize_to_avoid_bottom_inset {
            if base > 0.0 && view_bottom < base {
                Val::Px(base)
            } else {
                Val::Px(view_bottom)
            }
        } else {
            Val::Px(base)
        };
        if let Ok(mut node) = contents.get_mut(target.content)
            && node.padding.bottom != expected
        {
            node.padding.bottom = expected;
        }
    }
}

/// Foundation no-scaling scaler attached to scaffold-owned bar roots so
/// the live nav/tab font syncs resolve the authored size (C56).
pub(super) const fn no_scaling_scaler() -> TextScaler {
    TextScaler::no_scaling()
}

/// Safe-area node maintaining only the top edge (navigation bars,
/// Flutter `cupertino/nav_bar.dart:1861-1865`).
pub(super) const fn top_safe_area_node() -> SafeAreaNode {
    SafeAreaNode::new().bottom(false).left(false).right(false)
}

/// Safe-area node maintaining only the bottom edge (tab bars,
/// Flutter `cupertino/bottom_tab_bar.dart:148,183`).
pub(super) const fn bottom_safe_area_node() -> SafeAreaNode {
    SafeAreaNode::new().left(false).right(false).top(false)
}

/// Spawns a [`CupertinoContent`] slot under `parent`.
pub(super) fn spawn_content(
    commands: &mut Commands,
    parent: Entity,
    content: &CupertinoContent,
    theme: &CupertinoThemeData,
) -> Option<Entity> {
    match content {
        CupertinoContent::Empty => None,
        CupertinoContent::Text(text) => {
            // Scaffold-spawned string content uses no text scaling:
            // the plan's simplified mapping of Flutter's scaffold
            // `MediaQuery.withNoTextScaling` wrappers
            // (`cupertino/page_scaffold.dart:220`,
            // `cupertino/tab_scaffold.dart:358`) to the one text the
            // scaffold itself materializes — the authored size spawns
            // unscaled. Foreign entities have no scale to undo.
            // WP-26-5/CUP-F01: scaffold string content binds the theme
            // `text` style through the styled spawn (tracking -0.41,
            // `cupertino/text_theme.dart:23`, via Flutter's ambient
            // `DefaultTextStyle`, `cupertino/app.dart:597`) at the
            // authored, unscaled size above.
            let entity = spawn_text_styled_with_size(
                commands,
                parent,
                text.as_str(),
                &theme.text_theme.text,
                theme,
                theme.text_theme.text.font_size,
            );
            // The former navigation-only `spawn_text` centred its layout;
            // keep that component on content text.
            commands
                .entity(entity)
                .insert((CupertinoContentText, TextLayout::justify(Justify::Center)));
            Some(entity)
        }
        CupertinoContent::Entity(entity) => {
            commands.entity(*entity).insert(ChildOf(parent));
            Some(*entity)
        }
    }
}
