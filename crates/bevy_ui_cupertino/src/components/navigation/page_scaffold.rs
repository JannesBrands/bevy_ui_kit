//! Page scaffold: a single `iOS` page with an optional overlaid navigation
//! bar and bottom-inset handling.

use super::helpers::{CupertinoScaffoldBottomInset, no_scaling_scaler, no_scaling_theme};
use super::{
    BackgroundColor, ChildOf, Commands, Component, CupertinoBgColor, CupertinoContent,
    CupertinoDynamicColor, CupertinoNavigationBar, CupertinoStatusBarTap, CupertinoThemeData,
    Entity, FlexDirection, Node, PositionType, UiRect, Val, spawn_content,
};
use bevy::color::Alpha;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::ui::{ComputedNode, ZIndex};
use bevy_ui_foundation::ScrollToTop;
use bevy_ui_foundation::numeric::positive_or;

// ── Page scaffold ──────────────────────────────────────────────────────────

/// Marker for a [`CupertinoPageScaffold`] root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoPageScaffoldMarker;

/// Marker for the content area of a [`CupertinoPageScaffold`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoPageScaffoldContent;

/// Overlay wiring of a page scaffold spawned with `overlay_navigation_bar(true)`.
///
/// The sync system pads the content by the bar's laid-out
/// `ComputedNode` height, but only when the bar fully obstructs
/// (opaque background) — a translucent bar lets content run
/// underneath it (Flutter's `shouldFullyObstruct` rule,
/// `cupertino/page_scaffold.dart:170-190`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoPageScaffoldOverlay {
    /// Navigation bar root entity measured by the sync.
    pub bar: Entity,
    /// Content entity receiving the top padding.
    pub content: Entity,
    /// Whether the bar background fully obstructs the content.
    pub opaque: bool,
}

/// Fluent builder for a single `iOS` page.
///
/// The scaffold paints the theme's
/// [`scaffold_background_color`](CupertinoThemeData::scaffold_background_color)
/// and stacks an optional navigation bar *over* the page content
/// (Flutter's `Stack` model, `cupertino/page_scaffold.dart:211-221`):
/// the bar is absolutely positioned and the content is padded by its
/// height only when it fully obstructs (opaque background, alpha
/// `0xFF`); a translucent bar lets content run underneath. The bar is
/// tinted with the scaffold colour (and loses its hairline) under
/// `automaticBackgroundVisibility`, and spawns under a
/// `withNoTextScaling` context (`page_scaffold.dart:220`). Hosts that
/// want the legacy in-flow row opt out with
/// [`Self::layout_in_flow`].
#[derive(Debug, Clone, Default)]
pub struct CupertinoPageScaffold {
    navigation_bar: Option<CupertinoNavigationBar>,
    pub(super) content: CupertinoContent,
    pub(super) background_color: Option<CupertinoDynamicColor>,
    overlay_navigation_bar: bool,
    resize_to_avoid_bottom_inset: bool,
}

impl CupertinoPageScaffold {
    /// Creates an empty page.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            navigation_bar: None,
            content: CupertinoContent::Empty,
            background_color: None,
            overlay_navigation_bar: true,
            resize_to_avoid_bottom_inset: true,
        }
    }

    /// Sets the navigation bar at the top of the page.
    ///
    /// Accepts both [`CupertinoNavigationBar`] and
    /// [`crate::components::navigation::CupertinoSliverNavigationBar`] (the latter converts to its static
    /// large-title bar).
    #[must_use]
    pub fn navigation_bar(mut self, bar: impl Into<CupertinoNavigationBar>) -> Self {
        self.navigation_bar = Some(bar.into());
        self
    }

    /// Sets a text label as the page content.
    #[must_use]
    pub fn content(mut self, text: impl Into<String>) -> Self {
        self.content = CupertinoContent::Text(text.into());
        self
    }

    /// Sets a pre-spawned entity as the page content.
    #[must_use]
    pub fn child(mut self, entity: Entity) -> Self {
        self.content = CupertinoContent::Entity(entity);
        self
    }

    /// Overrides the scaffold background.
    #[must_use]
    pub const fn background(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Stacks the navigation bar absolutely over the content
    /// instead of occupying its own layout row (Flutter's scaffold
    /// stack model, `cupertino/page_scaffold.dart:205-232`). This is
    /// the default; in overlay mode an opaque bar pads the content by
    /// the bar's laid-out height (spawn-time `height_dp`, then
    /// post-layout `ComputedNode` measurement via
    /// `sync_cupertino_page_scaffold_overlay_system`); a translucent
    /// bar lets content run underneath.
    #[must_use]
    pub const fn overlay_navigation_bar(mut self, overlay: bool) -> Self {
        self.overlay_navigation_bar = overlay;
        self
    }

    /// Opts out of the overlay stack: the navigation bar occupies
    /// its own layout row above the content (the pre-WP-12 Bevy
    /// default, kept for hosts whose layout already accounts for the
    /// row). Flutter has no such mode — its scaffold always stacks —
    /// so this is a documented Bevy-side opt-out only.
    #[must_use]
    pub const fn layout_in_flow(mut self, in_flow: bool) -> Self {
        self.overlay_navigation_bar = !in_flow;
        self
    }

    /// Returns `true` when the bar overlays the content.
    #[must_use]
    pub const fn is_overlay_navigation_bar(&self) -> bool {
        self.overlay_navigation_bar
    }

    /// Stores whether the scaffold should resize around the bottom
    /// view inset (Flutter's `resizeToAvoidBottomInset`, default
    /// `true`). The content's bottom padding mirrors the foundation
    /// [`ViewInsets`](bevy_ui_foundation::ViewInsets) resource (the
    /// host supplies the keyboard height; Bevy has no keyboard-inset
    /// API of its own) via
    /// `sync_cupertino_scaffold_bottom_inset_system`
    /// (`cupertino/page_scaffold.dart:153-201`).
    #[must_use]
    pub const fn resize_to_avoid_bottom_inset(mut self, resize: bool) -> Self {
        self.resize_to_avoid_bottom_inset = resize;
        self
    }

    /// Returns the stored resize-to-avoid-bottom-inset flag.
    #[must_use]
    pub const fn avoids_bottom_inset(&self) -> bool {
        self.resize_to_avoid_bottom_inset
    }

    /// Spawns the page as a child of `parent` and returns its root entity.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let background = self
            .background_color
            .unwrap_or(theme.scaffold_background_color);
        let root = commands
            .spawn((
                CupertinoPageScaffoldMarker,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                BackgroundColor(theme.resolved_color(&background)),
                CupertinoBgColor(background),
                ChildOf(parent),
            ))
            .id();

        let mut overlay_bar: Option<(Entity, bool, f32)> = None;
        if let Some(bar) = &self.navigation_bar {
            // Record the scaffold colour for the bar's automatic
            // background visibility (the bar spawn resolves the tint
            // and the scroll-link lerp endpoints from it); the spawn
            // theme is the NoScaling clone Flutter wraps the bar in
            // (`cupertino/page_scaffold.dart:220`), and the matching
            // foundation scaler pins the live font syncs.
            let mut bar = bar.clone();
            bar.page_scaffold_background = Some(background);
            let bar_theme = no_scaling_theme(theme);
            let bar_entity = bar.spawn(commands, root, &bar_theme);
            commands.entity(bar_entity).insert(no_scaling_scaler());
            if self.overlay_navigation_bar {
                // Flutter's `shouldFullyObstruct`: alpha exactly
                // `0xFF` (`cupertino/nav_bar.dart:641`), judged on the
                // colour the bar actually paints (the scaffold tint
                // under automatic visibility, else its own colour).
                let painted =
                    if bar.is_automatic_background_visibility() && bar.background_color.is_none() {
                        background
                    } else {
                        bar.background_color.unwrap_or(theme.bar_background_color)
                    };
                // Bit-exact: Flutter's test is `alpha == 0xFF`, and
                // `srgba_u8(..., 0xFF)` resolves to exactly `1.0`.
                let opaque = theme.resolved_color(&painted).alpha().to_bits() == 1.0_f32.to_bits();
                let bar_height = bar.height_dp();
                // Absolutely position the bar over the content (the
                // scaffold stack model); the safe-area padding stays
                // on its own component and grows the measured height.
                // `ZIndex(1)` makes the stack order explicit: the bar
                // is spawned before the content below, so without it
                // Bevy would paint the (later) content sibling above
                // the bar and an opaque banner scrolling underneath
                // would cover the translucent bar (audit 28-06).
                commands.entity(bar_entity).insert((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(0.0),
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        min_height: Val::Px(bar_height),
                        flex_direction: FlexDirection::Column,
                        ..Node::default()
                    },
                    ZIndex(1),
                ));
                overlay_bar = Some((bar_entity, opaque, bar_height));
            }
        }

        let content_top_padding = overlay_bar
            .filter(|(_, opaque, _)| *opaque)
            .map_or(Val::ZERO, |(_, _, height)| Val::Px(height));
        let content = commands
            .spawn((
                CupertinoPageScaffoldContent,
                Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::top(content_top_padding),
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();
        if let Some((bar_entity, opaque, _)) = overlay_bar {
            commands.entity(root).insert(CupertinoPageScaffoldOverlay {
                bar: bar_entity,
                content,
                opaque,
            });
        }
        commands.entity(root).insert(CupertinoScaffoldBottomInset {
            content,
            resize_to_avoid_bottom_inset: self.resize_to_avoid_bottom_inset,
            opaque_base_dp: 0.0,
        });
        // Status-bar tap (WP-16/C58/F8): forward to the foundation
        // scroll-to-top scoped to this scaffold's subtree.
        commands.entity(root).observe(on_cupertino_status_bar_tap);
        spawn_content(commands, content, &self.content, theme);

        root
    }
}

/// Pads overlay-scaffold content by the bar's laid-out height.
///
/// Only an opaque bar obstructs (`shouldFullyObstruct`): the
/// content top padding becomes the bar root's logical
/// `ComputedNode` height (which includes any safe-area growth);
/// a translucent bar leaves the padding at zero so content runs
/// underneath. Registered by `CupertinoNavigationPlugin`.
pub fn sync_cupertino_page_scaffold_overlay_system(
    bars: Query<&ComputedNode>,
    overlays: Query<&CupertinoPageScaffoldOverlay>,
    mut contents: Query<&mut Node, With<CupertinoPageScaffoldContent>>,
) {
    for overlay in &overlays {
        let expected_top = if overlay.opaque {
            match bars.get(overlay.bar) {
                Ok(computed) => {
                    let inverse = computed.inverse_scale_factor;
                    let inverse = positive_or(inverse, 1.0);
                    let height = computed.size().y * inverse;
                    if height.is_finite() && height > 0.0 {
                        Val::Px(height)
                    } else {
                        continue;
                    }
                }
                Err(_) => continue,
            }
        } else {
            Val::ZERO
        };
        if let Ok(mut node) = contents.get_mut(overlay.content)
            && node.padding.top != expected_top
        {
            node.padding.top = expected_top;
        }
    }
}

/// Forwards a host-emitted [`CupertinoStatusBarTap`] to the foundation
/// scroll-to-top, scoped to this scaffold's subtree (Flutter's
/// `handleStatusBarTap`, `cupertino/page_scaffold.dart:114-134`:
/// the primary controller animates to `0.0` over 500 ms, guarded to
/// the foreground scaffold; WP-16/C58/F8). Only primary scroll views
/// inside the scaffold react; hosts without the foundation plugin
/// registered keep the message queued unread (harmless no-op).
fn on_cupertino_status_bar_tap(
    tap: On<CupertinoStatusBarTap>,
    mut writer: MessageWriter<ScrollToTop>,
) {
    writer.write(ScrollToTop::scoped(tap.entity));
}
