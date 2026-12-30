//! Submenu panels and the `PopupMenuButton` composite (md-surfaces WP-5).
//!
//! Split out of `menu.rs` for the LOC limit: this module owns opening a
//! submenu panel beside its row, positioning it (mirrored under RTL), and
//! the icon-button + popup-menu composite Flutter exposes as
//! `PopupMenuButton` (`popup_menu.dart:1330-1536`).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu_state::{
    Md3MenuItem, Md3MenuItemIndex, Md3MenuKind, Md3MenuState, Md3PopupMenuPosition,
};
use crate::components::actions::buttons::{Md3ButtonVariant, Md3CommonButton, Md3IconButton};
use crate::components::communication::Md3TooltipState;
use crate::core::assets::Md3IconId;
use crate::core::events::{Activate, DismissReason, Md3Dismissed, Md3MenuCancelled};
use crate::foundations::button_style::Md3ButtonStyle;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::picking::events::{PointerOut, PointerOver, PointerPress};
use bevy::time::Time;
use bevy::ui::{GlobalZIndex, Node, UiRect, Val};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{AnchorAlign, AnchorSide, OverlayAnchorPlacement};

/// Marker on a spawned submenu panel, linking it to its parent menu row.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SubmenuPanel {
    /// The parent menu surface that owns this panel.
    pub parent_menu: Entity,
    /// Index of the submenu entry inside the parent menu.
    pub item_index: usize,
}

/// Placement of a submenu panel beside its parent-menu row
/// (WP-28-1/F-18).
///
/// Flutter's `SubmenuButton` resolves `_MenuDefaultsM3.alignment`
/// (`AlignmentDirectional.topEnd`, `menu_anchor.dart:4231`) against the
/// row: LTR hangs the panel at the row's right edge, RTL at its left edge,
/// top-aligned with the row.
///
/// The default menu padding offset shifts the panel up by its top padding
/// so the first child entry aligns with the submenu button
/// (`menu_anchor.dart:2118-2125`).
#[must_use]
pub(super) fn submenu_portal_placement(
    direction: LayoutDirection,
    top_padding: f32,
) -> OverlayAnchorPlacement {
    let side = match direction {
        LayoutDirection::Rtl => AnchorSide::Left,
        LayoutDirection::Ltr => AnchorSide::Right,
    };
    OverlayAnchorPlacement::new()
        .side(side)
        .align(AnchorAlign::Start)
        .offset(Vec2::new(0.0, -top_padding))
}

/// [`submenu_portal_placement`] for a spawned panel node: reads the
/// node's top padding so the first entry aligns with the submenu row.
#[must_use]
pub(super) fn submenu_node_portal_placement(
    direction: LayoutDirection,
    node: &Node,
) -> OverlayAnchorPlacement {
    let top_padding = match node.padding.top {
        Val::Px(px) => px,
        _ => 0.0,
    };
    submenu_portal_placement(direction, top_padding)
}

/// Host of a submenu panel: the same parent as the parent menu, so the
/// panel is never a child of the parent menu surface and never inherits
/// its scroll or clip (WP-28-1/F-18).
fn submenu_host(menu: Entity, parents: &Query<&ChildOf>) -> Entity {
    parents.get(menu).map_or(menu, ChildOf::parent)
}

/// Pending hover-open countdown on a submenu row (WP-27-2/F35).
///
/// Flutter's `SubmenuButton` starts a `Timer(hoverOpenDelay)` when the
/// button is hovered and cancels it on exit (`menu_anchor.dart:2336-2350`):
/// the submenu opens only when the timer fires while the pointer is still
/// on the row.
///
/// The ECS form is this component on the row entity, armed by
/// [`on_submenu_row_pointer_over`], cancelled by
/// [`on_submenu_row_pointer_out`], and expired by
/// [`advance_submenu_hover_timers_system`]. A zero delay never arms a
/// timer — the hover opens immediately, like Flutter's `Duration.zero`
/// fast path (`menu_anchor.dart:2336-2339`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3SubmenuHoverTimer {
    /// Parent menu surface that owns the pending panel.
    pub(super) menu: Entity,
    /// Submenu entry index inside the parent menu.
    pub(super) index: usize,
    /// Configured delay in seconds the timer was armed with.
    pub(super) delay_secs: f32,
    /// Seconds remaining before the panel opens.
    pub(super) remaining_secs: f32,
}

impl Md3SubmenuHoverTimer {
    /// Arms a timer for `menu`/`index` with `delay_secs` (sanitised
    /// to a finite non-negative duration).
    #[must_use]
    pub(super) const fn new(menu: Entity, index: usize, delay_secs: f32) -> Self {
        let delay_secs = positive_or(delay_secs, 0.0);
        Self {
            menu,
            index,
            delay_secs,
            remaining_secs: delay_secs,
        }
    }

    /// Counts down by `dt_secs` (non-finite/negative deltas are
    /// ignored) and returns `true` once the delay has elapsed.
    pub(super) fn advance(&mut self, dt_secs: f32) -> bool {
        if dt_secs.is_finite() && dt_secs > 0.0 {
            self.remaining_secs = (self.remaining_secs - dt_secs).max(0.0);
        }
        self.remaining_secs <= 0.0
    }
}

/// Hover-entry observer for submenu rows (WP-27-2/F35).
///
/// With a zero effective delay the panel opens immediately (the
/// pre-existing behaviour). With a positive delay the row instead arms an
/// [`Md3SubmenuHoverTimer`].
///
/// A repeated entry while armed re-arms the countdown, and
/// [`advance_submenu_hover_timers_system`] opens the panel on expiry
/// unless [`on_submenu_row_pointer_out`] cancels first.
pub(super) fn on_submenu_row_pointer_over(
    over: On<PointerOver>,
    mut menus: Query<&mut Md3MenuState>,
    indices: Query<&Md3MenuItemIndex>,
    parents: Query<&ChildOf>,
    panels: Query<(Entity, &Md3SubmenuPanel)>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    // Submenu hover-open is mouse behaviour; a finger dragging over
    // the row must not arm or open anything.
    if over.pointer.id.is_touch() {
        return;
    }
    let row = over.entity;
    let Ok(index) = indices.get(row).map(|marker| marker.0) else {
        return;
    };
    let Ok(parent) = parents.get(row) else {
        return;
    };
    let menu_entity = parent.parent();
    let Ok(mut state) = menus.get_mut(menu_entity) else {
        return;
    };
    let Some(item) = state.items.get(index) else {
        return;
    };
    if item.disabled || item.children.is_empty() {
        return;
    }
    let delay_secs = state.resolved_hover_open_delay_secs(item);
    if delay_secs > 0.0 {
        commands
            .entity(row)
            .insert(Md3SubmenuHoverTimer::new(menu_entity, index, delay_secs));
        return;
    }
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let host = submenu_host(menu_entity, &parents);
    let _ = open_submenu_panel(
        &mut commands,
        theme,
        menu_entity,
        row,
        host,
        index,
        &mut state,
        &panels,
    );
}

/// Hover-exit observer for submenu rows (WP-27-2/F35).
///
/// Cancels a pending [`Md3SubmenuHoverTimer`] so a pointer that leaves
/// before the delay elapses never opens the panel (Flutter cancels its
/// hover timer on exit, `menu_anchor.dart:2175-2178`).
///
/// `PointerOut` bubbles to ancestors, so only an event originally
/// targeting the row itself cancels (the foundation mouse-region guard).
pub(super) fn on_submenu_row_pointer_out(out: On<PointerOut>, mut commands: Commands) {
    if out.original_event_target() != out.entity {
        return;
    }
    commands.entity(out.entity).remove::<Md3SubmenuHoverTimer>();
}

/// Advances every pending [`Md3SubmenuHoverTimer`] and opens the
/// submenu panel when a delay elapses (WP-27-2/F35).
///
/// Registered by the selection plugin after the menu display sync. Expiry
/// removes the timer first, then opens through the same
/// [`open_submenu_panel`] path hover entry uses — so a zero-delay hover and
/// a delayed hover land on identical panels.
///
/// Without a [`Md3Theme`] resource the expired timer is dropped unopened,
/// mirroring the hover observer's theme requirement.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(crate) re-export in the private sliders_menus module; pub(crate) keeps the registration crate-internal"
)]
pub(crate) fn advance_submenu_hover_timers_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut timers: Query<(Entity, &mut Md3SubmenuHoverTimer)>,
    mut menus: Query<&mut Md3MenuState>,
    parents: Query<&ChildOf>,
    panels: Query<(Entity, &Md3SubmenuPanel)>,
    mut commands: Commands,
) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let mut expired: Vec<(Entity, Entity, usize)> = Vec::new();
    for (entity, mut timer) in &mut timers {
        if timer.advance(dt_secs) {
            expired.push((entity, timer.menu, timer.index));
        }
    }
    for (row, menu, index) in expired {
        commands.entity(row).remove::<Md3SubmenuHoverTimer>();
        let Some(theme) = theme.as_deref() else {
            continue;
        };
        let Ok(mut state) = menus.get_mut(menu) else {
            continue;
        };
        let host = submenu_host(menu, &parents);
        let _ = open_submenu_panel(
            &mut commands,
            theme,
            menu,
            row,
            host,
            index,
            &mut state,
            &panels,
        );
    }
}

/// Wires the `anchorTapClosesMenu` tap on a menu's anchor entity
/// (WP-11/M16, Flutter `menu_anchor.dart:260,330-355`).
///
/// The observer is attached unconditionally and reads the flag at
/// activation time, so runtime flips of
/// [`Md3MenuState::anchor_tap_closes_menu`] take effect without respawning.
/// It only ever closes: an open, enabled menu whose flag is set closes with
/// [`DismissReason::OutsideClick`] (the tap lands outside the panel); a
/// closed menu is never opened by an anchor tap.
///
/// Toggle behaviour for button triggers stays with the trigger's own
/// observer (see [`Md3PopupMenuButton::spawn`]), which — as Flutter
/// documents for `anchorTapClosesMenu: true` on a toggling button — runs
/// after this close and may reopen the menu.
pub(super) fn observe_menu_anchor_tap(commands: &mut Commands, anchor: Entity, menu: Entity) {
    if anchor == Entity::PLACEHOLDER {
        return;
    }
    commands.entity(anchor).observe(
        move |_: On<Activate>, mut menus: Query<&mut Md3MenuState>, mut commands: Commands| {
            let Ok(mut state) = menus.get_mut(menu) else {
                return;
            };
            if state.anchor_tap_closes_menu && state.is_open() && !state.disabled {
                state.close();
                commands.trigger(Md3Dismissed {
                    entity: menu,
                    reason: DismissReason::OutsideClick,
                });
                commands.trigger(Md3MenuCancelled { entity: menu });
            }
        },
    );
}

/// Opens (or replaces) the submenu panel for `index` of `menu`.
///
/// Despawns any previous panel of the same menu, records the entry on the
/// parent's submenu stack, and spawns the children as an `Md3Menu` panel
/// under `host` (the parent menu's parent, never the parent menu itself)
/// carrying an `OverlayPortal` anchored to the parent-menu row `row`.
///
/// Placement beside the row (LTR right / RTL left, top-aligned minus the
/// menu top padding) is owned by the portal through
/// [`submenu_portal_placement`], and the panel's lifecycle follows the
/// portal's open/close state.
///
/// Returns the new panel entity, or `None` when the entry has no children,
/// is disabled, or the menu is closed/disabled. Keyboard entry (WP-21-3/M1)
/// uses the returned entity to hand the panel to native focus acquisition.
#[allow(
    clippy::too_many_arguments,
    reason = "observer payload: parent menu, anchor row, portal host, entry index plus state/queries"
)]
pub(super) fn open_submenu_panel(
    commands: &mut Commands,
    theme: &Md3Theme,
    menu: Entity,
    row: Entity,
    host: Entity,
    index: usize,
    state: &mut Md3MenuState,
    panels: &Query<(Entity, &Md3SubmenuPanel)>,
) -> Option<Entity> {
    if !state.open || state.disabled {
        return None;
    }
    let item = state.items.get(index)?;
    if item.disabled || item.children.is_empty() {
        return None;
    }
    let children = item.children.clone();
    close_submenu_panels(commands, menu, panels);
    state.submenu_stack.clear();
    state.submenu_stack.push(index);
    let panel = super::menu::Md3Menu::new()
        .items(children)
        .opened()
        // WP-27-2/F35: the parent menu's surface delay carries into
        // nested panels (per-item delays on the child entries still
        // win at their own hover resolution).
        .hover_open_delay_secs(state.hover_open_delay_secs)
        // F-18: the panel is an anchored overlay portal, not an in-flow
        // child of the parent menu surface.
        .submenu_anchor(row)
        .spawn(commands, host, theme);
    commands.entity(panel).insert((
        Md3SubmenuPanel {
            parent_menu: menu,
            item_index: index,
        },
        GlobalZIndex(3),
    ));
    Some(panel)
}

/// Despawns every submenu panel belonging to `menu`.
pub(super) fn close_submenu_panels(
    commands: &mut Commands,
    menu: Entity,
    panels: &Query<(Entity, &Md3SubmenuPanel)>,
) {
    let stale: Vec<Entity> = panels
        .iter()
        .filter(|(_, panel)| panel.parent_menu == menu)
        .map(|(entity, _)| entity)
        .collect();
    for entity in stale {
        commands.entity(entity).despawn();
    }
}

/// Despawns submenu panels whose parent menu has closed.
///
/// Placement beside the parent-menu row is owned by the panel's own
/// foundation `bevy_ui_foundation::OverlayPortal`
/// (`submenu_portal_placement`), so this cleanup pass only enforces the
/// portal lifecycle: a panel exists while its parent menu is open and is
/// despawned with the chain.
///
/// The panel lives under the host, never inside the parent menu, so it
/// cannot inherit the parent's scroll or clip (WP-28-1/F-18).
pub(crate) fn sync_submenu_panels_system(
    panels: Query<(Entity, &Md3SubmenuPanel)>,
    parent_states: Query<&Md3MenuState>,
    mut commands: Commands,
) {
    let stale: Vec<Entity> = panels
        .iter()
        .filter(|(_, panel)| {
            !parent_states
                .get(panel.parent_menu)
                .is_ok_and(|state| state.open)
        })
        .map(|(entity, _)| entity)
        .collect();
    for entity in stale {
        commands.entity(entity).despawn();
    }
}

/// Thin composite builder for Flutter's `PopupMenuButton`: an icon button
/// that toggles a popup-kind menu anchored below it.
///
/// Spawning returns `(button, menu)`: the icon-button entity and the menu
/// surface entity (kind [`Md3MenuKind::PopupMenu`], 300 ms opening,
/// 112–280 dp width clamp). Activating the button toggles the menu;
/// selection dismisses it through the normal menu paths.
///
/// Opens announce [`Md3MenuOpened`](crate::core::events::Md3MenuOpened);
/// closes without a selection announce
/// [`Md3MenuCancelled`](crate::core::events::Md3MenuCancelled) (Flutter
/// `onOpened`/`onCanceled`, `popup_menu.dart:1360-1381`). Activating a
/// button with no entries is a no-op, like Flutter's `showButtonMenu`
/// guard (`popup_menu.dart:1694`).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3PopupMenuButton {
    icon: Md3IconId,
    items: Vec<Md3MenuItem>,
    tooltip: Option<String>,
    offset: Vec2,
    disabled: bool,
    elevation: Option<ThemeElevation>,
    shape: Option<ShapeSpec>,
    menu_padding: Option<UiRect>,
    popup_position: Option<Md3PopupMenuPosition>,
    initial_value_index: Option<usize>,
    initial_value_id: Option<String>,
    padding_dp: f32,
    icon_color: Option<Color>,
}

/// Default trigger padding in logical pixels (Flutter
/// `PopupMenuButton.padding = EdgeInsets.all(8.0)`, `popup_menu.dart:1339`).
pub const POPUP_MENU_BUTTON_PADDING_DP: f32 = 8.0;

/// Wires the popup button's toggle behaviour onto its trigger entity.
///
/// The observer reads the menu state at activation time: an open menu
/// closes with a `Programmatic` dismissal plus `Md3MenuCancelled`
/// (Flutter routes a toggle-close through the same null-result path as
/// any other cancel), a closed menu opens unless it has no entries.
fn attach_popup_toggle(
    commands: &mut Commands,
    button: Entity,
    menu: Entity,
    disabled: bool,
    has_items: bool,
) {
    if disabled {
        return;
    }
    // Flutter hides the trigger tooltip as soon as the button is
    // pressed (`_handleTapToDismiss`, `raw_tooltip.dart:672-746`): a
    // pointer-down on the button dismisses a visible tooltip for the
    // rest of this hover, instead of leaving it painted over the
    // opening panel.
    commands.entity(button).observe(
        move |_event: On<PointerPress>, mut tooltips: Query<&mut Md3TooltipState>| {
            if let Ok(mut tooltip) = tooltips.get_mut(button) {
                // Hard hide, not the exit fade: Flutter's tap-to-dismiss
                // clears the overlay at once (the soft exit would still
                // paint it over the opening panel for ~175 ms).
                tooltip.hide();
                tooltip.hover_dismissed = true;
            }
        },
    );
    commands.entity(button).observe(
        move |_event: On<Activate>,
              mut menus: Query<&mut Md3MenuState>,
              mut tooltips: Query<&mut Md3TooltipState>,
              mut commands: Commands| {
            let Ok(mut state) = menus.get_mut(menu) else {
                return;
            };
            if state.is_open() {
                state.close();
                commands.trigger(Md3Dismissed {
                    entity: menu,
                    reason: DismissReason::Programmatic,
                });
                commands.trigger(Md3MenuCancelled { entity: menu });
            } else if has_items {
                state.open();
                if let Ok(mut tooltip) = tooltips.get_mut(button) {
                    tooltip.end_hover();
                    tooltip.hover_dismissed = true;
                }
            }
        },
    );
}

impl Md3PopupMenuButton {
    /// Creates a popup-menu button with no entries and the default
    /// `more_vert` icon (Flutter's default `PopupMenuButton.icon`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            icon: Md3IconId::MoreVert,
            items: Vec::new(),
            tooltip: None,
            offset: Vec2::ZERO,
            disabled: false,
            elevation: None,
            shape: None,
            menu_padding: None,
            popup_position: None,
            initial_value_index: None,
            initial_value_id: None,
            padding_dp: POPUP_MENU_BUTTON_PADDING_DP,
            icon_color: None,
        }
    }

    /// Sets the trigger icon.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.icon = icon;
        self
    }

    /// Sets the menu entries.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Appends one menu entry.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Sets the button tooltip (Flutter `PopupMenuButton.tooltip`).
    ///
    /// Unset, the trigger carries Flutter's default
    /// `MaterialLocalizations.showMenuTooltip` ("Show menu",
    /// `popup_menu.dart:1791,1821`), which paints on hover like any
    /// other action tooltip.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Sets the menu offset from the button (Flutter
    /// `PopupMenuButton.offset`, applied below the button by default).
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// Marks the composite disabled (button inert, menu stays closed).
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the panel elevation level (Flutter
    /// `PopupMenuButton.elevation`, `popup_menu.dart:965`), painted
    /// through the panel's `ThemeElevation` (M3 default: Level2, 3 dp).
    #[must_use]
    pub const fn elevation(mut self, level: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(level));
        self
    }

    /// Sets the panel elevation from a free dp value (Flutter
    /// `PopupMenuButton.elevation` double), bound continuously through
    /// [`ThemeElevation::at_dp`] — no quantisation to the nearest M3 rung
    /// (WP-26-1/F30).
    ///
    /// Non-finite input keeps the M3 menu default (Level2, 3 dp).
    #[must_use]
    pub const fn elevation_dp(mut self, dp: f32) -> Self {
        self.elevation = Some(if dp.is_finite() {
            ThemeElevation::at_dp(dp)
        } else {
            ThemeElevation::new(super::menu_state::menu_elevation_level_for_dp(dp))
        });
        self
    }

    /// Sets the panel shape (Flutter `PopupMenuButton.shape`,
    /// `popup_menu.dart:969`).
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Sets the padding inside the popup panel (Flutter
    /// `PopupMenuButton.menuPadding`, `popup_menu.dart:970`).
    #[must_use]
    pub const fn menu_padding(mut self, padding: UiRect) -> Self {
        self.menu_padding = Some(padding);
        self
    }

    /// Sets whether the panel opens over or under the button (Flutter
    /// `PopupMenuButton.position`, `popup_menu.dart:1656-1667`); the
    /// default is [`Md3PopupMenuPosition::Over`].
    #[must_use]
    pub const fn position(mut self, position: Md3PopupMenuPosition) -> Self {
        self.popup_position = Some(position);
        self
    }

    /// Sets the entry highlighted and scrolled into view on open by
    /// index (Flutter `PopupMenuButton.initialValue`,
    /// `popup_menu.dart:964`).
    #[must_use]
    pub const fn initial_value_index(mut self, index: usize) -> Self {
        // Index wins over an id set earlier (id resolution is the
        // fallback in `spawn_menu`); clearing the `String` here would
        // need a destructor, which const fn forbids.
        self.initial_value_index = Some(index);
        self
    }

    /// Sets the entry highlighted on open by item id.
    ///
    /// Mirrors Flutter's value match (`represents(initialValue)` picks the
    /// first matching entry, `popup_menu.dart:1018-1023`).
    #[must_use]
    pub fn initial_value(mut self, id: impl Into<String>) -> Self {
        self.initial_value_id = Some(id.into());
        self.initial_value_index = None;
        self
    }

    /// Sets the uniform trigger padding in logical pixels (Flutter
    /// `PopupMenuButton.padding`, default `EdgeInsets.all(8.0)`).
    ///
    /// Applied per side to the icon trigger. The custom-child trigger keeps
    /// its button-tier padding.
    #[must_use]
    pub const fn padding_dp(mut self, padding_dp: f32) -> Self {
        self.padding_dp = padding_dp;
        self
    }

    /// Sets the trigger icon colour (Flutter
    /// `PopupMenuButton.iconColor`, `popup_menu.dart:1406`).
    #[must_use]
    pub const fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Builds the popup-kind menu surface for `button` from the
    /// builder's panel options (shared by both spawn paths).
    fn spawn_menu(&self, commands: &mut Commands, button: Entity, theme: &Md3Theme) -> Entity {
        let mut builder = super::menu::Md3Menu::new()
            .items(self.items.clone())
            .dropdown(button)
            // `dropdown()` selects the Dropdown kind; the popup button's
            // surface is a PopupMenu, so set the kind afterwards.
            .kind(Md3MenuKind::PopupMenu)
            .offset(self.offset);
        if let Some(binding) = self.elevation {
            builder = builder.elevation_binding(binding);
        }
        if let Some(shape) = self.shape {
            builder = builder.shape(shape);
        }
        if let Some(padding) = self.menu_padding {
            builder = builder.menu_padding(padding);
        }
        if let Some(position) = self.popup_position {
            builder = builder.popup_position(position);
        }
        let initial_index = self.initial_value_index.or_else(|| {
            self.initial_value_id
                .as_ref()
                .and_then(|id| self.items.iter().position(|item| &item.id == id))
        });
        if let Some(index) = initial_index {
            builder = builder.initial_value_index(index);
        }
        builder.spawn(commands, button, theme)
    }

    /// Spawns the button + popup menu under `parent`.
    ///
    /// Returns `(button_entity, menu_entity)`.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
    ) -> (Entity, Entity) {
        let has_items = !self.items.is_empty();
        let disabled = self.disabled;
        let mut button_builder = Md3IconButton::new(self.icon.clone())
            .disabled(disabled)
            .padding_dp(self.padding_dp);
        let tooltip = self
            .tooltip
            .clone()
            .unwrap_or_else(|| "Show menu".to_owned());
        button_builder = button_builder.tooltip(tooltip);
        // Flutter's `PopupMenuButton` paints its icon in the ambient
        // `IconTheme` colour, not the icon button's variant foreground
        // (`popup_menu.dart:1776-1788`: `widget.iconColor ??
        // popupMenuTheme.iconColor ?? iconTheme.color`): the more_vert
        // dots measure (34,33,34) against the variant's (73,69,78). The
        // glyph keeps the kit's opaque `onSurface` approximation of that
        // ambient colour; an explicit builder colour still wins for the
        // glyph (and, through the icon button's colour fallback, for
        // the state-layer wash).
        let scheme = theme.color_scheme();
        let color = self.icon_color.unwrap_or(scheme.on_surface);
        button_builder = button_builder.color(color);
        if self.icon_color.is_none() {
            // That ambient colour is `IconThemeData`'s default
            // (`kDefaultIconDarkColor` 0xDD000000 in light,
            // `kDefaultIconLightColor` 0xFFFFFFFF in dark,
            // `material/constants.dart:63-69`;
            // `material/theme_data.dart:526-528`): `IconButton` routes it
            // through `styleFrom(foregroundColor:)`, whose overlay
            // fallback washes hover/pressed/focus in its RGB
            // (`icon_button.dart:674-685`) -- black at 8 % over the light
            // surface measures (233,228,235), not the variant's
            // `onSurfaceVariant` wash (239,233,241) a plain icon button
            // paints (issue #367). Only the tint RGB reaches the state
            // layers (their alphas stay the M3 tokens), so the style
            // overlay carries the ambient RGB; the glyph above keeps its
            // opaque approximation because Bevy blends the semi-
            // transparent original in linear space.
            let ambient = if scheme.is_dark {
                Color::WHITE
            } else {
                Color::BLACK
            };
            button_builder = button_builder.style(
                Md3ButtonStyle::empty()
                    .overlay_color(ambient)
                    .hover_overlay_color(ambient)
                    .focused_overlay_color(ambient)
                    .pressed_overlay_color(ambient),
            );
        }
        let button = button_builder.spawn(commands, parent, theme);
        let menu = self.spawn_menu(commands, button, theme);
        attach_popup_toggle(commands, button, menu, disabled, has_items);
        (button, menu)
    }

    /// Spawns the composite with a custom trigger child under `parent`.
    ///
    /// The ECS equivalent of Flutter's `PopupMenuButton.child`
    /// (`popup_menu.dart:1330`): the closure builds the trigger content
    /// (typically a label/icon row with its own `Node` sizing) inside a
    /// text-variant button, replacing the icon.
    ///
    /// Toggle behaviour, panel options, and events are identical to
    /// [`Self::spawn`].
    ///
    /// Returns `(button_entity, menu_entity)`.
    #[must_use]
    pub fn spawn_with_child<F>(
        self,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
        build_child: F,
    ) -> (Entity, Entity)
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        let has_items = !self.items.is_empty();
        let disabled = self.disabled;
        let child = commands.spawn((Node::default(), ChildOf(parent))).id();
        commands.entity(child).with_children(build_child);
        let mut button_builder = Md3CommonButton::new("")
            .variant(Md3ButtonVariant::Text)
            .disabled(disabled)
            .child(child);
        let tooltip = self
            .tooltip
            .clone()
            .unwrap_or_else(|| "Show menu".to_owned());
        button_builder = button_builder.tooltip(tooltip);
        let button = button_builder.spawn(commands, parent, theme);
        let menu = self.spawn_menu(commands, button, theme);
        attach_popup_toggle(commands, button, menu, disabled, has_items);
        (button, menu)
    }
}

impl Default for Md3PopupMenuButton {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns a popup-menu button with the default configuration and one entry.
#[must_use]
pub fn md_popup_menu_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    item: Md3MenuItem,
) -> (Entity, Entity) {
    Md3PopupMenuButton::new()
        .item(item)
        .spawn(commands, parent, theme)
}

/// Closes the parent menu when a submenu panel dismisses.
///
/// Selection or outside dismissal inside a submenu closes the whole menu
/// chain in Flutter (`MenuAnchor` routes pop together); the panel's own
/// `Md3Dismissed` covers the panel entity, this helper mirrors it on the
/// parent so hosts see one dismissal per surface.
///
/// No-op for top-level menus (no [`Md3SubmenuPanel`] marker).
pub(super) fn dismiss_parent_menu(
    menu_entity: Entity,
    reason: DismissReason,
    panels: &Query<(Entity, &Md3SubmenuPanel)>,
    menus: &mut Query<&mut Md3MenuState>,
    commands: &mut Commands,
) {
    let Ok((_, panel)) = panels.get(menu_entity) else {
        return;
    };
    let parent = panel.parent_menu;
    if let Ok(mut parent_state) = menus.get_mut(parent)
        && parent_state.is_open()
    {
        parent_state.close();
        commands.trigger(Md3Dismissed {
            entity: parent,
            reason,
        });
        if reason != DismissReason::Action {
            commands.trigger(Md3MenuCancelled { entity: parent });
        }
    }
}
