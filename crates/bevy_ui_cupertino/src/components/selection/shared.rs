//! Components and helpers shared by the Cupertino selection controls.

use crate::foundation::UiMotionConfig;
use crate::foundation::UiOpacity;
use crate::foundation::motion::{EasingCurve, TimedCurve};
use crate::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoDynamicColor, CupertinoThemeScope,
};
use crate::foundations::scope::{
    nearest_theme_scope_entity, scoped_direction_or, scoped_reduced_motion_or,
};
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoFocusHalo, CupertinoTextColor,
    CupertinoTextDirection, CupertinoThemeData,
};
use accesskit::Role;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::{Component, Mutable};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Query;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::prelude::{BackgroundColor, BorderColor, Text, TextColor};
use bevy::time::Time;
use bevy::ui::{ComputedNode, InteractionDisabled, Node, UiGlobalTransform, UiTransform};
use bevy_ui_foundation::SemanticsProperties;
use bevy_ui_foundation::numeric::positive_or;

/// Duration of the toggleable (checkbox/radio) position animation
/// (`_kToggleDuration`, 200 ms in `toggleable.dart`).
pub const TOGGLEABLE_ANIMATION_SECS: f32 = 0.2;

/// Tap-recognizer press timeout in seconds (`kPressTimeout`, 100 ms
/// in `gestures/constants.dart:14`): `onTapDown` — and with it every
/// toggleable press reaction (`_handleTapDown` in
/// `widgets/toggleable.dart`, which sets `downPosition` and forwards
/// the reaction controller) — fires only once this deadline elapses
/// while the pointer stays down, or when the tap wins the arena on
/// release, whichever comes first (`gestures/tap.dart`,
/// `BaseTapGestureRecognizer.didExceedDeadline`).
pub(super) const PRESS_TIMEOUT_SECS: f32 = 0.1;

/// Whether accrued press time reached [`PRESS_TIMEOUT_SECS`].
///
/// The accrual sums 10 ms frame deltas in `f32`, landing a hair
/// under the exact deadline (10 × 0.01 = 0.09999999); Flutter's
/// fake clock sums integer microseconds and fires the deadline
/// timer at exactly 100 ms, so a 1µs tolerance keeps the nominal
/// 100 ms frame on the reached side.
pub(super) const fn press_deadline_reached(secs: f32) -> bool {
    secs + 1e-6 >= PRESS_TIMEOUT_SECS
}

// ── Easing / colour helpers ────────────────────────────────────────────
//
// Flutter's `Curves.ease` delegates to the foundation
// [`EasingCurve::Ease`] variant (identical cubic-bezier control points),
// and `Curves.fastOutSlowIn` is the canonical foundation
// `bevy_ui_foundation::scroll::fast_out_slow_in` re-exported below.
// Edge behaviour is unchanged by either delegation: both the direct
// `cubic_bezier_ease` call and `EasingCurve::ease` clamp finite `t` to
// `0.0..=1.0` and map non-finite `t` to `0.0`, and the canonical
// `fast_out_slow_in` runs the same solver with the same control points,
// so it matches `EasingCurve::FastOutSlowIn.ease` at every input.
// Colour lerping delegates to [`CupertinoDynamicColor::lerped`]
// (foundation `lerp_srgba`).

/// Flutter's `Curves.ease` = `Cubic(0.25, 0.1, 0.25, 1)`.
pub(super) fn flutter_ease(t: f32) -> f32 {
    EasingCurve::Ease.ease(t)
}

/// Flutter's `Curves.fastOutSlowIn` = `Cubic(0.4, 0, 0.2, 1)`.
pub(super) use bevy_ui_foundation::scroll::fast_out_slow_in;

/// Builds a selection control's initial semantics properties: `role`,
/// the builder `label` when set, and the disabled flag (WP-5/A-07).
/// Spawned explicitly (instead of relying on the Bevy widget's
/// required default node) so the label lands at spawn; the foundation
/// sync publishes the node from these properties (`PostUpdate`, after
/// `PostLayout` — the single `AccessibilityNode` writer), and the
/// control's sync keeps writing its state
/// (toggled/selected/value) onto the properties.
pub(super) fn selection_semantics_properties(
    role: Role,
    label: Option<&str>,
    disabled: bool,
) -> SemanticsProperties {
    let mut properties = SemanticsProperties::new(role);
    if let Some(label) = label {
        properties.label = Some(label.to_owned());
    }
    if disabled {
        properties.disabled = Some(true);
    }
    properties
}

/// Mirrors `disabled` onto semantics properties in both directions
/// (Flutter's `SemanticsConfiguration.isEnabled`,
/// `widgets/toggleable.dart:388,398`), returning whether the
/// properties changed.
pub(super) fn sync_accessibility_disabled(
    properties: &mut Mut<SemanticsProperties>,
    disabled: bool,
) -> bool {
    if properties.is_disabled() == disabled {
        return false;
    }
    properties.disabled = Some(disabled);
    true
}

/// Mirrors a runtime `disabled` flip onto the interaction surface:
/// `InteractionDisabled` always, plus `UiOpacity(0.5)` when `dim` (the
/// switch/toggleable segmented dimming Flutter paints via its disabled
/// opacity; the slider paints disabled exactly like enabled, so it passes
/// `dim = false`). Both directions are applied — enabling removes what
/// disabling inserted — and the return value reports whether any command
/// was issued so callers can repaint. A host that drives its own
/// `UiOpacity` fade on the same entity will see the 0.5 dim overwritten
/// while disabled; that mirrors Flutter, where the widget owns the
/// disabled opacity.
#[allow(
    clippy::too_many_arguments,
    reason = "surface state read from one query row"
)]
pub(super) fn sync_disabled_surface(
    commands: &mut bevy::ecs::system::Commands,
    entity: bevy::ecs::entity::Entity,
    disabled: bool,
    has_interaction_disabled: bool,
    opacity: Option<&UiOpacity>,
    dim: bool,
) -> bool {
    let mut cmd = commands.entity(entity);
    let mut changed = false;
    if disabled {
        if !has_interaction_disabled {
            cmd.insert(InteractionDisabled);
            changed = true;
        }
        if dim && opacity.is_none_or(|opacity| opacity.0.to_bits() != 0.5f32.to_bits()) {
            cmd.insert(UiOpacity(0.5));
            changed = true;
        }
    } else {
        if has_interaction_disabled {
            cmd.remove::<InteractionDisabled>();
            changed = true;
        }
        if dim && opacity.is_some() {
            cmd.remove::<UiOpacity>();
            changed = true;
        }
    }
    changed
}

/// Mirrors `disabled` onto the tab stop and focus halo of `entity`:
/// disabled drops both; enabled installs `TabIndex(0)` and (when
/// `halo_enabled`) [`CupertinoFocusHalo`]. Only divergences issue
/// commands. The shared step context for every toggleable: the
/// *root-entity* variant (switch/checkbox — target is the state
/// entity itself) passes the root, the *inner-entity* variant
/// (slider — state on the root, focus surface on the inner track
/// entity) passes the inner entity; roving-tabindex surfaces
/// (radio members, segmented items) keep their own `TabIndex(-1)`
/// logic and do not use this helper.
#[allow(
    clippy::too_many_arguments,
    reason = "surface state read from one query row"
)]
pub(super) fn sync_tab_stop_and_halo(
    commands: &mut bevy::ecs::system::Commands,
    entity: bevy::ecs::entity::Entity,
    disabled: bool,
    tab_index: Option<&TabIndex>,
    has_halo: bool,
    halo_enabled: bool,
) -> bool {
    let mut changed = false;
    if disabled {
        if tab_index.is_some() {
            commands.entity(entity).remove::<TabIndex>();
            changed = true;
        }
        if has_halo {
            commands.entity(entity).remove::<CupertinoFocusHalo>();
            changed = true;
        }
    } else {
        if tab_index != Some(&TabIndex(0)) {
            commands.entity(entity).insert(TabIndex(0));
            changed = true;
        }
        if halo_enabled && !has_halo {
            commands.entity(entity).insert(CupertinoFocusHalo);
            changed = true;
        } else if !halo_enabled && has_halo {
            commands.entity(entity).remove::<CupertinoFocusHalo>();
            changed = true;
        }
    }
    changed
}

/// Mirrors `enabled` onto the focus halo of a visual *part* entity
/// (switch track, checkbox indicator, radio ring — CUP-21): the
/// part carries its basis/geometry permanently from spawn, only the
/// [`CupertinoFocusHalo`] marker toggles, and disabling also
/// collapses any painted `Outline` so a stale ring cannot outlive
/// the marker. Only divergences issue commands; returns whether a
/// change was issued.
pub(super) fn sync_part_halo(
    commands: &mut bevy::ecs::system::Commands,
    part: bevy::ecs::entity::Entity,
    enabled: bool,
    has_halo: bool,
) -> bool {
    if enabled && !has_halo {
        commands.entity(part).insert(CupertinoFocusHalo);
        true
    } else if !enabled && has_halo {
        commands
            .entity(part)
            .remove::<CupertinoFocusHalo>()
            .insert(bevy::ui::Outline::new(
                bevy::ui::Val::Px(0.0),
                bevy::ui::Val::Px(0.0),
                bevy::color::Color::NONE,
            ));
        true
    } else {
        false
    }
}

/// Finds the direct child of a widget root carrying `part`.
pub(super) fn find_control_part(
    children: &Children,
    part: CupertinoControlPart,
    kinds: &Query<&CupertinoControlPart>,
) -> Option<bevy::ecs::entity::Entity> {
    children
        .iter()
        .copied()
        .find(|child| kinds.get(*child).is_ok_and(|kind| *kind == part))
}

/// The full toggleable step surface in one call: disabled surface
/// ([`sync_disabled_surface`]) plus tab stop/halo
/// ([`sync_tab_stop_and_halo`]) against one target entity. Callers
/// that repaint on disabled-surface changes only (checkbox, switch)
/// keep the two calls separate so tab/halo flips alone never trigger
/// a repaint; this combined form is for surfaces that repaint on any
/// surface change.
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "surface state read from one query row, split across the two shared helpers"
)]
pub(super) fn sync_toggleable_surface(
    commands: &mut bevy::ecs::system::Commands,
    entity: bevy::ecs::entity::Entity,
    disabled: bool,
    has_interaction_disabled: bool,
    opacity: Option<&UiOpacity>,
    dim: bool,
    tab_index: Option<&TabIndex>,
    has_halo: bool,
    halo_enabled: bool,
) -> bool {
    let surface_changed = sync_disabled_surface(
        commands,
        entity,
        disabled,
        has_interaction_disabled,
        opacity,
        dim,
    );
    let focus_changed = sync_tab_stop_and_halo(
        commands,
        entity,
        disabled,
        tab_index,
        has_halo,
        halo_enabled,
    );
    surface_changed || focus_changed
}

/// Composites `foreground` over `background` variant-by-variant
/// (straight-alpha sRGB), mirroring Flutter's pressed-overlay paints
/// (`Color.withOpacity(0.15)` drawn over the filled box/circle).
pub(super) fn blend_over_dynamic(
    foreground: CupertinoDynamicColor,
    background: CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    // Single canonical implementation in `foundations::colors`
    // (shared with the switch thumb blend).
    foreground.blend_over(background)
}

/// Pressed overlay colour shared by the toggleables
/// (`_kPressedOverlayOpacity` 0.15, `checkbox.dart:43` /
/// `radio.dart:51`).
///
/// Flutter picks the overlay from the theme's raw `brightness`
/// field, not the resolved appearance: black only when
/// `brightness == Brightness.light`, white otherwise
/// (`checkbox.dart:646-648`, `radio.dart:542-544`). The default
/// cupertino theme leaves `brightness` null (`theme.dart:24`, the
/// `_kDefaultTheme` brightness), so the default appearance paints
/// the white overlay even in light mode — invisible over the white
/// unselected fill, lightening the blue selected fill to
/// `(38, 142, 255)`. The colour is therefore concrete (never a
/// dark/light dynamic pair): hosts pinning
/// [`CupertinoThemeData::brightness`] to `Some(Light)` get the black
/// overlay Flutter paints for that theme.
pub(super) const fn pressed_overlay_color(
    theme_brightness: Option<CupertinoBrightness>,
) -> CupertinoDynamicColor {
    match theme_brightness {
        Some(CupertinoBrightness::Light) => {
            CupertinoDynamicColor::new(bevy::color::Color::srgba(0.0, 0.0, 0.0, 0.15))
        }
        _ => CupertinoDynamicColor::new(bevy::color::Color::srgba(1.0, 1.0, 1.0, 0.15)),
    }
}

/// Applies a radio-style exclusive selection to Bevy's `Checked`
/// projection: every `(entity, selected)` member carries `Checked`
/// exactly when `selected` is set.
///
/// This is the common core of the group-selection application shared by
/// the Cupertino radio group (`radio/paint.rs`) and the classic
/// segmented control's `RadioGroup` migration: each widget keeps its own
/// state/paint/event logic around it, but the mutual-exclusion write to
/// Bevy's `Checked` component lives in exactly one place. Removal of an
/// absent `Checked` (and insertion of a present one) is deferred through
/// `commands`, mirroring the other selection writes.
pub(super) fn apply_radio_checked_projection(
    commands: &mut bevy::ecs::system::Commands,
    members: impl IntoIterator<Item = (bevy::ecs::entity::Entity, bool)>,
) {
    for (entity, selected) in members {
        if selected {
            commands.entity(entity).insert(bevy::ui::Checked);
        } else {
            commands.entity(entity).remove::<bevy::ui::Checked>();
        }
    }
}

/// Lerps two dynamic colours variant-by-variant in sRGB, so a lerped binding
/// still resolves correctly in every brightness/contrast quadrant.
pub(super) fn lerp_dynamic_color(
    from: CupertinoDynamicColor,
    to: CupertinoDynamicColor,
    t: f32,
) -> CupertinoDynamicColor {
    from.lerped(to, t)
}

/// Settled toggleable progress curve pinned at `value` (0 or 1).
///
/// Completed at construction: `TimedCurve::new` starts incomplete
/// even when `from == to`, which would accrue (and mark the state
/// changed) on every idle frame until the duration elapses. A
/// retarget from here still runs the full proportional duration via
/// `full_duration_secs`.
pub(super) fn settled_toggleable(value: f32) -> TimedCurve {
    let mut curve = TimedCurve::new(
        value,
        value,
        TOGGLEABLE_ANIMATION_SECS,
        if value >= 1.0 {
            EasingCurve::EaseIn
        } else {
            EasingCurve::EaseOut
        },
    );
    curve.completed = true;
    curve.elapsed_secs = curve.duration_secs;
    curve
}

/// Returns `true` when reduced motion is in effect: the theme flag OR the
/// global motion config.
///
/// The single implementation lives in
/// [`crate::components::shared::reduced_motion`]; this re-export keeps the
/// selection-local spelling working (menu and the shared step context
/// below) without a second OR-ing site.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups; the implementation lives in `components::shared`"
)]
pub(crate) use crate::components::shared::reduced_motion;

// ── Checkbox / radio geometry ──────────────────────────────────────────

/// Identifies a visual or interactive part of a Cupertino control.
///
/// Widget roots carry their state component; every child of the visual tree
/// carries one of these variants so painting systems can find the part they
/// own without a marker type per part.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoControlPart {
    /// The switch track.
    SwitchTrack,
    /// The switch track-shaped clip node carrying the thumb (and its
    /// icon): Flutter clips the canvas to the track rect before
    /// painting the thumb shadow (`switch.dart`, `_paintTrackWith`
    /// ends in `canvas.clipRRect(trackRRect)`), so the shadow never
    /// falls outside the track.
    SwitchTrackClip,
    /// The switch thumb.
    SwitchThumb,
    /// The switch's in-track "on" (`|`) label (`switch.dart:1204-1208`).
    SwitchOnLabel,
    /// The switch's in-track "off" (`O`) label (`switch.dart:1210-1217`).
    SwitchOffLabel,
    /// The switch thumb's optional icon glyph (`switch.dart:1334-1347`).
    SwitchThumbIcon,
    /// The checkbox box.
    CheckboxIndicator,
    /// Short leg of the checkbox check stroke (`_drawCheck` first
    /// segment, `checkbox.dart:606-613`).
    CheckboxCheckShort,
    /// Long leg of the checkbox check stroke (`_drawCheck` second
    /// segment, `checkbox.dart:614-618`).
    CheckboxCheckLong,
    /// Indeterminate checkbox dash stroke (`_drawDash`,
    /// `checkbox.dart:622-628`).
    CheckboxDash,
    /// The radio ring.
    RadioRing,
    /// The radio dot (dot style).
    RadioDot,
    /// The radio checkmark (`macOS` style).
    RadioGlyph,
    /// The inactive slider track.
    SliderTrack,
    /// The active (filled) slider track.
    SliderActiveTrack,
    /// The slider thumb.
    SliderThumb,
    /// A classic segmented-control item carrying its application value.
    Segment(u32),
    /// A classic segmented-control separator line between segments
    /// (the centred stroke the segment rects share at their edges).
    SegmentSeparator,
    /// A sliding segmented-control item carrying its application value.
    SlidingSegment(u32),
    /// The sliding segmented-control thumb.
    SlidingThumb,
    /// The sliding segmented-control thumb clip node: Flutter clips
    /// the canvas to the rounded track before painting the thumb
    /// (`sliding_segmented_control.dart:978-988`), so the thumb
    /// shadow never falls outside the track.
    SlidingThumbClip,
    /// A sliding segmented-control separator between segments.
    SlidingSeparator,
    /// The menu trigger button.
    MenuTrigger,
    /// The overlay portal that mounts the menu.
    MenuPortal,
    /// The menu panel.
    MenuPanel,
    /// A menu item carrying its index.
    MenuItem(usize),
}

/// Visual components a [`CupertinoControlPart`] child may carry.
///
/// A single query with optional mutable access keeps every paint helper free of
/// overlapping `&mut` queries; entities that do not have a component simply
/// yield `None` for it.
pub(super) type PartVisuals<'a> = (
    &'a CupertinoControlPart,
    Option<&'a mut Node>,
    Option<&'a mut BackgroundColor>,
    Option<&'a mut BorderColor>,
    Option<&'a mut CupertinoBgColor>,
    Option<&'a mut CupertinoBorderColor>,
    Option<&'a mut Text>,
    Option<&'a mut TextColor>,
    Option<&'a mut CupertinoTextColor>,
    Option<&'a mut UiTransform>,
);

/// Rebases a dp pointer position onto the entity's local origin.
///
/// `position` is in dp: callers convert a window pointer position
/// with `PointerSpace::to_dp` first. The resolved [`ComputedNode`]
/// size and the [`UiGlobalTransform`] centre are both scaled by
/// `scale_factor` (callers pass the node's `inverse_scale_factor`)
/// into dp; a non-finite or non-positive factor falls back to `1.0`.
/// This is the unified two-axis form of the former `pointer_local_x`/
/// `pointer_local_y` helpers: `pointer_local_x` below delegates to
/// it, and the picker tap handler uses its `y`.
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pickers module is outside `selection`, so the fn is re-exported pub(crate) from `selection`"
)]
pub(crate) fn pointer_local(
    position: Vec2,
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
    scale_factor: f32,
) -> Vec2 {
    let scale = positive_or(scale_factor, 1.0);
    let size = computed.size() * scale;
    let center = transform.translation * scale;
    position - (center - size * 0.5)
}

/// Returns the x of a dp pointer position in the entity's local space.
///
/// With a resolved [`ComputedNode`] and [`UiGlobalTransform`] the dp
/// pointer position is rebased onto the node's left edge. Headless
/// harnesses without layout fall back to treating the dp position as
/// already local, which keeps interaction tests deterministic.
pub(super) fn pointer_local_x(
    position: Vec2,
    computed: Option<&ComputedNode>,
    transform: Option<&UiGlobalTransform>,
) -> f32 {
    match (computed, transform) {
        (Some(computed), Some(transform)) => {
            pointer_local(position, computed, transform, computed.inverse_scale_factor).x
        }
        _ => position.x,
    }
}

/// Returns the ambient writing direction, defaulting to LTR.
pub(super) fn text_direction(theme: Option<&CupertinoThemeData>) -> CupertinoTextDirection {
    theme.map_or(CupertinoTextDirection::Ltr, |theme| theme.direction)
}

/// Returns the writing direction governing `entity` (WP-26-5,
/// CUP-F02 rest): the nearest `CupertinoThemeScope` snapshot's
/// direction when one governs the entity, else the global theme's
/// (LTR without a theme) — the scoped reading of [`text_direction`]
/// for the selection controls' observer/step paths, whose pointer
/// math and paints mirror under RTL.
pub(super) fn text_direction_scoped(
    entity: bevy::ecs::entity::Entity,
    theme: Option<&CupertinoThemeData>,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoTextDirection {
    scoped_direction_or(entity, text_direction(theme), scopes, parents)
}

/// Returns whether reduced motion is in effect for `entity`
/// (WP-26-5, CUP-F02 rest): the nearest scope snapshot's flag when
/// one governs the entity (else the global theme's), OR-ed with
/// the foundation motion config — the scoped reading of
/// [`step_context`]'s motion pair for per-control step systems.
pub(super) fn reduced_motion_scoped(
    entity: bevy::ecs::entity::Entity,
    theme: Option<&CupertinoThemeData>,
    motion: Option<&UiMotionConfig>,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> bool {
    scoped_reduced_motion_or(
        entity,
        theme.is_some_and(|theme| theme.reduced_motion),
        scopes,
        parents,
    ) || motion.is_some_and(|motion| motion.reduced_motion)
}

/// Copyable theme fields the selection step systems resolve per
/// entity: the nearest `CupertinoThemeScope` snapshot's fields when
/// one governs the entity, else the global theme's (Flutter's
/// `CupertinoTheme.of(context)`, `cupertino/theme.dart:69-73`).
/// Reading the fields directly avoids cloning the whole theme per
/// entity per frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScopedThemeFields {
    /// Raw brightness override (`theme.brightness`, `null` by default).
    pub brightness: Option<CupertinoBrightness>,
    /// Scaffold background colour.
    pub scaffold_background_color: CupertinoDynamicColor,
    /// Primary accent colour.
    pub primary_color: CupertinoDynamicColor,
    /// Whether themed widgets take the primary colour.
    pub apply_theme_to_all: bool,
}

/// Returns the [`ScopedThemeFields`] governing `entity`.
pub(super) fn scoped_theme_fields(
    entity: bevy::ecs::entity::Entity,
    global: Option<&CupertinoThemeData>,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> ScopedThemeFields {
    let theme = nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map(|scope| &scope.0)
        .or(global);
    theme.map_or(
        ScopedThemeFields {
            brightness: None,
            scaffold_background_color: CupertinoColors::SYSTEM_BACKGROUND,
            primary_color: CupertinoColors::ACTIVE_BLUE,
            apply_theme_to_all: false,
        },
        |theme| ScopedThemeFields {
            brightness: theme.brightness,
            scaffold_background_color: theme.scaffold_background_color,
            primary_color: theme.primary_color,
            apply_theme_to_all: theme.apply_theme_to_all,
        },
    )
}

/// Computes the `(dt_secs, reduced_motion)` pair shared by the step systems.
pub(super) fn step_context(
    time: Option<&Time>,
    theme: Option<&CupertinoThemeData>,
    motion: Option<&UiMotionConfig>,
) -> Option<(f32, bool)> {
    let time = time?;
    Some((time.delta_secs(), reduced_motion(theme, motion)))
}

/// Returns the resized layout width when it changed beyond the paint
/// threshold, so width-sync systems repaint only on real resizes.
pub(super) fn resized_width(computed: &ComputedNode, current: f32) -> Option<f32> {
    let width = computed.size().x * computed.inverse_scale_factor;
    (width.is_finite() && width > 0.0 && (width - current).abs() > 0.5).then_some(width)
}

/// Animation advance shared by every toggleable/segmented control state.
pub(super) trait StepAdvance {
    /// Advances the state's animation, returning whether it changed.
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool;

    /// Whether the state is settled: no animation is running and
    /// nothing is pending, so stepping it would only mark the
    /// component changed (idle cost). The shared advance-and-paint
    /// reads this immutably first and skips the mutable advance for
    /// settled entities.
    fn is_idle(&self) -> bool {
        false
    }
}

impl StepAdvance for super::switch::CupertinoSwitchState {
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.advance(dt_secs, reduced_motion)
    }

    fn is_idle(&self) -> bool {
        !self.position.status().is_animating()
            && self.reaction.is_complete()
            && !self.reaction_delay_pending
    }
}

impl StepAdvance for super::checkbox::CupertinoCheckboxState {
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.advance(dt_secs, reduced_motion)
    }

    fn is_idle(&self) -> bool {
        self.progress.is_complete()
    }
}

impl StepAdvance for super::radio::CupertinoRadioState {
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.advance(dt_secs, reduced_motion)
    }

    fn is_idle(&self) -> bool {
        self.progress.is_complete()
    }
}

impl StepAdvance for super::slider::CupertinoSliderState {
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.advance(dt_secs, reduced_motion)
    }
}

impl StepAdvance for super::segmented::CupertinoSegmentedControlState {
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.advance(dt_secs, reduced_motion)
    }
}

impl StepAdvance for super::sliding_segmented::CupertinoSlidingSegmentedControlState {
    fn advance_step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.advance(dt_secs, reduced_motion)
    }
}

/// Advances every state in `states`, repainting the entities whose
/// animation changed via `paint`.
pub(super) fn advance_and_paint<S>(
    states: &mut Query<(bevy::ecs::entity::Entity, &mut S, &Children)>,
    parts: &mut Query<PartVisuals<'_>>,
    dt_secs: f32,
    reduced_motion_for: impl Fn(bevy::ecs::entity::Entity) -> bool,
    paint: fn(&Children, &S, &mut Query<PartVisuals<'_>>),
) where
    S: StepAdvance + Component<Mutability = Mutable>,
{
    for (entity, mut state, children) in &mut *states {
        // Settled states skip the mutable advance entirely: calling
        // it would mark the state component changed every frame
        // even though nothing moves (idle cost).
        if !state.is_idle() && state.advance_step(dt_secs, reduced_motion_for(entity)) {
            paint(children, &state, parts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Node with `size` physical pixels at `inverse_scale_factor`.
    fn computed(size: Vec2, inverse_scale_factor: f32) -> ComputedNode {
        ComputedNode {
            size,
            inverse_scale_factor,
            ..ComputedNode::default()
        }
    }

    #[test]
    fn pointer_local_rebases_onto_the_node_origin() {
        let node = computed(Vec2::new(200.0, 100.0), 1.0);
        let transform = UiGlobalTransform::from_xy(200.0, 150.0);
        assert_eq!(
            pointer_local(Vec2::new(210.0, 110.0), &node, &transform, 1.0),
            Vec2::new(110.0, 10.0),
            "centre (200,150) minus half size (100,50) is the origin"
        );
        // A 0.5 factor scales centre and size into dp; the position is in dp.
        assert_eq!(
            pointer_local(Vec2::new(150.0, 100.0), &node, &transform, 0.5),
            Vec2::new(100.0, 50.0),
        );
        // Non-finite/non-positive factors fall back to 1.0.
        assert_eq!(
            pointer_local(Vec2::new(210.0, 110.0), &node, &transform, f32::NAN),
            Vec2::new(110.0, 10.0),
        );
    }

    #[test]
    fn flutter_easings_delegate_to_foundation_curves_at_the_edges() {
        // Delegation must be behaviour-identical at the boundaries: the
        // old direct `cubic_bezier_ease` calls clamped finite input and
        // mapped non-finite input to 0.0, exactly like `EasingCurve::ease`.
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(flutter_ease(t), EasingCurve::Ease.ease(t), "ease({t})");
            assert_eq!(
                fast_out_slow_in(t),
                EasingCurve::FastOutSlowIn.ease(t),
                "fastOutSlowIn({t})"
            );
        }
        assert_eq!(flutter_ease(-0.5), 0.0);
        assert_eq!(flutter_ease(1.5), 1.0);
        assert_eq!(fast_out_slow_in(f32::NAN), 0.0);
        assert_eq!(fast_out_slow_in(f32::INFINITY), 0.0);
    }

    #[test]
    fn pointer_local_x_falls_back_without_layout() {
        let position = Vec2::new(42.0, 7.0);
        assert_eq!(pointer_local_x(position, None, None), 42.0);
        let node = computed(Vec2::new(200.0, 100.0), 1.0);
        let transform = UiGlobalTransform::from_xy(200.0, 150.0);
        assert_eq!(
            pointer_local_x(position, Some(&node), Some(&transform)),
            position.x - 100.0,
        );
    }
}
