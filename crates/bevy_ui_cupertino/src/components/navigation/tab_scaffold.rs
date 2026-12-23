//! Tab scaffold and per-tab views.
//!
//! A [`CupertinoTabScaffold`] stacks the active [`CupertinoTabView`] above a
//! [`CupertinoTabBar`]. Tabs can spawn lazily on first activation, each view
//! may host its own navigator, and the scaffold swaps the visible view
//! whenever the bar emits [`CupertinoTabChanged`].

use super::helpers::{CupertinoScaffoldBottomInset, no_scaling_scaler, no_scaling_theme};
use super::{
    BackgroundColor, ChildOf, Children, Commands, Component, CupertinoBgColor, CupertinoContent,
    CupertinoDynamicColor, CupertinoNavigator, CupertinoNavigatorState, CupertinoPageRoute,
    CupertinoStatusBarTap, CupertinoTabBar, CupertinoTabChanged, CupertinoThemeData, Display,
    Entity, FlexDirection, Node, On, Pickable, PositionType, Query, Res, Val, spawn_content,
};
use bevy::color::Alpha;
use bevy::ecs::message::MessageWriter;
use bevy_ui_foundation::ScrollToTop;

// ── Tab scaffold & tab view ─────────────────────────────────────────────────

/// Marker for a [`CupertinoTabScaffold`] root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabScaffoldMarker;

/// Marker for the content area above the tab bar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabContentArea;

/// Runtime state attached to every [`CupertinoTabScaffold`] root.
///
/// Tab switches are instant swaps (Flutter's `_TabSwitchingView`
/// `Offstage` stack, `cupertino/tab_scaffold.dart:478-507`): the
/// previously invented 250 ms content fade was removed in WP-12 (C56).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabScaffoldState {
    /// Index of the visible tab view.
    pub current_index: usize,
}

/// Marker for one tab view inside a [`CupertinoTabScaffold`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabContentMarker {
    /// Scaffold that owns this tab view.
    pub scaffold: Entity,
    /// Zero-based tab index.
    pub index: usize,
}

/// Marker for a [`CupertinoTabView`] root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabViewMarker;

/// Pending tab builders of a [`CupertinoTabScaffold`].
///
/// Inactive tabs are not spawned until first activation by default
/// (Flutter's `shouldBuildTab` latch,
/// `cupertino/tab_scaffold.dart:484,496-498`; `spawned[index]`
/// tracks which tabs are live). `lazy_tabs(false)` spawns every
/// tab eagerly instead.
#[derive(Component, Debug, Clone)]
pub struct CupertinoTabScaffoldPendingTabs {
    /// Content area the tab views spawn into.
    pub content_area: Entity,
    /// Tab builders awaiting first activation.
    pub tabs: Vec<CupertinoTabView>,
    /// Per-tab live flags.
    pub spawned: Vec<bool>,
    /// Whether lazy spawning is active.
    pub lazy: bool,
}

/// Fluent builder for a tab's content container.
///
/// Mirrors the role of Flutter's `CupertinoTabView` (one navigation
/// stack per tab, `cupertino/tab_view.dart`): without a navigator the
/// view is a plain content slot (text label or pre-spawned entity
/// tree); with [`Self::navigator`] it hosts a full
/// [`CupertinoNavigator`] — its own stack, named routing table, and
/// restoration scope, none of which sibling tabs share. System back
/// (back-swipe / nav-bar back button) pops only the *active* tab's
/// navigator (Flutter's `NavigatorPopHandler(enabled: _isActive)`,
/// `tab_view.dart:187-208`): the scaffold toggles each tab
/// navigator's active flag on tab switches.
#[derive(Debug, Clone, Default)]
pub struct CupertinoTabView {
    pub(super) content: CupertinoContent,
    pub(super) navigator: Option<CupertinoNavigator>,
}

impl CupertinoTabView {
    /// Creates an empty tab view.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            content: CupertinoContent::Empty,
            navigator: None,
        }
    }

    /// Gives this tab its own navigator (one route stack per tab,
    /// Flutter's `CupertinoTabView`); takes precedence over the plain
    /// content slot.
    #[must_use]
    pub fn navigator(mut self, navigator: CupertinoNavigator) -> Self {
        self.navigator = Some(navigator);
        self
    }

    /// Shorthand for a tab navigator whose default (`"/"`) route is
    /// `route` (Flutter's `CupertinoTabView.builder`).
    #[must_use]
    pub fn initial_route(mut self, route: CupertinoPageRoute) -> Self {
        let navigator = self
            .navigator
            .take()
            .unwrap_or_default()
            .initial_route(route);
        self.navigator = Some(navigator);
        self
    }

    /// Registers a named page route on this tab's navigator (creating
    /// the navigator when absent; Flutter's per-tab `routes` table).
    #[must_use]
    pub fn route(mut self, name: impl Into<String>, route: CupertinoPageRoute) -> Self {
        let navigator = self.navigator.take().unwrap_or_default().route(name, route);
        self.navigator = Some(navigator);
        self
    }

    /// Returns `true` when this tab view hosts a navigator.
    #[must_use]
    pub const fn has_navigator(&self) -> bool {
        self.navigator.is_some()
    }

    /// Sets a text label as the tab content.
    #[must_use]
    pub fn content(mut self, text: impl Into<String>) -> Self {
        self.content = CupertinoContent::Text(text.into());
        self
    }

    /// Sets a pre-spawned entity as the tab content.
    #[must_use]
    pub fn child(mut self, entity: Entity) -> Self {
        self.content = CupertinoContent::Entity(entity);
        self
    }

    /// Spawns the tab view as a child of `parent` and returns its root entity.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let view = commands
            .spawn((
                CupertinoTabViewMarker,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        if let Some(navigator) = &self.navigator {
            let _ = navigator.spawn(commands, view, theme);
        } else {
            spawn_content(commands, view, &self.content, theme);
        }
        view
    }
}

/// Fluent builder for a root tabbed layout.
///
/// The scaffold stacks the active [`CupertinoTabView`] above a
/// [`CupertinoTabBar`]. Tapping a tab emits [`CupertinoTabChanged`] on the bar;
/// the scaffold observes it and swaps the visible view. The number of tab
/// views should match the number of tab bar items.
#[derive(Debug, Clone)]
pub struct CupertinoTabScaffold {
    pub(super) tab_bar: CupertinoTabBar,
    pub(super) tabs: Vec<CupertinoTabView>,
    pub(super) background_color: Option<CupertinoDynamicColor>,
    lazy_tabs: bool,
    resize_to_avoid_bottom_inset: bool,
}

impl CupertinoTabScaffold {
    /// Creates a scaffold around `tab_bar`.
    #[must_use]
    pub const fn new(tab_bar: CupertinoTabBar) -> Self {
        Self {
            tab_bar,
            tabs: Vec::new(),
            background_color: None,
            lazy_tabs: true,
            resize_to_avoid_bottom_inset: true,
        }
    }

    /// Appends one tab view.
    #[must_use]
    pub fn tab(mut self, tab: CupertinoTabView) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Appends one text tab view.
    #[must_use]
    pub fn tab_text(self, text: impl Into<String>) -> Self {
        self.tab(CupertinoTabView::default().content(text))
    }

    /// Appends one tab view hosting its own navigator (Flutter's
    /// per-tab `CupertinoTabView` navigator).
    #[must_use]
    pub fn tab_navigator(self, navigator: CupertinoNavigator) -> Self {
        self.tab(CupertinoTabView::new().navigator(navigator))
    }

    /// Selects the initial tab index.
    #[must_use]
    pub const fn current_index(mut self, index: usize) -> Self {
        self.tab_bar.current_index = index;
        self
    }

    /// Overrides the scaffold background.
    #[must_use]
    pub const fn background(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Returns the tab bar builder used by this scaffold.
    #[must_use]
    pub const fn tab_bar(&self) -> &CupertinoTabBar {
        &self.tab_bar
    }

    /// Spawns inactive tab contents lazily on first activation
    /// instead of spawning every tab up front. This is the default:
    /// Flutter builds a tab only after its first visit
    /// (`shouldBuildTab`, `cupertino/tab_scaffold.dart:484,496-498`)
    /// and keeps unvisited tabs as shrink boxes. `lazy_tabs(false)`
    /// restores the eager spawn (all tabs laid out, inactive hidden
    /// via `Display::None`).
    #[must_use]
    pub const fn lazy_tabs(mut self, lazy: bool) -> Self {
        self.lazy_tabs = lazy;
        self
    }

    /// Returns whether inactive tabs spawn lazily.
    #[must_use]
    pub const fn is_lazy_tabs(&self) -> bool {
        self.lazy_tabs
    }

    /// Stores whether the scaffold should resize around the bottom
    /// view inset (Flutter's `resizeToAvoidBottomInset`, default
    /// `true`). The content's bottom padding mirrors the foundation
    /// `ViewInsets` resource (host-supplied keyboard height) with the
    /// Flutter branch shape: an opaque tab bar pads by its height
    /// unless the view inset already covers it
    /// (`cupertino/tab_scaffold.dart:314-341`), via
    /// `sync_cupertino_scaffold_bottom_inset_system`.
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

    /// Spawns the scaffold as a child of `parent` and returns its root entity.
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
        let current_index = self
            .tab_bar
            .current_index
            .min(self.tab_bar.item_count().saturating_sub(1))
            .min(self.tabs.len().saturating_sub(1));

        let root = commands
            .spawn((
                CupertinoTabScaffoldMarker,
                CupertinoTabScaffoldState { current_index },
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

        let content_area = commands
            .spawn((
                CupertinoTabContentArea,
                Node {
                    flex_grow: 1.0,
                    width: Val::Percent(100.0),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(root),
            ))
            .id();

        let mut spawned: Vec<bool> = Vec::with_capacity(self.tabs.len());
        for (index, tab) in self.tabs.iter().enumerate() {
            let lazy_pending = self.lazy_tabs && index != current_index;
            spawned.push(!lazy_pending);
            if lazy_pending {
                continue;
            }
            spawn_tab_content(
                commands,
                tab,
                content_area,
                root,
                index,
                index == current_index,
                theme,
            );
        }
        commands
            .entity(root)
            .insert(CupertinoTabScaffoldPendingTabs {
                content_area,
                tabs: self.tabs.clone(),
                spawned,
                lazy: self.lazy_tabs,
            });

        // Keep the bar's highlighted tab and the visible tab view in sync even
        // when the host passed mismatched item/view counts.
        let mut tab_bar = self.tab_bar.clone();
        tab_bar.current_index = current_index;
        // Flutter stacks the tab bar absolutely over the content
        // (`cupertino/tab_scaffold.dart:354-373`) under a
        // `withNoTextScaling` context (`:358`); the content is padded
        // by the bar height only when the bar fully obstructs
        // (alpha `0xFF`, `bottom_tab_bar.dart:140-143`), which the
        // bottom-inset sync owns.
        let bar_theme = no_scaling_theme(theme);
        let bar = tab_bar.spawn(commands, root, &bar_theme);
        commands.entity(bar).insert(no_scaling_scaler());
        let bar_height = tab_bar.height_dp();
        commands.entity(bar).insert(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            width: Val::Percent(100.0),
            min_height: Val::Px(bar_height),
            flex_direction: crate::components::shared::rtl_row_direction(theme.direction),
            align_items: super::AlignItems::Stretch,
            ..Node::default()
        });
        // Bit-exact `alpha == 0xFF` (Flutter's `opaque` test,
        // `cupertino/bottom_tab_bar.dart:140-143`).
        let bar_opaque = theme
            .resolved_color(
                &tab_bar
                    .background_color
                    .unwrap_or(theme.bar_background_color),
            )
            .alpha()
            .to_bits()
            == 1.0_f32.to_bits();
        commands.entity(root).insert(CupertinoScaffoldBottomInset {
            content: content_area,
            resize_to_avoid_bottom_inset: self.resize_to_avoid_bottom_inset,
            opaque_base_dp: if bar_opaque { bar_height } else { 0.0 },
        });
        commands.entity(bar).observe(on_tab_changed_sync_scaffold);
        // Status-bar tap (WP-16/C58/F8): forward to the foundation
        // scroll-to-top scoped to the active tab's subtree.
        commands
            .entity(root)
            .observe(on_cupertino_status_bar_tap_tab_scaffold);

        root
    }
}

/// Spawns one tab view's content into the scaffold's content area
/// (eager at scaffold spawn, or lazily on first activation).
fn spawn_tab_content(
    commands: &mut Commands,
    tab: &CupertinoTabView,
    content_area: Entity,
    scaffold: Entity,
    index: usize,
    visible: bool,
    theme: &CupertinoThemeData,
) {
    let content = tab.spawn(commands, content_area, theme);
    commands.entity(content).insert((
        CupertinoTabContentMarker { scaffold, index },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            display: if visible {
                Display::Flex
            } else {
                Display::None
            },
            flex_direction: FlexDirection::Column,
            ..Node::default()
        },
    ));
    // Per-tab navigator active flag (Flutter's `NavigatorPopHandler`
    // enabled by `_isActive`): a tab spawned hidden starts inactive
    // for system-back purposes; tab switches toggle it in
    // `on_tab_changed_sync_scaffold`.
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let Some(children) = world.get::<Children>(content) else {
            return;
        };
        let children: Vec<Entity> = children.iter().copied().collect();
        for child in children {
            if let Some(mut state) = world.get_mut::<CupertinoNavigatorState>(child) {
                state.set_active(visible);
            }
        }
    });
}

/// Swaps the visible tab view when the scaffold's tab bar changes index.
///
/// With `lazy_tabs(true)`, a not-yet-spawned tab is spawned on this
/// first activation (into the scaffold's content area, visible)
/// before the display swap runs.
fn on_tab_changed_sync_scaffold(
    changed: On<CupertinoTabChanged>,
    parents: Query<&ChildOf>,
    mut scaffolds: Query<&mut CupertinoTabScaffoldState>,
    mut contents: Query<(&CupertinoTabContentMarker, &mut Node)>,
    content_children: Query<(&CupertinoTabContentMarker, &Children)>,
    mut navigator_states: Query<&mut CupertinoNavigatorState>,
    mut pending_tabs: Query<&mut CupertinoTabScaffoldPendingTabs>,
    theme: Option<Res<CupertinoThemeData>>,
    mut commands: Commands,
) {
    let Ok(parent) = parents.get(changed.entity) else {
        return;
    };
    let scaffold = parent.parent();
    let Ok(mut state) = scaffolds.get_mut(scaffold) else {
        return;
    };
    state.current_index = changed.index;
    // Instant swap (Flutter's Offstage stack): no fade drives the
    // newly visible tab's opacity (C56).
    if let Ok(mut pending) = pending_tabs.get_mut(scaffold)
        && pending.lazy
        && pending.spawned.get(changed.index).copied() == Some(false)
    {
        pending.spawned[changed.index] = true;
        let tab = pending.tabs.get(changed.index).cloned();
        let content_area = pending.content_area;
        if let Some(tab) = tab {
            let theme_data = theme.as_deref().cloned().unwrap_or_default();
            spawn_tab_content(
                &mut commands,
                &tab,
                content_area,
                scaffold,
                changed.index,
                true,
                &theme_data,
            );
        }
    }
    for (marker, mut node) in &mut contents {
        if marker.scaffold != scaffold {
            continue;
        }
        let display = if marker.index == changed.index {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    // Per-tab navigator active flags: only the visible tab's
    // navigator answers system back (Flutter's `NavigatorPopHandler`
    // per `CupertinoTabView`, `tab_view.dart:187-208`).
    for (marker, children) in &content_children {
        if marker.scaffold != scaffold {
            continue;
        }
        let active = marker.index == changed.index;
        for child in children {
            if let Ok(mut state) = navigator_states.get_mut(*child)
                && state.is_active() != active
            {
                state.set_active(active);
            }
        }
    }
}

/// Forwards a host-emitted [`CupertinoStatusBarTap`] to the foundation
/// scroll-to-top, scoped to the *active* tab's subtree (Flutter
/// handles the tap in the foreground page scaffold,
/// `cupertino/page_scaffold.dart:114-134`; a Bevy tab's content is
/// host-built and may carry no page scaffold, so the tab scaffold
/// forwards to its active tab; WP-16/C58/F8). Inactive tabs keep
/// their scroll offsets.
fn on_cupertino_status_bar_tap_tab_scaffold(
    tap: On<CupertinoStatusBarTap>,
    scaffolds: Query<&CupertinoTabScaffoldState>,
    contents: Query<(Entity, &CupertinoTabContentMarker)>,
    mut writer: MessageWriter<ScrollToTop>,
) {
    let Ok(state) = scaffolds.get(tap.entity) else {
        return;
    };
    let active = contents
        .iter()
        .find(|(_, marker)| marker.scaffold == tap.entity && marker.index == state.current_index)
        .map(|(entity, _)| entity);
    if let Some(active) = active {
        writer.write(ScrollToTop::scoped(active));
    }
}
