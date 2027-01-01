//! Dropdown menu field, state, and synchronization.
//!
//! WP-18/F-04 boundary: this surface deliberately does *not* adopt
//! upstream `ListBox`. Its popup is an `Md3Menu` on upstream
//! `MenuPopup`/`MenuItem` (see `menu.rs`), whose items are actions,
//! not selectable listbox rows: they may carry leading icons,
//! disabled states and submenus.
//!
//! `ListBox` adoption applies to the autocomplete's bounded selection
//! popup instead (`text_inputs/listbox_bridge.rs`); long/virtualised
//! lists keep the foundation `VirtualListView`. A future
//! selection-only menu kind with a bounded item count (<~100
//! materialised rows) could revisit this, but the generic menu cannot.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::dropdown_controller::{
    Md3DropdownCloseBehavior, Md3DropdownCloseRequested, Md3DropdownFieldOwner,
    Md3DropdownFocusNode, Md3DropdownMenuSelected, Md3DropdownOpenRequested, dropdown_entry_value,
    handle_dropdown_menu_nav_key,
};
use super::dropdown_controller::{dropdown_focus_target, spawn_measure_strip};
use super::menu::Md3Menu;
use super::menu_state::{
    ARROW_DROP_DOWN_GLYPH, DROPDOWN_MENU_VIEWPORT_MARGIN_DP, Md3MenuItem, Md3MenuKind, Md3MenuState,
};
use crate::components::text_inputs::Md3TextFieldState;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::Md3ButtonIcon;
use crate::core::assets::{Md3IconId, material_symbol_glyph};
use crate::core::events::{
    Activate, DismissReason, Md3Dismissed, Md3MenuCancelled, Md3SelectionChanged, Md3TextChanged,
};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_rest::{Md3DropdownMenuThemeData, Md3MenuAnchorThemeData};
use crate::foundations::state_layer::{StateLayerTokens, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    Display, FlexDirection, InteractionDisabled, Node, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::{SemanticsCollapse, SemanticsExpand};

/// Top gap above the supporting (helper/error) line, below the trigger.
///
/// Flutter's gallery dropdown theme sets
/// `supportingTextPadding: EdgeInsets.only(top: 10)` over a 14 dp
/// helper line (`selection.dart:1217-1229` in the vendored gallery),
/// so a helper/error dropdown root is 56 + 10 + 14 = 80 dp tall.
pub(super) const SUPPORTING_TOP_GAP_DP: f32 = 10.0;

/// Height of the supporting (helper/error) line.
pub(super) const SUPPORTING_LINE_HEIGHT_DP: f32 = 14.0;

/// Supporting (helper/error) line below the trigger (B9): the
/// form-field sync rewrites its text/colour as validation state
/// changes (error replaces helper, helper returns when valid).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3DropdownSupportingLine {
    /// Owning dropdown root.
    pub(crate) dropdown: Entity,
}

/// Leading icon slot of a spawned dropdown menu trigger.
///
/// Flutter forwards the selected entry's `leadingIcon` to the text field's
/// `prefixIcon` (`dropdown_menu.dart:1430-1440`), so the trigger mirrors the
/// selected item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DropdownLeadingIcon {
    /// Owning dropdown root.
    dropdown: Entity,
}

/// Suffix arrow of a spawned dropdown menu trigger.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DropdownArrow {
    /// Owning dropdown root.
    pub(super) dropdown: Entity,
}

/// Runtime state of a Material Design 3 dropdown menu.
///
/// Mirrors the parts of Flutter's `DropdownMenu` that the crate can drive
/// headlessly: the trigger label, the selected entry, and the open state of
/// the attached [`Md3Menu`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent DropdownMenu properties (open/disabled/select_only/filter suppression)"
)]
pub struct Md3DropdownMenuState {
    /// Floating label of the trigger text field (WP-8/DD2: the builder
    /// `label` is the field's floating label, not its value).
    pub label: String,
    /// Current trigger field text (typed or selected entry label).
    pub text: String,
    /// Helper line configured at spawn (empty when none); the
    /// form-field sync restores it into the supporting line once a
    /// validation error clears (B9).
    pub(crate) helper_text: String,
    /// Selected entry index, if any.
    pub selected_index: Option<usize>,
    /// Whether the attached menu is open.
    pub open: bool,
    /// Entries shown in the menu.
    pub items: Vec<Md3MenuItem>,
    /// The attached menu surface.
    pub menu: Entity,
    /// Whether the trigger ignores activation.
    pub disabled: bool,
    /// The trigger entity spawned for this dropdown.
    ///
    /// Crate-internal: the frame sync uses it to mirror runtime `disabled`
    /// flips onto the trigger's tab stop and disabled markers (the spawn path
    /// sets it once; hosts never need to move it). Since WP-8/DD2 the
    /// trigger is the inner `Md3TextField` entity.
    pub(crate) trigger: Entity,
    /// The inner text field entity (focus return target on close).
    pub field: Entity,
    /// Host-supplied focus-node entity (WP-27-1/MAT-18; Flutter
    /// `focusNode`, `dropdown_menu.dart:502`), or `None` when the
    /// inner field carries the tab stop itself. See
    /// [`Md3DropdownMenu::focus_node`] on the builder for the
    /// registration contract.
    pub focus_node: Option<Entity>,
    /// Indices of `items` currently shown in the menu (filter state).
    pub(super) filtered_indices: Vec<usize>,
    /// Set while a selection write-back feeds the field, so the filter
    /// observer does not recompute the menu from the committed text.
    pub(super) suppress_filter: bool,
    /// Close behaviour applied after a selection (WP-26-9/MAT-18).
    pub close_behavior: Md3DropdownCloseBehavior,
    /// Whether the field is select-only: read-only text, Enter opens
    /// the menu (WP-26-9/MAT-18; Flutter `selectOnly`,
    /// `dropdown_menu.dart:544`).
    pub select_only: bool,
    /// Last text both sides agreed on; the frame sync uses it to
    /// tell external writes to this state apart from external
    /// writes to the inner field state (controller bridge).
    pub(super) last_synced_text: String,
    /// Explicit `disabledColor` from the builder theme data, kept so
    /// the frame sync can repaint the concrete disabled caret and
    /// supporting line for a new scheme (the solved default tint is
    /// scheme-dependent).
    pub(super) disabled_color: Option<Color>,
    /// Whether the root width is intrinsic (no explicit builder
    /// width): the frame sync measures the hidden strip and pins the
    /// root to the widest entry/label plus the icon boxes.
    pub(super) intrinsic_width: bool,
    /// Hidden measurement strip mirroring Flutter's `_initialMenu`
    /// sizing children; `None` for an explicit width.
    pub(super) measure_strip: Option<Entity>,
    /// Leading-box width in the intrinsic formula: the 16 dp padding
    /// box plus a 24 dp prefix icon when any entry carries one.
    pub(super) intrinsic_leading_dp: f32,
}

/// Builder for a Material Design 3 dropdown menu.
///
/// Flutter's `DropdownMenu` is a text-field trigger that opens a `MenuAnchor`
/// (`dropdown_menu.dart:154-230,1536-1544`). The trigger shows the selected
/// entry label and the `arrow_drop_down` / `arrow_drop_up` suffix icon, and
/// selecting an entry writes the label back into the field.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent DropdownMenu options (disabled/filter/search/expanded)"
)]
pub struct Md3DropdownMenu {
    label: String,
    items: Vec<Md3MenuItem>,
    selected_index: Option<usize>,
    disabled: bool,
    width_dp: Option<f32>,
    hint_text: Option<String>,
    helper_text: Option<String>,
    error_text: Option<String>,
    initial_text: Option<String>,
    enable_filter: bool,
    enable_search: bool,
    filter_callback: Option<fn(&str, &[String]) -> Vec<usize>>,
    search_callback: Option<fn(&str, &[String]) -> Option<usize>>,
    expanded_insets: bool,
    expanded_insets_rect: Option<UiRect>,
    menu_height: Option<f32>,
    close_behavior: Md3DropdownCloseBehavior,
    select_only: bool,
    focus_node: Option<Entity>,
    theme_data: Option<Md3DropdownMenuThemeData>,
}

/// Default filter: case-insensitive substring match over item
/// labels (WP-8/DD2). An empty needle keeps every entry.
#[must_use]
pub(super) fn default_dropdown_filter(text: &str, labels: &[String]) -> Vec<usize> {
    if text.is_empty() {
        return (0..labels.len()).collect();
    }
    let needle = text.to_lowercase();
    labels
        .iter()
        .enumerate()
        .filter(|(_, label)| label.to_lowercase().contains(&needle))
        .map(|(index, _)| index)
        .collect()
}

/// Default search (md-inputs WP-8/T08): the index of the first label
/// containing the needle case-insensitively, or `None` for an empty
/// needle / no match — Flutter's `search`
/// (`dropdown_menu.dart:888-899`).
#[must_use]
pub(super) fn default_dropdown_search(text: &str, labels: &[String]) -> Option<usize> {
    if text.is_empty() {
        return None;
    }
    let needle = text.to_lowercase();
    labels
        .iter()
        .position(|label| label.to_lowercase().contains(&needle))
}

impl Default for Md3DropdownMenu {
    /// The Flutter defaults: filtering off, search on
    /// (`dropdown_menu.dart:204-205`).
    fn default() -> Self {
        Self::new("")
    }
}

impl Md3DropdownMenu {
    /// Creates a dropdown menu whose trigger floating label is `label`
    /// (WP-8/DD2: the label floats above the field value; use
    /// [`Self::initial_text`] for the starting field text).
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            selected_index: None,
            disabled: false,
            width_dp: None,
            hint_text: None,
            helper_text: None,
            error_text: None,
            initial_text: None,
            // Flutter defaults (md-inputs WP-8/T08):
            // `enableFilter = false`, `enableSearch = true`
            // (`dropdown_menu.dart:204-205`).
            enable_filter: false,
            enable_search: true,
            filter_callback: None,
            search_callback: None,
            expanded_insets: false,
            expanded_insets_rect: None,
            menu_height: None,
            close_behavior: Md3DropdownCloseBehavior::All,
            select_only: false,
            focus_node: None,
            theme_data: None,
        }
    }

    /// Sets the component-theme overrides (`DropdownMenuThemeData`,
    /// WP-26-11/MAT-01) resolved under `Md3Theme::dropdown_menu_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3DropdownMenuThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Adds an entry.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds several entries.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Preselects an entry and adopts its label.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = Some(index);
        self
    }

    /// Disables the trigger and the attached menu.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets the trigger width in logical pixels.
    ///
    /// Unset, the width is intrinsic like Flutter's (`width: null`):
    /// the widest entry (or the label) plus the leading and trailing
    /// icon boxes, floored at 112 dp (`_RenderDropdownMenuBody`,
    /// `dropdown_menu.dart:1623-1649,1695-1745`). The menu panel
    /// follows the field width.
    #[must_use]
    pub const fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = Some(width_dp);
        self
    }

    /// Sets the hint shown by the trigger while no entry is selected.
    ///
    /// Mirrors `DropdownMenu.hintText`; a selected entry always wins.
    #[must_use]
    pub fn hint_text(mut self, hint: impl Into<String>) -> Self {
        self.hint_text = Some(hint.into());
        self
    }

    /// Sets the helper line rendered below the trigger.
    #[must_use]
    pub fn helper_text(mut self, helper: impl Into<String>) -> Self {
        self.helper_text = Some(helper.into());
        self
    }

    /// Sets the error line rendered below the trigger.
    ///
    /// An error replaces the helper line, matching Flutter's
    /// `InputDecoration.errorText` precedence.
    #[must_use]
    pub fn error_text(mut self, error: impl Into<String>) -> Self {
        self.error_text = Some(error.into());
        self
    }

    /// Sets the initial trigger field text (WP-8/DD2 controller text).
    ///
    /// A preselected entry wins over this value at spawn.
    #[must_use]
    pub fn initial_text(mut self, text: impl Into<String>) -> Self {
        self.initial_text = Some(text.into());
        self
    }

    /// Enables menu filtering as the user types (md-inputs WP-8/T08):
    /// off by default, matching Flutter's `enableFilter = false`
    /// (`dropdown_menu.dart:204`). When enabled, typing narrows the
    /// menu list to the [`Self::filter_callback`] indices.
    #[must_use]
    pub const fn enable_filter(mut self, enable: bool) -> Self {
        self.enable_filter = enable;
        self
    }

    /// Enables search highlighting as the user types (md-inputs
    /// WP-8/T08): on by default, matching Flutter's
    /// `enableSearch = true` (`dropdown_menu.dart:205`). Typing marks
    /// the first matching entry (see [`Self::search_callback`]) while
    /// the full list stays visible.
    #[must_use]
    pub const fn enable_search(mut self, enable: bool) -> Self {
        self.enable_search = enable;
        self
    }

    /// Sets the filter callback mapping field text + item labels to
    /// the indices shown in the menu (WP-8/DD2). Only consulted while
    /// [`Self::enable_filter`] is on. Migration note (WP-8/T08):
    /// callbacks that used to narrow the list through the old
    /// `search_callback` belong here, paired with
    /// `enable_filter(true)`.
    #[must_use]
    pub const fn filter_callback(mut self, callback: fn(&str, &[String]) -> Vec<usize>) -> Self {
        self.filter_callback = Some(callback);
        self
    }

    /// Sets the search callback used when search is enabled
    /// (md-inputs WP-8/T08).
    ///
    /// It receives the field text and the full item labels and returns
    /// the index (into that full list) of the entry to highlight, or
    /// `None` for no match. This is Flutter's `SearchCallback`
    /// (`dropdown_menu.dart:43-49,603-629`), whose default is the
    /// first case-insensitive contains match (`:888-899`).
    ///
    /// Out-of-range indices clear the highlight. The menu list itself
    /// is never narrowed by search.
    #[must_use]
    pub const fn search_callback(mut self, callback: fn(&str, &[String]) -> Option<usize>) -> Self {
        self.search_callback = Some(callback);
        self
    }

    /// Widens the menu to the field width (WP-8/DD2 `expandedInsets`
    /// stand-in): the root takes the parent width instead of the
    /// fixed `width_dp`.
    #[must_use]
    pub const fn expanded_insets(mut self, expanded: bool) -> Self {
        self.expanded_insets = expanded;
        self
    }

    /// Widens the field past the parent width by horizontal insets
    /// (WP-26-9/MAT-18; Flutter `expandedInsets: EdgeInsets`,
    /// `dropdown_menu.dart:562-566`): the root takes the parent
    /// width plus `rect.left + rect.right` (negative margins; the
    /// top/bottom insets are ignored, like Flutter). Wins over
    /// [`Self::expanded_insets`].
    #[must_use]
    pub const fn expanded_insets_rect(mut self, insets: UiRect) -> Self {
        self.expanded_insets_rect = Some(insets);
        self
    }

    /// Preselects an entry by index at spawn (WP-26-9/MAT-18;
    /// Flutter `initialSelection`, `dropdown_menu.dart:433`).
    /// Alias of [`Self::selected_index`].
    #[must_use]
    pub const fn initial_selection(mut self, index: usize) -> Self {
        self.selected_index = Some(index);
        self
    }

    /// Preselects the entry whose committed value (stable id, else
    /// label) equals `value` (WP-26-9/MAT-18; Flutter
    /// `initialSelection` by value). No match leaves the selection
    /// empty.
    #[must_use]
    pub fn initial_selection_value(mut self, value: impl Into<String>) -> Self {
        let value = value.into();
        self.selected_index = self
            .items
            .iter()
            .position(|item| dropdown_entry_value(item) == value);
        self
    }

    /// Sets what a selection does to open menus (WP-26-9/MAT-18;
    /// Flutter `closeBehavior`, default `all`).
    #[must_use]
    pub const fn close_behavior(mut self, behavior: Md3DropdownCloseBehavior) -> Self {
        self.close_behavior = behavior;
        self
    }

    /// Makes the field select-only (WP-26-9/MAT-18; Flutter
    /// `selectOnly`, `dropdown_menu.dart:544`): the inner field is
    /// read-only, and Enter on the closed menu opens it.
    #[must_use]
    pub const fn select_only(mut self, select_only: bool) -> Self {
        self.select_only = select_only;
        self
    }

    /// Binds a host-owned focus-node entity (WP-27-1/MAT-18; Flutter
    /// `focusNode`, `dropdown_menu.dart:502`).
    ///
    /// The pre-spawned entity receives the marker, the `TabIndex(0)` tab
    /// stop, and the focus ring instead of the inner text field (a
    /// disabled menu registers the marker only). Focus landing on it (tab
    /// or programmatic `InputFocus.set`) hands off to the editable field
    /// in the frame sync.
    ///
    /// The entity is carried on the state as
    /// [`Md3DropdownMenuState::focus_node`].
    #[must_use]
    pub const fn focus_node(mut self, entity: Entity) -> Self {
        self.focus_node = Some(entity);
        self
    }

    /// Caps the menu surface height (WP-8/DD2 `menuHeight`); without a
    /// cap the panel is bounded by the full window height (Flutter's
    /// `MenuAnchor` overlay bound) and scrolls past it.
    #[must_use]
    pub const fn menu_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp > 0.0 {
            self.menu_height = Some(height_dp);
        }
        self
    }

    /// Returns the initial field text: the preselected entry's label,
    /// else `initial_text`, else empty (the floating label is not a
    /// value since WP-8/DD2).
    #[must_use]
    pub fn resolved_label(&self) -> String {
        if let Some(index) = self.selected_index
            && let Some(item) = self.items.get(index)
        {
            return item.label.clone();
        }
        self.initial_text.clone().unwrap_or_default()
    }

    /// Spawns the dropdown under `parent`, resolving the theme from
    /// the nearest `ThemeScope` at or above `parent`
    /// (WP-26-11/MAT-02; `fallback` outside every scope).
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> Entity {
        let theme =
            crate::foundations::theme_scope::theme_for_spawn_parent(world, parent, fallback);
        let dropdown = {
            let mut commands = world.commands();
            self.spawn(&mut commands, parent, &theme)
        };
        world.flush();
        dropdown
    }

    /// Spawns the dropdown menu as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let scheme = theme.color_scheme();
        // WP-26-11/MAT-01: builder dropdown theme over
        // `Md3Theme.dropdown_menu_theme`.
        let theme_data = self
            .theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.dropdown_menu_theme.as_ref());
        let initial_text = self.resolved_label();
        let floating_label = self.label.clone();
        let items = self.items;
        let selected_index = self.selected_index;
        let disabled = self.disabled;
        let width_dp = self.width_dp;
        let expanded_insets = self.expanded_insets;
        let menu_height_cap = self.menu_height;
        let enable_filter = self.enable_filter;
        let enable_search = self.enable_search;
        let filter_callback = self.filter_callback;
        let search_callback = self.search_callback;
        let expanded_insets_rect = self.expanded_insets_rect;
        let close_behavior = self.close_behavior;
        let select_only = self.select_only;
        let focus_node = self.focus_node;

        // WP-26-9/MAT-18: an `EdgeInsets` expanded-insets rect widens
        // the root past the parent width via negative horizontal
        // margins (top/bottom ignored, like Flutter).
        let negate = |value: Val| match value {
            Val::Px(px) => Val::Px(-px),
            Val::Percent(percent) => Val::Percent(-percent),
            Val::Auto
            | Val::Vw(_)
            | Val::Vh(_)
            | Val::VMin(_)
            | Val::VMax(_)
            | Val::Em(_)
            | Val::Rem(_) => Val::Px(0.0),
        };
        // Intrinsic width (Flutter `width: null`): no explicit width
        // and no expanded insets. The root starts `Auto` (floored at
        // the 112 dp minimum) and the frame sync pins it to the
        // measured strip width plus the trailing/leading icon boxes.
        let intrinsic_width =
            expanded_insets_rect.is_none() && !expanded_insets && width_dp.is_none();
        let (root_width, root_margin) = expanded_insets_rect.map_or_else(
            || {
                if expanded_insets {
                    (Val::Percent(100.0), UiRect::ZERO)
                } else if let Some(width) = width_dp {
                    (Val::Px(width), UiRect::ZERO)
                } else {
                    (Val::Auto, UiRect::ZERO)
                }
            },
            |insets| {
                (
                    Val::Percent(100.0),
                    UiRect {
                        left: negate(insets.left),
                        right: negate(insets.right),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                    },
                )
            },
        );
        let root = commands
            .spawn((
                Md3InteractionState::new(),
                ChildOf(parent),
                Node {
                    width: root_width,
                    min_width: if intrinsic_width {
                        Val::Px(112.0)
                    } else {
                        Val::Auto
                    },
                    margin: root_margin,
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
            ))
            .id();

        // WP-8/DD2: the trigger is a real outlined Md3TextField (floating
        // label from `label`, hint as placeholder, initial/selected text
        // as value). Helper/error text is NOT delegated to the field
        // decoration: Md3TextField paints its footer inside the shell,
        // while Flutter's InputDecorator paints the supporting line
        // below the border box — the dropdown owns that row below.
        let initial_icon_name = selected_index
            .and_then(|index| items.get(index))
            .and_then(|item| item.leading_icon.clone())
            .or_else(|| items.iter().find_map(|item| item.leading_icon.clone()));
        let mut field_builder = crate::components::text_inputs::Md3TextField::new(floating_label.clone())
                .variant(crate::components::text_inputs::Md3TextFieldVariant::Outlined)
                .value(initial_text.clone())
                // Flutter's dropdown field never selects its text on
                // (re)focus: after a menu selection the written-back
                // label sits unselected with no selection toolbar.
                .select_all_on_focus(false)
                .disabled(disabled)
                // The supporting line below owns helper/error text, so
                // the inner field keeps the legacy spawn-only footer
                // (B9 leaves the row below).
                .footer_always_spawned(false);
        if let Some(hint) = &self.hint_text {
            field_builder = field_builder.placeholder(hint.clone());
        }
        if let Some(icon_name) = &initial_icon_name {
            field_builder = field_builder.prefix_icon(Md3IconId::Custom(icon_name.clone()));
        }
        if select_only {
            field_builder = field_builder.read_only(true);
        }
        let mut textfield_entity = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|child| {
            textfield_entity = field_builder.spawn(child, theme);
        });
        let trigger = textfield_entity;
        commands
            .entity(textfield_entity)
            .insert(Md3DropdownFieldOwner { root });
        // WP-27-1/MAT-18: a host focus node takes over the field's
        // tab stop (marker always; `TabIndex` + focus ring only
        // while enabled, like the toggles' spawn contract). The
        // removal queues after the field spawn's own insert.
        if let Some(node_entity) = focus_node {
            commands
                .entity(node_entity)
                .insert(Md3DropdownFocusNode { dropdown: root });
            if !disabled {
                commands
                    .entity(node_entity)
                    .insert((TabIndex(0), Md3FocusRing::new()));
                commands
                    .entity(textfield_entity)
                    .remove::<(TabIndex, Md3FocusRing)>();
            }
        }

        // `InputDecoration.errorText` replaces the helper line when set;
        // both sit below the trigger box (`input_decorator.dart` subtext
        // layout), inset by the 16 dp content padding. The fixed
        // 10 dp top gap + 14 dp line keeps the root at
        // 56 + 10 + 14 = 80 dp regardless of font line metrics (the
        // same fixed-row approach as the text field's label row).
        if let Some(support) = self.error_text.as_deref().or(self.helper_text.as_deref()) {
            let token = if self.error_text.is_some() {
                SemanticToken::Error
            } else {
                SemanticToken::OnSurfaceVariant
            };
            let color = if disabled {
                // `DropdownMenuThemeData.disabledColor` paints the
                // disabled supporting text when set.
                theme_data
                    .disabled_color
                    .unwrap_or_else(|| disabled_color(&scheme, StateLayerTokens::DISABLED_CONTENT))
            } else {
                scheme.color(token)
            };
            let text_scale = theme.effective_text_scale();
            let mut support_text = commands.spawn((
                Md3DropdownSupportingLine { dropdown: root },
                Text::new(support.to_owned()),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(12.0)),
                    ..TextFont::default()
                },
                TextColor(color),
                Node {
                    height: Val::Px(SUPPORTING_LINE_HEIGHT_DP * text_scale),
                    margin: UiRect {
                        left: Val::Px(16.0 * text_scale),
                        right: Val::Px(16.0 * text_scale),
                        top: Val::Px(SUPPORTING_TOP_GAP_DP * text_scale),
                        bottom: Val::Px(0.0),
                    },
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(root),
            ));
            if !disabled {
                support_text.insert(ThemeTextColor::new(token));
            }
        }
        // The error state (red border/label) still lives on the field:
        // mirror it onto the field state so the text field's visual
        // sync repaints border and label, without spawning the field's
        // own inside-the-shell footer row. An empty error string keeps
        // Flutter's reserved-space decoration semantics.
        if let Some(error) = &self.error_text {
            let error_message = error.clone();
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                if let Some(mut state) = world.get_mut::<Md3TextFieldState>(textfield_entity) {
                    state.error_decoration = error_message.is_empty();
                    state.error_text.clone_from(&error_message);
                }
                if !error_message.is_empty()
                    && let Some(mut meta) = world.get_mut::<Md3A11yMeta>(textfield_entity)
                {
                    meta.error_hint = Some(error_message);
                }
            });
        }

        // WP-8/SE3: the caret is its own tabbable Activate button in the
        // suffix slot, overlapping the field's trailing edge; toggling
        // it never moves focus out of the field.
        let caret = commands
            .spawn((
                Md3DropdownArrow { dropdown: root },
                Md3ButtonIcon {
                    icon: Md3IconId::ArrowDropDown,
                },
                bevy_ui_foundation::TapSlopGuard,
                UiWidgetButton,
                PickingInteraction::default(),
                // WP-8/T24: the caret advertises expanded/collapsed
                // (Flutter wires `expanded` + onExpand/onCollapse on
                // the dropdown semantics, `dropdown_menu.dart:1268-1278`);
                // the state sync below keeps it in step with the menu.
                Md3A11yMeta::new(Md3A11yRole::Button)
                    .with_label("Menu")
                    .with_expanded(false),
                UiTransform::default(),
                Text::new(ARROW_DROP_DOWN_GLYPH),
                TextFont {
                    font_size: FontSize::Px(24.0),
                    ..TextFont::default()
                },
                TextColor(if disabled {
                    // Flutter dims a disabled suffix icon to `onSurface`
                    // at 38 %; an explicit `disabledColor` wins.
                    theme_data.disabled_color.unwrap_or_else(|| {
                        disabled_color(&scheme, StateLayerTokens::DISABLED_CONTENT)
                    })
                } else {
                    scheme.color(SemanticToken::OnSurfaceVariant)
                }),
                // The theme binding would repaint the opaque enabled role over
                // the dimmed disabled colour, so a disabled caret is unbound.
                ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
                bevy::text::TextLayout::justify(bevy::text::Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    // Flutter centres the suffix glyph 28 dp from the
                    // field's right border (4 dp wrapper + half of the
                    // 48 dp tap target); with the 24 dp glyph box that
                    // is a 16 dp right inset (measured glyph centres:
                    // Flutter 28 dp from the border, kit was 24 dp).
                    right: Val::Px(16.0),
                    // Centred on the 56 dp trigger box, not the root:
                    // the supporting row below the field must not pull
                    // the caret down (Flutter centres the suffix icon in
                    // the field box, `dropdown_menu.dart` suffix icon).
                    top: Val::Px(28.0),
                    width: Val::Px(24.0),
                    height: Val::Px(24.0),
                    margin: UiRect::top(Val::Px(-12.0)),
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();
        if disabled {
            commands
                .entity(caret)
                .insert((InteractionDisabled, Md3Disabled));
            // The disabled colour (themed or dimmed) is a concrete
            // snapshot: drop the token binding so the colour sync keeps it.
            commands.entity(caret).remove::<ThemeTextColor>();
        } else {
            commands
                .entity(caret)
                .insert((TabIndex(0), Md3FocusRing::new()));
        }
        // Flutter's `MenuAnchor` child is the whole text field including
        // its supporting text (`dropdown_menu.dart:1316-1372`), so the
        // popup anchors to the dropdown root; the menu sync hangs the
        // absolute panel below that rect without growing the root.
        // Flutter's `DropdownMenu` builds its `MenuAnchor` without
        // `animated: true` and with `crossAxisUnconstrained: false`
        // (`dropdown_menu.dart:1316-1324`): the panel appears instantly
        // at exactly the field width.
        let mut menu = Md3Menu::new()
            .items(items.clone())
            .dropdown(root)
            .kind(Md3MenuKind::DropdownMenu)
            .cross_axis_unconstrained(false);
        if let Some(style) = theme_data.menu_style {
            menu = menu.menu_anchor_theme_data(Md3MenuAnchorThemeData {
                style: Some(style),
                submenu_icon_glyph: None,
            });
        }
        menu.state.selected_index = selected_index;
        if let Some(cap) = menu_height_cap {
            menu = menu.max_height(cap);
        }
        // Issue #263: record the viewport-derived bound on the state
        // before spawn. The menu display sync resolves it against the
        // live viewport height (`min(explicit, window)`), applies it
        // to the panel node and scroll extents, and re-resolves it on
        // every later window resize — a post-spawn write to the state
        // alone (the old queue below) never reached the panel.
        menu.state.viewport_max_height_margin_dp = Some(DROPDOWN_MENU_VIEWPORT_MARGIN_DP);
        if disabled {
            menu = menu.disabled();
        }
        let menu_entity = menu.spawn(commands, root, theme);

        let intrinsic_leading_dp = 16.0
            + if initial_icon_name.is_some() {
                24.0
            } else {
                0.0
            };
        let measure_strip = intrinsic_width
            .then(|| spawn_measure_strip(commands, root, theme, &items, &floating_label));

        let all_indices: Vec<usize> = (0..items.len()).collect();
        commands.entity(root).insert(Md3DropdownMenuState {
            label: floating_label,
            text: initial_text.clone(),
            helper_text: self.helper_text.clone().unwrap_or_default(),
            selected_index,
            open: false,
            items,
            menu: menu_entity,
            disabled,
            trigger,
            field: textfield_entity,
            focus_node,
            filtered_indices: all_indices,
            suppress_filter: false,
            close_behavior,
            select_only,
            last_synced_text: initial_text,
            disabled_color: theme_data.disabled_color,
            intrinsic_width,
            measure_strip,
            intrinsic_leading_dp: if intrinsic_width {
                intrinsic_leading_dp
            } else {
                0.0
            },
        });

        // WP-26-9/MAT-18: field keyboard ownership (Flutter
        // `handleUpKey`/`handleDownKey`/`handleEnterKey`,
        // `dropdown_menu.dart:1053-1100`): ArrowUp/ArrowDown cycle
        // the highlight over enabled entries while the menu is open
        // and mirror the label into the field; Enter opens a closed
        // select-only menu, otherwise commits the highlight (or
        // clears the selection with none) and closes per
        // `closeBehavior`. Headless keys arrive through the
        // foundation `FocusedInput` dispatch; the native-mode
        // delegation in the text keyboard dispatch routes arrows
        // here too (see `handle_dropdown_menu_nav_key`).
        let root_for_key = root;
        commands.entity(textfield_entity).observe(
            move |mut input: On<FocusedInput<KeyboardInput>>,
                  mut dropdowns: Query<&mut Md3DropdownMenuState>,
                  mut fields: Query<&mut Md3TextFieldState>,
                  mut menus: Query<&mut Md3MenuState>,
                  mut commands: Commands| {
                let (key_code, pressed, repeat) = {
                    let raw = &input.event().input;
                    (
                        raw.key_code,
                        raw.state == bevy::input::ButtonState::Pressed,
                        raw.repeat,
                    )
                };
                if !pressed || repeat {
                    return;
                }
                let Ok(mut dropdown) = dropdowns.get_mut(root_for_key) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                let field_entity = dropdown.field;
                let menu_entity = dropdown.menu;
                let select_only = dropdown.select_only;
                let close_behavior = dropdown.close_behavior;
                match key_code {
                    KeyCode::ArrowDown | KeyCode::ArrowUp => {
                        let down = key_code == KeyCode::ArrowDown;
                        let Ok(mut field_state) = fields.get_mut(field_entity) else {
                            return;
                        };
                        let Ok(mut menu) = menus.get_mut(menu_entity) else {
                            return;
                        };
                        if handle_dropdown_menu_nav_key(
                            field_entity,
                            down,
                            &mut dropdown,
                            &mut field_state,
                            &mut menu,
                            &mut commands,
                        ) {
                            input.propagate(false);
                        }
                    }
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        let is_open = menus.get(menu_entity).is_ok_and(Md3MenuState::is_open);
                        if !is_open {
                            if select_only && let Ok(mut menu) = menus.get_mut(menu_entity) {
                                menu.open();
                                input.propagate(false);
                            }
                            return;
                        }
                        input.propagate(false);
                        let highlighted = menus
                            .get(menu_entity)
                            .ok()
                            .and_then(|menu| menu.highlighted_index);
                        if let Some(position) = highlighted {
                            if close_behavior != Md3DropdownCloseBehavior::None
                                && let Ok(mut menu) = menus.get_mut(menu_entity)
                            {
                                menu.close();
                            }
                            commands.trigger(Md3SelectionChanged {
                                entity: menu_entity,
                                index: position,
                            });
                        } else {
                            dropdown.selected_index = None;
                            commands.trigger(Md3DropdownMenuSelected {
                                entity: root_for_key,
                                index: None,
                                text: dropdown.text.clone(),
                                value: String::new(),
                            });
                            if close_behavior != Md3DropdownCloseBehavior::None
                                && let Ok(mut menu) = menus.get_mut(menu_entity)
                            {
                                menu.close();
                            }
                        }
                    }
                    _ => {}
                }
            },
        );

        // WP-26-9/MAT-18: external-controller open/close requests
        // (Flutter `MenuController.open()/close()`).
        let root_for_open = root;
        commands.entity(root).observe(
            move |_: On<Md3DropdownOpenRequested>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownMenuState>,
                  rows: Query<(Entity, &super::menu_state::Md3MenuItemIndex, &ChildOf)>,
                  focus: Option<ResMut<InputFocus>>| {
                let Ok(dropdown) = dropdowns.get(root_for_open) else {
                    return;
                };
                if !dropdown.disabled
                    && let Ok(mut menu) = menus.get_mut(dropdown.menu)
                {
                    menu.open();
                    if let Some(mut focus) = focus {
                        let target = dropdown_focus_target(&rows, dropdown.menu, &menu);
                        focus.set(target, FocusCause::Navigated);
                    }
                }
            },
        );
        let root_for_close = root;
        commands.entity(root).observe(
            move |_: On<Md3DropdownCloseRequested>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownMenuState>| {
                let Ok(dropdown) = dropdowns.get(root_for_close) else {
                    return;
                };
                if let Ok(mut menu) = menus.get_mut(dropdown.menu) {
                    menu.close();
                }
            },
        );

        // Caret activation toggles the attached menu (SE3); focus
        // stays where it is (the caret path does not move focus into
        // the menu — only a field tap does, see the tap observer).
        // WP-8/T24: the caret's expanded flag follows at once (the
        // frame sync catches dismissals that bypass the caret).
        let root_for_caret = root;
        let caret_for_observer = caret;
        commands.entity(caret).observe(
            move |_: On<Activate>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownMenuState>,
                  mut metas: Query<&mut Md3A11yMeta>| {
                let Ok(mut menu) = menus.get_mut(menu_entity) else {
                    return;
                };
                let Ok(dropdown) = dropdowns.get(root_for_caret) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                let opening = !menu.is_open();
                if opening {
                    menu.open();
                } else {
                    menu.close();
                }
                if let Ok(mut meta) = metas.get_mut(caret_for_observer)
                    && meta.expanded != Some(opening)
                {
                    meta.expanded = Some(opening);
                }
            },
        );

        // WP-8/T24: assistive-technology Expand/Collapse on the caret
        // opens/closes the menu (Flutter `onExpand`/`onCollapse`,
        // `dropdown_menu.dart:1269-1278`). The foundation advertises
        // exactly one of the two actions from the expanded flag.
        let root_for_expand = root;
        let caret_for_expand = caret;
        commands.entity(caret).observe(
            move |_: On<SemanticsExpand>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownMenuState>,
                  mut metas: Query<&mut Md3A11yMeta>| {
                let Ok(dropdown) = dropdowns.get(root_for_expand) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                if let Ok(mut menu) = menus.get_mut(menu_entity) {
                    menu.open();
                }
                if let Ok(mut meta) = metas.get_mut(caret_for_expand)
                    && meta.expanded != Some(true)
                {
                    meta.expanded = Some(true);
                }
            },
        );
        let root_for_collapse = root;
        let caret_for_collapse = caret;
        commands.entity(caret).observe(
            move |_: On<SemanticsCollapse>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownMenuState>,
                  mut metas: Query<&mut Md3A11yMeta>| {
                let Ok(dropdown) = dropdowns.get(root_for_collapse) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                if let Ok(mut menu) = menus.get_mut(menu_entity) {
                    menu.close();
                }
                if let Ok(mut meta) = metas.get_mut(caret_for_collapse)
                    && meta.expanded != Some(false)
                {
                    meta.expanded = Some(false);
                }
            },
        );

        // Tapping the field opens the menu (Flutter field tap) and
        // moves focus into the menu scope like Flutter's `MenuAnchor`;
        // tapping the field again while the menu is open returns focus
        // to the field for typing (filter/search).
        let root_for_tap = root;
        commands.entity(textfield_entity).observe(
            move |_: On<crate::components::text_inputs::Md3TextFieldTapped>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownMenuState>,
                  rows: Query<(Entity, &super::menu_state::Md3MenuItemIndex, &ChildOf)>,
                  focus: Option<ResMut<InputFocus>>| {
                let Ok(mut menu) = menus.get_mut(menu_entity) else {
                    return;
                };
                let Ok(dropdown) = dropdowns.get(root_for_tap) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                if menu.is_open() {
                    if let Some(mut focus) = focus {
                        focus.set(textfield_entity, FocusCause::Pressed);
                    }
                } else {
                    menu.open();
                    if let Some(mut focus) = focus {
                        let target = dropdown_focus_target(&rows, menu_entity, &menu);
                        focus.set(target, FocusCause::Navigated);
                    }
                }
            },
        );

        // Flutter focuses its text field on tap, not on pointer-down,
        // and the menu takes focus as it opens, so a held press on the
        // field paints the hovered (not focused) border. The inner
        // field focuses synchronously on pointer-down; the dropdown
        // frame sync drops that focus again while the press is held
        // and the menu is closed (see sync_dropdown_menu_state_system).

        // Typing filters and/or searches the menu items (DD2, WP-8/T08).
        // Filtering (opt-in, Flutter default off) narrows the list;
        // search (Flutter default on) only moves the highlight to the
        // first match — the list stays complete
        // (`dropdown_menu.dart:1155-1184`).
        let root_for_filter = root;
        commands.entity(textfield_entity).observe(
            move |event: On<Md3TextChanged>,
                  mut dropdowns: Query<&mut Md3DropdownMenuState>,
                  mut menus: Query<&mut Md3MenuState>| {
                let Ok(mut dropdown) = dropdowns.get_mut(root_for_filter) else {
                    return;
                };
                dropdown.text.clone_from(&event.value);
                if dropdown.suppress_filter {
                    dropdown.suppress_filter = false;
                    return;
                }
                if !enable_filter && !enable_search {
                    return;
                }
                let labels: Vec<String> = dropdown
                    .items
                    .iter()
                    .map(|item| item.label.clone())
                    .collect();
                if enable_filter {
                    let indices = filter_callback.map_or_else(
                        || default_dropdown_filter(&event.value, &labels),
                        |callback| callback(&event.value, &labels),
                    );
                    let filtered: Vec<Md3MenuItem> = indices
                        .iter()
                        .filter_map(|index| dropdown.items.get(*index).cloned())
                        .collect();
                    dropdown.filtered_indices = indices;
                    if let Ok(mut menu) = menus.get_mut(menu_entity) {
                        menu.items = filtered;
                        // Index-based inverse mapping through the filtered
                        // indices: label equality would mark the first row
                        // carrying a duplicate label instead of the selected
                        // entry.
                        menu.selected_index = super::menu_state::filtered_position(
                            &dropdown.filtered_indices,
                            dropdown.selected_index,
                        );
                        if !enable_search {
                            menu.highlighted_index = None;
                        }
                    }
                }
                if enable_search {
                    // The callback indexes the *full* item list (WP-8/T08
                    // contract); with filtering on, the highlight lands
                    // on that entry's filtered position, and `None` when
                    // the match is currently filtered out.
                    let hit = search_callback.map_or_else(
                        || default_dropdown_search(&event.value, &labels),
                        |callback| callback(&event.value, &labels),
                    );
                    let highlighted =
                        hit.filter(|index| *index < dropdown.items.len())
                            .and_then(|index| {
                                super::menu_state::filtered_position(
                                    &dropdown.filtered_indices,
                                    Some(index),
                                )
                            });
                    if let Ok(mut menu) = menus.get_mut(menu_entity) {
                        menu.highlighted_index = highlighted;
                    }
                }
            },
        );

        // Selecting an entry writes its label back into the field,
        // swaps the prefix icon and closes the menu (SE3). Focus
        // stays with the menu scope; the field is not refocused.
        let root_for_selection = root;
        commands.entity(menu_entity).observe(
            move |event: On<Md3SelectionChanged>,
                  mut dropdowns: Query<&mut Md3DropdownMenuState>,
                  mut menus: Query<(Entity, &mut Md3MenuState)>,
                  mut fields: Query<&mut Md3TextFieldState>,
                  mut prefixes: Query<
                (Entity, &mut Text, Option<&mut Md3ButtonIcon>, &mut Node),
                With<crate::components::text_inputs::Md3TextFieldPrefixText>,
            >,
                  mut commands: Commands| {
                let Ok(mut dropdown) = dropdowns.get_mut(root_for_selection) else {
                    return;
                };
                let dropdown_index = dropdown
                    .filtered_indices
                    .get(event.index)
                    .copied()
                    .unwrap_or(event.index);
                let Some(item) = dropdown.items.get(dropdown_index) else {
                    return;
                };
                let label = item.label.clone();
                let value = dropdown_entry_value(item).to_owned();
                let leading_icon = item.leading_icon.clone();
                let mut core = super::menu_state::Md3DropdownStateCore::from_parts(
                    dropdown.open,
                    dropdown.selected_index,
                    dropdown.disabled,
                );
                if core.select(dropdown_index, dropdown.items.len()) {
                    dropdown.selected_index = core.selected_index;
                }
                dropdown.text.clone_from(&label);
                let close_behavior = dropdown.close_behavior;
                dropdown.open = close_behavior == Md3DropdownCloseBehavior::None;
                // The typing run is over: drop the search highlight
                // even when the selection event arrived without a
                // preceding menu close. WP-26-9/MAT-18 close
                // behaviour: `None` reopens this menu (the menu
                // pipeline already closed it on activation), `All`
                // also closes every other open menu, `SelfOnly`
                // leaves the others alone.
                for (other_entity, mut other_menu) in &mut menus {
                    if other_entity == menu_entity {
                        other_menu.highlighted_index = None;
                        if close_behavior == Md3DropdownCloseBehavior::None {
                            other_menu.open();
                        } else {
                            // Idempotent with the menu pipeline's own
                            // activation close; synthetic selection
                            // events (Enter commit, hosts) rely on it.
                            other_menu.close();
                        }
                    } else if close_behavior == Md3DropdownCloseBehavior::All
                        && other_menu.is_open()
                    {
                        other_menu.close();
                        commands.trigger(Md3Dismissed {
                            entity: other_entity,
                            reason: DismissReason::OutsideClick,
                        });
                        commands.trigger(Md3MenuCancelled {
                            entity: other_entity,
                        });
                    }
                }
                commands.trigger(Md3DropdownMenuSelected {
                    entity: root_for_selection,
                    index: Some(dropdown_index),
                    text: label.clone(),
                    value,
                });
                let field_entity = dropdown.field;
                if let Ok(mut field_state) = fields.get_mut(field_entity)
                    && let Some(changed) = field_state.set_value(field_entity, label)
                {
                    // A programmatic write selects the whole new value
                    // (`TextEditCore::set_value`); Flutter's write-back
                    // (`_effectiveTextEditingController.value = ...`)
                    // leaves no selected range, so no selection
                    // highlight or text-selection toolbar follows the
                    // selection. Collapse the caret to the end.
                    let end = field_state.value.len();
                    field_state.set_cursor(end);
                    // Silence the filter observer for this write-back
                    // event only (a no-op write leaves no stale flag).
                    dropdown.suppress_filter = true;
                    commands.trigger(changed);
                }
                let icon = leading_icon
                    .as_ref()
                    .map(|name| Md3IconId::Custom(name.clone()));
                let glyph = icon.as_ref().map_or("", |icon| material_symbol_glyph(icon));
                for (prefix_entity, mut text, button_icon, mut node) in &mut prefixes {
                    node.display = if icon.is_some() {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    glyph.clone_into(&mut text.0);
                    if let Some(icon) = &icon {
                        match button_icon {
                            Some(mut button_icon) => button_icon.icon = icon.clone(),
                            None => {
                                commands
                                    .entity(prefix_entity)
                                    .insert(Md3ButtonIcon { icon: icon.clone() });
                            }
                        }
                    }
                }
                // Focus is deliberately not returned to the field:
                // Flutter's field paints unfocused after a menu
                // selection (the menu scope held focus and releases
                // it on close), unlike the previous refocus here.
            },
        );

        // Keep the caret rotation in sync with the menu open state via
        // `sync_dropdown_menu_state_system` below.
        root
    }
}

/// Spawns a dropdown menu and returns its entity.
#[must_use]
pub fn md_dropdown_menu(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    label: impl Into<String>,
) -> Entity {
    Md3DropdownMenu::new(label).spawn(commands, parent, theme)
}
