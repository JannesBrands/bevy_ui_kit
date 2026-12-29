//! Modal scrim helpers shared by dialogs and sheets.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use crate::components::containment::insets_to_rect;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::core::layout::{Md3EdgeInsets, Md3ZLayer};
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::srgb_matched_alpha;
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use bevy::camera::visibility::Visibility;
use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::ecs::world::DeferredWorld;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, Display, FlexDirection, JustifyContent, Node, PositionType, Val,
    ZIndex,
};
use bevy::ui_widgets::{ModalDialogBarrier, RequestClose};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    AnimatedOpacityState, AnimatedPaddingState, AnimatedPrimitiveCompleted, ClipCornerOccluder,
    DisplayFeatureSubScreenNode, EasingCurve, MediaQueryData, MediaQueryDataComponent,
    MotionDriver, SpringScalar, TextDirection, TimedCurve, UiDirectionality, UiOpacity,
};

/// Opacity of the M3 scrim token (`ColorScheme.scrim` at 32 %).
///
/// Side sheets keep using it as their modal barrier default, as does
/// the modal navigation rail.
///
/// The Flutter *show* APIs resolve their M3 defaults to the scrim
/// token at this same 32 % nominal — see [`DIALOG_BARRIER_ALPHA`],
/// `NAVIGATION_DRAWER_SCRIM_OPACITY`, and `BOTTOM_SHEET_BARRIER_ALPHA`.
pub const MODAL_SCRIM_ALPHA: f32 = 0.32;

/// Nominal opacity of the barrier behind a modal dialog.
///
/// Source: Flutter's `showDialog` fallback chain resolves an unset
/// barrier colour to the M3 dialog default
/// `colorScheme.scrim.withOpacity(0.32)` (`dialog.dart:1733-1739`,
/// `generated/dialog_defaults_m3.g.dart:36`) — the scheme scrim token
/// (opaque black unless the scheme overrides it) at 32 %, the same
/// nominal as [`MODAL_SCRIM_ALPHA`]. `Colors.black54` is only the
/// Material 2 fallback in that chain and the constructor default of a
/// directly built `DialogRoute` (`dialog.dart:1906`), neither of which
/// this widget models.
///
/// The nominal is *not* the painted alpha: Bevy composites in linear
/// space, so the painted alpha is re-solved against the scheme surface
/// (and re-solved again on a theme switch) — black at a nominal 0.32 over the light
/// scheme surface (253, 247, 255) paints Flutter's composite
/// (172, 168, 173) only at a linear alpha of about 0.58, and over the
/// dark surface (20, 18, 24) at about 0.40.
///
/// Hosts override it per dialog via `Md3Dialog::barrier_color`; an
/// explicit colour keeps its authored alpha verbatim.
pub const DIALOG_BARRIER_ALPHA: f32 = 0.32;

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

/// Builds the settled opacity state of a freshly spawned modal scrim or sheet.
///
/// M3 dialogs and modal sheets fade the barrier on the same clock as their
/// surface (Flutter `DialogRoute`/`ModalBottomSheetRoute` drive the barrier
/// from the route animation).
///
/// Foundation's `UiFoundationPlugin` already registers the animated-primitive
/// step systems, which advance [`AnimatedOpacityState`] and write
/// [`UiOpacity`] every frame.
///
/// Dismissal observers retarget the timed curve, and
/// [`on_md3_scrim_transition_completed`] collapses the node to
/// `Display::None` when the fade reaches zero.
///
/// Reduced Motion is honored by the same runtime through
/// [`UiMotionConfig`](bevy_ui_foundation::UiMotionConfig), which
/// `Md3CorePlugin` mirrors from [`Md3Theme::reduced_motion`]
/// (`src/lib.rs:239-247`), and by the zero durations the observers pass under
/// Reduced Motion.
///
/// A freshly spawned scrim starts settled, so an initially-present surface
/// never fades its barrier in on the spawn frame.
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

/// Builds the dialog scrim fade for a freshly spawned dialog.
///
/// Unlike the settled sheet visibility ([`md3_scrim_visibility`]), an
/// initially open dialog plays Flutter's route entry fade: the barrier
/// factor starts at 0 and rises over [`DIALOG_FADE_SECS`] on the
/// barrier curve `Curves.ease` (the `barrierCurve` default,
/// `widgets/routes.dart:1869`), while the surface rides `easeOut`
/// ([`md3_dialog_fade`]). Reduced Motion collapses the duration to
/// zero via [`md3_dialog_barrier_fade`].
pub(crate) fn md3_dialog_scrim_entry_fade(
    visible: bool,
    reduced_motion: bool,
    foreground: Color,
    backdrop: Color,
    nominal_alpha: f32,
    explicit: bool,
) -> Md3ScrimFade {
    if !visible {
        return Md3ScrimFade::settled(foreground, backdrop, nominal_alpha, explicit, 0.0);
    }
    let (duration_secs, curve) = md3_dialog_barrier_fade(reduced_motion);
    Md3ScrimFade {
        foreground,
        backdrop,
        nominal_alpha,
        explicit,
        curve: TimedCurve::new(0.0, 1.0, duration_secs, curve),
        pending_completion: true,
    }
}

/// Fade state of a dialog scrim, driven by background alpha instead of
/// node opacity.
///
/// Flutter animates the barrier *colour* (`AnimatedModalBarrier` over
/// a `ColorTween` from transparent, `widgets/routes.dart:2300-2317`)
/// and the surface layer (`FadeTransition`, `dialog.dart:1960-1963`)
/// as independent layers. The kit's scrim is the surface's ancestor,
/// so fading it through `UiOpacity` would multiply the surface's own
/// fade a second time (at 50 ms the surface would sit at
/// `easeOut(1/3)^2 ≈ 0.24` instead of Flutter's `easeOut(1/3) ≈ 0.49`).
/// This component therefore carries the barrier's eased factor and
/// [`sync_md3_scrim_fade_system`] writes the matching background
/// alpha; the scrim node itself never carries a fading `UiOpacity`.
///
/// Painted alpha: for the default barrier the nominal alpha is
/// re-solved at every factor so Bevy's linear blend over the scheme
/// surface equals Flutter's sRGB blend of the nominal colour at that
/// factor (see `foundations/state_layer.rs` `srgb_matched_alpha`).
/// An explicit host colour (`explicit`) keeps its authored alpha
/// verbatim at every factor, as `Md3Dialog::barrier_color` documents.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3ScrimFade {
    /// Scrim foreground colour (its alpha is replaced per factor).
    pub(crate) foreground: Color,
    /// Scheme surface solved against (the assumed backdrop).
    pub(crate) backdrop: Color,
    /// Settled nominal alpha in `[0.0, 1.0]`.
    pub(crate) nominal_alpha: f32,
    /// Whether the colour is an explicit host override (verbatim alpha).
    pub(crate) explicit: bool,
    /// Eased factor clock (`0.0` transparent .. `1.0` settled).
    pub(crate) curve: TimedCurve,
    /// Whether a completion report is still owed for this run.
    pub(crate) pending_completion: bool,
}

impl Md3ScrimFade {
    /// Creates a fade settled at `factor` (no motion owed).
    pub(crate) fn settled(
        foreground: Color,
        backdrop: Color,
        nominal_alpha: f32,
        explicit: bool,
        factor: f32,
    ) -> Self {
        Self {
            foreground,
            backdrop,
            nominal_alpha,
            explicit,
            curve: TimedCurve::settled_at(factor),
            pending_completion: false,
        }
    }

    /// Current eased factor.
    pub(crate) fn factor(&self) -> f32 {
        self.curve.value()
    }

    /// Background colour at the current factor.
    pub(crate) fn color(&self) -> Color {
        self.color_at(self.factor())
    }

    /// Background colour at `factor`: solved against the backdrop for
    /// the default barrier, verbatim alpha for an explicit colour.
    pub(crate) fn color_at(&self, factor: f32) -> Color {
        let nominal = (self.nominal_alpha * factor).clamp(0.0, 1.0);
        let alpha = if self.explicit {
            nominal
        } else {
            srgb_matched_alpha(self.foreground, self.backdrop, nominal)
        };
        self.foreground.with_alpha(alpha)
    }

    /// Retargets the factor clock from its current value over
    /// `duration_secs` with `curve` (callers pass the flipped curve
    /// for an exit run so the shape matches Flutter's barrier reverse
    /// traversal, which replays the barrier curve over the falling
    /// controller value instead of mirroring the entry shape).
    pub(crate) fn retarget(&mut self, target: f32, duration_secs: f32, curve: EasingCurve) {
        self.curve = TimedCurve::new(self.factor(), target, duration_secs, curve);
        self.pending_completion = true;
    }
}

/// Advances every active [`Md3ScrimFade`] and writes its background
/// alpha.
///
/// The immutable scan runs first: a settled fade that owes no
/// completion is never touched through `&mut`, so neither the fade
/// state nor the background colour is marked changed on idle frames
/// (and the sRGB solve does not run). Completion emits
/// `AnimatedPrimitiveCompleted` exactly once per run, which the scrim
/// completion observer turns into the `Display::None` collapse on a
/// fade-out.
pub(crate) fn sync_md3_scrim_fade_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
    mut scrims: ParamSet<(
        Query<(Entity, &Md3ScrimFade)>,
        Query<(&mut Md3ScrimFade, &mut BackgroundColor)>,
    )>,
) {
    let dt_secs = time.map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.is_some_and(|theme| theme.reduced_motion);
    let mut active = Vec::new();
    for (entity, fade) in scrims.p0().iter() {
        if !fade.curve.completed || fade.pending_completion {
            active.push(entity);
        }
    }
    for entity in active {
        let mut query = scrims.p1();
        let Ok((mut fade, mut background)) = query.get_mut(entity) else {
            continue;
        };
        let _ = fade.curve.step(dt_secs, reduced_motion);
        let color = fade.color();
        if background.0 != color {
            background.0 = color;
        }
        if fade.pending_completion && fade.curve.completed {
            fade.pending_completion = false;
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

/// Spawn-time solve state of a modal sheet scrim.
///
/// Sheet scrims settle through `UiOpacity`, so they carry no
/// [`Md3ScrimFade`]; this marker records the nominal/foreground/
/// backdrop the settled alpha was solved against so
/// [`sync_md3_scrim_theme_system`] can re-solve it when the theme
/// changes (the sheet route has no explicit-colour API, so every
/// sheet scrim is a default solve).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3SheetScrimSolve {
    /// Settled nominal alpha the background was solved from.
    pub(crate) nominal_alpha: f32,
    /// Scrim token colour solved from.
    pub(crate) foreground: Color,
    /// Scheme surface solved against.
    pub(crate) backdrop: Color,
}

impl Md3SheetScrimSolve {
    /// Creates the solve record for a freshly spawned sheet scrim.
    pub(crate) const fn new(nominal_alpha: f32, foreground: Color, backdrop: Color) -> Self {
        Self {
            nominal_alpha,
            foreground,
            backdrop,
        }
    }

    /// Settled background colour for the stored solve inputs.
    pub(crate) fn settled_color(&self) -> Color {
        self.foreground.with_alpha(srgb_matched_alpha(
            self.foreground,
            self.backdrop,
            self.nominal_alpha,
        ))
    }
}

/// Re-solves default modal scrims when the scheme changes.
///
/// A settled default alpha depends on the scheme surface (about 0.58
/// solved over the light surface, 0.40 over the dark), so a runtime
/// light/dark switch must repaint dialog and sheet scrims — and
/// their derived clip-backdrop occluders — exactly as a fresh spawn
/// in the new theme would. Explicit host colours (`Md3ScrimFade`
/// with `explicit`) and host clip backdrops are left verbatim; an
/// occluder counts as scrim-derived when it still carries the
/// scrim's previous settled colour.
///
/// The immutable scans run first; on frames where the stored
/// foreground/backdrop already match the current scheme nothing is
/// touched through `&mut`.
pub(crate) fn sync_md3_scrim_theme_system(
    theme: Option<Res<Md3Theme>>,
    mut scrims: ParamSet<(
        Query<(Entity, &Md3ScrimFade, &Md3ModalScrim)>,
        Query<(Entity, &Md3SheetScrimSolve, &Md3ModalScrim)>,
        Query<(&mut Md3ScrimFade, &mut BackgroundColor)>,
        Query<(&mut Md3SheetScrimSolve, &mut BackgroundColor)>,
        Query<&mut ClipCornerOccluder>,
        Query<&Children>,
    )>,
) {
    let Some(theme) = theme else {
        return;
    };
    let scheme = theme.color_scheme();
    let foreground = scheme.color(SemanticToken::Scrim);
    let backdrop = scheme.surface;

    // (surface, previous settled linear colour, new settled colour)
    let mut restamps: Vec<(Entity, bevy::color::LinearRgba, Color)> = Vec::new();
    let mut dialog_updates: Vec<(Entity, Color)> = Vec::new();
    for (scrim, fade, modal) in scrims.p0().iter() {
        if fade.explicit || (fade.backdrop == backdrop && fade.foreground == foreground) {
            continue;
        }
        let replacement = Md3ScrimFade {
            foreground,
            backdrop,
            ..*fade
        };
        restamps.push((
            modal.target,
            fade.color_at(1.0).to_linear(),
            replacement.color_at(1.0),
        ));
        dialog_updates.push((scrim, replacement.color()));
    }
    let mut sheet_updates: Vec<(Entity, Color)> = Vec::new();
    for (scrim, solve, modal) in scrims.p1().iter() {
        if solve.backdrop == backdrop && solve.foreground == foreground {
            continue;
        }
        let replacement = Md3SheetScrimSolve::new(solve.nominal_alpha, foreground, backdrop);
        restamps.push((
            modal.target,
            solve.settled_color().to_linear(),
            replacement.settled_color(),
        ));
        sheet_updates.push((scrim, replacement.settled_color()));
    }
    if restamps.is_empty() {
        return;
    }
    for (scrim, color) in dialog_updates {
        let mut query = scrims.p2();
        if let Ok((mut fade, mut background)) = query.get_mut(scrim) {
            fade.foreground = foreground;
            fade.backdrop = backdrop;
            if background.0 != color {
                background.0 = color;
            }
        }
    }
    for (scrim, color) in sheet_updates {
        let mut query = scrims.p3();
        if let Ok((mut solve, mut background)) = query.get_mut(scrim) {
            solve.foreground = foreground;
            solve.backdrop = backdrop;
            if background.0 != color {
                background.0 = color;
            }
        }
    }
    for (target, previous, next) in restamps {
        let children_query = scrims.p5();
        let Ok(children) = children_query.get(target) else {
            continue;
        };
        let child_entities: Vec<Entity> = children.iter().copied().collect();
        let next_linear = next.to_linear();
        for child in child_entities {
            let mut query = scrims.p4();
            if let Ok(mut occluder) = query.get_mut(child)
                && occluder.color == previous
            {
                occluder.color = next_linear;
            }
        }
    }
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

/// Resolves the dialog *barrier* fade duration/curve.
///
/// The barrier does not ride the surface's `easeOut`: Flutter drives
/// the modal barrier through `CurveTween(curve: barrierCurve)` over
/// the raw route controller (`widgets/routes.dart:2300-2317`), and
/// `barrierCurve` defaults to `Curves.ease`
/// (cubic-bezier `(0.25, 0.1, 0.25, 1)`, `widgets/routes.dart:1869`).
/// Reduced Motion collapses the duration to zero like the surface.
pub(crate) const fn md3_dialog_barrier_fade(reduced_motion: bool) -> (f32, EasingCurve) {
    if reduced_motion {
        (0.0, EasingCurve::Ease)
    } else {
        (DIALOG_FADE_SECS, EasingCurve::Ease)
    }
}

/// Cubic-bezier points of the flipped `Curves.easeOut`
/// (`(0.42, 0, 1, 1)`): a `1 -> 0` timed run on this curve replays
/// `easeOut(1 - p)`, Flutter's `CurvedAnimation` reverse shape.
pub(crate) const DIALOG_FADE_REVERSED_POINTS: [f32; 4] = [0.42, 0.0, 1.0, 1.0];

/// Cubic-bezier points of the flipped `Curves.ease`
/// (`(0.75, 0, 0.75, 0.9)`): the barrier's exit shape (see
/// [`DIALOG_FADE_REVERSED_POINTS`]).
pub(crate) const DIALOG_BARRIER_REVERSED_POINTS: [f32; 4] = [0.75, 0.0, 0.75, 0.9];

/// Collapses a modal scrim node once its exit fade completes.
///
/// Registered on every modal scrim this crate spawns. The observer ignores
/// completions of other timed properties on the scrim (inset padding) and
/// only hides the node when the opacity fade itself reached zero.
pub(crate) fn on_md3_scrim_transition_completed(
    completed: On<AnimatedPrimitiveCompleted>,
    scrims: Query<&Md3ModalScrim>,
    opacities: Query<&AnimatedOpacityState>,
    fades: Query<&Md3ScrimFade>,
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
    }) || fades.get(scrim).is_ok_and(|fade| {
        fade.curve.completed && fade.curve.to <= f32::EPSILON && fade.factor() <= 0.001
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
/// of jumping.
///
/// This component carries that state on the dialog surface: inserting a
/// replacement whose [`Self::target`] differs retargets the scrim's
/// [`AnimatedPaddingState`] over [`Self::duration_secs`] with
/// [`Self::curve`] (see `sync_dialog_inset_padding_on_insert`), and Reduced
/// Motion snaps through `UiMotionConfig`.
///
/// The spawn path seeds `current == target`, so a freshly presented dialog
/// renders at its authored inset without an entry jump, exactly like
/// Flutter's first `AnimatedPadding` frame.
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
        self.duration_secs = positive_or(duration_secs, 0.0);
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
        let duration_secs = positive_or(inset.duration_secs, 0.0);
        padding.set_timed_padding(insets_to_rect(inset.target), duration_secs, inset.curve);
    }
}

/// Returns the surface visibility guard for an initially open/closed surface.
///
/// The `bevy_ui` layout bridge rewrites `Node::display` to
/// [`Display::Flex`](Display::Flex) whenever an [`Md3LayoutSpec`] is added
/// (`src/backend/bevy_ui/apply.rs:54-56`), which would re-show a dialog or
/// sheet that was spawned closed.
///
/// `Visibility` is not owned by the bridge and is respected by both UI
/// extraction and picking (`bevy_ui-0.20.1/src/picking_backend.rs:92`), so it
/// remains the authoritative "this surface is not on screen" flag for the
/// spawn frame.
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
/// raises from a bubbling `FocusedInput`.
///
/// The flag is written by [`record_md3_barrier_press`] while the press is
/// still being dispatched and lets the close observer attribute the request
/// to the pointer.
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
/// identical.
///
/// Only the visibility seed, inset padding, flex placement, barrier colour,
/// label, route anchor/direction, and the spawned surface differ.
///
/// The surface spawn closure runs inside the route's Foundation
/// [`DisplayFeatureSubScreenNode`] wrapper (ADAPT-29), so the wrapper's
/// padding places the content in the display sub-screen and its published
/// [`MediaQueryDataComponent`] carries the `remove_display_features`-reduced
/// child query.
///
/// The wrapper flex placement comes from `route_layout` (in-flow sheet
/// docking, F40) and the wrapper is [`Pickable::IGNORE`] so barrier hits fall
/// through to the scrim (F41).
///
/// [`Md3ModalScrim::target`] is still wired to the surface entity afterwards.
///
/// Returns `(surface, scrim)`: dialogs restamp the scrim with their
/// [`Md3ScrimFade`] right after the spawn, so they need its entity.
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
) -> (Entity, Entity)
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
    let scrim = overlay.id();
    (surface, scrim)
}

#[cfg(test)]
mod tests {
    use super::Md3ModalScrim;
    use super::Md3ScrimFade;
    use crate::components::containment::Md3Dialog;
    use bevy::app::App;
    use bevy::prelude::MinimalPlugins;
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui::{BackgroundColor, Node};
    use std::time::Duration;

    #[allow(
        clippy::expect_used,
        clippy::unwrap_used,
        reason = "inline test asserts on the fixture entities it spawned"
    )]
    #[test]
    fn settled_dialog_scrim_fade_stays_idle() {
        // A settled scrim owes no frames: the fade sync must not
        // touch `Md3ScrimFade` or its `BackgroundColor` through
        // `&mut` on idle frames, or every frame wakes their
        // `Changed<…>` readers for no reason.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
        app.insert_resource(bevy::asset::Assets::<bevy::mesh::Mesh>::default());
        app.insert_resource(bevy::asset::Assets::<
            bevy::mesh::skinning::SkinnedMeshInverseBindposes,
        >::default());
        app.add_plugins(crate::Md3Plugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));

        let theme = crate::foundations::theme::Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut dialog = bevy::ecs::entity::Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                dialog = Md3Dialog::new().title("Idle").spawn(child, &theme);
            });
        }
        app.world_mut().flush();

        // Settle the 150 ms entry fade and its completion report.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            200,
        )));
        app.update();
        app.update();
        let scrim = {
            let world = app.world_mut();
            let mut query = world.query::<(bevy::ecs::entity::Entity, &Md3ModalScrim)>();
            let world = &*world;
            query
                .iter(world)
                .find_map(|(entity, modal)| (modal.target == dialog).then_some(entity))
                .expect("dialog scrim")
        };
        assert!(
            app.world()
                .get::<Md3ScrimFade>(scrim)
                .is_some_and(|fade| fade.curve.completed && !fade.pending_completion),
            "fixture scrim should be settled before sampling ticks"
        );

        let ticks = |app: &App| {
            let entity = app.world().entity(scrim);
            (
                entity
                    .get_change_ticks::<Md3ScrimFade>()
                    .expect("fade ticks")
                    .changed
                    .get(),
                entity
                    .get_change_ticks::<BackgroundColor>()
                    .expect("background ticks")
                    .changed
                    .get(),
            )
        };
        let before = ticks(&app);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(
            ticks(&app),
            before,
            "settled scrim writes no fade/background components on idle frames"
        );
    }
}
