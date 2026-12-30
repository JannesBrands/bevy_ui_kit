//! Focus ring, keyboard activation, and focus traversal.

use super::meta::{FOCUS_RING_OFFSET_DP, FOCUS_RING_WIDTH_DP};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Focused;
use crate::effects::ripple::Md3RipplePaintTarget;
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};
use bevy::camera::visibility::InheritedVisibility;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
use bevy::input_focus::tab_navigation::{NavAction, TabIndex, TabNavigation, TabNavigationError};
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::math::{CompassOctant, Vec2};
use bevy::picking::events::PointerPress;
use bevy::ui::{Outline, Val};
use bevy::ui_widgets::{Activate, Button as UiWidgetButton, Checkbox as UiCheckbox};
use bevy::window::PrimaryWindow;
use bevy_ui_foundation::numeric::non_negative_or;
use bevy_ui_foundation::{
    FocusKeyFrameState, FocusSurfaceState, NativeTabNavigationActive, TabGroupGatherable,
};

/// Keys inspected by [`handle_md3_keyboard_traversal_system`], in a stable
/// order so multiple simultaneous presses resolve deterministically.
pub const TRAVERSAL_KEYS: [KeyCode; 8] = [
    KeyCode::Tab,
    KeyCode::ArrowDown,
    KeyCode::ArrowUp,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::Enter,
    KeyCode::Space,
    KeyCode::Escape,
];

/// Visual focus-ring state for a focusable MD3 control.
///
/// Backends paint a ring of [`Self::width_dp`] offset from the control
/// outline by [`Self::offset_dp`]. The component deliberately stores only
/// geometry: the colour comes from the theme's `Secondary`/`Primary` role.
///
/// Like Flutter's `FocusHighlightMode.traditional`, the ring is reserved for
/// keyboard navigation. Pointer focus never paints it; see
/// [`Md3FocusRingPolicy`] and [`sync_focus_ring_system`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3FocusRing {
    /// Whether the ring is painted this frame.
    pub visible: bool,
    /// Ring stroke width in logical pixels.
    pub width_dp: f32,
    /// Gap between the control outline and the ring in logical pixels.
    pub offset_dp: f32,
}

impl Md3FocusRing {
    /// Creates a hidden focus ring with the Material stroke width.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            visible: false,
            width_dp: FOCUS_RING_WIDTH_DP,
            offset_dp: FOCUS_RING_OFFSET_DP,
        }
    }

    /// Returns a copy of the ring with a different stroke width.
    #[must_use]
    pub const fn with_width(mut self, width_dp: f32) -> Self {
        self.width_dp = width_dp;
        self
    }

    /// Returns a copy of the ring with a different outline gap.
    #[must_use]
    pub const fn with_offset(mut self, offset_dp: f32) -> Self {
        self.offset_dp = offset_dp;
        self
    }

    /// Returns `true` while the ring should be painted.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the outer ring rectangle for a control of `size_dp`.
    #[must_use]
    pub fn ring_rect_size(&self, size_dp: Vec2) -> Vec2 {
        let outset = 2.0 * (self.width_dp.max(0.0) + self.offset_dp.max(0.0));
        size_dp + Vec2::splat(outset)
    }
}

impl Default for Md3FocusRing {
    fn default() -> Self {
        Self::new()
    }
}

/// Tracks whether focus was last acquired through a pointer.
///
/// Flutter's `FocusHighlightMode.traditional` paints the focus indicator only for keyboard
/// navigation. Clicking or touching a control still focuses it, but must never draw the ring.
///
/// The plugin sets [`Self::pointer_focus`] from a [`PointerPress`] observer and clears it
/// again on any key press (see [`handle_md3_keyboard_traversal_system`]). That matches
/// Flutter switching the highlight mode back to traditional keyboard input.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3FocusRingPolicy {
    /// `true` after a pointer press until a key press clears it.
    pub pointer_focus: bool,
}

/// Whether the focus highlight currently paints: `false` while
/// [`Md3FocusRingPolicy::pointer_focus`] suppresses it (focus last
/// acquired by a pointer press, until a key press clears the policy).
///
/// The single gate every paint site that reads the raw
/// `Md3InteractionState.focused` flag must apply through
/// [`highlighted_focus`]. Flutter's counterpart is
/// `FocusableActionDetector.onShowFocusHighlight`
/// (`widgets/actions.dart`): the toggleables never request focus on
/// tap (`widgets/toggleable.dart`), and touch/stylus pointer events
/// additionally switch `FocusManager` to touch highlight mode
/// (`widgets/focus_manager.dart` `_HighlightModeManager`; mouse,
/// trackpad and unknown kinds stay traditional). The kit focuses on
/// click — mouse or touch — and suppresses the highlight through
/// this policy instead, so a keyboard-focused toggle loses its disc
/// on any pointer press here where Flutter keeps it after a mouse
/// press (known difference, out of scope for the touch fix).
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported crate-wide through the private a11y module, like the tab-stop helpers"
)]
pub(crate) fn focus_highlight_shown(policy: Option<&Md3FocusRingPolicy>) -> bool {
    !policy.is_some_and(|policy| policy.pointer_focus)
}

/// `focused` as paint may read it: raw focus AND the highlight
/// currently shown (see [`focus_highlight_shown`]).
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported crate-wide through the private a11y module, like the tab-stop helpers"
)]
pub(crate) fn highlighted_focus(focused: bool, policy: Option<&Md3FocusRingPolicy>) -> bool {
    focused && focus_highlight_shown(policy)
}

/// Observer: a pointer press hides the keyboard focus indicator.
///
/// The observer is global because clicking anywhere leaves Flutter's
/// traditional highlight mode, including clicks on decorative surfaces that
/// never receive focus themselves.
pub(super) fn on_md3_pointer_press_clears_focus_ring(
    _press: On<PointerPress>,
    mut policy: ResMut<Md3FocusRingPolicy>,
    mut focus_visible: Option<ResMut<InputFocusVisible>>,
) {
    policy.pointer_focus = true;
    if let Some(focus_visible) = focus_visible.as_deref_mut()
        && focus_visible.0
    {
        focus_visible.0 = false;
    }
}

/// Clears the pointer-focus suppression after a key press.
///
/// Also restores [`InputFocusVisible`], Bevy's native focus-indicator flag, so
/// non-MD3 widgets in the same app switch back to keyboard highlight mode
/// together with the Material ring.
pub(super) const fn clear_pointer_focus(
    policy: Option<&mut Md3FocusRingPolicy>,
    focus_visible: Option<&mut InputFocusVisible>,
) {
    if let Some(policy) = policy
        && policy.pointer_focus
    {
        policy.pointer_focus = false;
    }
    if let Some(focus_visible) = focus_visible
        && !focus_visible.0
    {
        focus_visible.0 = true;
    }
}

/// Mirrors keyboard focus from [`InputFocus`] into [`Md3InteractionState`].
///
/// Only entities that opt in with an [`Md3FocusRing`] are touched, so pointer
/// hover and press state owned by other systems stays intact. The system does
/// nothing when [`InputFocus`] is unavailable.
pub fn sync_focus_interaction_state_system(
    focus: Option<Res<InputFocus>>,
    mut states: Query<(Entity, &mut Md3InteractionState), With<Md3FocusRing>>,
) {
    let Some(focus) = focus else {
        return;
    };
    let focused_entity = focus.get();
    for (entity, mut state) in &mut states {
        let focused = focused_entity == Some(entity);
        if state.focused != focused {
            state.focused = focused;
        }
    }
}

/// Shows the focus ring for the currently focused, enabled control.
///
/// Focus is taken from [`InputFocus`], the [`Md3Focused`] marker, or
/// [`Md3InteractionState::focused`]. Disabled controls never show a ring,
/// matching Material Design 3.
///
/// [`Md3FocusRingPolicy::pointer_focus`] suppresses the ring for focus acquired by a mouse or
/// touch press. Flutter only paints the indicator for keyboard navigation
/// (`FocusHighlightMode.traditional`), so a click that focuses a button must not draw the
/// Material outline.
///
/// The next `Tab` or arrow traversal clears the suppression again.
pub fn sync_focus_ring_system(
    focus: Option<Res<InputFocus>>,
    policy: Option<Res<Md3FocusRingPolicy>>,
    mut rings: Query<(
        Entity,
        &mut Md3FocusRing,
        Option<&Md3InteractionState>,
        Has<Md3Focused>,
    )>,
) {
    let pointer_focus = policy.as_deref().is_some_and(|policy| policy.pointer_focus);
    let focused_entity = focus.as_deref().and_then(InputFocus::get);
    for (entity, mut ring, interaction, focused_marker) in &mut rings {
        let focused = focused_marker
            || focused_entity == Some(entity)
            || interaction.is_some_and(|state| state.focused);
        let disabled = interaction.is_some_and(|state| state.disabled);
        let visible = focused && !disabled && !pointer_focus;
        if ring.visible != visible {
            ring.visible = visible;
        }
    }
}

/// Whether Bevy's focused-input dispatch already emits widget activation for keyboard presses.
///
/// That means `Activate` for `Button` and `ValueChange<bool>` for `Checkbox`. `Md3CorePlugin`
/// (and its `finish` pass) sets this from whether `InputDispatchPlugin` ended up registered.
///
/// In full apps the native widgets own activation and
/// [`handle_md3_keyboard_traversal_system`] must emit only [`Md3KeyboardActivated`] for them:
/// emitting `Activate` too double-toggles every MD3 button/checkbox observer.
///
/// In headless apps without dispatch the traversal system remains the sole activation source.
/// An absent resource (system used standalone) also means "not owned", preserving the
/// standalone behaviour.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3NativeKeyboardActivation(pub bool);

/// Bundles the native-ownership probes and the shared frame state into one system parameter.
///
/// This keeps [`handle_md3_keyboard_traversal_system`] within Bevy's 16-parameter limit
/// (WP-22-5/F-03). It holds the dispatch-activation mirror, the foundation tab probe, and the
/// foundation `FocusKeyFrameState` consulted before re-handling any key.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Md3NativeKeyboardProbes<'w> {
    /// Whether native dispatch owns widget activation.
    native_activation: Option<Res<'w, Md3NativeKeyboardActivation>>,
    /// Whether the native tab engine is registered.
    native_tab_navigation: Option<Res<'w, NativeTabNavigationActive>>,
    /// Shared foundation handled/consumed key records this frame.
    /// `ResMut` since WP-22-9/F-08: a handled (or host-blocked) arrow
    /// press is recorded here so the foundation directional pass
    /// registered after this system stands down for it.
    frame: Option<ResMut<'w, FocusKeyFrameState>>,
}

/// Paints [`Md3FocusRing`] as a Bevy `bevy_ui` [`Outline`].
///
/// Controls with a separate painted surface ([`Md3RipplePaintTarget`]) get
/// the outline there, so it follows the visible shape and not the larger
/// touch target.
///
/// A visible ring writes its own [`Md3FocusRing::width_dp`]/[`Md3FocusRing::offset_dp`]
/// geometry with the theme's secondary colour. Geometry is sanitised: non-finite values fall
/// back to the Material tokens, and negatives clamp to zero.
///
/// An invisible ring collapses the outline to zero width/offset and [`Color::NONE`] instead of
/// removing the component, because repeated insertion and removal would move the entity between
/// archetypes every frame.
///
/// Both branches compare the full [`Outline`] before writing, including colour, so a stale
/// non-zero outline from any earlier state is cleared and idle frames stay change-detection
/// free.
///
/// The system tolerates entities without a [`Md3FocusRing`] and entities that never received an
/// [`Outline`]: the latter get one inserted on the first visible frame.
pub fn sync_focus_ring_visual_system(
    theme: Res<Md3Theme>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut commands: Commands,
    rings: Query<(Entity, &Md3FocusRing, Option<&Md3RipplePaintTarget>)>,
    mut outlines: Query<&mut Outline>,
) {
    let mut ring_color = None;
    for (entity, ring, paint_target) in &rings {
        let surface = paint_target.map_or(entity, |target| target.0);
        let outline = outlines.get_mut(surface).ok();
        if ring.is_visible() {
            let color = *ring_color.get_or_insert_with(|| {
                resolve_scheme(&theme, scheme_cache.as_deref_mut()).secondary
            });
            let desired = Outline::new(
                Val::Px(non_negative_or(ring.width_dp, FOCUS_RING_WIDTH_DP)),
                Val::Px(non_negative_or(ring.offset_dp, FOCUS_RING_OFFSET_DP)),
                color,
            );
            if let Some(mut outline) = outline {
                if *outline != desired {
                    *outline = desired;
                }
            } else if let Ok(mut surface) = commands.get_entity(surface) {
                surface.try_insert(desired);
            }
        } else if let Some(mut outline) = outline {
            let desired = Outline::new(Val::Px(0.0), Val::Px(0.0), Color::NONE);
            if *outline != desired {
                *outline = desired;
            }
        }
    }
}

/// One discrete keyboard action resolved from a traversal key.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3KeyboardAction {
    /// Move to the next widget in sequential order (`Tab`).
    FocusNext,
    /// Move to the previous widget in sequential order (`Shift+Tab`).
    FocusPrevious,
    /// Move to the next widget inside the current group (arrow key).
    MoveNext,
    /// Move to the previous widget inside the current group (arrow key).
    MovePrevious,
    /// Activate the focused widget (`Enter` or `Space`).
    Activate,
    /// Dismiss the focused overlay (`Escape`).
    Dismiss,
    /// The key does not participate in traversal.
    #[default]
    None,
}

/// Resolves a key press into an [`Md3KeyboardAction`].
///
/// Horizontal arrows follow the reading direction: in right-to-left layouts
/// `ArrowRight` moves backwards and `ArrowLeft` moves forwards, which keeps
/// group navigation spatially consistent with the mirrored layout.
#[must_use]
pub const fn resolve_keyboard_action(key: KeyCode, shift: bool, rtl: bool) -> Md3KeyboardAction {
    match (key, shift, rtl) {
        (KeyCode::Tab, true, _) => Md3KeyboardAction::FocusPrevious,
        (KeyCode::Tab, false, _) => Md3KeyboardAction::FocusNext,
        (KeyCode::ArrowDown, _, _)
        | (KeyCode::ArrowRight, _, false)
        | (KeyCode::ArrowLeft, _, true) => Md3KeyboardAction::MoveNext,
        (KeyCode::ArrowUp, _, _)
        | (KeyCode::ArrowRight, _, true)
        | (KeyCode::ArrowLeft, _, false) => Md3KeyboardAction::MovePrevious,
        (KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space, _, _) => {
            Md3KeyboardAction::Activate
        }
        (KeyCode::Escape, _, _) => Md3KeyboardAction::Dismiss,
        _ => Md3KeyboardAction::None,
    }
}

/// Emitted on the focused widget when `Enter` or `Space` activates it.
///
/// The traversal system always emits this semantic event. It also emits the
/// native [`bevy::ui_widgets::Activate`] contract only when native dispatch
/// does not already own activation for that widget.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3KeyboardActivated {
    /// The focused widget that was activated.
    pub entity: Entity,
}

/// Emitted on the focused widget when `Escape` dismisses its overlay.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3KeyboardDismissed {
    /// The focused overlay or control that was dismissed.
    pub entity: Entity,
}

/// Explicit sequential focus order: a host override over Bevy's tab hierarchy.
///
/// When [`Self::order`] is non-empty it is authoritative for `Tab` / `Shift+Tab`, and
/// [`handle_md3_keyboard_traversal_system`] steps it first (WP-28-2: Flutter's
/// `FocusTraversalOrder` precedence over reading order, and the host/test contract).
///
/// Only with an empty order does the Bevy `TabGroup`/`TabIndex` hierarchy decide, resolved
/// through Bevy's `TabNavigation` system parameter (and, in windowed apps, through
/// `TabNavigationPlugin`'s window observer).
///
/// The system's own native `TabIndex`-stop tier remains the last fallback when no group gathers
/// a stop for the current focus. The explicit tier leads because it is the only deterministic
/// one for a current focus that is not itself a stop (a text field's native value child).
///
/// Upstream navigation then returns the first gathered stop, whose group wins by query
/// iteration order across equal-order groups. By contrast, `step()` here is a pure query over
/// the registered list: it receives no `World` or queries, so it cannot read `TabIndex`
/// components, and needs none. Hosts that want hierarchy order simply leave the list empty.
///
/// Widgets that manage focus themselves can disable [`Self::group_navigation`] to keep arrow
/// keys out of the traversal. The flag is still honoured by the keyboard system before it
/// consults Bevy's directional navigation map or this list.
///
/// Since WP-22-9/F-08 the map also carries the foundation feed's generated geometric edges for
/// `AutoDirectionalNavigation`-marked roots (manual edges such as the segmented/toggle neighbour
/// edges still win), so the sequential `step` above is only the explicit-host-order tier for
/// roots with neither a map edge nor fed geometry.
///
/// A handled or opted-out arrow is recorded in the shared foundation frame state so the
/// foundation directional pass after this system never re-steps it.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Md3FocusTraversal {
    /// Focusable entities in sequential (`Tab`) order.
    pub order: Vec<Entity>,
    /// Whether arrow keys move focus with the same order as `Tab`.
    pub group_navigation: bool,
}

impl Default for Md3FocusTraversal {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3FocusTraversal {
    /// Creates an empty traversal with group navigation enabled.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            order: Vec::new(),
            group_navigation: true,
        }
    }

    /// Creates a traversal from an explicit entity order.
    #[must_use]
    pub const fn with_order(order: Vec<Entity>) -> Self {
        Self {
            order,
            group_navigation: true,
        }
    }

    /// Returns the number of focusable entities.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.order.len()
    }

    /// Returns `true` when no entity can receive focus.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// Returns the position of `entity` in the traversal order.
    #[must_use]
    pub fn position(&self, entity: Entity) -> Option<usize> {
        self.order.iter().position(|candidate| *candidate == entity)
    }

    /// Resolves the next or previous entity, wrapping at both ends.
    ///
    /// Without a current entity the first entry is chosen when moving forward
    /// and the last entry when moving backward. An entity that is no longer in
    /// the order is treated the same way, which keeps focus stable after a
    /// widget is respawned.
    #[must_use]
    pub fn step(&self, current: Option<Entity>, forward: bool) -> Option<Entity> {
        let count = self.order.len();
        if count == 0 {
            return None;
        }
        let index = current
            .and_then(|entity| self.position(entity))
            .map_or_else(
                || if forward { 0 } else { count - 1 },
                |index| {
                    if forward {
                        (index + 1) % count
                    } else {
                        (index + count - 1) % count
                    }
                },
            );
        self.order.get(index).copied()
    }

    /// Returns whether arrow keys traverse the group.
    #[must_use]
    pub const fn is_group_navigation_enabled(&self) -> bool {
        self.group_navigation
    }

    /// Enables or disables arrow-key traversal.
    pub const fn set_group_navigation(&mut self, enabled: bool) {
        self.group_navigation = enabled;
    }
}

/// Maps an arrow key to a physical [`CompassOctant`]: `ArrowRight`
/// is east on screen in both reading directions. Flutter's
/// directional traversal sorts rectangles physically
/// (`focus_traversal.dart` `_sortAndFilterHorizontally`, "doesn't
/// need to take into account directionality"); reading order only
/// applies to sequential `Tab`. Mirroring here double-negated
/// whenever the layout itself was mirrored, and disagreed with the
/// foundation's physical pass on the same strip (#368). The
/// explicit-order fallback in `resolve_keyboard_action` keeps its
/// RTL mirroring: a host order list is logical, so stepping
/// backwards in it is the physical-east move on a mirrored row.
const fn arrow_octant(key: KeyCode) -> Option<CompassOctant> {
    match key {
        KeyCode::ArrowDown => Some(CompassOctant::South),
        KeyCode::ArrowUp => Some(CompassOctant::North),
        KeyCode::ArrowRight => Some(CompassOctant::East),
        KeyCode::ArrowLeft => Some(CompassOctant::West),
        _ => None,
    }
}

/// Ordered `(TabIndex, Entity ordinal, entity)` stops for the no-group `Tab` fallback tier.
///
/// Only visible sequential stops are returned (`TabIndex >= 0`, `InheritedVisibility` unset or
/// visible, matching upstream's gather rules), sorted exactly like the text-input
/// `next`/`previous` stepper so both tiers agree on the order (WP-22-1/F-01).
///
/// The query's `Without<FocusSurfaceState>` filter (at the call site) keeps foundation-bound
/// surfaces out: the foundation polling traversal owns those while no group gathers.
fn sequential_tab_stops(
    tabs: &Query<(Entity, &TabIndex, Option<&InheritedVisibility>), Without<FocusSurfaceState>>,
) -> Vec<(i32, u32, Entity)> {
    let mut stops: Vec<(i32, u32, Entity)> = tabs
        .iter()
        .filter(|(_, tab_index, visibility)| {
            tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
        })
        .map(|(entity, tab_index, _)| (tab_index.0, entity.index().index(), entity))
        .collect();
    stops.sort_by_key(|(index, ordinal, _)| (*index, *ordinal));
    stops
}

/// Thin keyboard layer on top of Bevy focus navigation.
///
/// A non-empty explicit [`Md3FocusTraversal`] order steps `Tab` / `Shift+Tab` first (WP-28-2:
/// authoritative host order, and the only deterministic tier for a current focus that is not
/// itself a stop; see the resource docs). With an empty order, `Tab` delegates to Bevy's
/// `TabNavigation` (`TabGroup`/`TabIndex` hierarchy order).
///
/// Arrow keys delegate to Bevy's `DirectionalNavigationMap` by
/// physical direction (east is screen-right in both reading
/// directions, like Flutter's rect-based directional traversal).
/// The map carries manual edges plus the foundation feed's generated
/// geometric edges for marked roots (WP-22-9/F-08).
///
/// When the Bevy hierarchy cannot navigate (no `TabGroup` gathers a stop, or no directional edge
/// and none blocked) and the explicit list is empty, `Tab` falls back to the native sequential
/// `TabIndex` stops in `(TabIndex, spawn ordinal)` order.
///
/// The step goes through the foundation's shared [`bevy_ui_foundation::step_tab_focus`], the
/// same tier the text-input `next`/`previous` actions use, which also covers headless hosts
/// without a window. That fallback covers the default-app shape, where the root group on the
/// primary window gathers nothing because Bevy UI roots are parentless (WP-22-1/F-01).
///
/// Since WP-25-3/F-38 the foundation materializes the root group on parentless root containers,
/// so that shape gathers natively and only stops outside every `Node` root reach this tier.
///
/// Only when the native tab engine's window observer will actually fire does this system stand
/// down for `Tab`:
///
/// * the probe ([`NativeTabNavigationActive`]: tab navigation *and* focused-input dispatch
///   registered, mirrored again by [`Md3NativeKeyboardActivation`]) is on,
/// * a primary window is present for the observer to attach to, and
/// * the engine gathers from the current focus ([`TabGroupGatherable::is_gatherable_for`],
///   WP-22-1 + WP-25-3/FOK-18).
///
/// In that case dispatch has already handled `Tab` this frame, so stepping again would move
/// focus twice per press (WP-6: the gate is that conjunction, not the window alone; a window
/// without dispatch would otherwise leave `Tab` dead).
///
/// Probe plus window alone left default-app `Tab` dead: upstream errors `NoTabGroups` and this
/// system stood down. A grouped stop elsewhere likewise no longer silences the fallback for an
/// ungrouped focus. The system still handles activation, dismissal, and highlight-mode
/// restoration.
///
/// `Enter`/`Space` always emit [`Md3KeyboardActivated`], plus Bevy's `Activate` only when the
/// focused entity is not a native `Button`/`Checkbox` widget (or native dispatch is absent; see
/// [`Md3NativeKeyboardActivation`]).
///
/// In full apps Bevy's own widget observers already turn the dispatched `Enter`/`Space` into
/// `Activate` (buttons) or `ValueChange<bool>` (checkboxes), and emitting `Activate` here too
/// would toggle every MD3 button and checkbox twice. `Escape` emits [`Md3KeyboardDismissed`]:
/// behaviours Bevy navigation does not provide.
///
/// WP-22-5/F-03: keys the foundation frame state records as handled/skipped or
/// shortcut-consumed this frame are skipped entirely (no activation/dismissal/step
/// re-handling). That is the same shared state the foundation dispatch chain writes, instead of
/// a per-widget guard.
///
/// The system tolerates missing [`ButtonInput`], [`InputFocus`], directional map, or traversal
/// resources so headless apps and tests never panic. Events are triggered on the focused entity,
/// which lets observers sit directly on widgets.
///
/// Any key press also clears [`Md3FocusRingPolicy::pointer_focus`] and restores
/// [`InputFocusVisible`], so the focus ring appears again as soon as the user navigates by
/// keyboard. This matches Flutter's switch back to `FocusHighlightMode.traditional`
/// (`FocusManager` switches mode on key events rather than only on successful focus moves).
#[allow(
    clippy::too_many_arguments,
    reason = "Bevy system parameters are injected, not called; each is an independent optional resource/query the headless-tolerant traversal needs"
)]
#[allow(
    private_interfaces,
    reason = "the bundled probes type is a module-private detail of this registered system"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive traversal pass: probe gates, tab/directional delegation, activation, dismissal, frame-state skip"
)]
pub fn handle_md3_keyboard_traversal_system(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    theme: Res<Md3Theme>,
    traversal: Option<Res<Md3FocusTraversal>>,
    focus: Option<ResMut<InputFocus>>,
    mut policy: Option<ResMut<Md3FocusRingPolicy>>,
    mut focus_visible: Option<ResMut<InputFocusVisible>>,
    directional_map: Option<Res<DirectionalNavigationMap>>,
    // WP-22-5/F-03: bundled probes (see `Md3NativeKeyboardProbes`).
    // On the dispatch path the frame marks are fresh from
    // `PreUpdate` dispatch; on the polling path the registration
    // edge below orders this system after the foundation
    // handler/shortcut passes. Absent (standalone Md3 without the
    // foundation plugin) nothing is suppressed — the pre-WP-22-5
    // behaviour.
    mut probes: Md3NativeKeyboardProbes<'_>,
    gatherable: TabGroupGatherable,
    native_buttons: Query<(), With<UiWidgetButton>>,
    native_checkboxes: Query<(), With<UiCheckbox>>,
    // Fallback-tier stops (WP-22-1/F-01): native sequential `TabIndex`
    // stops. Foundation-bound surfaces are excluded — the foundation
    // polling traversal owns those while no group gathers, so stepping
    // them here too would double-step a mixed host.
    tabs: Query<(Entity, &TabIndex, Option<&InheritedVisibility>), Without<FocusSurfaceState>>,
    tab_navigation: TabNavigation,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let (Some(keys), Some(mut focus)) = (keys, focus) else {
        return;
    };

    if keys.get_just_pressed().next().is_some() {
        clear_pointer_focus(policy.as_deref_mut(), focus_visible.as_deref_mut());
    }

    let native_activation_owned = probes
        .native_activation
        .as_deref()
        .is_some_and(|flag| flag.0);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let rtl = theme.direction.is_rtl();
    let current = focus.get();
    let group_navigation = traversal
        .as_deref()
        .is_none_or(|resource| resource.group_navigation);
    // The plugin observer owns Tab only when it can actually fire this
    // frame: the native engine registered (foundation probe: tab
    // navigation plus input dispatch, whose PreUpdate dispatch feeds
    // the observer — `Md3NativeKeyboardActivation` mirrors the dispatch
    // half from the Md3 side), a primary window for the observer to
    // have attached to at Startup, and the engine gathering from the
    // current focus (WP-22-1/F-01 + WP-25-3/FOK-18 — without the
    // per-focus gather half, upstream errors `NoTabGroups` on the
    // default-app shape and standing down here left Tab dead, and an
    // existential gather elsewhere silenced this fallback for
    // ungrouped focuses). A primary-window focus counts as no focus
    // (upstream recovers it onto the first gathered stop). Stepping
    // here then would move focus twice per press. In every other
    // shape — headless host, window without dispatch, no gatherable
    // group for this focus yet, or this system used standalone
    // without the probe — the delegation below is the one stepping
    // engine (WP-6/A-10, WP-22-1/F-01).
    let gate_current = current
        .filter(|entity| !primary_windows.contains(*entity))
        .and_then(|entity| gatherable.tab_stop_of(entity).or(Some(entity)));
    let bevy_tab_owns = probes
        .native_tab_navigation
        .as_deref()
        .is_some_and(|probe| probe.0)
        && native_activation_owned
        && !primary_windows.is_empty()
        && gatherable.is_gatherable_for(gate_current);

    for key in TRAVERSAL_KEYS {
        if !keys.just_pressed(key) {
            continue;
        }
        // WP-22-5/F-03: a key a focus handler handled/skipped or a
        // consuming shortcut owned this frame (the shared foundation
        // frame state — no per-widget guard) is not re-handled here
        // as activation, dismissal, or a traversal step.
        // WP-25-3/FOK-18: a `Tab` the foundation traversal terminal
        // step already owned this frame (traversal-consumed) is not
        // re-stepped here either — that is the dispatch-path owner
        // for ungrouped focuses under `closedLoop`.
        if probes.frame.as_deref().is_some_and(|frame| {
            frame.stops(key) || frame.shortcut_consumed(key) || frame.traversal_consumed(key)
        }) {
            continue;
        }
        let action = resolve_keyboard_action(key, shift, rtl);
        match action {
            Md3KeyboardAction::FocusNext | Md3KeyboardAction::FocusPrevious => {
                if bevy_tab_owns {
                    continue;
                }
                let forward = matches!(action, Md3KeyboardAction::FocusNext);
                // WP-28-2: a non-empty explicit `Md3FocusTraversal` order
                // is authoritative and steps first (the host/test
                // contract, and Flutter's `FocusTraversalOrder`
                // precedence over reading order). It used to be consulted
                // only when Bevy's hierarchy navigation errored; since
                // WP-25-3/F-38 materializes a root `TabGroup` on every
                // parentless root, navigation succeeds in headless apps
                // too — and for a current focus that is not itself a
                // stop (a text field's native value child) upstream
                // returns the *first* gathered stop, whose group wins by
                // query iteration order across equal-order groups. That
                // made the Tab target flip between roots run-to-run
                // (the `field_focus` flake: focus landed on the sibling
                // field, so the ring sync correctly hid the ring). The
                // explicit list has no such ambiguity: `step` is a pure
                // function of the registered order.
                // #351: focus can rest on a descendant of a stop (a
                // text field's native editor child) rather than on
                // the stop itself. Neither the explicit order nor
                // upstream navigation positions a descendant, so
                // resolve it to its ancestor stop first; the
                // sequential tier below then steps from the ancestor.
                let ancestor_stop = current
                    .filter(|entity| {
                        traversal
                            .as_deref()
                            .is_none_or(|resource| resource.position(*entity).is_none())
                            && !tabs.contains(*entity)
                    })
                    .and_then(|entity| gatherable.ancestor_tab_stop(entity))
                    .filter(|ancestor| {
                        traversal
                            .as_deref()
                            .is_some_and(|resource| resource.position(*ancestor).is_some())
                            || tabs.contains(*ancestor)
                    });
                let effective_current = ancestor_stop.or(current);
                let stepped = traversal
                    .as_deref()
                    .and_then(|resource| resource.step(effective_current, forward));
                if let Some(next) = stepped {
                    focus.set(next, FocusCause::Navigated);
                } else if let Some(current_entity) = current.filter(|_| ancestor_stop.is_some()) {
                    // Descendant focus with no explicit order entry:
                    // the shared foundation step from the ancestor
                    // stop (upstream navigation over a temporary
                    // ancestor focus — tree order and modal traps
                    // included; upstream from the descendant itself
                    // would return its first stop).
                    let _ = gatherable.step_tab_from_descendant_focus(
                        &tab_navigation,
                        &mut focus,
                        current_entity,
                        forward,
                    );
                } else {
                    let action = if forward {
                        NavAction::Next
                    } else {
                        NavAction::Previous
                    };
                    // WP-25-3/FOK-18: upstream's `NoTabGroupForCurrentFocus`
                    // recovery is taken only for a primary-window focus
                    // (its no-focus equivalent: land on the first gathered
                    // stop). For a real ungrouped focus it would jump into
                    // a foreign group, so it falls through to the native
                    // sequential-stop tier below like every other
                    // navigation error.
                    let recovered = match tab_navigation.navigate(&focus, action) {
                        Ok(next) => Some(next),
                        Err(TabNavigationError::NoTabGroupForCurrentFocus {
                            previous_focus,
                            new_focus,
                        }) if primary_windows.contains(previous_focus) => Some(new_focus),
                        Err(_) => None,
                    };
                    if let Some(next) = recovered {
                        focus.set(next, FocusCause::Navigated);
                    } else {
                        // No gatherable hierarchy for this focus (or no
                        // focusable stop in it) and no explicit order:
                        // the native sequential `TabIndex` stops
                        // (WP-22-1/F-01 — the default-app tier; sorted
                        // exactly like the text-input next/previous
                        // stepper).
                        let stops = sequential_tab_stops(&tabs);
                        let _ = bevy_ui_foundation::step_tab_focus(
                            &mut focus, &stops, current, forward,
                        );
                    }
                }
            }
            Md3KeyboardAction::MoveNext | Md3KeyboardAction::MovePrevious => {
                if !group_navigation {
                    // Host opt-out is a consumed press, not a miss:
                    // record it so the foundation directional pass
                    // (registered after this system, WP-22-9/F-08)
                    // stands down instead of navigating anyway.
                    if let Some(frame) = probes.frame.as_deref_mut() {
                        frame.mark_stopped(key);
                    }
                    continue;
                }
                let forward = matches!(action, Md3KeyboardAction::MoveNext);
                let mut handled = false;
                if let (Some(map), Some(from), Some(octant)) =
                    (directional_map.as_deref(), current, arrow_octant(key))
                {
                    match map.get_neighbor(from, octant) {
                        NavNeighbor::Set(next) => {
                            focus.set(next, FocusCause::Navigated);
                            handled = true;
                        }
                        // An explicit block is a Bevy navigation result, not
                        // a miss: do not fall back to the sequential order.
                        NavNeighbor::Blocked => handled = true,
                        // `Auto` means no manual or foundation-fed edge
                        // (`sync_directional_navigation_map_system`
                        // feeds geometric edges for marked roots while
                        // its probe is on — WP-22-9/F-08): only then
                        // does the explicit host order below step.
                        NavNeighbor::Auto => {}
                    }
                }
                if !handled
                    && let Some(next) = traversal
                        .as_deref()
                        .and_then(|resource| resource.step(current, forward))
                {
                    focus.set(next, FocusCause::Navigated);
                    handled = true;
                }
                if handled && let Some(frame) = probes.frame.as_deref_mut() {
                    // Record the handled arrow so the foundation
                    // directional pass after this system does not step
                    // the same press a second time.
                    frame.mark_stopped(key);
                }
            }
            Md3KeyboardAction::Activate => {
                if let Some(entity) = focus.get() {
                    // The semantic accessibility event is what screen readers
                    // and custom hosts observe; it is always emitted.
                    commands.trigger(Md3KeyboardActivated { entity });
                    // Native `Button`/`Checkbox` widgets in a full app
                    // (focused-input dispatch registered) already received
                    // this same Enter/Space as `FocusedInput` and emit
                    // `Activate`/`ValueChange<bool>` themselves; emitting
                    // `Activate` here as well toggles their Md3 observers
                    // twice. Custom hosts and headless apps without
                    // dispatch still get the native contract from here.
                    let native_owned = native_activation_owned
                        && (native_buttons.contains(entity) || native_checkboxes.contains(entity));
                    if !native_owned {
                        commands.trigger(Activate { entity });
                    }
                }
            }
            Md3KeyboardAction::Dismiss => {
                if let Some(entity) = focus.get() {
                    commands.trigger(Md3KeyboardDismissed { entity });
                }
            }
            Md3KeyboardAction::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Md3KeyboardActivated, Md3NativeKeyboardActivation};
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::observer::On;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::ResMut;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input::{ButtonInput, ButtonState, InputPlugin};
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::Checked;
    use bevy::ui_widgets::{
        Activate, Button as UiWidgetButton, Checkbox as UiCheckbox, checkbox_self_update,
    };
    use bevy::window::{PrimaryWindow, Window};

    /// Counts emitted activation events across the app under test.
    #[derive(Resource, Debug, Default)]
    struct ActivationCounts {
        activate: usize,
        keyboard: usize,
    }

    fn count_activate(_event: On<Activate>, mut counts: ResMut<ActivationCounts>) {
        counts.activate += 1;
    }

    fn count_keyboard(_event: On<Md3KeyboardActivated>, mut counts: ResMut<ActivationCounts>) {
        counts.keyboard += 1;
    }

    /// Builds a DefaultPlugins-style headless app (input + focus dispatch +
    /// `Md3CorePlugin`) with a primary window, mirroring Bevy's own widget
    /// test wiring so real `KeyboardInput` messages flow through both
    /// `InputDispatchPlugin` (to the native widget observers) and the MD3
    /// traversal system (from `ButtonInput`).
    fn keyboard_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(InputPlugin);
        app.add_plugins(crate::Md3CorePlugin);
        app.init_resource::<ActivationCounts>()
            .add_observer(count_activate)
            .add_observer(count_keyboard)
            .add_observer(checkbox_self_update);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        (app, window)
    }

    fn press_enter(app: &mut App, window: Entity) {
        // `ButtonInput` only re-fires `just_pressed` on an up→down
        // transition, so release first (a real key tap); the native
        // dispatch path sees raw messages either way.
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Released,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
    }

    #[test]
    fn enter_on_native_button_and_checkbox_activates_exactly_once() {
        let (mut app, window) = keyboard_app();
        assert!(
            app.world()
                .contains_resource::<Md3NativeKeyboardActivation>()
                && app.world().resource::<Md3NativeKeyboardActivation>().0,
            "full app with InputPlugin must register native-dispatch ownership"
        );

        // Native Checkbox toggle: Bevy emits ValueChange via dispatch; the
        // traversal system must not also emit Activate (which Md3 checkbox
        // observers would apply as a second toggle).
        let checkbox = app.world_mut().spawn((UiCheckbox, ChildOf(window))).id();
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(checkbox, bevy::input_focus::FocusCause::Navigated);
        app.update();
        assert!(!app.world().entity(checkbox).contains::<Checked>());

        press_enter(&mut app, window);
        assert!(
            app.world().entity(checkbox).contains::<Checked>(),
            "first Enter toggles the checkbox on exactly once"
        );
        let counts = app.world().resource::<ActivationCounts>();
        assert_eq!(counts.keyboard, 1, "Md3KeyboardActivated always emitted");
        assert_eq!(
            counts.activate, 0,
            "core must not emit Activate for a native Checkbox (dispatch owns it)"
        );

        press_enter(&mut app, window);
        assert!(
            !app.world().entity(checkbox).contains::<Checked>(),
            "second Enter toggles back off exactly once (no double toggle)"
        );

        // Native Button: Bevy emits Activate via dispatch; core must skip
        // its own Activate so observers see exactly one.
        let button = app
            .world_mut()
            .spawn((UiWidgetButton, ChildOf(window)))
            .id();
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(button, bevy::input_focus::FocusCause::Navigated);
        app.update();
        let before = app.world().resource::<ActivationCounts>().activate;
        press_enter(&mut app, window);
        let counts = app.world().resource::<ActivationCounts>();
        assert_eq!(
            counts.activate,
            before + 1,
            "native Button activation fires exactly once"
        );

        // Custom (non-widget) entity: core remains the Activate source.
        // The native widgets are despawned first so the focus plugin's
        // fallback cannot steal focus back to one of them (a skipped
        // Activate on the checkbox would otherwise mask the assertion).
        app.world_mut().despawn(checkbox);
        app.world_mut().despawn(button);
        let custom = app
            .world_mut()
            .spawn((
                bevy::input_focus::tab_navigation::TabIndex(0),
                ChildOf(window),
            ))
            .id();
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(custom, bevy::input_focus::FocusCause::Navigated);
        app.update();
        assert_eq!(
            app.world()
                .resource::<bevy::input_focus::InputFocus>()
                .get(),
            Some(custom),
            "custom entity must hold focus for the activation assertion"
        );
        let before = app.world().resource::<ActivationCounts>().activate;
        press_enter(&mut app, window);
        let counts = app.world().resource::<ActivationCounts>();
        assert_eq!(
            counts.activate,
            before + 1,
            "custom hosts still receive Activate from the traversal system"
        );
    }

    /// WP-6/A-10 analog: a primary window alone must not silence Md3
    /// Tab traversal. Without `InputPlugin` there is no focused-input
    /// dispatch for `TabNavigationPlugin`'s observer to feed on, so the
    /// observer can never step — the traversal system must delegate to
    /// `TabNavigation` itself (exactly one step), where the previous
    /// window-only gate skipped the press entirely.
    #[test]
    fn tab_delegates_when_window_present_but_dispatch_absent() {
        use bevy::input_focus::InputFocus;
        use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
        use bevy_ui_foundation::NativeTabNavigationActive;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // No InputPlugin: Md3CorePlugin registers TabNavigationPlugin
        // but cannot register InputDispatchPlugin.
        app.add_plugins(crate::Md3CorePlugin);
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let group = app.world_mut().spawn(TabGroup::new(0)).id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(group))).id();
        let second = app.world_mut().spawn((TabIndex(1), ChildOf(group))).id();
        app.insert_resource(super::Md3FocusTraversal::with_order(vec![first, second]));
        app.update();

        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(false),
            "Md3CorePlugin registered TabNavigationPlugin, but without dispatch the probe (both halves) stays off"
        );
        assert!(
            !app.world().resource::<Md3NativeKeyboardActivation>().0,
            "no InputPlugin, so no dispatch owns Tab"
        );
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, bevy::input_focus::FocusCause::Navigated);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "exactly one delegated Tab step despite the primary window"
        );
    }

    /// WP-28-2 regression (`field_focus` flake): a non-empty explicit
    /// `Md3FocusTraversal` order steps `Tab` before the Bevy hierarchy.
    /// Hierarchy navigation from the first stop would land on the second
    /// stop; the explicit order `[first, third]` must win
    /// deterministically instead of depending on upstream gathering.
    #[test]
    fn tab_steps_explicit_order_before_hierarchy() {
        use bevy::input_focus::InputFocus;
        use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // No InputPlugin: the Md3 traversal system owns Tab (the native
        // tab observer has no dispatch to feed on), as in
        // `tab_delegates_when_window_present_but_dispatch_absent`.
        app.add_plugins(crate::Md3CorePlugin);
        app.insert_resource(ButtonInput::<KeyCode>::default());
        let group = app.world_mut().spawn(TabGroup::new(0)).id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(group))).id();
        // The middle hierarchy stop the explicit order must skip.
        let _second = app.world_mut().spawn((TabIndex(1), ChildOf(group))).id();
        let third = app.world_mut().spawn((TabIndex(2), ChildOf(group))).id();
        app.insert_resource(super::Md3FocusTraversal::with_order(vec![first, third]));
        app.update();

        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, bevy::input_focus::FocusCause::Navigated);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(third),
            "explicit order steps first (third), not hierarchy next (second)"
        );
    }

    /// WP-22-5/F-03: an Enter a foundation `FocusKeyHandler`
    /// handled on the dispatch bubble (recorded in the shared
    /// `FocusKeyFrameState` during `PreUpdate`) is not re-handled
    /// by the Md3 traversal system's activation path; once the
    /// handler ignores the key, activation flows again — exactly
    /// one `Md3KeyboardActivated`/`Activate` pair per press.
    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertion on the shared handler result"
    )]
    fn handled_enter_skips_md3_keyboard_activation() {
        use bevy_ui_foundation::{FocusKeyHandler, KeyEventResult};
        use std::sync::{Arc, Mutex};

        let (mut app, window) = keyboard_app();
        let result: Arc<Mutex<KeyEventResult>> = Arc::new(Mutex::new(KeyEventResult::Handled));
        let sink = Arc::clone(&result);
        let leaf = {
            let mut commands = app.world_mut().commands();
            let leaf = commands.spawn(ChildOf(window)).id();
            commands
                .entity(leaf)
                .insert(FocusKeyHandler::new(move |_, event| {
                    if event.key_code == KeyCode::Enter {
                        *sink.lock().unwrap()
                    } else {
                        KeyEventResult::Ignored
                    }
                }));
            leaf
        };
        app.world_mut().flush();
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(leaf, bevy::input_focus::FocusCause::Navigated);
        app.update();

        press_enter(&mut app, window);
        let counts = app.world().resource::<ActivationCounts>();
        assert_eq!(
            counts.keyboard, 0,
            "handler-handled Enter is not re-handled as Md3 activation"
        );
        assert_eq!(counts.activate, 0, "no Activate side effect either");
        assert!(
            app.world()
                .resource::<bevy_ui_foundation::FocusKeyFrameState>()
                .stops(KeyCode::Enter),
            "the bubble recorded the handled key in the shared frame state"
        );

        *result.lock().unwrap() = KeyEventResult::Ignored;
        press_enter(&mut app, window);
        let counts = app.world().resource::<ActivationCounts>();
        assert_eq!(
            counts.keyboard, 1,
            "ignored Enter activates through Md3 exactly once"
        );
        assert_eq!(counts.activate, 1);
    }

    /// WP-22-1/F-01 host shape: full bundle app (`InputPlugin` + dispatch +
    /// tab navigation + primary window, probe on) but *no* explicit
    /// `TabGroup` — stops live under a parentless root, so upstream's
    /// gather finds nothing (`NoTabGroups`; the root group on the window
    /// gathers only window-parented subtrees). `Tab` must still move
    /// focus exactly one stop, and `Shift+Tab` back, through the
    /// fallback tiers. Before the fix the probe+window gate stood this
    /// system down and Tab was dead in the default app.
    #[test]
    fn tab_steps_native_stops_without_explicit_group() {
        use bevy::input_focus::InputFocus;
        use bevy::input_focus::tab_navigation::TabGroup;
        use bevy_ui_foundation::NativeTabNavigationActive;

        let (mut app, window) = keyboard_app();
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "full bundle app: engine registered, probe on"
        );
        assert!(
            app.world().get::<TabGroup>(window).is_some(),
            "the non-modal root TabGroup is spawned on the primary window"
        );
        let root = app.world_mut().spawn_empty().id();
        let first = app
            .world_mut()
            .spawn((
                bevy::input_focus::tab_navigation::TabIndex(0),
                ChildOf(root),
            ))
            .id();
        let second = app
            .world_mut()
            .spawn((
                bevy::input_focus::tab_navigation::TabIndex(1),
                ChildOf(root),
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let send_key = |app: &mut App, key_code: KeyCode, state: ButtonState| {
            let logical_key = match key_code {
                KeyCode::ShiftLeft => Key::Shift,
                _ => Key::Tab,
            };
            assert!(
                app.world_mut()
                    .write_message(KeyboardInput {
                        key_code,
                        logical_key,
                        state,
                        text: None,
                        repeat: false,
                        window,
                    })
                    .is_some()
            );
            app.update();
        };
        // Real tap edges (release first so `just_pressed` re-fires).
        send_key(&mut app, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "Tab moves exactly one native stop with no explicit TabGroup"
        );
        send_key(&mut app, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
        send_key(&mut app, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(first),
            "Shift+Tab steps back exactly one stop"
        );
    }

    /// WP-22-9/F-08: arrows navigate marked roots generically and
    /// exactly once per press — the foundation feed's generated
    /// map edge carries the step (no explicit `Md3FocusTraversal`
    /// order is registered), a manual map edge overrides the fed
    /// one, and `group_navigation: false` blocks the press for every
    /// later pass (recorded in the shared frame state).
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertions on the fed navigation map and focus steps"
    )]
    fn arrows_navigate_marked_roots_via_fed_map_once_per_press() {
        use bevy::camera::visibility::InheritedVisibility;
        use bevy::input_focus::InputFocus;
        use bevy::input_focus::directional_navigation::DirectionalNavigationMap;
        use bevy::math::{CompassOctant, Vec2};
        use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
        use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

        let (mut app, window) = keyboard_app();
        let marked = |app: &mut App, center: Vec2| {
            app.world_mut()
                .spawn((
                    AutoDirectionalNavigation::default(),
                    ComputedUiTargetCamera::default(),
                    ComputedNode {
                        size: Vec2::new(50.0, 50.0),
                        ..ComputedNode::default()
                    },
                    UiGlobalTransform::from_translation(center),
                    InheritedVisibility::VISIBLE,
                ))
                .id()
        };
        let left = marked(&mut app, Vec2::new(25.0, 25.0));
        let right = marked(&mut app, Vec2::new(125.0, 25.0));
        let below = marked(&mut app, Vec2::new(25.0, 125.0));
        app.update();
        assert_eq!(
            app.world()
                .resource::<DirectionalNavigationMap>()
                .get_neighbor(left, CompassOctant::East),
            bevy::input_focus::directional_navigation::NavNeighbor::Set(right),
            "the foundation feed generated the East edge for marked roots"
        );
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let logical = |key: KeyCode| match key {
            KeyCode::ArrowDown => Key::ArrowDown,
            KeyCode::ArrowLeft => Key::ArrowLeft,
            KeyCode::ArrowRight => Key::ArrowRight,
            _ => Key::Tab,
        };
        let tap = |app: &mut App, key: KeyCode| {
            for state in [ButtonState::Released, ButtonState::Pressed] {
                assert!(
                    app.world_mut()
                        .write_message(KeyboardInput {
                            key_code: key,
                            logical_key: logical(key),
                            state,
                            text: None,
                            repeat: false,
                            window,
                        })
                        .is_some()
                );
                app.update();
            }
        };
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(right),
            "one ArrowRight press steps exactly once (fed edge, no double-step)"
        );
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(left),
            "ArrowLeft steps back exactly once"
        );

        // Manual override beats the fed geometric edge.
        app.world_mut()
            .resource_mut::<DirectionalNavigationMap>()
            .add_edge(left, below, CompassOctant::East);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(below),
            "a manual map edge overrides the fed East edge"
        );

        // Group-navigation opt-out blocks every later arrow pass.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, bevy::input_focus::FocusCause::Navigated);
        app.world_mut()
            .resource_mut::<super::Md3FocusTraversal>()
            .set_group_navigation(false);
        app.update();
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(left),
            "group_navigation=false keeps arrows inert (no foundation re-step)"
        );
    }
}
