//! `iOS`-style bottom tab bar ([`CupertinoTabBar`]).
//!
//! The bar paints one icon or label per tab over a translucent background and
//! a top hairline, and keeps the active selection in [`CupertinoTabBarState`].
//! Selection runs on Bevy's tab widgets when `TabPlugin` is present, with a
//! legacy `Activate` fallback otherwise; the systems here also re-tint,
//! re-scale and localize the spawned items.

use super::{
    Activate, Added, AlignItems, BackgroundColor, Changed, ChildOf, Children, Color, Commands,
    Component, CupertinoBgColor, CupertinoColors, CupertinoDynamicColor, CupertinoIcon,
    CupertinoIconColor, CupertinoIconGlyph, CupertinoIconSpec, CupertinoTabChanged,
    CupertinoTabTapped, CupertinoTextColor, CupertinoThemeData, Entity, FlexDirection, FontSize,
    HAIRLINE_DP, Has, InteractionDisabled, Justify, JustifyContent, Node, On, Or, Pickable,
    PositionType, Query, Res, SelectedTab, TAB_BAR_BORDER_COLOR, TAB_BAR_HEIGHT_DP,
    TAB_BAR_ICON_SIZE_DP, Tab, TabIndex, TabList, Text, TextColor, TextFont, TextLayout, UiRect,
    Val, ValueChange, With, Without, bottom_safe_area_node,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_line_height, effective_text_style,
    project_text_font, rtl_row_direction, scaled_size_for_factor, spawn_text_styled,
    sync_text_style_decorations, write_letter_spacing,
};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::localization_scope::CupertinoLocalizationInputs;
use crate::foundations::scope::scoped_theme;
use accesskit::Role;
use bevy::color::Alpha as _;
use bevy::ecs::change_detection::DetectChanges;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::text::LetterSpacing;
use bevy_ui_foundation::{
    ControlledOutcome, ControlledSync, SemanticsProperties, TapSlopGuard, TapSlopTracker, reconcile,
};

// ── Tab bar ─────────────────────────────────────────────────────────────────

/// One item of a [`CupertinoTabBar`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CupertinoTabItem {
    /// Icon shown while the tab is inactive.
    pub icon: CupertinoIcon,
    /// Optional icon shown while the tab is active.
    pub active_icon: Option<CupertinoIcon>,
    /// Optional label below the icon.
    pub label: Option<String>,
    /// Optional screen-reader label for icon-only tabs (audit 28-15):
    /// painted nowhere — it only feeds the tab's semantics label when
    /// `label` is `None`. A non-empty value here wins over the visible
    /// `label` for assistive technology; empty values are ignored.
    /// When neither is set (plain [`Self::icon_only`]), the spawn
    /// derives the semantics label from the icon identity (the
    /// catalog `icon_spec` name when set, else `icon.name()`), so every
    /// tab is named for screen readers even without visible text.
    pub semantic_label: Option<String>,
    /// Optional pre-spawned entity shown in place of the glyph icon
    /// while inactive (Flutter's arbitrary item icon widget).
    pub icon_entity: Option<Entity>,
    /// Optional pre-spawned entity shown while active; falls back
    /// to `icon_entity`. Placement is spawn-time (the entity is
    /// re-parented once, for the initially active state).
    pub active_icon_entity: Option<Entity>,
    /// Optional builder-ready catalog icon shown while inactive
    /// (CUPF-01), overriding the painted glyph of `icon` when set —
    /// use it for any of the 1,322 Flutter catalog names outside
    /// the typed [`CupertinoIcon`] subset. The typed `icon` still
    /// drives the icon-font binding fallback.
    pub icon_spec: Option<CupertinoIconSpec>,
    /// Optional catalog icon shown while active (CUPF-01),
    /// overriding `active_icon`/`icon_spec` when set.
    pub active_icon_spec: Option<CupertinoIconSpec>,
}

impl CupertinoTabItem {
    /// Creates an item with an icon and a label.
    #[must_use]
    pub fn new(icon: CupertinoIcon, label: impl Into<String>) -> Self {
        Self {
            icon,
            active_icon: None,
            label: Some(label.into()),
            semantic_label: None,
            icon_entity: None,
            active_icon_entity: None,
            icon_spec: None,
            active_icon_spec: None,
        }
    }

    /// Creates an item without a label.
    #[must_use]
    pub const fn icon_only(icon: CupertinoIcon) -> Self {
        Self {
            icon,
            active_icon: None,
            label: None,
            semantic_label: None,
            icon_entity: None,
            active_icon_entity: None,
            icon_spec: None,
            active_icon_spec: None,
        }
    }

    /// Sets the screen-reader label painted nowhere (audit 28-15):
    /// the assistive-technology name of an icon-only tab, e.g.
    /// `CupertinoTabItem::icon_only(Home).semantic_label("Home")`.
    /// A non-empty value wins over the visible `label` for semantics;
    /// without it the spawn falls back to the visible label, then to
    /// the icon identity (see the `semantic_label` field docs).
    #[must_use]
    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.semantic_label = Some(label.into());
        self
    }

    /// Sets the icon shown while the tab is active.
    #[must_use]
    pub const fn active_icon(mut self, icon: CupertinoIcon) -> Self {
        self.active_icon = Some(icon);
        self
    }

    /// Paints the catalog icon `spec` while inactive (CUPF-01),
    /// overriding the glyph of the typed `icon`; pair with any
    /// typed icon (the fallback glyph binding) via
    /// [`Self::new`]/[`Self::icon_only`].
    #[must_use]
    pub const fn icon_spec(mut self, spec: CupertinoIconSpec) -> Self {
        self.icon_spec = Some(spec);
        self
    }

    /// Paints the catalog icon `spec` while active (CUPF-01),
    /// overriding `active_icon` and falling back to `icon_spec`
    /// when unset.
    #[must_use]
    pub const fn active_icon_spec(mut self, spec: CupertinoIconSpec) -> Self {
        self.active_icon_spec = Some(spec);
        self
    }

    /// Shows a pre-spawned entity instead of the glyph while inactive.
    #[must_use]
    pub const fn icon_entity(mut self, entity: Entity) -> Self {
        self.icon_entity = Some(entity);
        self
    }

    /// Shows a pre-spawned entity instead of the glyph while active.
    #[must_use]
    pub const fn active_icon_entity(mut self, entity: Entity) -> Self {
        self.active_icon_entity = Some(entity);
        self
    }
}

/// Derived screen-reader label of a tab item with no usable label of
/// its own (audit 28-15): the painted icon's identity prettified for
/// announcement (`"house_fill"` -> `"House fill"`, `"home"` ->
/// `"Home"`). The catalog `icon_spec` names the glyph actually
/// painted while inactive, so it wins over the typed `icon` name;
/// an empty/blank derivation falls back to `"Tab"`, keeping every
/// tab named.
fn derived_tab_semantics_label(item: &CupertinoTabItem) -> String {
    let raw = item
        .icon_spec
        .and_then(CupertinoIconSpec::name)
        .unwrap_or_else(|| item.icon.name());
    let mut label = String::with_capacity(raw.len());
    for (index, character) in raw.chars().enumerate() {
        if character == '_' {
            label.push(' ');
        } else if index == 0 {
            label.extend(character.to_uppercase());
        } else {
            label.push(character);
        }
    }
    if label.trim().is_empty() {
        "Tab".to_owned()
    } else {
        label
    }
}

/// Marker for a [`CupertinoTabBar`] root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabBarMarker;

/// Runtime state attached to every [`CupertinoTabBar`] root.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabBarState {
    /// Index of the currently active tab.
    pub current_index: usize,
    /// Number of tabs in the bar.
    pub item_count: usize,
    /// Whether taps are ignored.
    pub disabled: bool,
}

/// Active and inactive tint of a [`CupertinoTabBar`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoTabBarTint {
    /// Tint of the active icon and label.
    pub active: CupertinoDynamicColor,
    /// Tint of the inactive icons and labels.
    pub inactive: CupertinoDynamicColor,
}

/// Marker for the interactive root of one tab item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabItemMarker {
    /// Tab bar that owns this item.
    pub bar: Entity,
    /// Zero-based tab index.
    pub index: usize,
}

/// Marker for the icon glyph of one tab item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabItemIcon {
    /// Tab bar that owns this icon.
    pub bar: Entity,
    /// Zero-based tab index.
    pub index: usize,
    /// Icon shown while inactive.
    pub icon: CupertinoIcon,
    /// Optional icon shown while active.
    pub active_icon: Option<CupertinoIcon>,
    /// Optional catalog icon shown while inactive (CUPF-01),
    /// overriding the painted glyph of `icon` when set.
    pub icon_spec: Option<CupertinoIconSpec>,
    /// Optional catalog icon shown while active (CUPF-01),
    /// overriding `active_icon` when set.
    pub active_icon_spec: Option<CupertinoIconSpec>,
}

/// Marker for the label of one tab item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabItemLabel {
    /// Tab bar that owns this label.
    pub bar: Entity,
    /// Zero-based tab index.
    pub index: usize,
}

/// Marker for the top hairline painted by a tab bar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabBarHairline;

/// Marker on a host entity placed in a tab item's icon slot.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTabItemEntityIcon {
    /// Tab bar that owns this item.
    pub bar: Entity,
    /// Zero-based tab index.
    pub index: usize,
}

/// Fluent builder for an `iOS`-style bottom tab bar.
///
/// The bar is 50 dp high, filled with the theme's translucent
/// [`bar_background_color`](CupertinoThemeData::bar_background_color), and
/// separated from the content by a 0.5 dp top hairline. Selection behaviour
/// runs on Bevy's tab widgets under Cupertino visuals: the root carries
/// `TabList` (horizontal, manual activation — arrows move focus,
/// `Enter`/`Space` select) plus `SelectedTab`, and each item carries `Tab`
/// instead of a button (a `Button`'s click observer would stop propagation
/// to the list, and its automatic `Button` accessibility role would fight
/// the `Tab` role). With the Bevy `TabPlugin` registered (the navigation
/// plugin does this for you), clicks and focused keys propose a new
/// selection through `ValueChange`; the bar's write-back observer applies
/// it to [`CupertinoTabBarState`], retints the icons and labels, and emits
/// [`CupertinoTabChanged`] exactly once per real change. Every tap
/// (including re-tapping the selected tab) additionally emits
/// [`CupertinoTabTapped`], mirroring Flutter's `onTap` (CUP-05).
/// Removing `TabList`
/// from the root stands Bevy's observers down and revives the legacy
/// `Activate` fallback on the items, for pure-state usage.
#[derive(Debug, Clone)]
pub struct CupertinoTabBar {
    pub(super) items: Vec<CupertinoTabItem>,
    pub(super) current_index: usize,
    disabled: bool,
    active_color: Option<CupertinoDynamicColor>,
    inactive_color: Option<CupertinoDynamicColor>,
    pub(super) background_color: Option<CupertinoDynamicColor>,
    pub(super) border_color: Option<CupertinoDynamicColor>,
    pub(super) height_dp: f32,
    icon_size_dp: f32,
    apply_safe_area: bool,
    border_width_dp: f32,
}

impl Default for CupertinoTabBar {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: 0,
            disabled: false,
            active_color: None,
            inactive_color: None,
            background_color: None,
            border_color: None,
            height_dp: TAB_BAR_HEIGHT_DP,
            icon_size_dp: TAB_BAR_ICON_SIZE_DP,
            apply_safe_area: true,
            border_width_dp: HAIRLINE_DP,
        }
    }
}

impl CupertinoTabBar {
    /// Creates a tab bar from its items.
    ///
    /// Apple's `HIG` recommends at least two tabs; the builder accepts any
    /// count so hosts can build and tear down the bar incrementally.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = CupertinoTabItem>) -> Self {
        Self {
            items: items.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Appends one tab item.
    #[must_use]
    pub fn item(mut self, item: CupertinoTabItem) -> Self {
        self.items.push(item);
        self
    }

    /// Selects the initial active tab.
    ///
    /// The index is clamped to the item count when the bar is spawned.
    #[must_use]
    pub const fn current_index(mut self, index: usize) -> Self {
        self.current_index = index;
        self
    }

    /// Disables every tab: no tint changes and no [`CupertinoTabChanged`].
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Overrides the active tint (defaults to the theme's primary colour).
    #[must_use]
    pub const fn active_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.active_color = Some(color);
        self
    }

    /// Overrides the inactive tint (defaults to
    /// [`CupertinoColors::INACTIVE_GRAY`]).
    #[must_use]
    pub const fn inactive_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.inactive_color = Some(color);
        self
    }

    /// Overrides the translucent bar fill.
    #[must_use]
    pub const fn background(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the top hairline colour.
    #[must_use]
    pub const fn border(mut self, color: CupertinoDynamicColor) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Overrides the top border thickness in logical pixels
    /// (Flutter's `border` top side width). The builder defaults to
    /// [`HAIRLINE_DP`]. A non-positive or non-finite value resolves to
    /// [`HAIRLINE_DP`] at spawn. Only the top edge is modelled (the
    /// simplified border verdict).
    #[must_use]
    pub const fn border_width(mut self, width_dp: f32) -> Self {
        self.border_width_dp = width_dp;
        self
    }

    /// Returns the configured border thickness in logical pixels.
    /// A non-positive or non-finite value resolves to [`HAIRLINE_DP`]
    /// at spawn.
    #[must_use]
    pub const fn border_width_dp(&self) -> f32 {
        self.border_width_dp
    }

    /// Overrides the bar height.
    #[must_use]
    pub const fn height(mut self, height_dp: f32) -> Self {
        self.height_dp = height_dp;
        self
    }

    /// Overrides the icon size.
    #[must_use]
    pub const fn icon_size(mut self, icon_size_dp: f32) -> Self {
        self.icon_size_dp = icon_size_dp;
        self
    }

    /// Keeps the bar clear of the bottom safe-area inset (the home
    /// indicator), mirroring Flutter's `height + viewPadding.bottom`
    /// box with the tab row padded up by the inset
    /// (`cupertino/bottom_tab_bar.dart:148,175,183`). Default `true`;
    /// set `false` when the host already pads for the inset itself, so
    /// the inset is not applied twice. The inset is driven at runtime
    /// by the foundation `sync_safe_area_system` (registered by
    /// `UiFoundationPlugin`, which `CupertinoPlugin` bundles); at a
    /// zero inset the layout is unchanged.
    #[must_use]
    pub const fn apply_safe_area(mut self, apply: bool) -> Self {
        self.apply_safe_area = apply;
        self
    }

    /// Returns `true` when the bottom safe-area inset is applied.
    #[must_use]
    pub const fn applies_safe_area(&self) -> bool {
        self.apply_safe_area
    }

    /// Returns the number of configured items.
    #[must_use]
    pub const fn item_count(&self) -> usize {
        self.items.len()
    }

    /// Returns the configured bar height in density-independent pixels.
    #[must_use]
    pub const fn height_dp(&self) -> f32 {
        self.height_dp
    }

    /// Spawns the bar as a child of `parent` and returns its root entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the bar subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        // Flutter asserts at least two items, a valid current index,
        // and a non-negative height (`cupertino/bottom_tab_bar.dart:72-80`).
        // Empty bars stay spawnable for incremental building
        // (`Default` + `.item(..)`), so the count assert only fires
        // for a non-empty bar below the HIG minimum.
        debug_assert!(
            self.items.is_empty() || self.items.len() >= 2,
            "Tabs need at least 2 items to conform to Apple's HIG"
        );
        debug_assert!(
            self.items.is_empty() || self.current_index < self.items.len(),
            "currentIndex must be within the tab items"
        );
        debug_assert!(self.height_dp >= 0.0, "tab bar height must be >= 0");
        let item_count = self.items.len();
        let current_index = self.current_index.min(item_count.saturating_sub(1));
        // Item tints are solved against the scaffold like the bar
        // background: theme defaults take the exact solve, explicit
        // host colours keep their RGB. Opaque tints (the defaults)
        // pass through unchanged.
        let active_color = super::shared::solved_bar_background(
            &self.active_color.unwrap_or(theme.primary_color),
            theme,
            self.active_color.is_none(),
        );
        let inactive_color = super::shared::solved_bar_background(
            &self
                .inactive_color
                .unwrap_or(CupertinoColors::INACTIVE_GRAY),
            theme,
            self.inactive_color.is_none(),
        );
        // The default bar material takes the exact sRGB solve against
        // the scaffold; an explicit host colour keeps its RGB (see
        // `solved_bar_background`).
        let background = super::shared::solved_bar_background(
            &self.background_color.unwrap_or(theme.bar_background_color),
            theme,
            self.background_color.is_none(),
        );
        let border = self.border_color.unwrap_or(TAB_BAR_BORDER_COLOR);
        let height = self.height_dp.max(0.0);
        let icon_size = self.icon_size_dp.max(0.0);
        // Standalone tab labels scale with the full ambient factor
        // (Flutter's tab bar has no `_clampedTextScaler` — only the
        // nav bar's toolbar components clamp, `cupertino/
        // bottom_tab_bar.dart:179-182` vs `nav_bar.dart:2203-2206`);
        // inside a tab scaffold the NoScaling spawn theme pins them
        // at the authored size (C56/C-22). The styled label spawn
        // below derives that size from the style at the theme scale.

        let root = commands
            .spawn((
                CupertinoTabBarMarker,
                CupertinoTabBarState {
                    current_index,
                    item_count,
                    disabled: self.disabled,
                },
                CupertinoTabBarTint {
                    active: active_color,
                    inactive: inactive_color,
                },
                // Bevy tab behaviour: horizontal strip, manual activation
                // (arrows/Home/End move focus, Enter/Space and clicks
                // select) — the pre-migration Cupertino semantics, where
                // focus alone never changed the active tab. `TabList`
                // requires `SelectedTab` and auto-adds the `TabList`
                // accessibility role; the concrete selection is inserted
                // below once the items exist.
                TabList::default(),
                Node {
                    width: Val::Percent(100.0),
                    // `min_height`, not a fixed height: the safe-area
                    // bottom padding must grow the total bar height past
                    // the inset-free height (Flutter
                    // `bottom_tab_bar.dart:175`), which a fixed `height`
                    // would squeeze away.
                    min_height: Val::Px(height),
                    // RTL spawn: the first tab sits at the right edge
                    // (Flutter resolves the tab row against textDirection).
                    flex_direction: rtl_row_direction(theme.direction),
                    align_items: AlignItems::Stretch,
                    ..Node::default()
                },
                BackgroundColor(theme.resolved_color(&background)),
                CupertinoBgColor(background),
                // CUP-20: non-opaque tab bars wrap in a 10 dp
                // `BackdropFilter` blur (`bottom_tab_bar.dart:198-203`,
                // gated by `opaque()` at `:139-143`). `bevy_ui` has no
                // backdrop pass; the spec is stamped for a host pass.
                crate::foundations::backdrop::cupertino_bar_backdrop_filter(
                    true,
                    theme.resolved_color(&background).alpha(),
                ),
                ChildOf(parent),
            ))
            .id();
        if self.apply_safe_area {
            commands.entity(root).insert(bottom_safe_area_node());
        }
        // Bevy-originated selection requests (`ValueChange` from clicks and
        // focused keys) land here; see `on_cupertino_tab_value_change`.
        commands.entity(root).observe(on_cupertino_tab_value_change);

        let border_width = if self.border_width_dp > 0.0 && self.border_width_dp.is_finite() {
            self.border_width_dp
        } else {
            HAIRLINE_DP
        };
        commands.spawn((
            CupertinoTabBarHairline,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                height: Val::Px(border_width),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&border)),
            CupertinoBgColor(border),
            Pickable::IGNORE,
            ChildOf(root),
        ));

        let mut selected_entity: Option<Entity> = None;
        for (index, item) in self.items.iter().enumerate() {
            let active = index == current_index;
            let color = if active { active_color } else { inactive_color };
            let shown_icon = if active {
                item.active_icon.unwrap_or(item.icon)
            } else {
                item.icon
            };
            // CUPF-01: a catalog spec paints its resolved glyph over
            // the typed icon's glyph (typed binding stays as the
            // icon-font fallback).
            let shown_spec = if active {
                item.active_icon_spec.or(item.icon_spec)
            } else {
                item.icon_spec
            };
            let shown_glyph = shown_spec
                .and_then(CupertinoIconSpec::glyph)
                .unwrap_or_else(|| shown_icon.glyph());

            // Accessibility: the item label rides on the tab's
            // semantics properties (published by the foundation sync,
            // WP-5/A-07). Transferred at spawn from
            // `CupertinoTabItem` (an explicit `semantic_label` wins,
            // then the visible `label` — whose Text is spawned below
            // from the same value — then the derived icon name); the selected flag is
            // seeded from the spawn selection and kept in step by the
            // localization sync from `CupertinoTabBarState`.
            // Boundary: tabs are configured once at spawn — there is no
            // runtime tab-list mutation API, so mutating the label
            // `Text` afterwards does not re-sync the properties
            // (respawn the bar to relabel).
            let mut tab_a11y = SemanticsProperties::new(Role::Tab).selected(active);
            // Audit 28-15: an explicit `semantic_label` names the tab
            // for assistive technology without painting visible text;
            // otherwise the visible label names it, and an icon-only
            // tab derives its name from the icon identity so it is
            // never unnamed. Empty strings on either field count as
            // unset.
            tab_a11y.label = Some(
                item.semantic_label
                    .as_deref()
                    .filter(|label| !label.is_empty())
                    .map(str::to_owned)
                    .or_else(|| {
                        item.label
                            .as_deref()
                            .filter(|label| !label.is_empty())
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| derived_tab_semantics_label(item)),
            );
            let item_entity = commands
                .spawn((
                    CupertinoTabItemMarker { bar: root, index },
                    // Bevy tab header (auto `Tab` accessibility role,
                    // `Selectable`, derived `Selected`): deliberately not a
                    // `Button`, whose click observer stops propagation to
                    // the `TabList` and whose Enter/Space handling would
                    // double-step with the tab keyboard observer. The
                    // explicit sequential `TabIndex` is the no-plugin
                    // fallback (tab through every item, like before
                    // migration); with `TabPlugin` the derived-state system
                    // rewrites it to the roving pattern (0/-1).
                    Tab,
                    tab_a11y,
                    TabIndex(i32::try_from(index).unwrap_or(i32::MAX)),
                    Node {
                        // Flutter wraps every tab in `Expanded`, so all items
                        // share the bar width equally. A zero basis makes the
                        // flex growth distribute the full width instead of
                        // only the space left over after each item's content.
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        height: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexEnd,
                        align_items: AlignItems::Center,
                        // Flutter pads the item column by 4 dp
                        // (`bottom_tab_bar.dart` item padding); Bevy's
                        // text baseline sits ~0.5 dp higher than
                        // Flutter's at this size (measured label ink
                        // 1px up), so the pad is 0.5 dp narrower to
                        // land the glyphs at the measured position.
                        padding: UiRect::bottom(Val::Px(3.5)),
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    TapSlopGuard,
                    TapSlopTracker::default(),
                    ChildOf(root),
                ))
                .id();
            if active {
                selected_entity = Some(item_entity);
            }
            if self.disabled {
                commands.entity(item_entity).insert(InteractionDisabled);
            }
            commands.entity(item_entity).observe(on_tab_item_activated);
            // CUP-05: tap observers emit `CupertinoTabTapped` on
            // every tap (including re-taps of the selected tab,
            // which Bevy's `ValueChange` proposals suppress) while
            // the `TabList` path owns selection changes.
            commands
                .entity(item_entity)
                .observe(on_tab_item_pointer_click);
            commands
                .entity(item_entity)
                .observe(on_tab_item_focused_input);

            let icon_slot = commands
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        width: Val::Percent(100.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(item_entity),
                ))
                .id();

            // Entity icon slot: a pre-spawned entity replaces the
            // glyph for the state the item spawns in (active slot
            // falls back to the inactive entity). The glyph path
            // keeps swapping on selection changes; entity placement
            // is spawn-time only.
            let entity_icon = if active {
                item.active_icon_entity.or(item.icon_entity)
            } else {
                item.icon_entity
            };
            if let Some(entity) = entity_icon {
                commands.entity(entity).insert((
                    CupertinoTabItemEntityIcon { bar: root, index },
                    ChildOf(icon_slot),
                ));
            } else {
                commands.spawn((
                    CupertinoTabItemIcon {
                        bar: root,
                        index,
                        icon: item.icon,
                        active_icon: item.active_icon,
                        icon_spec: item.icon_spec,
                        active_icon_spec: item.active_icon_spec,
                    },
                    CupertinoIconGlyph(shown_icon),
                    Text::new(shown_glyph),
                    TextFont {
                        font_size: FontSize::Px(icon_size),
                        ..TextFont::default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(theme.resolved_color(&color)),
                    CupertinoIconColor(color),
                    Node {
                        width: Val::Px(icon_size),
                        height: Val::Px(icon_size),
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(icon_slot),
                ));
            }

            if let Some(label) = &item.label {
                // WP-24-7/CUP-F01: the bound `tabLabelTextStyle` drives
                // the spawn through `spawn_text_styled` — size at the
                // theme scale, weight, tracking
                // (-0.24, `cupertino/text_theme.dart:68`), font handle,
                // slant/features/variations, and decorations all ride
                // the style instead of being re-extracted as scalars.
                // Both states merge only the colour
                // (`cupertino/bottom_tab_bar.dart:181,272-273`), so the
                // selection-state binding and the centred layout (and
                // the plain default `Node` the hand-built spawn
                // required) override the styled defaults.
                let label_entity = spawn_text_styled(
                    commands,
                    item_entity,
                    label.as_str(),
                    &theme.text_theme.tab_label,
                    theme,
                );
                commands.entity(label_entity).insert((
                    CupertinoTabItemLabel { bar: root, index },
                    TextLayout::justify(Justify::Center),
                    CupertinoTextColor(color),
                    TextColor(theme.resolved_color(&color)),
                    Node::default(),
                ));
            }
        }

        // Seed both selection copies and the sync marker in agreement, so
        // the first sync pass cannot mistake the initial selection for a
        // change (and emit a spurious `CupertinoTabChanged`).
        let controlled_sync = ControlledSync::adopted(selected_entity);
        commands
            .entity(root)
            .insert((SelectedTab(selected_entity), controlled_sync));

        root
    }
}

/// Switches the active tab when a tab item is activated (legacy fallback).
///
/// Presence gate: while the bar carries `TabList`, Bevy's `TabPlugin` owns
/// activation (clicks and focused keys propose `ValueChange`, applied by
/// [`on_cupertino_tab_value_change`]) and this handler stands down, so the
/// two paths can never double-apply. Removing `TabList` from the root (the
/// pure-state/headless fallback) stands Bevy's observers down and revives
/// this handler unchanged: it ignores disabled bars and re-activation of
/// the current tab, so [`CupertinoTabChanged`] fires only for a real index
/// change, and it keeps `SelectedTab` and the sync marker in agreement for
/// if `TabList` is restored.
fn on_tab_item_activated(
    activate: On<Activate>,
    items: Query<&CupertinoTabItemMarker>,
    mut bars: Query<(
        &mut CupertinoTabBarState,
        Option<&mut ControlledSync<Option<Entity>>>,
        Has<TabList>,
    )>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    let Ok((mut state, sync, has_tab_list)) = bars.get_mut(item.bar) else {
        return;
    };
    if has_tab_list {
        return;
    }
    if state.disabled {
        return;
    }
    // CUP-05: every activation is a tap, including re-tapping the
    // selected tab; the change event below stays change-only.
    commands.trigger(CupertinoTabTapped {
        entity: item.bar,
        index: item.index,
    });
    if state.current_index == item.index {
        return;
    }
    state.current_index = item.index;
    if let Some(mut sync) = sync {
        sync.adopt(Some(activate.entity));
        commands
            .entity(item.bar)
            .insert(SelectedTab(Some(activate.entity)));
    }
    commands.trigger(CupertinoTabChanged {
        entity: item.bar,
        index: item.index,
    });
}

/// Emits [`CupertinoTabTapped`] for a primary pointer tap on a tab
/// item while the bar carries `TabList` (CUP-05).
///
/// Bevy's `tablist_on_click` consumes the click but deliberately does
/// not re-emit `ValueChange` for the already-selected tab, so without
/// this observer a re-tap would be silent (Flutter's `onTap` fires for
/// every tap, `bottom_tab_bar.dart:228-232`). The observer runs as the
/// click bubbles through the item — before the root's proposal — and
/// does not stop propagation, so a changing tap emits `Tapped` here
/// and `CupertinoTabChanged` from the write-back observer. Disabled
/// bars/items and non-primary buttons emit nothing; without `TabList`
/// the legacy `Activate` fallback owns tap emission instead.
fn on_tab_item_pointer_click(
    click: On<PointerClick>,
    items: Query<(&CupertinoTabItemMarker, Has<InteractionDisabled>)>,
    bars: Query<(&CupertinoTabBarState, Has<TabList>)>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let Ok((item, item_disabled)) = items
        .get(click.entity)
        .or_else(|_| items.get(click.original_event_target()))
    else {
        return;
    };
    if item_disabled {
        return;
    }
    let Ok((state, has_tab_list)) = bars.get(item.bar) else {
        return;
    };
    if !has_tab_list || state.disabled {
        return;
    }
    commands.trigger(CupertinoTabTapped {
        entity: item.bar,
        index: item.index,
    });
}

/// Emits [`CupertinoTabTapped`] when a focused tab item is activated
/// with `Enter`/`Space` while the bar carries `TabList` (CUP-05).
///
/// The keyboard counterpart of [`on_tab_item_pointer_click`]: Bevy's
/// tab key observer suppresses the re-proposal for the selected tab,
/// so a focused re-activation would otherwise be silent. Arrow/Home/
/// End focus moves are not activations and emit nothing here.
fn on_tab_item_focused_input(
    input: On<FocusedInput<KeyboardInput>>,
    items: Query<(&CupertinoTabItemMarker, Has<InteractionDisabled>)>,
    bars: Query<(&CupertinoTabBarState, Has<TabList>)>,
    mut commands: Commands,
) {
    if input.input.state != ButtonState::Pressed || input.input.repeat {
        return;
    }
    if !matches!(input.input.key_code, KeyCode::Enter | KeyCode::Space) {
        return;
    }
    let Ok((item, item_disabled)) = items.get(input.focused_entity) else {
        return;
    };
    if item_disabled {
        return;
    }
    let Ok((state, has_tab_list)) = bars.get(item.bar) else {
        return;
    };
    if !has_tab_list || state.disabled {
        return;
    }
    commands.trigger(CupertinoTabTapped {
        entity: item.bar,
        index: item.index,
    });
}

/// Applies Bevy-originated `ValueChange<Option<Entity>>` proposals (source:
/// the tab-bar root) to the Cupertino state.
///
/// This is the write-back observer for Bevy's controlled tab pattern: the
/// `TabPlugin` observers (primary click, `Enter`/`Space` on the focused
/// tab, and — in automatic activation mode only — focus moves) never mutate
/// `SelectedTab` themselves, so this observer resolves the proposed tab to
/// its index, updates [`CupertinoTabBarState`], writes `SelectedTab` back,
/// advances the sync marker, and emits [`CupertinoTabChanged`] exactly once
/// per real change (re-selecting the current tab emits nothing, matching
/// Bevy, which does not even propose it). Disabled bars and disabled or
/// foreign tabs ignore proposals, matching the Bevy observers' own gates.
/// It supersedes Bevy's `tablist_self_update` helper — registering both
/// would race two uncoordinated `SelectedTab` writes.
fn on_cupertino_tab_value_change(
    change: On<ValueChange<Option<Entity>>>,
    items: Query<(&CupertinoTabItemMarker, Has<InteractionDisabled>)>,
    mut bars: Query<(
        &mut CupertinoTabBarState,
        Option<&mut ControlledSync<Option<Entity>>>,
        Has<TabList>,
    )>,
    mut commands: Commands,
) {
    let bar = change.source;
    let Some(tab) = change.value else {
        return;
    };
    let Ok((item, item_disabled)) = items.get(tab) else {
        return;
    };
    if item.bar != bar || item_disabled {
        return;
    }
    let index = item.index;
    let Ok((mut state, sync, has_tab_list)) = bars.get_mut(bar) else {
        return;
    };
    if !has_tab_list || state.disabled {
        return;
    }
    let changed = state.current_index != index;
    if changed {
        state.current_index = index;
    }
    if let Some(mut sync) = sync {
        sync.adopt(Some(tab));
    }
    commands.entity(bar).insert(SelectedTab(Some(tab)));
    if changed {
        commands.trigger(CupertinoTabChanged { entity: bar, index });
    }
}

/// Reconciles [`CupertinoTabBarState`] with Bevy's `SelectedTab`.
///
/// `ControlledSync<Option<Entity>>` is the last agreed selection (the
/// state's tab projected to its entity): whichever side moved away from
/// it is the change source and is copied to the other side, so a change
/// is applied exactly once and never feeds back. This covers the
/// paths the observers cannot see — a host writing `current_index` directly
/// flows into `SelectedTab` (no event, exactly like a programmatic write
/// behaved before migration; the visual sync repaints), and a host writing
/// `SelectedTab` directly flows into the state and emits
/// [`CupertinoTabChanged`] (which is what drives the scaffold swap). If
/// both sides moved in the same frame to different tabs, Bevy's
/// `SelectedTab` wins (it is the widget truth when the plugin is active);
/// a `SelectedTab` pointing at `None`, a stale/foreign entity, or a
/// disabled tab is not a usable native value (passed as `native = None`,
/// the legacy fallback) and is reverted to the state's tab instead.
/// Disabled bars are frozen in both directions (matching the input
/// handlers): pending divergence applies once re-enabled, Bevy side
/// first. Bars without `TabList` (pure-state fallback) or without
/// `SelectedTab` (host removed it) are left alone (the reconcile is
/// skipped entirely and the marker stays stale).
pub(super) fn sync_cupertino_tab_bar_bevy_system(
    mut bars: Query<(
        Entity,
        &mut CupertinoTabBarState,
        &mut ControlledSync<Option<Entity>>,
        &Children,
        Option<&SelectedTab>,
        Has<TabList>,
    )>,
    items: Query<(&CupertinoTabItemMarker, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    for (bar, mut state, mut sync, children, selected, has_tab_list) in &mut bars {
        if !has_tab_list {
            continue;
        }
        let Some(selected) = selected else {
            continue;
        };
        if state.disabled {
            continue;
        }
        let expected = children.iter().copied().find_map(|child| {
            items.get(child).ok().and_then(|(marker, _disabled)| {
                (marker.bar == bar && marker.index == state.current_index).then_some(child)
            })
        });
        let bevy_selected = selected.0;
        // A usable native value must name an enabled tab of this bar.
        // `None`, stale, foreign, or disabled tab entities fall back to
        // the legacy own-side path (`native = None`): the state leads and
        // the component is snapped back below.
        let bevy_index = bevy_selected.and_then(|tab| {
            items.get(tab).ok().and_then(|(marker, disabled)| {
                (!disabled && marker.bar == bar).then_some(marker.index)
            })
        });
        let native = bevy_index.map(|_| bevy_selected);
        let previous_index = state.current_index;
        match reconcile(native.as_ref(), &expected, &mut sync) {
            // Bevy leads with a valid tab: adopt its index. Emit only on
            // a real change from the previous own index (both sides
            // moving to the same tab reports `Unchanged` instead —
            // WP-17/REA-01 — and emits nothing).
            ControlledOutcome::Native(_) => {
                if let Some(index) = bevy_index {
                    state.current_index = index;
                    if index != previous_index {
                        commands.trigger(CupertinoTabChanged { entity: bar, index });
                    }
                }
            }
            // Own state leads (including the invalid-native fallback):
            // mirror the state's tab into `SelectedTab`.
            ControlledOutcome::Own(_) => {
                commands.entity(bar).insert(SelectedTab(expected));
            }
            // Agreed already — except that an invalid native component
            // still has to be snapped back to the state's tab.
            ControlledOutcome::Unchanged(_) => {
                if bevy_index.is_none() && bevy_selected != expected {
                    commands.entity(bar).insert(SelectedTab(expected));
                }
            }
        }
    }
}

/// Re-tints and re-glyphs every item of a tab bar whose active index changed.
pub(super) fn sync_cupertino_tab_bar_visuals_system(
    theme: Res<CupertinoThemeData>,
    bars: Query<
        (Entity, &CupertinoTabBarState, &CupertinoTabBarTint),
        Or<(Changed<CupertinoTabBarState>, Changed<CupertinoTabBarTint>)>,
    >,
    // WP-26-5/CUP-F02: the tint binding re-resolves against the
    // nearest scope snapshot governing each item, not only the
    // global theme (a scoped dark subtree keeps dark tints).
    scopes: Query<&crate::foundations::colors::CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut icons: Query<(
        Entity,
        &CupertinoTabItemIcon,
        &mut Text,
        &mut CupertinoIconGlyph,
        &mut TextColor,
        &mut CupertinoIconColor,
    )>,
    mut labels: Query<
        (
            Entity,
            &CupertinoTabItemLabel,
            &mut TextColor,
            &mut CupertinoTextColor,
        ),
        Without<CupertinoTabItemIcon>,
    >,
) {
    for (bar, state, tint) in &bars {
        for (entity, icon, mut text, mut glyph, mut text_color, mut icon_color) in &mut icons {
            if icon.bar != bar {
                continue;
            }
            let active = icon.index == state.current_index;
            let color = if active { tint.active } else { tint.inactive };
            let shown = if active {
                icon.active_icon.unwrap_or(icon.icon)
            } else {
                icon.icon
            };
            // CUPF-01: a catalog spec paints over the typed glyph
            // (the typed binding above stays the icon-font fallback).
            let shown_spec = if active {
                icon.active_icon_spec.or(icon.icon_spec)
            } else {
                icon.icon_spec
            };
            let glyph_str = shown_spec
                .and_then(CupertinoIconSpec::glyph)
                .unwrap_or_else(|| shown.glyph());
            if glyph.0 != shown {
                glyph.0 = shown;
            }
            if text.0 != glyph_str {
                glyph_str.clone_into(&mut text.0);
            }
            if icon_color.0 != color {
                icon_color.0 = color;
            }
            let scoped_snapshot = scoped_theme(entity, &theme, &scopes, &parents);
            let resolved = scoped_snapshot.resolved_color(&color);
            if text_color.0 != resolved {
                text_color.0 = resolved;
            }
        }
        for (entity, label, mut text_color, mut binding) in &mut labels {
            if label.bar != bar {
                continue;
            }
            let active = label.index == state.current_index;
            let color = if active { tint.active } else { tint.inactive };
            if binding.0 != color {
                binding.0 = color;
            }
            let scoped_snapshot = scoped_theme(entity, &theme, &scopes, &parents);
            let resolved = scoped_snapshot.resolved_color(&color);
            if text_color.0 != resolved {
                text_color.0 = resolved;
            }
        }
    }
}

/// Live text scaling for tab labels (C56/C-22, WP-3 gate): each
/// label resolves its scale through the subtree scalers — full
/// ambient scale standalone, `1.0` under a tab scaffold's
/// `NoScaling` ancestor. Idle frames return unless a scale input
/// (theme, media query, subtree scaler, or scope) changed or was
/// removed.
pub(super) fn sync_cupertino_tab_bar_fonts_system(
    theme: Res<CupertinoThemeData>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    added_labels: Query<(), Added<CupertinoTabItemLabel>>,
    mut labels: Query<
        (
            Entity,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            Option<&mut CupertinoTextColor>,
            Option<&mut TextColor>,
        ),
        With<CupertinoTabItemLabel>,
    >,
    mut commands: Commands,
) {
    // A freshly spawned label dues the pass even when no scale input
    // changed since startup (the spawn itself carries no registry
    // access, so the first pass is what binds the registered font).
    let label_added = added_labels.iter().next().is_some();
    if !scale_inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale())) && !label_added {
        return;
    }
    // WP-26-5 (CUP-F01/F02/F05): the whole scoped `tabLabelTextStyle`
    // projects (slant/features/variations/font/weight/tracking with
    // the media overrides, decorations); the *colour* stays the
    // selection tint merged over the style (visual sync owns the
    // binding value), re-resolved here against the scoped snapshot.
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    let line_override = scale_inputs.line_height_override();
    for (entity, mut font, mut spacing, mut binding, mut color) in &mut labels {
        let resolved = scale_inputs.factor(entity, &theme);
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let style = effective_text_style(&scoped_theme.text_theme.tab_label, &scoped_theme);
        let size = scaled_size_for_factor(style.font_size, resolved);
        crate::components::shared::write_font_size_if_changed(&mut font, size);
        project_text_font(font.reborrow(), &style, bold_text, registry, None);
        let tracking = LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
        write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
        if let (Some(binding), Some(color)) = (binding.as_deref_mut(), color.as_deref_mut()) {
            let tint = binding.0;
            let resolved_color = scoped_theme.resolved_color(&tint);
            if color.0 != resolved_color {
                color.0 = resolved_color;
            }
        }
        let line_height = effective_line_height(&style, line_override);
        sync_text_style_decorations(&mut commands, entity, &style, &scoped_theme, line_height);
    }
}

/// Writes each tab's semantics hint ("Tab 2 of 5", Flutter
/// `bottom_tab_bar.dart:223` + `localizations.dart:486-490`) from the
/// effective localizations — nearest
/// [`CupertinoLocalizationScope`](crate::foundations::localization_scope::CupertinoLocalizationScope)
/// over the global resource, else English defaults (WP-13, CUP-F09)
/// — into the properties' `description` (AccessKit has no hint
/// property; Flutter's semantics hint maps to the description slot),
/// and mirrors the selected flag from
/// `CupertinoTabBarState::current_index` (WP-5/A-07: the foundation
/// sync is the single node writer; the state already reconciles with
/// Bevy's `SelectedTab`, the widget truth when the plugin is live).
/// Runs every frame but writes only on divergence.
pub(super) fn sync_cupertino_tab_bar_localizations_system(
    localization_inputs: CupertinoLocalizationInputs,
    bars: Query<(Entity, &CupertinoTabBarState)>,
    mut items: Query<(Entity, &CupertinoTabItemMarker, &mut SemanticsProperties)>,
) {
    for (bar, state) in &bars {
        let count = state.item_count.max(1);
        for (item_entity, marker, mut properties) in &mut items {
            if marker.bar != bar {
                continue;
            }
            let loc = localization_inputs.resolve(item_entity);
            let expected = loc.tab_semantics_label(marker.index + 1, count);
            if properties.description.as_deref() != Some(expected.as_str()) {
                properties.description = Some(expected);
            }
            let selected = marker.index == state.current_index;
            if properties.selected != Some(selected) {
                properties.selected = Some(selected);
            }
        }
    }
}
