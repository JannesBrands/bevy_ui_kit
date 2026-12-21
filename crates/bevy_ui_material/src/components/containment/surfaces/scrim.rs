//! Modal scrim helpers shared by dialogs and sheets.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use crate::components::containment::insets_to_rect;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::core::layout::{Md3EdgeInsets, Md3ZLayer};
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ecs::world::DeferredWorld;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::ui::{
    AlignItems, BackgroundColor, Display, FlexDirection, JustifyContent, Node, PositionType, Val,
    ZIndex,
};
use bevy::ui_widgets::{ModalDialogBarrier, RequestClose};
use bevy_ui_foundation::{
    AnimatedOpacityState, AnimatedPaddingState, AnimatedPrimitiveCompleted,
    DisplayFeatureSubScreenNode, EasingCurve, MediaQueryData, MediaQueryDataComponent,
    MotionDriver, SpringScalar, TextDirection, TimedCurve, UiDirectionality, UiOpacity,
};

/// Opacity of the M3 scrim token (`ColorScheme.scrim` at 32 %).
///
/// Side sheets keep using it as their modal barrier default, as does
/// the modal navigation rail. The Flutter *routes* do not: dialogs,
/// modal drawers, and modal bottom sheets default their barriers to
/// `Colors.black54` (0.54) instead — see [`DIALOG_BARRIER_ALPHA`],
/// `NAVIGATION_DRAWER_SCRIM_OPACITY` (`drawer.dart:694`), and
/// `BOTTOM_SHEET_BARRIER_ALPHA` (`bottom_sheet.dart:1106`) (md-nav
/// WP-21-1, NAV-02).
pub const MODAL_SCRIM_ALPHA: f32 = 0.32;

/// Opacity of the barrier behind a modal dialog.
///
/// Source: Flutter `DialogRoute` defaults its `barrierColor` to
/// `Colors.black54` (`dialog.dart:1824`), and the `showDialog` fallback
/// chain ends at the same colour (`dialog.dart:1654-1658`) — black at
/// 54 % opacity, not the M3 scrim token's 32 %
/// ([`MODAL_SCRIM_ALPHA`], still the side-sheet/rail token; drawer and
/// bottom-sheet routes now default to black54 as well, NAV-02). Hosts
/// override it per dialog via `Md3Dialog::barrier_color`.
pub const DIALOG_BARRIER_ALPHA: f32 = 0.54;

/// Duration of the dialog surface/barrier fade in seconds.
///
/// Source: Flutter `DialogRoute` uses a 150 ms transition in both directions
/// (`dialog.dart` `transitionDuration`/`reverseTransitionDuration`).
pub(crate) const DIALOG_FADE_SECS: f32 = 0.150;

/// Duration of the dialog inset-padding animation in seconds.
///
/// Source: Flutter `Dialog.insetAnimationDuration` defaults to 100 ms
/// (`dialog.dart:77`).
pub(crate) const DIALOG_INSET_ANIMATION_SECS: f32 = 0.100;

/// Cubic-bezier control points of Flutter's `Curves.decelerate`
/// (`Cubic(0.0, 0.0, 0.2, 1.0)`), the default `insetAnimationCurve`.
pub(crate) const DIALOG_INSET_CURVE_POINTS: [f32; 4] = [0.0, 0.0, 0.2, 1.0];

/// Default dialog inset-animation curve: Flutter's `Curves.decelerate`
/// (`Dialog.insetAnimationCurve`, `dialog.dart:78,96`).
pub(crate) const DIALOG_INSET_DEFAULT_CURVE: EasingCurve =
    EasingCurve::Cubic(DIALOG_INSET_CURVE_POINTS);

/// Builds the animated opacity state shared by modal scrims.
///
/// M3 dialogs and modal sheets fade the barrier on the same clock as their
/// surface (Flutter `DialogRoute`/`ModalBottomSheetRoute` drive the barrier
/// from the route animation). Foundation's `UiFoundationPlugin` already
/// registers the animated-primitive step systems,
/// which advance [`AnimatedOpacityState`] and write [`UiOpacity`] every
/// frame; dismissal observers retarget the timed curve and
/// [`on_md3_scrim_transition_completed`] collapses the node to
/// `Display::None` when the fade reaches zero. Reduced Motion is honored by
/// the same runtime through [`UiMotionConfig`](bevy_ui_foundation::UiMotionConfig),
/// which `Md3CorePlugin` mirrors from [`Md3Theme::reduced_motion`]
/// (`src/lib.rs:239-247`), and by the zero durations the observers pass under
/// Reduced Motion. A freshly spawned scrim starts settled, so an
/// initially-present surface never fades its barrier in on the spawn frame.
pub(crate) fn md3_scrim_visibility(visible: bool) -> (AnimatedOpacityState, UiOpacity) {
    let opacity = if visible { 1.0 } else { 0.0 };
    (
        AnimatedOpacityState {
            opacity: SpringScalar::new(opacity),
            timed: None,
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        },
        UiOpacity(opacity),
    )
}

/// Builds the dialog scrim visibility for a freshly spawned dialog.
///
/// Unlike [`md3_scrim_visibility`] (settled, used by sheets), an initially
/// open dialog plays Flutter's `DialogRoute` entry fade: the barrier starts
/// at opacity 0 and fades in over [`DIALOG_FADE_SECS`] with `easeOut`
/// (`dialog.dart` `transitionDuration`), synchronised with the surface.
/// Reduced Motion collapses the duration to zero via [`md3_dialog_fade`].
pub(crate) fn md3_dialog_scrim_entry_visibility(
    visible: bool,
    reduced_motion: bool,
) -> (AnimatedOpacityState, UiOpacity) {
    if !visible {
        return md3_scrim_visibility(false);
    }
    let (duration_secs, curve) = md3_dialog_fade(reduced_motion);
    let mut spring = SpringScalar::new(0.0);
    spring.target = 1.0;
    (
        AnimatedOpacityState {
            opacity: spring,
            timed: Some(TimedCurve::new(0.0, 1.0, duration_secs, curve)),
            driver: MotionDriver::default(),
            emit_on_end: true,
            timed_pending: false,
        },
        UiOpacity(0.0),
    )
}

/// Returns the dialog inset-animation duration for a dialog kind.
///
/// Source: Flutter `Dialog.insetAnimationDuration` defaults to 100 ms for
/// basic dialogs and `Duration.zero` for full-screen dialogs
/// (`dialog.dart:91-107`).
pub(crate) const fn md3_dialog_inset_duration_secs(full_screen: bool) -> f32 {
    if full_screen {
        0.0
    } else {
        DIALOG_INSET_ANIMATION_SECS
    }
}

/// Builds the animated padding state for a modal scrim.
///
/// The springs start settled at `inset`, so the authored scrim padding is
/// rendered unchanged until a host retargets [`Md3DialogInsetPadding`], which
/// animates the edges over [`DIALOG_INSET_ANIMATION_SECS`] with
/// `Curves.decelerate` (Flutter's `AnimatedPadding`, `dialog.dart:306-310`).
pub(crate) fn md3_scrim_padding(inset: Md3EdgeInsets) -> AnimatedPaddingState {
    let mut state = AnimatedPaddingState::default();
    state.set_target_padding(insets_to_rect(inset));
    state
}

/// Resolves the dialog fade duration/curve for the current motion setting.
///
/// Flutter's `DialogRoute` uses 150 ms with `Curves.easeOut`
/// (cubic-bezier `(0, 0, 0.58, 1)`) in both directions. Under Reduced Motion
/// the duration collapses to zero so the primitives step snaps the fade in
/// the first frame.
pub(crate) const fn md3_dialog_fade(reduced_motion: bool) -> (f32, EasingCurve) {
    if reduced_motion {
        (0.0, EasingCurve::EaseOut)
    } else {
        (DIALOG_FADE_SECS, EasingCurve::EaseOut)
    }
}

/// Collapses a modal scrim node once its exit fade completes.
///
/// Registered on every modal scrim this crate spawns. The observer ignores
/// completions of other timed properties on the scrim (inset padding) and
/// only hides the node when the opacity fade itself reached zero.
pub(crate) fn on_md3_scrim_transition_completed(
    completed: On<AnimatedPrimitiveCompleted>,
    scrims: Query<&Md3ModalScrim>,
    opacities: Query<&AnimatedOpacityState>,
    mut nodes: Query<&mut Node>,
) {
    let scrim = completed.entity;
    if scrims.get(scrim).is_err() {
        return;
    }
    let faded_out = opacities.get(scrim).is_ok_and(|opacity| {
        opacity
            .timed
            .as_ref()
            .is_some_and(|timed| timed.completed && timed.to <= f32::EPSILON)
            && opacity.value() <= 0.001
    });
    if faded_out && let Ok(mut node) = nodes.get_mut(scrim) {
        node.display = Display::None;
    }
}

/// Animated inset padding of a dialog, mirroring Flutter's `AnimatedPadding`.
///
/// Flutter wraps the dialog child in
/// `AnimatedPadding(padding: insetPadding, duration: 100 ms, curve:
/// Curves.decelerate)` (`dialog.dart:306-310`); when the effective inset
/// changes (for example with the view insets) the padding animates instead
/// of jumping. This component carries that state on the dialog surface:
/// inserting a replacement whose [`Self::target`] differs retargets the
/// scrim's [`AnimatedPaddingState`] over [`Self::duration_secs`] with
/// [`Self::curve`] (see `sync_dialog_inset_padding_on_insert`), and Reduced
/// Motion snaps through `UiMotionConfig`. The spawn path seeds
/// `current == target`, so a freshly presented dialog renders at its
/// authored inset without an entry jump, exactly like Flutter's first
/// `AnimatedPadding` frame.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(on_insert = sync_dialog_inset_padding_on_insert)]
pub struct Md3DialogInsetPadding {
    /// Inset currently being rendered (the animation's logical target once a
    /// retarget starts; the primitives padding state owns the live value).
    pub current: Md3EdgeInsets,
    /// Requested inset the scrim padding animates towards.
    pub target: Md3EdgeInsets,
    /// Inset-animation duration in seconds (0 ms for full-screen dialogs,
    /// 100 ms for basic dialogs).
    pub duration_secs: f32,
    /// Inset-animation curve (Flutter's `insetAnimationCurve`); defaults to
    /// `Curves.decelerate` (`Cubic(0.0, 0.0, 0.2, 1.0)`).
    pub curve: EasingCurve,
}

impl Md3DialogInsetPadding {
    /// Creates a settled inset state pinned at `inset`.
    #[must_use]
    pub const fn new(inset: Md3EdgeInsets) -> Self {
        Self {
            current: inset,
            target: inset,
            duration_secs: DIALOG_INSET_ANIMATION_SECS,
            curve: DIALOG_INSET_DEFAULT_CURVE,
        }
    }

    /// Creates an inset state for a dialog kind; full-screen dialogs snap
    /// (0 ms) because Flutter's full-screen `insetAnimationDuration` is
    /// `Duration.zero` (`dialog.dart:91-107`).
    #[must_use]
    pub const fn for_kind(inset: Md3EdgeInsets, full_screen: bool) -> Self {
        Self {
            current: inset,
            target: inset,
            duration_secs: md3_dialog_inset_duration_secs(full_screen),
            curve: DIALOG_INSET_DEFAULT_CURVE,
        }
    }

    /// Creates an inset state requesting `target`; the insert hook animates
    /// the scrim padding from its currently rendered value towards it.
    #[must_use]
    pub const fn with_target(target: Md3EdgeInsets) -> Self {
        Self {
            current: target,
            target,
            duration_secs: DIALOG_INSET_ANIMATION_SECS,
            curve: DIALOG_INSET_DEFAULT_CURVE,
        }
    }

    /// Returns a copy requesting `target`, preserving this state's
    /// inset-animation duration and curve.
    ///
    /// The viewport sync uses it so a keyboard/safe-area retarget animates
    /// on the dialog's own `insetAnimationDuration`/`insetAnimationCurve`
    /// clock instead of resetting to the basic-dialog defaults.
    #[must_use]
    pub const fn retargeted(self, target: Md3EdgeInsets) -> Self {
        Self {
            current: target,
            target,
            duration_secs: self.duration_secs,
            curve: self.curve,
        }
    }

    /// Returns a copy with an explicit inset-animation duration in seconds.
    ///
    /// Non-finite or negative durations collapse to 0 (snap).
    #[must_use]
    pub const fn with_duration_secs(mut self, duration_secs: f32) -> Self {
        self.duration_secs = if duration_secs.is_finite() && duration_secs > 0.0 {
            duration_secs
        } else {
            0.0
        };
        self
    }

    /// Returns a copy with an explicit inset-animation curve.
    ///
    /// Mirrors Flutter's `Dialog.insetAnimationCurve` (`dialog.dart:78,96`),
    /// which defaults to `Curves.decelerate` for both dialog kinds.
    #[must_use]
    pub const fn with_curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }
}

/// Retargets the parent scrim's animated padding when a dialog's inset state
/// is inserted or replaced.
fn sync_dialog_inset_padding_on_insert(mut world: DeferredWorld, context: HookContext) {
    let Some(inset) = world.get::<Md3DialogInsetPadding>(context.entity).copied() else {
        return;
    };
    // Keep `current` in step with the requested target: the primitives
    // padding state owns the live rendered value, and `current` is the
    // logical inset the next retarget starts from.
    if let Some(mut inset_state) = world.get_mut::<Md3DialogInsetPadding>(context.entity) {
        inset_state.current = inset.target;
    }
    // The route's DisplayFeatureSubScreen wrapper may sit between the
    // dialog surface and its scrim (ADAPT-29): walk up to the owning
    // scrim instead of assuming the direct parent.
    let mut current = world.get::<ChildOf>(context.entity).map(ChildOf::parent);
    let mut owner = None;
    while let Some(candidate) = current {
        if world.get::<Md3ModalScrim>(candidate).is_some() {
            owner = Some(candidate);
            break;
        }
        current = world.get::<ChildOf>(candidate).map(ChildOf::parent);
    }
    let Some(scrim) = owner else {
        return;
    };
    if let Some(mut padding) = world.get_mut::<AnimatedPaddingState>(scrim) {
        let duration_secs = if inset.duration_secs.is_finite() && inset.duration_secs > 0.0 {
            inset.duration_secs
        } else {
            0.0
        };
        padding.set_timed_padding(insets_to_rect(inset.target), duration_secs, inset.curve);
    }
}

/// Returns the surface visibility guard for an initially open/closed surface.
///
/// The `bevy_ui` layout bridge rewrites `Node::display` to
/// [`Display::Flex`](Display::Flex) whenever an [`Md3LayoutSpec`] is added
/// (`src/backend/bevy_ui/apply.rs:54-56`), which would re-show a dialog or
/// sheet that was spawned closed. `Visibility` is not owned by the bridge and
/// is respected by both UI extraction and picking
/// (`bevy_ui-0.20.1/src/picking_backend.rs:92`), so it remains the authoritative
/// "this surface is not on screen" flag for the spawn frame.
pub(crate) const fn md3_surface_visibility(visible: bool) -> Visibility {
    if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    }
}

/// Marker and back-reference for the scrim behind a modal surface.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ModalScrim {
    /// The modal surface the scrim belongs to.
    pub target: Entity,
}

impl Md3ModalScrim {
    /// Creates a scrim back-reference for `target`.
    #[must_use]
    pub const fn new(target: Entity) -> Self {
        Self { target }
    }
}

/// Bookkeeping for a pointer press that landed on a modal barrier.
///
/// `bevy_ui_widgets` turns a barrier press into a [`RequestClose`] that is
/// queued behind the current pointer dispatch, so by the time the close request
/// is observed it is indistinguishable from the `Escape` request the barrier
/// raises from a bubbling `FocusedInput`. The flag is written by
/// [`record_md3_barrier_press`] while the press is still being dispatched and
/// lets the close observer attribute the request to the pointer.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3BarrierPressPending {
    /// Whether a barrier press is waiting for its queued close request.
    pub pending: bool,
}

/// Records a pointer press on a modal barrier for the queued [`RequestClose`].
pub(crate) fn record_md3_barrier_press(
    press: On<PointerPress>,
    mut barriers: Query<&mut Md3BarrierPressPending>,
) {
    if let Ok(mut barrier) = barriers.get_mut(press.entity) {
        barrier.pending = true;
    }
}

/// Consumes the pending barrier press flag for `entity`.
///
/// Returns `true` when the close request belongs to a scrim press and the flag
/// is cleared, and `false` for a keyboard request.
pub(crate) fn take_md3_barrier_press(
    entity: Entity,
    barriers: &mut Query<&mut Md3BarrierPressPending>,
) -> bool {
    let Ok(mut barrier) = barriers.get_mut(entity) else {
        return false;
    };
    let pending = barrier.pending;
    barrier.pending = false;
    pending
}

/// Dismissal gates of a modal surface behind an [`Md3ModalScrim`].
///
/// Implemented by the dialog state (independent barrier/Escape gates) and
/// the sheet state (a single `dismissible` flag); the shared scrim observer
/// trio below drives both through this trait so the scrim spawn and the
/// [`Activate`]/click/`RequestClose` handling exist exactly once.
pub(crate) trait Md3ModalState:
    Component<Mutability = bevy::ecs::component::Mutable>
{
    /// Whether the surface is currently presented.
    fn modal_is_present(&self) -> bool;
    /// Whether `reason` may dismiss the surface.
    fn modal_can_dismiss(&self, reason: DismissReason) -> bool;
}

/// Dismisses the modal surface behind a scrim when its gates allow it.
///
/// Every dismissal path (semantic `Activate`, pointer click, stock barrier)
/// funnels into the shared [`Md3Dismissed`] event; the surface's own
/// dismissal observer owns the visual transition.
fn dismiss_modal_from_scrim<S: Md3ModalState>(
    target: Entity,
    reason: DismissReason,
    states: &Query<&mut S>,
    commands: &mut Commands,
) {
    let Ok(state) = states.get(target) else {
        return;
    };
    if !state.modal_is_present() || !state.modal_can_dismiss(reason) {
        return;
    }
    commands.trigger(Md3Dismissed {
        entity: target,
        reason,
    });
}

/// Semantic [`Activate`] dismissal for a modal scrim of state type `S`.
fn on_md3_modal_scrim_activated<S: Md3ModalState>(
    activate: On<Activate>,
    scrims: Query<&Md3ModalScrim>,
    states: Query<&mut S>,
    mut commands: Commands,
) {
    let Ok(scrim) = scrims.get(activate.entity) else {
        return;
    };
    dismiss_modal_from_scrim(
        scrim.target,
        DismissReason::OutsideClick,
        &states,
        &mut commands,
    );
}

/// Pointer-click dismissal for a modal scrim of state type `S`.
///
/// A click targeting the scrim itself, or its route wrapper (the direct
/// `DisplayFeatureSubScreen` child, F41), counts as a barrier click; clicks
/// bubbling from the surface content are contained by
/// [`contain_modal_pointer_click`].
fn on_md3_modal_scrim_clicked<S: Md3ModalState>(
    click: On<PointerClick>,
    scrims: Query<&Md3ModalScrim>,
    routes: Query<(), With<Md3RouteDisplayFeatureSubScreen>>,
    parents: Query<&ChildOf>,
    states: Query<&mut S>,
    mut commands: Commands,
) {
    let target = click.original_event_target();
    let target_is_barrier = target == click.entity
        || (routes.contains(target)
            && parents
                .get(target)
                .is_ok_and(|parent| parent.parent() == click.entity));
    if !target_is_barrier {
        return;
    }
    let Ok(scrim) = scrims.get(click.entity) else {
        return;
    };
    dismiss_modal_from_scrim(
        scrim.target,
        DismissReason::OutsideClick,
        &states,
        &mut commands,
    );
}

/// Stock-barrier `RequestClose` dismissal for a modal scrim of state `S`.
///
/// A queued barrier press maps to [`DismissReason::OutsideClick`]; every
/// other request is the keyboard `Escape`.
fn on_md3_modal_request_close<S: Md3ModalState>(
    request: On<RequestClose>,
    scrims: Query<&Md3ModalScrim>,
    mut barriers: Query<&mut Md3BarrierPressPending>,
    states: Query<&mut S>,
    mut commands: Commands,
) {
    let Ok(scrim) = scrims.get(request.source) else {
        return;
    };
    let pressed = take_md3_barrier_press(request.source, &mut barriers);
    let reason = if pressed {
        DismissReason::OutsideClick
    } else {
        DismissReason::Escape
    };
    dismiss_modal_from_scrim(scrim.target, reason, &states, &mut commands);
}

/// Stops a pointer press on modal surface content from bubbling to the scrim.
pub(crate) fn contain_modal_pointer_press(mut press: On<PointerPress>) {
    press.propagate(false);
}

/// Stops a pointer click on modal surface content from bubbling to the scrim.
pub(crate) fn contain_modal_pointer_click(mut click: On<PointerClick>) {
    click.propagate(false);
}

/// Marker of the Foundation `DisplayFeatureSubScreen` wrapper that every
/// modal route content subtree sits under (ADAPT-29).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3RouteDisplayFeatureSubScreen;

/// Flex placement of a modal route's `DisplayFeatureSubScreen` wrapper.
///
/// Flutter's route wrapper is a `Padding` that constrains its child to the
/// selected sub-screen. Dialogs align on the row scrim axes; modal sheets
/// are in-flow flex children docked to their edge (F40), so the wrapper's
/// sub-screen padding bounds the sheet's layout box directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3RouteLayout {
    /// Flex direction of the route wrapper.
    pub(crate) flex_direction: FlexDirection,
    /// Main-axis placement of the visible surface.
    pub(crate) justify_content: JustifyContent,
    /// Cross-axis placement of the visible surface.
    pub(crate) align_items: AlignItems,
}

impl Md3RouteLayout {
    /// Route placement matching a dialog alignment (row scrim axes).
    #[must_use]
    pub(crate) const fn dialog(justify_content: JustifyContent, align_items: AlignItems) -> Self {
        Self {
            flex_direction: FlexDirection::Row,
            justify_content,
            align_items,
        }
    }

    /// Bottom sheet docked to the bottom edge of the sub-screen.
    #[must_use]
    pub(crate) const fn bottom_sheet() -> Self {
        Self {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::FlexStart,
        }
    }

    /// Side sheet docked to the leading or trailing edge of the sub-screen.
    #[must_use]
    pub(crate) const fn side_sheet(leading: bool) -> Self {
        Self {
            flex_direction: FlexDirection::Row,
            justify_content: if leading {
                JustifyContent::FlexStart
            } else {
                JustifyContent::FlexEnd
            },
            align_items: AlignItems::Stretch,
        }
    }
}

/// Maps the Material layout direction onto the foundation text direction.
const fn route_text_direction(direction: LayoutDirection) -> TextDirection {
    match direction {
        LayoutDirection::Ltr => TextDirection::Ltr,
        LayoutDirection::Rtl => TextDirection::Rtl,
    }
}

/// Finds the owning [`Md3ModalScrim`] ancestor of `entity`, skipping the
/// route's `DisplayFeatureSubScreen` wrapper (ADAPT-29).
pub(crate) fn nearest_modal_scrim(
    entity: Entity,
    parents: &Query<&ChildOf>,
    scrims: &Query<&Md3ModalScrim>,
) -> Option<Entity> {
    let mut current = parents.get(entity).ok().map(ChildOf::parent);
    while let Some(candidate) = current {
        if scrims.contains(candidate) {
            return Some(candidate);
        }
        current = parents.get(candidate).ok().map(ChildOf::parent);
    }
    None
}

/// Keeps the route wrapper's directional fallback in step with the
/// active Material theme direction.
///
/// Flutter's `DialogRoute`/`ModalBottomSheetRoute` inherit the caller's
/// `Directionality`; the Bevy route wrapper captures the theme
/// direction at spawn and this system republishes live theme flips
/// (so a runtime LTR<->RTL change repads the route in place, ADAPT-29).
pub(crate) fn sync_md3_route_directionality_system(
    theme: Option<Res<Md3Theme>>,
    mut routes: Query<
        (&mut UiDirectionality, &mut DisplayFeatureSubScreenNode),
        With<Md3RouteDisplayFeatureSubScreen>,
    >,
) {
    let Some(theme) = theme else {
        return;
    };
    let direction = route_text_direction(theme.direction);
    for (mut ui_direction, mut node) in &mut routes {
        if ui_direction.direction != direction {
            ui_direction.direction = direction;
        }
        if node.direction != Some(direction) {
            node.direction = Some(direction);
        }
    }
}

/// Spawns a modal scrim plus the surface inside it and returns the surface.
///
/// Shared by dialogs and modal sheets: the scrim tuple (barrier marker,
/// press bookkeeping, animated opacity/padding, blocking pickable node on
/// the modal layer, accessibility label) and the observer trio are
/// identical, only the visibility seed, inset padding, flex placement,
/// barrier colour, label, route anchor/direction, and the spawned
/// surface differ. The surface spawn closure runs inside the route's
/// Foundation [`DisplayFeatureSubScreenNode`] wrapper (ADAPT-29), so the
/// wrapper's padding places the content in the display sub-screen and
/// its published [`MediaQueryDataComponent`] carries the
/// `remove_display_features`-reduced child query; the wrapper flex
/// placement comes from `route_layout` (in-flow sheet docking, F40) and
/// the wrapper is [`Pickable::IGNORE`] so barrier hits fall through to
/// the scrim (F41). [`Md3ModalScrim::target`] is still wired to the
/// surface entity afterwards.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the shared modal scrim carries the full route placement surface (visibility, inset, alignment, barrier colour, label, anchor, direction)"
)]
pub(crate) fn spawn_modal_scrim<S, F>(
    parent: &mut ChildSpawnerCommands<'_>,
    visible: bool,
    visibility: (AnimatedOpacityState, UiOpacity),
    inset: Md3EdgeInsets,
    justify_content: JustifyContent,
    align_items: AlignItems,
    background: Color,
    label: String,
    anchor_point: Option<Vec2>,
    direction: LayoutDirection,
    route_layout: Md3RouteLayout,
    spawn_surface: F,
) -> Entity
where
    S: Md3ModalState,
    F: FnOnce(&mut ChildSpawnerCommands<'_>) -> Entity,
{
    let mut overlay = parent.spawn((
        Md3ModalScrim {
            target: Entity::PLACEHOLDER,
        },
        Md3BarrierPressPending::default(),
        visibility,
        md3_scrim_padding(inset),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content,
            align_items,
            padding: insets_to_rect(inset),
            display: if visible {
                Display::Flex
            } else {
                Display::None
            },
            ..Node::default()
        },
        BackgroundColor(background),
        Pickable {
            should_block_lower: true,
            is_hoverable: true,
        },
        ZIndex(Md3ZLayer::ModalScrim.z_index()),
        Md3A11yMeta::new(Md3A11yRole::Generic).with_label(label),
    ));
    // A surface spawned closed/hidden must not install the stock modal
    // barrier (it would trap focus and log `NoFocusableEntities` at
    // rest); the surface's opened observer reinstalls it on open and
    // the dismissed observer removes it again.
    if visible {
        overlay.insert(ModalDialogBarrier);
    }
    overlay.observe(on_md3_modal_scrim_activated::<S>);
    overlay.observe(on_md3_modal_scrim_clicked::<S>);
    overlay.observe(on_md3_modal_request_close::<S>);
    overlay.observe(record_md3_barrier_press);
    overlay.observe(on_md3_scrim_transition_completed);

    let text_direction = route_text_direction(direction);
    let mut route_node = DisplayFeatureSubScreenNode::new();
    route_node.anchor_point = anchor_point;
    route_node.direction = Some(text_direction);
    let mut surface = Entity::PLACEHOLDER;
    overlay.with_children(|child| {
        child
            .spawn((
                Md3RouteDisplayFeatureSubScreen,
                route_node,
                MediaQueryDataComponent::new(MediaQueryData::default()),
                UiDirectionality::new(text_direction),
                Pickable::IGNORE,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: route_layout.flex_direction,
                    justify_content: route_layout.justify_content,
                    align_items: route_layout.align_items,
                    ..Node::default()
                },
            ))
            .with_children(|route| {
                surface = spawn_surface(route);
            });
    });
    overlay.insert(Md3ModalScrim { target: surface });
    surface
}
