//! Keyboard scrolling (Flutter `ScrollAction`/`ScrollIntent`,
//! `widgets/scrollable_helpers.dart:386-517`; found-scroll-sliver
//! WP-5/SCROLL-09 + FEHL-09, re-audit S-09/S-10).
//!
//! Target resolution mirrors Flutter's `ScrollAction.invoke`: the
//! scroll view enclosing the focused entity ([`InputFocus`]) wins.
//! When focus sits outside every scroll view (or nowhere), the primary
//! fallback applies.
//!
//! That fallback is `PrimaryScrollController.maybeOf`'s nearest-ancestor
//! resolution first (a [`super::control::PrimaryScrollControllerComponent`]
//! at or above the focused entity, WP-24-8), then the app-wide
//! [`PrimaryScrollController`] resource — but only when it resolves to
//! exactly one scroll root (Flutter asserts the single-position case,
//! `widgets/scrollable_helpers.dart:464-483`; this system silently does
//! nothing for zero or several clients).
//!
//! A nearer ancestor primary shadows the resource wholesale, even when
//! empty (Flutter's `.none` analogue): the fallback never falls
//! through. Focus inside a [`KeyboardScrollExempt`] subtree disables
//! keyboard scrolling entirely (including the primary fallback): the
//! focused widget owns the keys.
//!
//! Arrow keys are gated by the platform modifier the target view's
//! [`ScrollConfig::platform`] implies (Flutter's shortcut tables,
//! `widgets/app.dart:1294-1313,1337-1348,1367-1395`): Ctrl on
//! Windows/Linux/Android/Fuchsia, Meta on macOS/iOS, plain (legacy /
//! web-style) when no platform is stamped.
//!
//! Plain arrows on a platform-stamped view are focus traversal, so they
//! never scroll here. `PageUp`/`PageDown` need no modifier on any
//! platform. `Home`/`End` are a documented Bevy extension (Flutter's
//! `ScrollIntent` defaults have no such intents) and follow the arrow
//! modifier rule.
//!
//! Accepted intents still pass two gates before anything moves
//! (Flutter `ScrollAction.invoke`, `widgets/scrollable_helpers.dart:503-517`):
//! the view must accept user offsets
//! ([`ScrollViewState::should_accept_user_offset`] — never-scrollable
//! and measured fits-content views stay put), and the directional
//! increment must match the view's axis (PageUp/PageDown only scroll
//! vertically, Left/Right only horizontally on single-axis views;
//! `Both` views take both).
//!
//! The step size comes from the optional [`KeyboardIncrementCalculator`]
//! component, else the Flutter defaults: 50 px per line, 80 % of the
//! viewport per page.
//!
//! Arrow and page intents translate through the view's [`AxisDirection`]
//! (WP-3): on a reversed view `ArrowDown` decreases the offset.
//! Everything animates over 100 ms `EaseInOut` via
//! [`ScrollViewState::animate_to`] (reduced motion snaps).

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::config::ScrollPlatform;
use super::constants::KEYBOARD_SCROLL_LINE_PX;
use super::constants::SCROLL_PAGE_FRACTION;
use super::constants::SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS;
use super::control::PrimaryScrollController;
use super::control::PrimaryScrollControllerComponent;
use super::control::ScrollControllerRegistry;
use super::control::nearest_primary_scroll_controller;
use super::notifications::ScrollMetricsSnapshot;
use super::physics::ScrollAxis;
use super::state::ScrollViewState;
use crate::input::FocusKeyFrameState;
use crate::motion::EasingCurve;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use std::sync::Arc;

/// Whether a keyboard scroll step is a line or a page step (Flutter
/// `ScrollIncrementType`, `widgets/scrollable_helpers.dart:386-398`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollIncrementType {
    /// A line step (arrow keys; Flutter default 50 px).
    #[default]
    Line,
    /// A page step (PageUp/PageDown; Flutter default 80 % of the
    /// viewport along the intent's axis).
    Page,
}

/// Inputs handed to a [`KeyboardIncrementCalculator`] (Flutter
/// `ScrollIncrementDetails`, `widgets/scrollable_helpers.dart:374-384`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollIncrementDetails {
    /// The kind of step being sized.
    pub increment_type: ScrollIncrementType,
    /// The target view's metrics at request time (`ScrollMetrics`).
    pub metrics: ScrollMetricsSnapshot,
}

/// Factory sizing one keyboard scroll step (Flutter
/// `ScrollIncrementCalculator`).
pub type KeyboardIncrementCalculatorFn = Arc<dyn Fn(ScrollIncrementDetails) -> f32 + Send + Sync>;

/// Optional per-view keyboard-increment hook (Flutter
/// `Scrollable.incrementCalculator`, `widgets/scrollable.dart`;
/// WP-5/SCROLL-09).
///
/// Insert it on a scroll root to replace the default step sizes
/// (50 px line / 80 % viewport page).
///
/// The closure receives the step kind and the view's
/// [`ScrollIncrementDetails::metrics`] and returns the
/// (unsigned-by-convention) increment magnitude; the directional sign
/// is applied afterwards exactly like Flutter's `getDirectionalIncrement`
/// (`widgets/scrollable_helpers.dart:452-460`). A non-finite return
/// falls back to the default for that step kind, so a broken closure
/// cannot wedge the view.
///
/// This lives on its own component — not on [`ScrollConfig`] —
/// because a closure is neither `PartialEq` nor a plain data value
/// (the same reason [`super::policy::ScrollBallisticOverride`] is a
/// component).
#[derive(Component, Clone)]
pub struct KeyboardIncrementCalculator {
    /// The sizing factory (see [`KeyboardIncrementCalculatorFn`]).
    pub calculator: KeyboardIncrementCalculatorFn,
}

impl std::fmt::Debug for KeyboardIncrementCalculator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyboardIncrementCalculator(..)")
    }
}

impl KeyboardIncrementCalculator {
    /// Creates a calculator from any `'static`, thread-safe closure
    /// sizing a step from its [`ScrollIncrementDetails`].
    pub fn new<F>(calculator: F) -> Self
    where
        F: Fn(ScrollIncrementDetails) -> f32 + Send + Sync + 'static,
    {
        Self {
            calculator: Arc::new(calculator),
        }
    }

    /// Runs the calculator for `details`, dropping a non-finite
    /// result to `None` so the caller falls back to the Flutter
    /// default step for that kind.
    #[must_use]
    pub fn increment_for(&self, details: ScrollIncrementDetails) -> Option<f32> {
        let value = (self.calculator)(details);
        value.is_finite().then_some(value)
    }
}

/// Marker opting a focused subtree out of keyboard scrolling
/// (Flutter skips scroll actions while a text field/slid­er owns the
/// keys, `widgets/scrollable_helpers.dart:386-443`).
///
/// Text inputs and sliders in the design-system layers insert this on
/// their root entity; the keyboard system then never scrolls an
/// ancestor view while focus is inside. Foundational code only
/// defines the marker — inserting it is the input layers' job.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyboardScrollExempt;

/// The platform modifier arrow-key scroll intents require (Flutter
/// default shortcuts, `widgets/app.dart:1294-1395`; WP-5/S-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArrowKeyModifier {
    /// No modifier: plain arrows scroll (no platform stamped — the
    /// legacy/web-style behaviour, `app.dart:1337-1348`).
    None,
    /// Ctrl must be held (Windows/Linux/Android/Fuchsia defaults).
    Control,
    /// Meta (Super/Command) must be held (macOS/iOS defaults).
    Meta,
}

/// Derives the arrow-scroll modifier from a view's explicit
/// [`ScrollConfig::platform`]: Ctrl for Windows/Linux/Android/
/// Fuchsia, Meta for macOS/iOS, plain when no platform is stamped.
const fn arrow_modifier_for(platform: Option<ScrollPlatform>) -> ArrowKeyModifier {
    match platform {
        Some(ScrollPlatform::MacOs | ScrollPlatform::Ios) => ArrowKeyModifier::Meta,
        Some(
            ScrollPlatform::Windows
            | ScrollPlatform::Linux
            | ScrollPlatform::Android
            | ScrollPlatform::Fuchsia,
        ) => ArrowKeyModifier::Control,
        None => ArrowKeyModifier::None,
    }
}

/// Whether the modifier `platform` requires for arrow scrolling is
/// currently held (always true for [`ArrowKeyModifier::None`]).
fn arrow_modifier_held(platform: Option<ScrollPlatform>, keys: &ButtonInput<KeyCode>) -> bool {
    match arrow_modifier_for(platform) {
        ArrowKeyModifier::None => true,
        ArrowKeyModifier::Control => {
            keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)
        }
        ArrowKeyModifier::Meta => {
            keys.pressed(KeyCode::SuperLeft) || keys.pressed(KeyCode::SuperRight)
        }
    }
}

/// Whether keyboard input may move `state` at all (Flutter's
/// `shouldAcceptUserOffset` gate, `widgets/scrollable_helpers.dart:503-507`).
///
/// Measured views answer from [`ScrollViewState::should_accept_user_offset`]
/// (never-scrollable physics never accepts; fits-content views only
/// with always-scrollable). Unmeasured views keep the historical
/// permissive behaviour the wheel/drag gates use, except that
/// never-scrollable physics is refused outright.
fn accepts_keyboard(state: &ScrollViewState) -> bool {
    state.physics.allows_user_scrolling()
        && (!state.has_measured_extents() || state.should_accept_user_offset())
}

/// The default (no calculator) increment magnitude for `kind` along
/// `intent_axis` (Flutter `_calculateScrollIncrement` defaults,
/// `widgets/scrollable_helpers.dart:439-450`).
fn default_increment(
    kind: ScrollIncrementType,
    intent_axis: ScrollAxis,
    metrics: ScrollMetricsSnapshot,
) -> f32 {
    match kind {
        ScrollIncrementType::Line => KEYBOARD_SCROLL_LINE_PX,
        ScrollIncrementType::Page => {
            SCROLL_PAGE_FRACTION
                * match intent_axis {
                    ScrollAxis::Vertical | ScrollAxis::Both => metrics.viewport.y,
                    ScrollAxis::Horizontal => metrics.viewport.x,
                }
        }
    }
}

/// The view direction an intent on `intent_axis` is compared against.
///
/// For a two-dimensional root it is the root's own per-axis direction
/// (issue #46), else the state's resolved [`AxisDirection`]. A
/// [`ScrollAxis::Both`] view (whose resolved direction is the vertical
/// one) derives its horizontal direction from the same reversed flag
/// (the pre-existing both-axes sign flip).
const fn view_direction_for_axis(
    state: &ScrollViewState,
    intent_axis: ScrollAxis,
) -> AxisDirection {
    match (state.both_directions, intent_axis) {
        (Some((horizontal, _)), ScrollAxis::Horizontal) => horizontal,
        (Some((_, vertical)), _) => vertical,
        (None, ScrollAxis::Horizontal) if matches!(state.axis, ScrollAxis::Both) => {
            if state.axis_direction.is_reversed() {
                AxisDirection::Left
            } else {
                AxisDirection::Right
            }
        }
        (None, _) => state.axis_direction,
    }
}

/// Signed pixels-space increment for one directional intent (Flutter
/// `ScrollAction.getDirectionalIncrement`,
/// `widgets/scrollable_helpers.dart:452-460`).
///
/// `+increment` when the intent direction equals the view's direction
/// on that axis, `-increment` when it is the opposite, `0.0` when the
/// intent's axis does not match the view's axis at all. The magnitude
/// comes from `calculator` when present and finite, else the Flutter
/// defaults (50 px line, 80 % page).
fn directional_increment(
    intent: AxisDirection,
    kind: ScrollIncrementType,
    state: &ScrollViewState,
    metrics: ScrollMetricsSnapshot,
    calculator: Option<&KeyboardIncrementCalculator>,
) -> f32 {
    let view_direction = view_direction_for_axis(state, intent.axis());
    if intent.axis() != view_direction.axis() {
        return 0.0;
    }
    let details = ScrollIncrementDetails {
        increment_type: kind,
        metrics,
    };
    let magnitude = calculator
        .and_then(|calculator| calculator.increment_for(details))
        .unwrap_or_else(|| default_increment(kind, intent.axis(), metrics));
    if intent == view_direction {
        magnitude
    } else {
        -magnitude
    }
}

/// Places a signed pixels-space increment on the intent's axis
/// component (vertical intents move `y`, horizontal move `x`).
const fn intent_delta(intent: AxisDirection, increment: f32) -> Vec2 {
    match intent.axis() {
        ScrollAxis::Vertical | ScrollAxis::Both => Vec2::new(0.0, increment),
        ScrollAxis::Horizontal => Vec2::new(increment, 0.0),
    }
}

/// How the focused entity relates to a scroll root (WP-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusResolution {
    /// Nearest enclosing (or self) scroll root.
    Root(Entity),
    /// An exempt marker sits on the path: the focused widget owns
    /// the keys — no scrolling, no primary fallback.
    Exempt,
    /// Focus is outside every scroll view (or absent): the primary
    /// fallback may apply.
    Outside,
}

/// Walks from `focused` up to the nearest scroll root (see module
/// docs). `is_scroll_root` reports whether an entity carries a
/// [`ScrollViewState`].
fn resolve_focused_root(
    focused: Entity,
    parents: &Query<&ChildOf>,
    exempt: &Query<(), With<KeyboardScrollExempt>>,
    mut is_scroll_root: impl FnMut(Entity) -> bool,
) -> FocusResolution {
    let mut current = focused;
    for _ in 0..super::constants::MAX_HIERARCHY_DEPTH {
        if exempt.contains(current) {
            return FocusResolution::Exempt;
        }
        if is_scroll_root(current) {
            return FocusResolution::Root(current);
        }
        match parents.get(current) {
            Ok(child_of) => current = child_of.parent(),
            Err(_) => return FocusResolution::Outside,
        }
    }
    FocusResolution::Outside
}

/// Resolves the primary fallback root (WP-5): the
/// [`PrimaryScrollController`] target via `registry`, but only when
/// it resolves to exactly one entity (Flutter's single-position
/// rule, `widgets/scrollable_helpers.dart:464-483`). The caller
/// passes the already-resolved effective primary (nearest ancestor
/// component over the app-wide resource, WP-24-8).
fn primary_root(
    primary: Option<&PrimaryScrollController>,
    registry: Option<&ScrollControllerRegistry>,
) -> Option<Entity> {
    let entities = primary?.entities(registry);
    match entities.as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

/// Keyboard scrolling (see module docs).
#[allow(
    clippy::too_many_arguments,
    reason = "Bevy system parameters: one query/resource per input surface (keys, focus, hierarchy, config, calculator, metrics scale, primary fallback)"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the cohesive intent-resolution pass (target, modifiers, gates, home/end) reads top-to-bottom in one place"
)]
pub fn keyboard_scroll_system(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Option<Res<InputFocus>>,
    frame: Option<Res<FocusKeyFrameState>>,
    primary: Option<Res<PrimaryScrollController>>,
    registry: Option<Res<ScrollControllerRegistry>>,
    primary_components: Query<&PrimaryScrollControllerComponent>,
    parents: Query<&ChildOf>,
    exempt: Query<(), With<KeyboardScrollExempt>>,
    configs: Query<&ScrollConfig>,
    calculators: Query<&KeyboardIncrementCalculator>,
    nodes: Query<&ComputedNode>,
    mut states: Query<&mut ScrollViewState>,
) {
    let Some(keys) = keys.as_deref() else {
        return;
    };
    // WP-22-5/F-03: keys a focus handler handled or a shortcut
    // consumed this frame (the shared `FocusKeyFrameState`; fresh
    // from `PreUpdate` dispatch when dispatch owns the keys) never
    // scroll — one key, one owner, like every other consumer.
    let not_stopped = |key: KeyCode| {
        frame
            .as_deref()
            .is_none_or(|frame| !frame.stops(key) && !frame.shortcut_consumed(key))
    };
    let arrow_down = keys.just_pressed(KeyCode::ArrowDown) && not_stopped(KeyCode::ArrowDown);
    let arrow_up = keys.just_pressed(KeyCode::ArrowUp) && not_stopped(KeyCode::ArrowUp);
    let arrow_left = keys.just_pressed(KeyCode::ArrowLeft) && not_stopped(KeyCode::ArrowLeft);
    let arrow_right = keys.just_pressed(KeyCode::ArrowRight) && not_stopped(KeyCode::ArrowRight);
    let page_down = keys.just_pressed(KeyCode::PageDown) && not_stopped(KeyCode::PageDown);
    let page_up = keys.just_pressed(KeyCode::PageUp) && not_stopped(KeyCode::PageUp);
    let home = keys.just_pressed(KeyCode::Home) && not_stopped(KeyCode::Home);
    let end = keys.just_pressed(KeyCode::End) && not_stopped(KeyCode::End);
    let has_arrows = arrow_down || arrow_up || arrow_left || arrow_right;
    if !(has_arrows || page_down || page_up || home || end) {
        return;
    }

    // Target: the focused scroll root, else the primary fallback.
    let focused = focus.as_deref().and_then(InputFocus::get);
    let resolution = focused.map_or(FocusResolution::Outside, |focused| {
        resolve_focused_root(focused, &parents, &exempt, |entity| states.contains(entity))
    });
    let root = match resolution {
        FocusResolution::Root(root) => root,
        // Exempt focus owns the keys: no scroll, no fallback.
        FocusResolution::Exempt => return,
        FocusResolution::Outside => {
            // Flutter's `PrimaryScrollController.maybeOf(context)`
            // (`widgets/scrollable_helpers.dart:465`): the nearest
            // ancestor component above the focused entity shadows the
            // app-wide resource wholesale (WP-24-8); with no focused
            // entity there is no context to inherit through.
            let ancestor_primary = focused.and_then(|focused| {
                nearest_primary_scroll_controller(focused, &primary_components, &parents)
            });
            let effective_primary = ancestor_primary.as_ref().or(primary.as_deref());
            let Some(root) = primary_root(effective_primary, registry.as_deref()) else {
                return;
            };
            root
        }
    };

    // Modifier gate (arrows + the Home/End extension only; page
    // keys scroll plain on every platform, `widgets/app.dart`).
    let platform = configs.get(root).map_or(None, |config| config.platform);
    if (has_arrows || home || end) && !arrow_modifier_held(platform, keys) {
        return;
    }

    let calculator = calculators.get(root).ok();
    let scale_factor = nodes.get(root).map_or(1.0, |node| {
        if node.inverse_scale_factor > 0.0 {
            1.0 / node.inverse_scale_factor
        } else {
            1.0
        }
    });
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    // shouldAcceptUserOffset gate (Flutter invoke order: gate before
    // the increment is even sized, so calculators never run for
    // views that would refuse the offset).
    if !accepts_keyboard(&state) {
        return;
    }
    let metrics = ScrollMetricsSnapshot::from_state(&state, scale_factor);

    let mut delta = Vec2::ZERO;
    let mut accumulate = |intent: AxisDirection, kind: ScrollIncrementType| {
        delta += intent_delta(
            intent,
            directional_increment(intent, kind, &state, metrics, calculator),
        );
    };
    if arrow_down {
        accumulate(AxisDirection::Down, ScrollIncrementType::Line);
    }
    if arrow_up {
        accumulate(AxisDirection::Up, ScrollIncrementType::Line);
    }
    if arrow_right {
        accumulate(AxisDirection::Right, ScrollIncrementType::Line);
    }
    if arrow_left {
        accumulate(AxisDirection::Left, ScrollIncrementType::Line);
    }
    if page_down {
        accumulate(AxisDirection::Down, ScrollIncrementType::Page);
    }
    if page_up {
        accumulate(AxisDirection::Up, ScrollIncrementType::Page);
    }
    // Off-axis components cannot occur (directional_increment zeroes
    // mismatched axes), but the mask keeps Both/single-axis mixes
    // exact if the helpers ever grow a cross-axis term.
    let mut target = state.offset + state.axis.mask(delta);
    // Home/End stay in pixels space (`min`/`max`, WP-9) on either
    // direction (documented Bevy extension; gated above like the
    // arrows).
    if home {
        let min_offset = state.finite_min_offset();
        if state.axis.allows_horizontal() {
            target.x = min_offset.x;
        }
        if state.axis.allows_vertical() {
            target.y = min_offset.y;
        }
    }
    if end {
        let max_offset = state.finite_max_offset();
        if state.axis.allows_horizontal() {
            target.x = max_offset.x;
        }
        if state.axis.allows_vertical() {
            target.y = max_offset.y;
        }
    }

    if target != state.offset {
        state.animate_to(
            target,
            SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS,
            EasingCurve::EaseInOut,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::ArrowKeyModifier;
    use super::KeyboardIncrementCalculator;
    use super::ScrollIncrementDetails;
    use super::ScrollIncrementType;
    use super::accepts_keyboard;
    use super::arrow_modifier_for;
    use super::arrow_modifier_held;
    use super::directional_increment;
    use super::intent_delta;
    use crate::scroll::AxisDirection;
    use crate::scroll::ScrollMetricsSnapshot;
    use crate::scroll::ScrollPhysics;
    use crate::scroll::ScrollPlatform;
    use crate::scroll::ScrollViewState;
    use bevy::input::ButtonInput;
    use bevy::input::keyboard::KeyCode;
    use bevy::math::Vec2;

    fn state(axis_direction: AxisDirection, axis: crate::scroll::ScrollAxis) -> ScrollViewState {
        ScrollViewState {
            axis,
            axis_direction,
            offset: Vec2::new(0.0, 200.0),
            viewport_extent: Vec2::new(300.0, 200.0),
            content_extent: Vec2::new(1_000.0, 1_000.0),
            ..ScrollViewState::default()
        }
    }

    fn metrics(state: &ScrollViewState) -> ScrollMetricsSnapshot {
        ScrollMetricsSnapshot::from_state(state, 1.0)
    }

    #[test]
    fn directional_increment_matches_flutter_sign_and_axis_rules() {
        // Flutter `getDirectionalIncrement`
        // (`scrollable_helpers.dart:452-460`): same direction →
        // +increment, opposite → -increment, other axis → 0.
        let down = state(AxisDirection::Down, crate::scroll::ScrollAxis::Vertical);
        let m = metrics(&down);
        assert_eq!(
            directional_increment(
                AxisDirection::Down,
                ScrollIncrementType::Line,
                &down,
                m,
                None
            ),
            50.0
        );
        assert_eq!(
            directional_increment(AxisDirection::Up, ScrollIncrementType::Line, &down, m, None),
            -50.0
        );
        assert_eq!(
            directional_increment(
                AxisDirection::Right,
                ScrollIncrementType::Line,
                &down,
                m,
                None
            ),
            0.0
        );
        // Page default: 80 % of the 200 px viewport = 160 px.
        assert_eq!(
            directional_increment(
                AxisDirection::Down,
                ScrollIncrementType::Page,
                &down,
                m,
                None
            ),
            160.0
        );

        // Reversed (Up) view: ArrowDown (Down intent) decreases.
        let up = state(AxisDirection::Up, crate::scroll::ScrollAxis::Vertical);
        assert_eq!(
            directional_increment(
                AxisDirection::Down,
                ScrollIncrementType::Line,
                &up,
                metrics(&up),
                None
            ),
            -50.0
        );
        assert_eq!(
            directional_increment(
                AxisDirection::Up,
                ScrollIncrementType::Line,
                &up,
                metrics(&up),
                None
            ),
            50.0
        );

        // Horizontal view: page uses the x viewport (300 * 0.8).
        let right = state(AxisDirection::Right, crate::scroll::ScrollAxis::Horizontal);
        assert_eq!(
            directional_increment(
                AxisDirection::Right,
                ScrollIncrementType::Page,
                &right,
                metrics(&right),
                None
            ),
            240.0
        );
        assert_eq!(
            directional_increment(
                AxisDirection::Down,
                ScrollIncrementType::Page,
                &right,
                metrics(&right),
                None
            ),
            0.0
        );
    }

    #[test]
    fn calculator_overrides_and_sanitizes() {
        let down = state(AxisDirection::Down, crate::scroll::ScrollAxis::Vertical);
        let m = metrics(&down);
        let custom = KeyboardIncrementCalculator::new(|details: ScrollIncrementDetails| {
            match details.increment_type {
                ScrollIncrementType::Line => 25.0,
                ScrollIncrementType::Page => details.metrics.viewport.y,
            }
        });
        assert_eq!(
            directional_increment(
                AxisDirection::Down,
                ScrollIncrementType::Line,
                &down,
                m,
                Some(&custom)
            ),
            25.0
        );
        assert_eq!(
            directional_increment(
                AxisDirection::Up,
                ScrollIncrementType::Page,
                &down,
                m,
                Some(&custom)
            ),
            -200.0
        );
        // Non-finite calculator output falls back to the default.
        let broken = KeyboardIncrementCalculator::new(|_| f32::NAN);
        assert_eq!(
            directional_increment(
                AxisDirection::Down,
                ScrollIncrementType::Line,
                &down,
                m,
                Some(&broken)
            ),
            50.0
        );
    }

    #[test]
    fn intent_delta_places_on_intent_axis() {
        assert_eq!(
            intent_delta(AxisDirection::Down, 50.0),
            Vec2::new(0.0, 50.0)
        );
        assert_eq!(
            intent_delta(AxisDirection::Left, -50.0),
            Vec2::new(-50.0, 0.0)
        );
    }

    #[test]
    fn arrow_modifier_mapping_matches_flutter_shortcuts() {
        // `widgets/app.dart`: Ctrl group (android/fuchsia/linux/
        // windows), Meta group (iOS/macOS), plain when unstamped.
        assert_eq!(arrow_modifier_for(None), ArrowKeyModifier::None);
        for platform in [
            ScrollPlatform::Windows,
            ScrollPlatform::Linux,
            ScrollPlatform::Android,
            ScrollPlatform::Fuchsia,
        ] {
            assert_eq!(
                arrow_modifier_for(Some(platform)),
                ArrowKeyModifier::Control,
                "{platform:?}"
            );
        }
        for platform in [ScrollPlatform::MacOs, ScrollPlatform::Ios] {
            assert_eq!(
                arrow_modifier_for(Some(platform)),
                ArrowKeyModifier::Meta,
                "{platform:?}"
            );
        }

        let mut keys = ButtonInput::<KeyCode>::default();
        assert!(arrow_modifier_held(None, &keys));
        assert!(!arrow_modifier_held(Some(ScrollPlatform::Windows), &keys));
        keys.press(KeyCode::ControlRight);
        assert!(arrow_modifier_held(Some(ScrollPlatform::Windows), &keys));
        assert!(!arrow_modifier_held(Some(ScrollPlatform::MacOs), &keys));
        keys.release(KeyCode::ControlRight);
        keys.press(KeyCode::SuperLeft);
        assert!(arrow_modifier_held(Some(ScrollPlatform::MacOs), &keys));
    }

    #[test]
    fn accepts_keyboard_gates_never_and_fits_content() {
        // Measured fits-content (viewport == content): refused.
        let mut fits = state(AxisDirection::Down, crate::scroll::ScrollAxis::Vertical);
        fits.offset = Vec2::ZERO;
        fits.content_extent = fits.viewport_extent;
        fits.measured_extents = crate::scroll::ScrollExtentsMeasured {
            viewport_x: true,
            viewport_y: true,
            content_x: true,
            content_y: true,
        };
        assert!(!accepts_keyboard(&fits));
        // Always-scrollable fits: accepted.
        fits.always_scrollable = true;
        assert!(accepts_keyboard(&fits));
        // NeverScrollable: refused even with range.
        let mut never = state(AxisDirection::Down, crate::scroll::ScrollAxis::Vertical);
        never.physics = ScrollPhysics::NeverScrollable;
        assert!(!accepts_keyboard(&never));
        // Scrollable with range: accepted.
        let roomy = state(AxisDirection::Down, crate::scroll::ScrollAxis::Vertical);
        assert!(roomy.should_accept_user_offset());
        assert!(accepts_keyboard(&roomy));
    }
}
