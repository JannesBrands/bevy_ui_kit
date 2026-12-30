//! Tab strip state, specs, builder, and strip drag observers. Per-tab
//! spawning lives in [`super::tab_custom`].

use super::animation::{Md3TabStripScroll, Md3TabsVisualSync, TAB_INDICATOR_DURATION};
use super::model::{
    Md3TabAlignment, Md3TabDivider, Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3TabsMarker,
    Md3TabsStyle, Md3TabsVariant, TAB_HEIGHT_DP, TAB_START_OFFSET_DP, TABS_ICON_LABEL_HEIGHT_DP,
};
use super::spawn::clamp_index;
use super::tab_custom::{Md3TabContent, Md3TabsDirection};
use super::tab_indicator::on_md3_tablist_value_changed;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::Md3ScrollViewport;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3TabBarThemeData;
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::BVec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::ui::{
    AlignItems, BackgroundColor, FlexDirection, IgnoreScroll, JustifyContent, Node, Overflow,
    OverflowAxis, PositionType, Pressed, RelativeCursorPosition, ScrollPosition, UiRect, Val,
    ZIndex,
};
use bevy::ui_widgets::SelectedTab;
use bevy_ui_foundation::numeric::finite_or;
use bevy_ui_foundation::{
    AxisDirection, DragStartBehavior, GestureConfig, GesturePointerKind, PointerSpace, ScrollAxis,
    ScrollDecelerationRate, ScrollPhysics, ScrollViewState, compute_slops,
};

/// Runtime state of a tab strip.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3TabsState {
    /// Primary or secondary style.
    pub variant: Md3TabsVariant,
    /// Whether the tabs scroll horizontally instead of sharing the width.
    pub scrollable: bool,
    /// Index of the active tab.
    pub selected_index: usize,
    /// Number of tabs, when known (the builder sets it from its tab
    /// list; `None` leaves [`Self::select`] unbounded, the pre-count
    /// behaviour for hand-built states). Mirrors
    /// `Md3RadioGroupState::count`.
    pub count: Option<usize>,
    /// Host-pager fractional position (WP-7, N-19/F-03): while set, the
    /// indicator tracks this value directly and labels blend by
    /// distance; [`Self::select`] clears it. A linked
    /// [`Md3TabBarView`](super::tab_view::Md3TabBarView) writes it
    /// continuously while the user swipes the pager and clears it
    /// through [`Self::select`] once the pager settles (md-nav WP-14,
    /// NAV-F1).
    pub fractional_value: Option<f32>,
}

impl Md3TabsState {
    /// Creates a fixed tab strip with the first tab selected.
    #[must_use]
    pub const fn new(variant: Md3TabsVariant) -> Self {
        Self {
            variant,
            scrollable: false,
            selected_index: 0,
            count: None,
            fractional_value: None,
        }
    }

    /// Returns this state with the tab count set (bounds
    /// [`Self::select`] to the valid index range).
    #[must_use]
    pub const fn with_count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Returns this state with the scrollable flag set.
    #[must_use]
    pub const fn with_scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Returns this state with `selected_index` selected.
    #[must_use]
    pub const fn with_selected_index(mut self, selected_index: usize) -> Self {
        self.selected_index = selected_index;
        self
    }

    /// Returns this state with the fractional pager value set.
    #[must_use]
    pub const fn with_fractional_value(mut self, value: f32) -> Self {
        self.fractional_value = if value.is_finite() { Some(value) } else { None };
        self
    }

    /// Selects `index`, clears any fractional pager value, and reports
    /// whether the selection changed.
    ///
    /// When [`Self::count`] is known the index clamps to the last valid
    /// tab instead of storing an out-of-range selection.
    pub const fn select(&mut self, index: usize) -> bool {
        self.fractional_value = None;
        let index = match self.count {
            Some(count) if count > 0 => {
                if index >= count {
                    count - 1
                } else {
                    index
                }
            }
            _ => index,
        };
        if self.selected_index == index {
            return false;
        }
        self.selected_index = index;
        true
    }

    /// Returns `true` when `index` is the active tab.
    #[must_use]
    pub const fn is_selected(self, index: usize) -> bool {
        self.selected_index == index
    }
}

/// Content of one tab: a text label, an icon, an icon plus a label, or an
/// arbitrary custom entity (Flutter's `Tab.child`, `material/tabs.dart:122-130`).
///
/// Material tabs support these combinations. The text-only form is still the
/// default produced by [`Md3Tabs::new`]; icon-only and icon-plus-label tabs are
/// built with [`Md3TabSpec::icon`] and [`Md3TabSpec::icon_label`], and a
/// host-built widget (badge, avatar, …) with [`Md3TabSpec::custom`]
/// (md-nav WP-12, NAV-14).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3TabSpec {
    label: Option<String>,
    icon: Option<Md3IconId>,
    /// Pre-spawned custom content entity (`Tab.child`), reparented under
    /// the tab's content slot at spawn (md-nav WP-12, NAV-14).
    custom: Option<Entity>,
    /// Accessible-label override for a custom tab: contributes the name
    /// prefix without spawning a visible text label (Flutter merges a
    /// custom child's own semantics; hosts with a labelled custom widget
    /// use [`Self::labeled_custom`]).
    accessible_label: Option<String>,
    /// Per-tab content height in dp (`Tab.height`,
    /// `material/tabs.dart:166-188`; md-nav WP-12, re-audit NAV-10).
    height_dp: Option<f32>,
    /// Per-tab icon bottom margin in dp (`Tab.iconMargin`,
    /// `material/tabs.dart:154`; md-nav WP-12, NAV-14).
    icon_margin_dp: Option<f32>,
}

impl Md3TabSpec {
    /// Creates a text-only tab.
    #[must_use]
    pub fn label(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            icon: None,
            custom: None,
            accessible_label: None,
            height_dp: None,
            icon_margin_dp: None,
        }
    }

    /// Creates an icon-only tab. Its accessible name is only the position
    /// suffix (`Tab <index> of <count>`), matching Flutter.
    #[must_use]
    pub const fn icon(icon: Md3IconId) -> Self {
        Self {
            label: None,
            icon: Some(icon),
            custom: None,
            accessible_label: None,
            height_dp: None,
            icon_margin_dp: None,
        }
    }

    /// Creates a tab that shows `icon` above `label`.
    #[must_use]
    pub fn icon_label(icon: Md3IconId, label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            icon: Some(icon),
            custom: None,
            accessible_label: None,
            height_dp: None,
            icon_margin_dp: None,
        }
    }

    /// Creates a tab whose content is the pre-spawned `entity`
    /// (Flutter's `Tab(child:)`, `material/tabs.dart:122-130`; md-nav
    /// WP-12, NAV-14).
    ///
    /// The builder reparents `entity` under the tab's content slot at
    /// spawn, mirroring `Md3TabBarView` pages. The entity keeps its own
    /// layout: the host owns its width/height (a custom tab without an
    /// icon contributes Flutter's 46 dp content height to the strip,
    /// `tabs.dart:199-205`; with an icon, 72 dp). The tab's accessible
    /// name is only the position suffix unless
    /// [`Self::labeled_custom`] supplies one. Because picking targets
    /// the tab slot, hosts should leave the custom root pickable as
    /// usual — activation observers on the slot still fire for semantic
    /// `Activate` events; for pointer activation mark the custom root
    /// `Pickable::IGNORE` so presses reach the slot's button, exactly
    /// like the crate's own icon/label nodes.
    #[must_use]
    pub const fn custom(entity: Entity) -> Self {
        Self {
            label: None,
            icon: None,
            custom: Some(entity),
            accessible_label: None,
            height_dp: None,
            icon_margin_dp: None,
        }
    }

    /// Creates a custom-content tab with an accessible name prefix.
    ///
    /// The label is *not* rendered as text; it only feeds the tab's
    /// merged accessible name (`"<label> Tab <index> of <count>"`),
    /// matching Flutter's semantics merge for a labelled custom child.
    #[must_use]
    pub fn labeled_custom(entity: Entity, label: impl Into<String>) -> Self {
        Self {
            label: None,
            icon: None,
            custom: Some(entity),
            accessible_label: Some(label.into()),
            height_dp: None,
            icon_margin_dp: None,
        }
    }

    /// Creates a tab that shows `icon` above a custom child entity
    /// (Flutter's `Tab(icon:, child:)`, `material/tabs.dart:122,206-214`).
    #[must_use]
    pub const fn icon_custom(icon: Md3IconId, entity: Entity) -> Self {
        Self {
            label: None,
            icon: Some(icon),
            custom: Some(entity),
            accessible_label: None,
            height_dp: None,
            icon_margin_dp: None,
        }
    }

    /// Sets this tab's content height in dp (`Tab.height`,
    /// `material/tabs.dart:166-188`), sanitised to finite positive
    /// values (anything else clears it back to the calculated height:
    /// 72 dp with icon plus label/child, 46 dp otherwise,
    /// `tabs.dart:199-205`). The strip height is the maximum over all
    /// tabs plus the raw layout indicator weight (`TabBar.preferredSize`,
    /// `tabs.dart:1509-1516`), mirroring Flutter.
    #[must_use]
    pub const fn height_dp(mut self, height_dp: f32) -> Self {
        self.height_dp = if height_dp.is_finite() && height_dp > 0.0 {
            Some(height_dp)
        } else {
            None
        };
        self
    }

    /// Sets this tab's icon bottom margin in dp (`Tab.iconMargin`,
    /// `material/tabs.dart:154`), sanitised to finite non-negative
    /// values. Wins over the strip-level `Md3Tabs::icon_margin_dp`.
    #[must_use]
    pub const fn icon_margin_dp(mut self, margin_dp: f32) -> Self {
        self.icon_margin_dp = if margin_dp.is_finite() && margin_dp >= 0.0 {
            Some(margin_dp)
        } else {
            None
        };
        self
    }

    /// Returns `true` when the tab renders a text label.
    #[must_use]
    pub const fn has_label(&self) -> bool {
        self.label.is_some()
    }

    /// Returns `true` when the tab renders an icon.
    #[must_use]
    pub const fn has_icon(&self) -> bool {
        self.icon.is_some()
    }

    /// Returns the visible label, if any.
    #[must_use]
    pub fn label_text(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Returns the icon, if any.
    #[must_use]
    pub const fn icon_id(&self) -> Option<&Md3IconId> {
        self.icon.as_ref()
    }

    /// Returns `true` when the tab renders custom child content.
    #[must_use]
    pub const fn has_custom(&self) -> bool {
        self.custom.is_some()
    }

    /// Returns the custom content entity, if any.
    #[must_use]
    pub const fn custom_entity(&self) -> Option<Entity> {
        self.custom
    }

    /// Returns the explicit per-tab content height in dp, if set.
    #[must_use]
    pub const fn explicit_height_dp(&self) -> Option<f32> {
        self.height_dp
    }

    /// Returns the explicit per-tab icon margin in dp, if set.
    #[must_use]
    pub const fn explicit_icon_margin_dp(&self) -> Option<f32> {
        self.icon_margin_dp
    }

    /// Resolves this tab's content height in dp (md-nav WP-12,
    /// re-audit NAV-10): a strip-uniform `tab_height_dp` wins (the
    /// builder's crate-level override), then the per-tab
    /// [`Self::height_dp`], then Flutter's calculated height — 72 dp
    /// with an icon plus a label or custom child, 46 dp otherwise
    /// (`_kTextAndIconTabHeight` / `_kTabHeight`,
    /// `material/tabs.dart:199-205`).
    #[must_use]
    pub const fn content_height_dp(&self, uniform_height_dp: Option<f32>) -> f32 {
        if let Some(height) = uniform_height_dp
            && height.is_finite()
            && height > 0.0
        {
            return height;
        }
        if let Some(height) = self.height_dp
            && height.is_finite()
            && height > 0.0
        {
            return height;
        }
        if self.icon.is_some() && (self.label.is_some() || self.custom.is_some()) {
            TABS_ICON_LABEL_HEIGHT_DP
        } else {
            TAB_HEIGHT_DP
        }
    }

    /// Returns the accessible name used by the tab semantics.
    ///
    /// Flutter merges the tab's text with the localizations' `tabLabel`
    /// (`Tab $index of $count`, `material_localizations.dart`), so a labelled
    /// tab reads `Overview Tab 1 of 3` and an icon-only tab reads
    /// `Tab 1 of 3` — the icon name never contributes.
    pub(super) fn accessible_name(&self, index: usize, total: usize) -> String {
        let position = format!("Tab {} of {total}", index + 1);
        match self.label.as_ref().or(self.accessible_label.as_ref()) {
            Some(label) => format!("{label} {position}"),
            None => position,
        }
    }
}

/// Marker on a tab's label text node (WP-7, N-16 label-width measure).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Md3TabLabel;

/// Marker component on one rendered tab.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3TabItem {
    /// Zero-based tab index.
    pub index: usize,
    /// Accessible tab name: the visible label (if any) followed by Flutter's
    /// `Tab <index> of <count>` position suffix.
    pub label: String,
    /// Icon rendered above the label, if any.
    pub icon: Option<Md3IconId>,
    /// Custom content entity reparented under this tab, if any
    /// (md-nav WP-12, NAV-14).
    pub custom: Option<Entity>,
}

/// Fluent builder for a Material Design 3 tab strip.
///
/// Tabs can show a text label, an icon, an icon above a label, or a
/// custom entity. Fixed tabs share the available width evenly with no
/// minimum width (Flutter's `Expanded` slots,
/// `material/tabs.dart:2109-2111`); scrollable tabs size intrinsically
/// (or at [`Self::min_width_dp`] when set) and expose horizontal
/// overflow through [`Md3ScrollViewport`].
pub struct Md3Tabs<A: Bundle = ()> {
    tabs: Vec<Md3TabSpec>,
    variant: Md3TabsVariant,
    scrollable: bool,
    selected_index: usize,
    style: Md3TabsStyle,
    alignment: Option<Md3TabAlignment>,
    fractional_value: Option<f32>,
    tab_height_dp: Option<f32>,
    theme_data: Option<Md3TabBarThemeData>,
    // WP-31/NAV-01: the divider height style slot is a plain `f32`
    // default, so theme resolution needs explicitness tracking.
    divider_height_explicit: bool,
    action: A,
}

impl Md3Tabs<()> {
    /// Creates a fixed primary tab strip from text labels.
    #[must_use]
    pub fn new<I, S>(tabs: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::from_specs(tabs.into_iter().map(Md3TabSpec::label))
    }

    /// Creates a fixed primary tab strip from explicit tab specifications.
    #[must_use]
    pub fn from_specs<I>(tabs: I) -> Self
    where
        I: IntoIterator<Item = Md3TabSpec>,
    {
        Self {
            tabs: tabs.into_iter().collect(),
            variant: Md3TabsVariant::Primary,
            scrollable: false,
            selected_index: 0,
            style: Md3TabsStyle::default(),
            alignment: None,
            fractional_value: None,
            tab_height_dp: None,
            theme_data: None,
            divider_height_explicit: false,
            action: (),
        }
    }
}

impl<A: Bundle> Md3Tabs<A> {
    /// Adds a single text label tab.
    #[must_use]
    pub fn tab(mut self, label: impl Into<String>) -> Self {
        self.tabs.push(Md3TabSpec::label(label));
        self
    }

    /// Adds an icon-only tab.
    #[must_use]
    pub fn icon_tab(mut self, icon: Md3IconId) -> Self {
        self.tabs.push(Md3TabSpec::icon(icon));
        self
    }

    /// Adds a tab that shows `icon` above `label`.
    #[must_use]
    pub fn icon_label_tab(mut self, icon: Md3IconId, label: impl Into<String>) -> Self {
        self.tabs.push(Md3TabSpec::icon_label(icon, label));
        self
    }

    /// Adds a custom-content tab over the pre-spawned `entity`
    /// (`Tab(child:)`, `material/tabs.dart:122-130`; see
    /// [`Md3TabSpec::custom`] for the host contract).
    #[must_use]
    pub fn custom_tab(mut self, entity: Entity) -> Self {
        self.tabs.push(Md3TabSpec::custom(entity));
        self
    }

    /// Selects the primary or secondary style.
    #[must_use]
    pub const fn variant(mut self, variant: Md3TabsVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Chooses fixed or horizontally scrollable tabs.
    #[must_use]
    pub const fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Selects the initially active tab.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = index;
        self
    }

    /// Overrides the selected tab label role (`TabBar.labelColor`).
    #[must_use]
    pub const fn label_color(mut self, token: SemanticToken) -> Self {
        self.style.label_color = Some(token);
        self
    }

    /// Overrides the unselected tab label role
    /// (`TabBar.unselectedLabelColor`).
    #[must_use]
    pub const fn unselected_label_color(mut self, token: SemanticToken) -> Self {
        self.style.unselected_label_color = Some(token);
        self
    }

    /// Chooses how the active indicator animates (`TabBar.indicatorAnimation`).
    /// Without an explicit animation the resolved size selects the mode
    /// (elastic for label, linear for tab; primary strips default to
    /// label size, secondary to tab size).
    #[must_use]
    pub const fn indicator_animation(mut self, animation: Md3TabIndicatorAnimation) -> Self {
        self.style.indicator_animation = Some(animation);
        self
    }

    /// Alias of [`Self::indicator_animation`].
    #[must_use]
    pub const fn indicator_animation_mode(self, animation: Md3TabIndicatorAnimation) -> Self {
        self.indicator_animation(animation)
    }

    /// Chooses the indicator size (`TabBar.indicatorSize`); when no
    /// animation is set explicitly, the size selects Flutter's default mode
    /// (elastic for label size, linear for tab size). Unset, primary
    /// strips use label size and secondary strips tab size (Flutter's
    /// `material/tabs.dart:2798` and `:2877` defaults): label size spans
    /// the measured label, tab size the whole tab slot
    /// (`material/tabs.dart:610-629`).
    #[must_use]
    pub const fn indicator_size(mut self, size: Md3TabIndicatorSize) -> Self {
        self.style.indicator_size = Some(size);
        self
    }

    /// Overrides the indicator weight in dp (`TabBar.indicatorWeight`).
    /// This is Flutter's raw field: it sets the strip's layout contribution
    /// (default 2 dp), so `0.0` — the gallery's custom-indicator value —
    /// removes the layout contribution while the painted bar still floors
    /// at the (variant, size) default (3 dp label-size primary, 2 dp
    /// otherwise; `material/tabs.dart:1619-1624`).
    #[must_use]
    pub const fn indicator_weight_dp(mut self, weight_dp: f32) -> Self {
        self.style.indicator_weight_dp = if weight_dp.is_finite() && weight_dp >= 0.0 {
            Some(weight_dp)
        } else {
            None
        };
        self
    }

    /// Sets a uniform tab content height in dp (`Tab.height`,
    /// `material/tabs.dart:186`); `None` keeps Flutter's calculated
    /// content heights (46 dp, or 72 dp with icon plus label). The strip
    /// height is this content height plus the raw layout indicator
    /// weight, matching `TabBar.preferredSize` (`tabs.dart:1516`).
    #[must_use]
    pub const fn tab_height_dp(mut self, height_dp: f32) -> Self {
        self.tab_height_dp = if height_dp.is_finite() && height_dp > 0.0 {
            Some(height_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the indicator bottom inset in dp (WP-7, N-15). Unset,
    /// the indicator sits on the strip's bottom edge (Flutter's
    /// `indicatorPadding: EdgeInsets.zero` default,
    /// `material/tabs.dart:1021`; md-nav WP-12, re-audit NAV-09); the
    /// gallery's 12 dp / 8 dp bottoms are explicit gallery choices.
    #[must_use]
    pub const fn indicator_bottom_dp(mut self, bottom_dp: f32) -> Self {
        self.style.indicator_bottom_dp = if bottom_dp.is_finite() && bottom_dp >= 0.0 {
            Some(bottom_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the horizontal indicator padding in dp
    /// (`TabBar.indicatorPadding` horizontal component,
    /// `material/tabs.dart:619-629`; md-nav WP-12, NAV-14). Every
    /// indicator rect deflates by this amount on both sides, primary
    /// and secondary alike; the tab label padding never insets it.
    #[must_use]
    pub const fn indicator_padding_x_dp(mut self, padding_dp: f32) -> Self {
        self.style.indicator_padding_x_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            Some(padding_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the bottom margin around every tab icon in dp
    /// (`Tab.iconMargin`, `material/tabs.dart:154,206-210`; md-nav WP-12,
    /// NAV-14). Unset, primary strips use 2 dp and secondary strips
    /// 10 dp (see `Md3TabsStyle::resolved_icon_margin_dp`); a per-tab
    /// `Md3TabSpec::icon_margin_dp` wins over this strip-level value.
    #[must_use]
    pub const fn icon_margin_dp(mut self, margin_dp: f32) -> Self {
        self.style.icon_margin_dp = if margin_dp.is_finite() && margin_dp >= 0.0 {
            Some(margin_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the horizontal padding around every tab's content in
    /// dp (`TabBar.labelPadding`, default 16 dp `kTabLabelPadding`,
    /// `material/tabs.dart:1308,1974`; md-nav WP-12, re-audit NAV-10).
    #[must_use]
    pub const fn label_padding_dp(mut self, padding_dp: f32) -> Self {
        self.style.label_padding_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            Some(padding_dp)
        } else {
            None
        };
        self
    }

    /// Sets a minimum tab width in dp for scrollable strips (md-nav
    /// WP-12, re-audit NAV-08). Unset, scrollable tabs size
    /// intrinsically at `0`; fixed strips always ignore it (Flutter's
    /// `Expanded` tabs have no minimum, `material/tabs.dart:2109-2111`).
    #[must_use]
    pub const fn min_width_dp(mut self, width_dp: f32) -> Self {
        self.style.min_width_dp = if width_dp.is_finite() && width_dp >= 0.0 {
            Some(width_dp)
        } else {
            None
        };
        self
    }

    /// Sets the strip's own horizontal padding in dp (`TabBar.padding`,
    /// `material/tabs.dart:1017,2141-2144`; md-nav WP-12, NAV-14),
    /// applied as the root node's horizontal padding (scrollable
    /// content, including the start-offset spacer, sits inside it).
    #[must_use]
    pub const fn padding_horizontal_dp(mut self, padding_dp: f32) -> Self {
        self.style.padding_horizontal_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            Some(padding_dp)
        } else {
            None
        };
        self
    }

    /// Chooses the scroll physics of a scrollable strip
    /// (`TabBar.physics`, `material/tabs.dart:1038,2146-2155`; md-nav
    /// WP-12, NAV-15). The default is [`ScrollPhysics::Clamping`]
    /// (Flutter's non-iOS default and the historical strip behaviour);
    /// [`ScrollPhysics::Bouncing`] rubber-bands past the edges during a
    /// drag and springs back on release, and
    /// [`ScrollPhysics::NeverScrollable`] rejects strip drags while
    /// programmatic centring keeps working. Fixed strips ignore it
    /// (they never scroll).
    #[must_use]
    pub const fn scroll_physics(mut self, physics: ScrollPhysics) -> Self {
        self.style.scroll_physics = Some(physics);
        self
    }

    /// Chooses where a strip drag begins (`TabBar.dragStartBehavior`,
    /// default `start`, `material/tabs.dart:1031`; md-nav WP-12,
    /// re-audit NAV-11): [`DragStartBehavior::Start`] debits the
    /// pre-acceptance travel (only incremental deltas move the strip),
    /// [`DragStartBehavior::Down`] replays the total distance from the
    /// down position on the first drag event.
    #[must_use]
    pub const fn drag_start_behavior(mut self, behavior: DragStartBehavior) -> Self {
        self.style.drag_start_behavior = Some(behavior);
        self
    }

    /// Overrides the divider role (`TabBar.dividerColor`).
    #[must_use]
    pub const fn divider_color(mut self, token: SemanticToken) -> Self {
        self.style.divider_color = Some(token);
        self
    }

    /// Sets the component-theme overrides (`TabBarThemeData`,
    /// `tab_bar_theme.dart:369-412` simplified) resolved under every
    /// explicit builder parameter (`widget > theme > M3 defaults`,
    /// WP-20-1/F03): the selected label colour resolves against the
    /// selected state, the unselected label and divider colours
    /// against the resting state.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3TabBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the divider thickness in dp; `0.0` removes the divider.
    #[must_use]
    pub const fn divider_height_dp(mut self, height_dp: f32) -> Self {
        self.divider_height_explicit = true;
        self.style.divider_height_dp = if height_dp.is_finite() && height_dp >= 0.0 {
            height_dp
        } else {
            1.0
        };
        self
    }

    /// Sets a strip-local text scale (`TabBar.textScaler`, WP-7 N-20).
    #[must_use]
    pub const fn text_scale(mut self, scale: f32) -> Self {
        self.style.text_scale = if scale.is_finite() && scale > 0.0 {
            Some(scale)
        } else {
            None
        };
        self
    }

    /// Chooses the strip alignment (`TabBar.tabAlignment`, WP-7 N-18).
    #[must_use]
    pub const fn tab_alignment(mut self, alignment: Md3TabAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Sets the initial fractional pager value (WP-7, N-19).
    #[must_use]
    pub const fn fractional_value(mut self, value: f32) -> Self {
        self.fractional_value = if value.is_finite() { Some(value) } else { None };
        self
    }

    /// Replaces the action bundle attached to the tab-strip root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3Tabs<B> {
        let Self {
            tabs,
            variant,
            scrollable,
            selected_index,
            style,
            alignment,
            fractional_value,
            tab_height_dp,
            theme_data,
            divider_height_explicit,
            ..
        } = self;
        Md3Tabs {
            tabs,
            variant,
            scrollable,
            selected_index,
            style,
            alignment,
            fractional_value,
            tab_height_dp,
            theme_data,
            divider_height_explicit,
            action,
        }
    }

    /// Spawns the tab strip as a child of `parent`.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the strip subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            tabs,
            variant,
            scrollable,
            selected_index,
            mut style,
            alignment,
            fractional_value,
            tab_height_dp,
            theme_data,
            divider_height_explicit,
            action,
        } = self;
        // WP-20-1/F03 + WP-24-5: widget > builder theme >
        // `Md3Theme.tab_bar_theme` > M3 defaults, resolved into the
        // style component the visual sync reads, so selection
        // repaints keep the theme roles.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.tab_bar_theme.as_ref());
        let selected_state = Md3InteractionState {
            selected: true,
            ..Md3InteractionState::new()
        };
        if style.label_color.is_none() {
            style.label_color =
                resolve_state_property(None, theme_data.label_color.as_ref(), selected_state)
                    .copied();
        }
        if style.unselected_label_color.is_none() {
            style.unselected_label_color = resolve_state_property(
                None,
                theme_data.unselected_label_color.as_ref(),
                Md3InteractionState::new(),
            )
            .copied();
        }
        if style.divider_color.is_none() {
            style.divider_color = resolve_state_property(
                None,
                theme_data.divider_color.as_ref(),
                Md3InteractionState::new(),
            )
            .copied();
        }
        // WP-31/NAV-01: the remaining `TabBarThemeData` slots fill
        // the style fields the tab spawns and the visual sync read,
        // under every explicit builder setter of the same name.
        if style.indicator_color.is_none() {
            style.indicator_color =
                resolve_state_property(None, theme_data.indicator_color.as_ref(), selected_state)
                    .copied();
        }
        if style.indicator_size.is_none() {
            style.indicator_size = theme_data.indicator_size;
        }
        if style.indicator_animation.is_none() {
            style.indicator_animation = theme_data.indicator_animation;
        }
        if !divider_height_explicit
            && let Some(height) = theme_data
                .divider_height_dp
                .filter(|height| height.is_finite() && *height >= 0.0)
        {
            style.divider_height_dp = height;
        }
        if style.label_padding_dp.is_none() {
            style.label_padding_dp = theme_data
                .label_padding_dp
                .filter(|padding| padding.is_finite() && *padding >= 0.0);
        }
        if style.label_style.is_none() {
            style.label_style = theme_data.label_style;
        }
        if style.unselected_label_style.is_none() {
            style.unselected_label_style = theme_data.unselected_label_style;
        }
        if style.overlay_color.is_none() {
            style.overlay_color = theme_data.overlay_color;
        }
        if style.mouse_cursor.is_none() {
            style.mouse_cursor = theme_data.mouse_cursor;
        }
        if style.text_scale.is_none() {
            style.text_scale = theme_data
                .text_scale
                .filter(|scale| scale.is_finite() && *scale > 0.0);
        }
        if style.splash_border_radius_dp.is_none() {
            style.splash_border_radius_dp = theme_data
                .splash_border_radius_dp
                .filter(|radius| radius.is_finite() && *radius >= 0.0);
        }
        let scheme = theme.color_scheme();
        let selected_index = clamp_index(selected_index, tabs.len());
        // Strip height follows Flutter's `TabBar.preferredSize`
        // (`material/tabs.dart:1516`): tab content height (46 dp, or 72 dp
        // with icon+label — `_kTabHeight`/`_kTextAndIconTabHeight`,
        // `tabs.dart:30-31`; an explicit `tab_height_dp` overrides it like
        // `Tab.height` at `tabs.dart:221`) plus the *raw* layout indicator
        // weight (default 2, `tabs.dart:1020`; the build pads tabs by
        // exactly that at `tabs.dart:2090`). The painted bar thickness is
        // a separate effective value (`tabs.dart:1619`) and must not be
        // added here: 48 dp is already 46 + 2, so adding the painted 3 dp
        // primary bar double-counts it (51 dp strips).
        // Strip height is the *maximum* tab content height, exactly like
        // Flutter's `TabBar.preferredSize` loop (`tabs.dart:1509-1516`):
        // each tab contributes its explicit `Tab.height` / uniform
        // `tab_height_dp` override, or its calculated height (72 dp with
        // icon plus label/child, 46 dp otherwise). An empty strip keeps
        // the 46 dp floor (Flutter's `maxHeight` seed).
        let content_height_dp = tabs
            .iter()
            .map(|tab| tab.content_height_dp(tab_height_dp))
            .fold(TAB_HEIGHT_DP, f32::max);
        let strip_height_dp = content_height_dp + style.resolved_layout_indicator_weight();
        // WP-31/NAV-01: `TabBarThemeData.tabAlignment` fills the
        // builder's unset alignment slot.
        let alignment =
            Md3TabAlignment::resolved(alignment.or(theme_data.tab_alignment), scrollable);
        // Center alignment shrink-wraps fixed tabs so JustifyContent can
        // centre the group; Fill keeps div5-n2's equal flex slots.
        let fixed_tabs = !scrollable && alignment == Md3TabAlignment::Fill;
        let state = Md3TabsState {
            variant,
            scrollable,
            selected_index,
            count: Some(tabs.len()),
            fractional_value,
        };
        // Flutter lays the tab row out against the ambient text
        // direction (`material/tabs.dart:417`): in RTL the first tab
        // sits at the right edge. Fixed strips mirror with
        // `RowReverse` on the root (like the navigation bar);
        // scrollable strips keep the root `Row` (Bevy scroll
        // translation is physical) and reverse an inner content
        // row instead, with the foundation state on a reversed
        // axis and physical offsets mirrored at the
        // centring/reveal targets (#368).
        let rtl = theme.direction.is_rtl();

        let mut root = parent.spawn((
            Md3TabsMarker,
            Md3TabsDirection { rtl },
            Md3TabsVisualSync {
                selected_index,
                variant,
                scrollable,
                fractional_value,
            },
            state,
            style,
            alignment,
            Md3A11yMeta::new(Md3A11yRole::TabList)
                .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Tabs)),
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(strip_height_dp),
                flex_direction: if rtl && !scrollable {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                },
                align_items: AlignItems::Stretch,
                // WP-7 (N-18/N-20): Center justification for centred
                // fixed strips; clips label overflow at the strip edge.
                justify_content: if !scrollable && alignment == Md3TabAlignment::Center {
                    JustifyContent::Center
                } else {
                    JustifyContent::FlexStart
                },
                // Scrollable strips clip vertically too: the primary
                // label indicator paints the top half of a pill that
                // extends one radius below the strip's bottom edge
                // (see `tab_custom::spawn_tab`), and Flutter's
                // `SingleChildScrollView` clips hard on both axes
                // (`tabs.dart:2141-2150`). The foundation scroll sync
                // applies the same axis mapping for `HardEdge`.
                overflow: if scrollable {
                    Overflow {
                        x: OverflowAxis::Scroll,
                        y: OverflowAxis::Clip,
                    }
                } else {
                    Overflow::clip()
                },
                // `TabBar.padding` (md-nav WP-12, NAV-14): the strip's
                // own horizontal padding on the root node, so scrollable
                // content (including the start-offset spacer below) sits
                // inside it like Flutter's `SingleChildScrollView`
                // padding (`tabs.dart:2141-2144`).
                padding: UiRect::horizontal(Val::Px(style.resolved_padding_horizontal_dp())),
                ..Default::default()
            },
            BackgroundColor(scheme.surface),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            action,
        ));
        if scrollable {
            // WP-2/A-01: the strip scrolls through the foundation bundle
            // (`ScrollViewState` + `ScrollPosition`), whose wheel system
            // is the single wheel consumer — never the stock `ScrollArea` observer,
            // whose phase-blind `ScrollPosition` writes would fight the
            // foundation pipeline. [`Md3ScrollViewport`] stays as the
            // host-desired input the drag handler and the centring
            // animation write; the backend projects it into
            // `ScrollPosition`, and the indicator reads the live
            // position back from `ScrollPosition` when the viewport
            // itself was not just written. The pointer-drag path is the
            // Material touch behaviour (Flutter's scrollable `TabBar`
            // uses a `Scrollable`, `material/tabs.dart:1830-1833`).
            // Auto-measure stays off: the strip has no measured content
            // extent of its own (the logical extents live on the
            // viewport, as declared by hosts/tests), so the foundation
            // state keeps its unmeasured-axes behaviour and Bevy layout
            // clamps the projected position to the real range.
            // WP-13/SCROLL-17: the strip root also carries the Material
            // `ScrollConfig` (Android platform preset), so its physics
            // materializes from the same config every other Md3 root
            // spawns with. The strip keeps its own drag handler below
            // (it also cancels the selection-centring animation, which
            // the foundation drag observers know nothing about); the
            // handler writes the foundation state/position directly.
            // Md-nav WP-12 (NAV-15): the builder's `scroll_physics`
            // materializes onto the config, the foundation state, and the
            // viewport's `bounce` flag (the backend projection passes
            // bouncing overscroll through raw), all spawn-time only —
            // mutate the root's `ScrollConfig` for a live physics
            // change, exactly like `md3_scroll_config`'s bounce note.
            let physics = style.resolved_scroll_physics();
            let mut scroll_config = crate::md3_scroll_config(physics == ScrollPhysics::Bouncing);
            scroll_config.physics = physics;
            let mut scroll_view = ScrollViewState::default();
            scroll_view.axis = ScrollAxis::Horizontal;
            scroll_view.axis_direction = if rtl {
                AxisDirection::Left
            } else {
                AxisDirection::Right
            };
            scroll_view.auto_measure = false;
            scroll_view.apply_effective_physics(&scroll_config.effective_physics());
            root.insert((
                Md3ScrollViewport {
                    bounce: physics == ScrollPhysics::Bouncing,
                    ..Default::default()
                },
                ScrollPosition(bevy::math::Vec2::ZERO),
                scroll_view,
                scroll_config,
                RelativeCursorPosition::default(),
                // Flutter centres the active tab as soon as the strip has its
                // metrics (`TabBar._initialScrollOffset`, `tabs.dart:1826`).
                Md3TabStripScroll::new(selected_index),
            ));
        }
        let owner = root.id();
        if scrollable {
            root.observe(cancel_tab_press_on_drag)
                .observe(on_tabs_pointer_drag)
                .observe(on_tabs_pointer_drag_end);
        }
        let mut tab_entities: Vec<Entity> = Vec::with_capacity(tabs.len());
        let total = tabs.len();
        // Scrollable strips lay their slots under an inner content
        // node: the strip root keeps the physical (LTR) scroll
        // window, the content row reverses in RTL. Child order
        // stays logical everywhere (Tab gather and accessibility
        // order follow the tree), so every slot keeps `TabIndex(0)`
        // (#368/#372). Fixed strips mirror on the root instead.
        let spawn_into = |parent: &mut ChildSpawnerCommands<'_>, tab_entities: &mut Vec<Entity>| {
            // WP-7 (N-18): StartOffset leaves 52 dp before the first
            // tab in the scroll content (Flutter's scrollable
            // default); first in logical order is the start side in
            // both directions.
            if scrollable && alignment == Md3TabAlignment::StartOffset {
                parent
                    .spawn((
                        Pickable::IGNORE,
                        Node {
                            width: Val::Px(TAB_START_OFFSET_DP),
                            flex_shrink: 0.0,
                            ..Default::default()
                        },
                    ))
                    .observe(on_tabs_pointer_drag_end);
            }
            let min_width_dp = style.resolved_min_width_dp(scrollable);
            for (index, tab) in tabs.iter().enumerate() {
                tab_entities.push(super::tab_custom::spawn_tab(
                    parent,
                    index,
                    total,
                    tab,
                    index == selected_index,
                    variant,
                    style,
                    fixed_tabs,
                    min_width_dp,
                    theme,
                ));
            }
        };
        if scrollable {
            root.with_children(|strip| {
                strip
                    .spawn((
                        Md3TabContent,
                        Node {
                            flex_shrink: 0.0,
                            height: Val::Percent(100.0),
                            flex_direction: if rtl {
                                FlexDirection::RowReverse
                            } else {
                                FlexDirection::Row
                            },
                            align_items: AlignItems::Stretch,
                            ..Default::default()
                        },
                    ))
                    .observe(on_tabs_pointer_drag_end)
                    .with_children(|content| spawn_into(content, &mut tab_entities));
            });
        } else {
            root.with_children(|strip| spawn_into(strip, &mut tab_entities));
        }
        if scrollable {
            // WP-24-9/SCROLL-02: material overscroll glow on the strip
            // root (before the divider below, which stays the last
            // child; the glow's local ZIndex paints it above anyway).
            bevy_ui_foundation::scroll::spawn_overscroll_indicator(
                root.commands_mut(),
                owner,
                ScrollAxis::Horizontal,
                crate::material_overscroll_indicator(theme),
            );
        }
        // WP-7 (N-17): the 1 dp outlineVariant divider along the strip's
        // bottom edge. It lies behind the tabs, so that the indicator covers
        // it, and stays viewport-fixed in scrollable strips.
        if style.divider_height_dp > 0.0 {
            let divider_token = style.resolved_divider_token();
            root.with_children(|strip| {
                strip.spawn((
                    Md3TabDivider,
                    ZIndex(-1),
                    // The line spans the strip, not the scrolled content.
                    IgnoreScroll(BVec2::TRUE),
                    Pickable::IGNORE,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        height: Val::Px(style.divider_height_dp),
                        ..Default::default()
                    },
                    BackgroundColor(scheme.color(divider_token)),
                    ThemeBackgroundColor::new(divider_token),
                ));
            });
        }
        // Seed the `SelectedTab` mirror with the initial MD3 selection.
        // The strip carries no Bevy `TabList`: its roving-tabindex
        // derived state parks every non-selected tab off the tab order,
        // which is not Flutter's per-tab `InkWell` focus (#350 — see
        // `tab_custom::spawn_tab`). A host `ValueChange` request is
        // still adopted through `on_md3_tablist_value_changed`.
        root.insert(SelectedTab(tab_entities.get(selected_index).copied()));
        root.observe(on_md3_tablist_value_changed);
        owner
    }
}

/// Drag-scrolls a scrollable tab strip through the strip's scroll physics.
///
/// Flutter's scrollable `TabBar` is backed by a `Scrollable`, so a horizontal
/// pointer drag pans the strip (`material/tabs.dart:1830-1833`) through
/// `TabBar.physics` (`tabs.dart:1038,2146-2155`; md-nav WP-12, NAV-15).
/// The handler walks up from the pointer target to the strip that owns
/// [`Md3ScrollViewport`] and resolves the movement with the foundation
/// physics, mirroring Flutter's sign convention: the finger delta is
/// negated into pixels-space before
/// [`ScrollPhysics::apply_physics_to_user_offset`] (rubber-banding for
/// [`ScrollPhysics::Bouncing`]), then
/// [`ScrollPhysics::apply_boundary_conditions`] reports the excess a
/// clamping policy rejects. Wheel input reaches the same offset through
/// the foundation wheel system (`ScrollViewState` → `ScrollPosition`);
/// this drag reads that live foundation offset as its base and writes
/// all three representations (foundation state, backend position, and
/// the host-input viewport) synchronously, so wheel and drag stay on
/// the single `Md3ScrollViewport`/`ScrollPosition` contract instead of
/// forking a third offset path. A bouncing overscroll rides in the
/// viewport (`bounce` passes it through the backend projection) until
/// [`on_tabs_pointer_drag_end`] springs it back.
pub(super) fn on_tabs_pointer_drag(
    mut drag: On<PointerDrag>,
    parents: Query<&ChildOf>,
    mut viewports: Query<&mut Md3ScrollViewport>,
    styles: Query<&Md3TabsStyle>,
    mut scrolls: Query<&mut Md3TabStripScroll>,
    mut scroll_views: Query<&mut ScrollViewState>,
    mut scroll_positions: Query<&mut ScrollPosition>,
    config: Option<Res<GestureConfig>>,
    space: PointerSpace,
) {
    let distance = space.to_dp(drag.distance);
    let delta = space.to_dp(drag.delta);
    // Horizontal-primary only: a vertical-dominant drag over the strip is
    // left for the surrounding scrollable. The horizontal sign stays
    // physical (finger-following) in RTL too — the strip row is laid out
    // physically in this backend, so the content follows the pointer.
    let (primary_dp, cross_dp) = crate::components::containment::drag_axes(distance, true);
    if !crate::components::containment::axis_dominant(primary_dp, cross_dp) {
        return;
    }
    drag.propagate(false);
    let mut current = drag.entity;
    loop {
        if let Ok(mut viewport) = viewports.get_mut(current) {
            let style = styles.get(current).copied().unwrap_or_default();
            let physics = style.resolved_scroll_physics();
            if physics == ScrollPhysics::NeverScrollable {
                return;
            }
            // Live base offset: the foundation state is where wheel,
            // ballistic, and previous drag writes landed; the viewport
            // is the fallback for hand-built roots without a state.
            let (state_offset, deceleration_rate, state_viewport_x) = scroll_views
                .get(current)
                .map_or((None, ScrollDecelerationRate::Normal, 0.0), |state| {
                    (
                        Some(state.offset),
                        state.deceleration_rate,
                        state.viewport_extent.x,
                    )
                });
            let current_x = state_offset.map_or(viewport.offset.x, |offset| offset.x);
            let current_x = finite_or(current_x, viewport.offset.x);
            let max_x = viewport.max_offset().x.max(0.0);
            let viewport_x = if viewport.viewport_size.x > 0.0 {
                viewport.viewport_size.x
            } else {
                state_viewport_x
            };
            // `DragStartBehavior` (md-nav WP-12, NAV-11): Flutter's drag
            // recognizer accumulates the pointer travel while the gesture
            // is still possible and hands it to `_checkDrag` on acceptance
            // (`gestures/monodrag.dart:801-812`): `down` replays the
            // pending total as the first update, while `start` (Flutter's
            // default, `TabBar.dragStartBehavior`
            // `material/tabs.dart:1031`) *discards* it and later updates
            // apply their incremental deltas only. Bevy's first
            // `PointerDrag` delta is measured from the press, so it is
            // exactly that pending travel — applying it under `start`
            // scrolled the strip by the whole pre-acceptance jump.
            // `scroll.dragging` is the accepted latch: sub-slop samples
            // of a gesture apply nothing, the crossing sample applies
            // the `down` replay or nothing, later samples their delta.
            // Hand-built roots without the scroll component keep the
            // historical always-incremental behaviour.
            let accepted = scrolls.get(current).is_ok_and(|scroll| scroll.dragging);
            let has_scroll = scrolls.get(current).is_ok();
            let finger_delta_x = if has_scroll && !accepted {
                let default_config = GestureConfig::default();
                let slop = compute_slops(
                    GesturePointerKind::from_pointer_id(drag.pointer.id),
                    config.as_deref().unwrap_or(&default_config),
                )
                .hit;
                if primary_dp.abs() <= slop {
                    return;
                }
                if style.resolved_drag_start_behavior() == DragStartBehavior::Down {
                    distance.x
                } else {
                    0.0
                }
            } else {
                delta.x
            };
            let applied = physics.apply_physics_to_user_offset(
                current_x,
                0.0,
                max_x,
                viewport_x,
                -finger_delta_x,
                deceleration_rate,
            );
            let proposed = current_x + applied;
            let proposed = finite_or(proposed, current_x);
            let overscroll = physics.apply_boundary_conditions(current_x, 0.0, max_x, proposed);
            let next_x = if physics == ScrollPhysics::Bouncing {
                proposed
            } else {
                (proposed - overscroll).clamp(0.0, max_x)
            };
            viewport.offset.x = next_x;
            viewport.bounce = physics == ScrollPhysics::Bouncing;
            // WP-2: the drag is an Md3-internal driver, so it writes the
            // live foundation position alongside the host-desired
            // viewport input (the backend would project the viewport
            // write into `ScrollPosition` a frame later anyway; writing
            // both keeps state and position in lock-step this frame).
            let next_y = state_offset.map_or(viewport.offset.y, |offset| offset.y);
            if let Ok(mut scroll_view) = scroll_views.get_mut(current) {
                let _ = scroll_view.jump_to(bevy::math::Vec2::new(next_x, next_y));
            }
            if let Ok(mut scroll_position) = scroll_positions.get_mut(current) {
                scroll_position.0.x = next_x;
            }
            // The user's drag cancels any in-flight selection scroll and
            // any spring-back: the strip stays where the pointer put it
            // until the next selection (or a viewport change that only
            // clamps the offset).
            if let Ok(mut scroll) = scrolls.get_mut(current) {
                scroll.dragging = true;
                scroll.spring_active = false;
                scroll.cancelled = true;
                scroll.from = next_x;
                scroll.to = next_x;
                scroll.elapsed = TAB_INDICATOR_DURATION.as_secs_f32();
            }
            return;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    }
}

/// Cancels the press of the tab under the finger once the strip is dragged.
///
/// The tab moves along with the finger, so Bevy still reports a click on
/// release. Without its [`Pressed`] marker the tab ignores that click, like
/// a tap that loses against the drag in Flutter. Movement within the hit
/// slop still counts as a tap.
fn cancel_tab_press_on_drag(
    drag: On<PointerDrag>,
    parents: Query<&ChildOf>,
    pressed: Query<(), With<Pressed>>,
    styles: Query<&Md3TabsStyle>,
    config: Option<Res<GestureConfig>>,
    space: PointerSpace,
    mut commands: Commands,
) {
    let physics = styles
        .get(drag.entity)
        .copied()
        .unwrap_or_default()
        .resolved_scroll_physics();
    if physics == ScrollPhysics::NeverScrollable {
        return;
    }
    let (primary_dp, cross_dp) =
        crate::components::containment::drag_axes(space.to_dp(drag.distance), true);
    let default_config = GestureConfig::default();
    let slop = compute_slops(
        GesturePointerKind::from_pointer_id(drag.pointer.id),
        config.as_deref().unwrap_or(&default_config),
    )
    .hit;
    if primary_dp.abs() <= slop
        || !crate::components::containment::axis_dominant(primary_dp, cross_dp)
    {
        return;
    }
    let target = drag.original_event_target();
    for entity in std::iter::once(target).chain(parents.iter_ancestors(target)) {
        if entity == drag.entity {
            return;
        }
        if pressed.contains(entity) {
            commands.entity(entity).remove::<Pressed>();
        }
    }
}

/// Releases a strip drag: a bouncing overscroll springs back to its edge.
///
/// Clamping strips settle into the legal range (a host write could have
/// left them out of it); bouncing strips hand their overscroll to the
/// foundation spring sampled by the strip advance system
/// ([`super::animation::Md3TabStripScroll`] spring fields), or snap
/// straight to the edge under Reduced Motion. The selection-centring
/// cancellation from the drag itself survives the spring-back, so the
/// strip stays at the edge until the next selection.
pub(super) fn on_tabs_pointer_drag_end(
    drag: On<PointerDragEnd>,
    parents: Query<&ChildOf>,
    theme: Option<Res<Md3Theme>>,
    mut viewports: Query<&mut Md3ScrollViewport>,
    styles: Query<&Md3TabsStyle>,
    mut scrolls: Query<&mut Md3TabStripScroll>,
    mut scroll_views: Query<&mut ScrollViewState>,
    mut scroll_positions: Query<&mut ScrollPosition>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let mut current = drag.entity;
    loop {
        if let Ok(mut viewport) = viewports.get_mut(current) {
            let physics = styles
                .get(current)
                .copied()
                .unwrap_or_default()
                .resolved_scroll_physics();
            let max_x = viewport.max_offset().x.max(0.0);
            let current_x = viewport.offset.x;
            let clamped_x = if current_x.is_finite() {
                current_x.clamp(0.0, max_x)
            } else {
                0.0
            };
            let overscrolled = current_x.is_finite() && (current_x < 0.0 || current_x > max_x);
            let spring_back = overscrolled && physics == ScrollPhysics::Bouncing && !reduced_motion;
            if overscrolled && !spring_back {
                viewport.offset.x = clamped_x;
                let next_y = viewport.offset.y;
                if let Ok(mut scroll_view) = scroll_views.get_mut(current) {
                    let _ = scroll_view.jump_to(bevy::math::Vec2::new(clamped_x, next_y));
                }
                if let Ok(mut scroll_position) = scroll_positions.get_mut(current) {
                    scroll_position.0.x = clamped_x;
                }
            }
            if let Ok(mut scroll) = scrolls.get_mut(current) {
                scroll.dragging = false;
                if spring_back {
                    scroll.spring_active = true;
                    scroll.spring_from = current_x;
                    scroll.spring_target = clamped_x;
                    scroll.spring_elapsed = 0.0;
                } else {
                    scroll.spring_active = false;
                }
                scroll.cancelled = true;
                scroll.from = if spring_back { current_x } else { clamped_x };
                scroll.to = clamped_x;
                scroll.elapsed = TAB_INDICATOR_DURATION.as_secs_f32();
            }
            return;
        }
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
    }
}

/// Spawns a fixed primary tab strip for `labels`.
pub fn md_tabs<I, S>(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme, labels: I) -> Entity
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    Md3Tabs::new(labels).spawn(parent, theme)
}
