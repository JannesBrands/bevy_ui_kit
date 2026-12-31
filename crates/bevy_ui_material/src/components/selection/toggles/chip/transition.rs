//! Chip selection animation: Flutter's three-controller model
//! (`chip.dart:1034-1083`).
//!
//! `RawChip` runs separate controllers whose curves sample a linear
//! controller value:
//!
//! * the select controller (195 ms, `_kSelectDuration`) drives the
//!   `selectionFade` background tween and, through its `Interval` tails,
//!   the checkmark (150 ms forward tail, 50 ms reverse tail);
//! * the avatar-drawer controller (150 ms, `_kDrawerDuration`, driven
//!   forward while the chip is selected or has an avatar) sizes the
//!   leading slot, with a 100 ms-of-195 ms `Interval` reverse curve.
//!
//! The shared [`Md3SelectionTransition`](super::super::transition::Md3SelectionTransition)
//! eases a single from-to segment, which cannot express the drawer
//! following its own controller (at 100 ms of a select run the drawer is
//! ~93 % open while the checkmark interval is only ~57 % through), so the
//! chip keeps its controllers here and
//! [`advance_chip_selection_system`] writes their values onto the
//! checkmark slot, glyph, and avatar drawer after the shared system.

use bevy::color::{Alpha, Color, Srgba};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::math::Rot2;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, Display, Node, UiTransform, Val};
use bevy_ui_foundation::TickerGate;
use bevy_ui_foundation::motion::EasingCurve;

use super::super::radio::Md3RadioDot;
use super::super::switch::{Md3SwitchThumb, Md3SwitchThumbIcon};
use super::{CHIP_AVATAR_DP, ChipLeading, Md3ChipAvatar, Md3ChipState};
use crate::foundations::theme::Md3Theme;

/// Duration of Flutter's avatar-drawer controller in seconds
/// (`_kDrawerDuration`, `chip.dart:45`). The reverse run uses the same
/// duration (`reverseDuration` null, `chip.dart:1044-1049`).
pub(super) const CHIP_DRAWER_SECS: f32 = 0.150;

/// Moves one linear controller value towards its target.
fn step_towards(value: f32, target: f32, dt_secs: f32, duration_secs: f32, snap: bool) -> f32 {
    if snap || duration_secs <= 0.0 || duration_secs.is_nan() {
        return target;
    }
    let step = dt_secs / duration_secs;
    if target > value {
        (value + step).min(target)
    } else {
        (value - step).max(target)
    }
}

/// Flutter's `Interval(begin, 1.0, curve: Curves.fastOutSlowIn)` for the
/// given tail duration inside the 195 ms select controller. The interval
/// fractions come from the framework constants (`chip.dart:1062-1070`),
/// not from a host-customised select duration, so they stay fixed here.
fn fast_out_slow_in_tail(tail_secs: f32) -> EasingCurve {
    let begin = (1.0 - tail_secs / super::super::transition::CHIP_SELECT_SECS).clamp(0.0, 1.0);
    EasingCurve::try_interval(begin, 1.0, EasingCurve::FastOutSlowIn)
        .unwrap_or(EasingCurve::FastOutSlowIn)
}

/// Stroke width of the chip checkmark in dp at the framework avatar size
/// (`_kCheckmarkStrokeWidth = 2.0`, `chip.dart:42`): Flutter scales it
/// with the avatar height (`2.0 * avatar.height / 24.0`,
/// `chip.dart:2179`), so the width is 2 dp only for a 24 dp avatar box.
#[must_use]
pub(super) const fn chip_checkmark_stroke_dp(avatar_height_dp: f32) -> f32 {
    2.0 * avatar_height_dp / 24.0
}

/// One checkmark stroke node's placement inside its plate: unrotated
/// `left`/`top`/`width` in dp plus the rotation (radians) about the
/// node's centre. The plate is `avatar_height_dp` square with its
/// origin at the avatar box's top-left, the coordinate space of
/// `_paintCheck` (`chip.dart:2191-2193`).
pub(super) type ChipCheckStrokePlacement = (f32, f32, f32, f32);

/// Placements of the two checkmark strokes at draw progress `t`
/// (`_paintCheck`, `chip.dart:2194-2205`), returned as `[short, long]`.
///
/// The short leg draws over the first half of `t` and the long leg over
/// the second; while reversing the caller passes `t = 1.0` (Flutter
/// fades the complete path out, `chip.dart:2180-2182`). Each leg
/// extends half a stroke past the joint once the long leg shows,
/// covering the butt-cap wedge the miter join fills in Flutter (the
/// checkbox mark uses the same construction,
/// `checkbox_mark_placements` in `../common.rs`).
/// The check is inset 1/8 of the avatar box and spans 3/4 of it
/// (`chip.dart:2224-2228`).
#[must_use]
pub(super) fn chip_checkmark_placements(
    avatar_height_dp: f32,
    t: f32,
) -> [ChipCheckStrokePlacement; 2] {
    let height = if avatar_height_dp.is_finite() && avatar_height_dp > 0.0 {
        avatar_height_dp
    } else {
        0.0
    };
    let t = t.clamp(0.0, 1.0);
    let size = height * 0.75;
    let inset = height * 0.125;
    let start = (size.mul_add(0.15, inset), size.mul_add(0.45, inset));
    let mid = (size.mul_add(0.40, inset), size.mul_add(0.70, inset));
    let end = (size.mul_add(0.85, inset), size.mul_add(0.25, inset));
    let half_stroke = chip_checkmark_stroke_dp(height) / 2.0;
    let short_frac = (t * 2.0).min(1.0);
    let long_frac = t.mul_add(2.0, -1.0).max(0.0);
    let joint_extend = if long_frac > 0.0 { half_stroke } else { 0.0 };
    // The legs are exactly perpendicular, so they tile at the joint:
    // the short leg runs half a stroke past the joint (its end cap
    // then passes through the miter point) and the long leg starts
    // half a stroke after it. The tiling is exact, so translucent
    // colours never paint twice at the joint; at DPR 1 one pixel at
    // the inner joint corner falls outside both rectangles (its
    // centre is 0.23 dp past both offset edges at the 20 dp avatar
    // box) where Flutter's antialiasing still covers it partially —
    // extending either leg along its own direction cannot cover
    // that pixel, and any overlap double-paints a visible dot at
    // DPR 2. While the long leg is shorter than its start offset
    // `leg` collapses it to width 0 — Flutter's miter wedge there
    // is already covered by the extended short leg.
    let leg = |from: (f32, f32), to: (f32, f32), frac: f32, back: f32, fwd: f32| {
        let dir = (to.0 - from.0, to.1 - from.1);
        let len = dir.0.hypot(dir.1);
        if len <= f32::EPSILON {
            return (from.0, from.1 - half_stroke, 0.0, 0.0);
        }
        let unit = (dir.0 / len, dir.1 / len);
        let drawn = len * frac;
        let (lo, hi) = (-back, drawn + fwd);
        if hi <= lo {
            return (from.0, from.1 - half_stroke, 0.0, unit.1.atan2(unit.0));
        }
        let width = hi - lo;
        let centre = (
            unit.0.mul_add(f32::midpoint(lo, hi), from.0),
            unit.1.mul_add(f32::midpoint(lo, hi), from.1),
        );
        (
            centre.0 - width / 2.0,
            centre.1 - half_stroke,
            width,
            unit.1.atan2(unit.0),
        )
    };
    [
        leg(start, mid, short_frac, 0.0, joint_extend),
        leg(mid, end, long_frac, -joint_extend, 0.0),
    ]
}

/// The selection scrim colour Flutter paints over an avatar
/// (`_kSelectScrimColor = 0x60191919`, `chip.dart:51`, evaluated
/// through the transparent-to-scrim tween at the checkmark value,
/// `chip.dart:2141-2144,2214`): Dart's `ColorTween` lerps every sRGB
/// channel, so at value `v` the grey is `25 * v` and the alpha
/// `0x60 / 255 * v`.
#[must_use]
pub(super) const fn chip_selection_scrim_srgba(v: f32) -> Srgba {
    let v = v.clamp(0.0, 1.0);
    let grey = (25.0 / 255.0) * v;
    Srgba::new(grey, grey, grey, (96.0 / 255.0) * v)
}

/// The colour a checkmark stroke paints at checkmark value `v`.
///
/// Forward (and at rest) Flutter paints the resolved paint colour
/// verbatim (`chip.dart:2172-2174`); a translucent paint is solved
/// against `backdrop` with `srgb_exact_color` so Bevy's linear blend
/// lands on Flutter's sRGB blend. While reversing Flutter evaluates
/// the transparent-to-paint `ColorTween` in sRGB (`chip.dart:2170-2173`):
/// every channel, alpha included, scales by `v`, and that colour is
/// solved against the backdrop the same way. A backdrop of the paint
/// colour itself (or an opaque target) returns the paint colour.
/// `pre_solved` paints already solved against their backdrop (the
/// disabled content tint) verbatim, fading by alpha in reverse.
#[must_use]
pub(super) fn chip_stroke_color(
    paint: Color,
    backdrop: Color,
    reversing: bool,
    v: f32,
    pre_solved: bool,
) -> Color {
    use bevy_ui_foundation::srgb_exact_color;
    let v = v.clamp(0.0, 1.0);
    if pre_solved {
        return if reversing {
            paint.with_alpha(paint.alpha() * v)
        } else {
            paint
        };
    }
    if reversing {
        let paint_srgb = paint.to_srgba();
        let alpha = paint_srgb.alpha() * v;
        if alpha <= 0.0 {
            return Color::NONE;
        }
        let faded = Color::Srgba(Srgba::new(
            paint_srgb.red * v,
            paint_srgb.green * v,
            paint_srgb.blue * v,
            1.0,
        ));
        srgb_exact_color(faded, backdrop, alpha)
    } else if paint.alpha() >= 1.0 {
        paint
    } else if paint.alpha() <= 0.0 {
        Color::NONE
    } else {
        srgb_exact_color(paint, backdrop, paint.alpha())
    }
}

/// The scrim colour painted over an avatar at checkmark value `v`,
/// solved against the avatar fill so the blend lands on Flutter's
/// sRGB result (`chip.dart:2213-2215`).
#[must_use]
pub(super) fn chip_scrim_color(avatar_fill: Color, v: f32) -> Color {
    use bevy_ui_foundation::srgb_exact_color;
    let scrim = chip_selection_scrim_srgba(v);
    if scrim.alpha() <= 0.0 {
        return Color::NONE;
    }
    let fg = Color::Srgba(Srgba::new(scrim.red, scrim.green, scrim.blue, 1.0));
    srgb_exact_color(fg, avatar_fill, scrim.alpha())
}

/// The opaque backdrop a checkmark stroke blends over at value `v`:
/// the chip background, or — over an avatar — the avatar fill already
/// darkened by the selection scrim at `v` (`chip.dart:2209-2228`
/// paints the scrim first, then the check).
#[must_use]
pub(super) fn chip_check_backdrop(mark: &Md3ChipCheckmark, v: f32) -> Color {
    use bevy_ui_foundation::srgb_blended_color;
    if mark.over_avatar {
        let scrim = chip_selection_scrim_srgba(v);
        srgb_blended_color(
            Color::Srgba(Srgba::new(scrim.red, scrim.green, scrim.blue, 1.0)),
            mark.backdrop,
            scrim.alpha(),
        )
    } else {
        mark.backdrop
    }
}

/// Chip selection controllers mirroring `_RawChipState` (`chip.dart:1034-1083`).
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3ChipSelectionAnimation {
    /// Linear value of the select controller (195 ms at the default).
    pub(super) select: f32,
    /// Select-controller target (`1.0` while selected).
    pub(super) select_target: f32,
    /// Whether the select controller last ran in reverse; the checkmark
    /// curve follows the controller status (`chip.dart:1067-1070`).
    pub(super) select_reversing: bool,
    /// Effective select-controller duration in seconds.
    pub(super) select_secs: f32,
    /// Linear value of the avatar-drawer controller (150 ms).
    pub(super) drawer: f32,
    /// Drawer target (`1.0` while selected or while an avatar is shown).
    pub(super) drawer_target: f32,
    /// Whether the drawer controller last ran in reverse; its value then
    /// follows the 100 ms `Interval` reverse curve (`chip.dart:1076-1080`).
    pub(super) drawer_reversing: bool,
}

impl Md3ChipSelectionAnimation {
    /// Creates an animation settled at the spawn selection state.
    pub(super) fn settled(selected: bool, drawer_open: bool, select_secs: f32) -> Self {
        Self {
            select: f32::from(u8::from(selected)),
            select_target: f32::from(u8::from(selected)),
            select_reversing: false,
            select_secs,
            drawer: f32::from(u8::from(drawer_open)),
            drawer_target: f32::from(u8::from(drawer_open)),
            drawer_reversing: false,
        }
    }

    /// Retargets both controllers like `didUpdateWidget` (`chip.dart:1272-1290`):
    /// the drawer runs forward while the chip is selected or has an avatar.
    pub(super) fn retarget(&mut self, selected: bool, drawer_open: bool, select_secs: f32) {
        let select_target = f32::from(u8::from(selected));
        if (select_target - self.select_target).abs() > f32::EPSILON {
            self.select_reversing = select_target < self.select;
            self.select_target = select_target;
        }
        let drawer_target = f32::from(u8::from(drawer_open));
        if (drawer_target - self.drawer_target).abs() > f32::EPSILON {
            self.drawer_reversing = drawer_target < self.drawer;
            self.drawer_target = drawer_target;
        }
        if select_secs > 0.0 && select_secs.is_finite() {
            self.select_secs = select_secs;
        }
    }

    /// Returns `true` when both controllers rest at their targets.
    pub(super) const fn is_settled(&self) -> bool {
        (self.select - self.select_target).abs() <= f32::EPSILON
            && (self.drawer - self.drawer_target).abs() <= f32::EPSILON
    }

    /// Returns `true` while the select controller reverses towards
    /// unselected without having settled.
    pub(super) const fn select_reverse_running(&self) -> bool {
        self.select_target <= 0.0 && (self.select - self.select_target).abs() > f32::EPSILON
    }

    /// Advances both controllers; returns `true` when either was in flight.
    pub(super) fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if self.is_settled() {
            return false;
        }
        let snap = reduced_motion || !dt_secs.is_finite();
        let dt = if snap { 0.0 } else { dt_secs.max(0.0) };
        self.select = step_towards(self.select, self.select_target, dt, self.select_secs, snap);
        self.drawer = step_towards(self.drawer, self.drawer_target, dt, CHIP_DRAWER_SECS, snap);
        true
    }

    /// The checkmark animation value (`chip.dart:1067-1070`): the 150 ms
    /// forward tail while running forwards, the 50 ms reverse tail while
    /// reversing. Flutter draws the stroke path progressively over this
    /// value forwards and fades the full path out over it in reverse
    /// (`chip.dart:2134-2167`).
    pub(super) fn checkmark_value(&self) -> f32 {
        if self.select_reversing {
            fast_out_slow_in_tail(super::super::transition::CHIP_CHECKMARK_REVERSE_SECS)
                .ease(self.select)
        } else {
            fast_out_slow_in_tail(super::super::transition::CHIP_CHECKMARK_FORWARD_SECS)
                .ease(self.select)
        }
        .clamp(0.0, 1.0)
    }

    /// The avatar-drawer animation value (`chip.dart:1076-1080`): plain
    /// `fastOutSlowIn` forwards over the 150 ms drawer controller, the
    /// 100 ms `Interval` reverse curve while reversing.
    pub(super) fn drawer_value(&self) -> f32 {
        if self.drawer_reversing {
            fast_out_slow_in_tail(0.100).ease(self.drawer)
        } else {
            EasingCurve::FastOutSlowIn.ease(self.drawer)
        }
        .clamp(0.0, 1.0)
    }
}

/// Marker for the leading checkmark slot of a chip.
///
/// Flutter paints the checkmark as a stroked path (`_paintCheck`,
/// `chip.dart:2160-2207`); the kit paints the same path as two rotated
/// stroke rectangles on a plate (the checkbox mark construction in
/// `../common.rs`). This marker carries the resolved paint colour and
/// backdrop the transition system fades between, so the alpha never
/// compounds across frames.
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3ChipCheckmark {
    /// Resolved checkmark paint colour at full reveal (widget colour,
    /// theme token, framework row, or the `_paintCheck` fallback),
    /// before any reverse-fade or sRGB solving.
    pub(in crate::components::selection) paint_color: Color,
    /// Opaque colour under the checkmark: the chip background, or the
    /// avatar fill when [`Self::over_avatar`].
    pub(in crate::components::selection) backdrop: Color,
    /// Whether the checkmark paints over an avatar (with the selection
    /// scrim) instead of reserving its own slot.
    pub(in crate::components::selection) over_avatar: bool,
    /// Whether `paint_color` is already solved against its backdrop
    /// (the disabled content tint), so stroke colours must paint it
    /// verbatim instead of solving a second time.
    pub(in crate::components::selection) paint_pre_solved: bool,
    /// Width of the checkmark slot box at full reveal (Flutter's
    /// `contentSize` avatar box, `chip.dart:1880-1888`); the selection
    /// transition animates the node width between 0 and this value for
    /// slot-capable chips.
    pub(in crate::components::selection) slot_width_dp: f32,
    /// Height of the avatar box the checkmark path is laid out in
    /// (Flutter `avatar.size.height`, `chip.dart:2179,2224`); the
    /// stroke width and path points scale with it.
    pub(in crate::components::selection) avatar_height_dp: f32,
}

/// Which leg of the checkmark path a [`Md3ChipCheckStroke`] node draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::components::selection) enum Md3ChipCheckStrokeKind {
    /// Short leg (`start` to `mid`, `chip.dart:2191-2192`).
    Short,
    /// Long leg (`mid` to `end`, `chip.dart:2192-2193`).
    Long,
}

/// Marker for one rotated rectangle drawing a checkmark leg.
#[derive(Component)]
pub(in crate::components::selection) struct Md3ChipCheckStroke(
    /// The leg this node draws.
    pub(in crate::components::selection) Md3ChipCheckStrokeKind,
);

/// Marker for the selection-scrim node painted over a chip avatar
/// (`_paintSelectionOverlay`, `chip.dart:2209-2222`).
#[derive(Component)]
pub(in crate::components::selection) struct Md3ChipCheckScrim;

/// Marker for the plate carrying a chip's checkmark strokes. Flutter
/// offsets the avatar box by the drawer deficit
/// (`start - avatar.width + scaledWidth`, `chip.dart:2087`), so the
/// transition system shifts the plate left by the same amount while
/// the drawer animates.
#[derive(Component)]
pub(in crate::components::selection) struct Md3ChipCheckPlate;

/// The checkmark stroke and scrim entities of one chip, recorded at
/// spawn so the transition and repaint systems address them directly
/// instead of searching the subtree per frame.
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3ChipCheckParts {
    /// Short-leg stroke node.
    pub(in crate::components::selection) short: Entity,
    /// Long-leg stroke node.
    pub(in crate::components::selection) long: Entity,
    /// Avatar scrim node (`None` without an avatar).
    pub(in crate::components::selection) scrim: Option<Entity>,
    /// Stroke plate node.
    pub(in crate::components::selection) plate: Entity,
}

/// Queries used by [`advance_chip_selection_system`].
#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::components::selection) struct ChipSelectionQueries<'w, 's> {
    chips: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Md3ChipSelectionAnimation,
            &'static Children,
            &'static Md3ChipState,
            Option<&'static Md3ChipCheckParts>,
        ),
    >,
    children: Query<'w, 's, &'static Children>,
    marks: Query<
        'w,
        's,
        (&'static mut Node, &'static Md3ChipCheckmark),
        (
            With<Md3ChipCheckmark>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchThumbIcon>,
            Without<Md3RadioDot>,
            Without<Md3ChipAvatar>,
            Without<Md3ChipCheckStroke>,
            Without<Md3ChipCheckPlate>,
        ),
    >,
    plates:
        Query<'w, 's, &'static mut Node, (With<Md3ChipCheckPlate>, Without<Md3ChipCheckStroke>)>,
    strokes: Query<
        'w,
        's,
        (
            &'static mut BackgroundColor,
            &'static mut Node,
            &'static mut UiTransform,
            &'static Md3ChipCheckStroke,
        ),
        (
            With<Md3ChipCheckStroke>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipCheckScrim>,
        ),
    >,
    scrims: Query<
        'w,
        's,
        &'static mut BackgroundColor,
        (With<Md3ChipCheckScrim>, Without<Md3ChipCheckStroke>),
    >,
    avatars: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3ChipAvatar>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipCheckStroke>,
            Without<Md3ChipCheckPlate>,
        ),
    >,
}

/// Advances the chip select/drawer controllers and writes their values
/// onto the checkmark slot, glyph, and avatar drawer.
///
/// Registered after the shared selection-transition system, whose chip
/// arm still writes the same nodes from its single eased progress; this
/// system runs last and overwrites them with the separate-controller
/// values while a run is in flight. Resting chips are never written.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-chip controller application step (slot, strokes, scrim, avatar)"
)]
pub(in crate::components::selection) fn advance_chip_selection_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    ticker_gate: TickerGate,
    mut queries: ChipSelectionQueries,
) {
    let ChipSelectionQueries {
        chips,
        children,
        marks,
        plates,
        strokes,
        scrims,
        avatars,
    } = &mut queries;
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);

    for (entity, mut animation, root_children, state, parts) in chips.iter_mut() {
        let was_settled = animation.is_settled();
        if !ticker_gate.allows(entity) {
            // Muted ticker: the controllers keep time (like the shared
            // accrue) but nothing is repainted this frame. A settled
            // chip must not call `advance` through the `Mut` at all —
            // the mutable deref alone would mark it changed every frame.
            if !was_settled {
                animation.advance(dt_secs, reduced_motion);
            }
            continue;
        }
        if was_settled || !animation.advance(dt_secs, reduced_motion) {
            continue;
        }
        let check = animation.checkmark_value();
        let drawer = animation.drawer_value();
        let reversing = animation.select_reversing;
        let checkmark_allowed = state.show_checkmark.unwrap_or(true);
        let slot_capable = checkmark_allowed
            && matches!(state.leading, ChipLeading::None | ChipLeading::Checkmark)
            && (state.kind.is_toggling() || state.leading.is_checkmark());

        // The checkmark and avatar live under the paint child, so
        // descend one level before matching markers (like the shared
        // transition's chip arm).
        let mut candidates: Vec<Entity> = root_children.iter().copied().collect();
        for child in root_children.iter().copied() {
            if let Ok(grandchildren) = children.get(child) {
                candidates.extend(grandchildren.iter().copied());
            }
        }
        let over_avatar = matches!(state.leading, ChipLeading::Avatar | ChipLeading::Entity(_));
        let avatar_slot_dp = candidates
            .iter()
            .find_map(|child| marks.get(*child).ok())
            .map_or(CHIP_AVATAR_DP, |(_, mark)| mark.avatar_height_dp);
        for &child in &candidates {
            if let Ok((mut node, mark)) = marks.get_mut(child) {
                // The slot node only reserves layout width; the strokes
                // themselves live on the plate (inside the slot, or over
                // the avatar) and are written through `parts` below.
                // Over an avatar the slot never mounts: Flutter keeps
                // the avatar box and paints the check over it
                // (`chip.dart:2209-2228`).
                if over_avatar {
                    node.display = Display::None;
                    node.width = Val::Px(0.0);
                } else {
                    let shown = checkmark_allowed && (check > 0.0 || animation.select_target > 0.0);
                    let width = if shown || slot_capable {
                        mark.slot_width_dp * drawer
                    } else {
                        0.0
                    };
                    node.display = if shown || slot_capable {
                        Display::Flex
                    } else {
                        Display::None
                    };
                    node.width = Val::Px(width);
                }
            }
            if let Ok(mut node) = avatars.get_mut(child) {
                // An avatar chip's drawer stays open (its target is 1
                // whenever an avatar is shown, `chip.dart:1269-1273`):
                // the avatar keeps its full box and the checkmark
                // paints over it with the selection scrim.
                node.width = Val::Px(avatar_slot_dp);
                node.display = Display::Flex;
            }
        }
        // The stroke path and scrim, addressed directly through the
        // parts recorded at spawn (no per-frame search).
        if let Some(parts) = parts
            && let Some(mark_entity) = candidates
                .iter()
                .copied()
                .find(|child| marks.get(*child).is_ok())
            && let Ok((_, mark)) = marks.get(mark_entity)
        {
            let mark = *mark;
            let shown = checkmark_allowed && (check > 0.0 || animation.select_target > 0.0);
            let draw_t = if reversing { 1.0 } else { check };
            // Flutter offsets the avatar box by the drawer deficit
            // (`chip.dart:2087`): the full-size box's right edge stays
            // fixed while its width animates, so the check origin
            // shifts left by `fullWidth - scaledWidth` mid-run.
            if !mark.over_avatar
                && let Ok(mut plate_node) = plates.get_mut(parts.plate)
            {
                plate_node.left = Val::Px(-mark.slot_width_dp * (1.0 - drawer));
            }
            let placements = chip_checkmark_placements(mark.avatar_height_dp, draw_t);
            let backdrop = chip_check_backdrop(&mark, check);
            let colour = if shown {
                chip_stroke_color(
                    mark.paint_color,
                    backdrop,
                    reversing,
                    check,
                    mark.paint_pre_solved,
                )
            } else {
                Color::NONE
            };
            for stroke_entity in [parts.short, parts.long] {
                if let Ok((mut background, mut node, mut transform, kind)) =
                    strokes.get_mut(stroke_entity)
                {
                    let placement = placements[match kind.0 {
                        Md3ChipCheckStrokeKind::Short => 0,
                        Md3ChipCheckStrokeKind::Long => 1,
                    }];
                    let (left, top, width, angle) = placement;
                    background.0 = colour;
                    node.left = Val::Px(left);
                    node.top = Val::Px(top);
                    node.width = Val::Px(width);
                    transform.rotation = Rot2::radians(angle);
                }
            }
            if let Some(scrim) = parts.scrim
                && let Ok(mut background) = scrims.get_mut(scrim)
            {
                background.0 = if shown || check > 0.0 {
                    chip_scrim_color(mark.backdrop, check)
                } else {
                    Color::NONE
                };
            }
        }
    }
}

impl super::ChipVisuals<'_, '_> {
    /// Repaints one chip's checkmark strokes and avatar scrim for a
    /// state change (called from `apply_visuals` in `../mod.rs`).
    ///
    /// Resolves the paint colour for the new state (widget colour,
    /// then theme token, then the framework row, then the
    /// `_paintCheck` fallback for kinds whose defaults carry no
    /// colour), records it with its backdrop on the mark, and paints
    /// the strokes at the current animation value. The transition
    /// system owns every later frame of the run; placements are not
    /// rewritten here, so a settled repaint touches colours only.
    #[allow(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "one repaint step carrying the already-resolved apply_visuals inputs"
    )]
    pub(super) fn repaint_chip_checkmark(
        &mut self,
        entity: Entity,
        paint_children: &[Entity],
        state: &Md3ChipState,
        scheme: Option<&crate::foundations::color::Md3ColorScheme>,
        disabled: bool,
        selected: bool,
        checkmark_reverse_running: bool,
        checkmark_token: crate::foundations::color::SemanticToken,
        theme_checkmark_applied: bool,
        widget_checkmark: Option<Color>,
        resolved_backdrop: Option<Color>,
    ) {
        use super::super::common::{disabled_container_color, disabled_content_color};
        use super::tokens::chip_fallback_checkmark_color;
        let Ok(parts) = self.check_parts.get(entity) else {
            return;
        };
        let parts = *parts;
        let Some(mark_entity) = paint_children
            .iter()
            .copied()
            .find(|child| self.checkmarks.get(*child).is_ok())
        else {
            return;
        };
        let (old_paint, over_avatar, avatar_height_dp) = self
            .checkmarks
            .get(mark_entity)
            .map_or((Color::NONE, false, 0.0), |mark| {
                (mark.paint_color, mark.over_avatar, mark.avatar_height_dp)
            });
        let avatar_bg = scheme.map(|scheme| {
            if disabled {
                disabled_container_color(scheme)
            } else {
                scheme.color(crate::foundations::color::SemanticToken::SurfaceContainerHighest)
            }
        });
        let paint_color = if disabled {
            scheme.map_or(old_paint, disabled_content_color)
        } else if let Some(widget) = widget_checkmark {
            widget
        } else if theme_checkmark_applied {
            scheme.map_or(old_paint, |scheme| scheme.color(checkmark_token))
        } else if matches!(
            state.kind,
            super::Md3ChipKind::Assist | super::Md3ChipKind::Plain
        ) {
            scheme.map_or(old_paint, |scheme| {
                chip_fallback_checkmark_color(scheme.is_dark, over_avatar)
            })
        } else {
            scheme.map_or(old_paint, |scheme| scheme.color(checkmark_token))
        };
        let backdrop = if over_avatar {
            avatar_bg.unwrap_or(Color::NONE)
        } else {
            resolved_backdrop.unwrap_or(Color::NONE)
        };
        let (value, reversing) = self.chip_animations.get(entity).map_or_else(
            |_| (f32::from(u8::from(selected)), false),
            |animation| (animation.checkmark_value(), animation.select_reversing),
        );
        let shown = state.show_checkmark.unwrap_or(true) && (selected || checkmark_reverse_running);
        let mut mark_ref = Md3ChipCheckmark {
            paint_color,
            backdrop,
            over_avatar,
            paint_pre_solved: disabled,
            slot_width_dp: 0.0,
            avatar_height_dp,
        };
        // Preserve the slot width recorded at spawn.
        if let Ok(existing) = self.checkmarks.get(mark_entity) {
            mark_ref.slot_width_dp = existing.slot_width_dp;
        }
        if let Ok(mut mark) = self.checkmarks.get_mut(mark_entity) {
            *mark = mark_ref;
        }
        let colour = if shown {
            chip_stroke_color(
                paint_color,
                chip_check_backdrop(&mark_ref, value),
                reversing,
                value,
                disabled,
            )
        } else {
            Color::NONE
        };
        // Only the colour is repainted here; placements are owned by
        // the transition system (and the spawn).
        for stroke_entity in [parts.short, parts.long] {
            if let Ok(mut background) = self.check_strokes.get_mut(stroke_entity) {
                background.0 = colour;
            }
        }
        if let Some(scrim) = parts.scrim
            && let Ok(mut background) = self.check_scrims.get_mut(scrim)
        {
            background.0 = if shown {
                chip_scrim_color(backdrop, value)
            } else {
                Color::NONE
            };
        }
    }
}

/// Duration of Flutter's chip shape animation in seconds
/// (`pressedAnimationDuration`, `chip.dart:999`, passed as the
/// `Material` `animationDuration` at `chip.dart:1408`): the shape —
/// including its `side` colour — lerps over 75 ms through
/// `AnimatedPhysicalModel` (`Curves.fastOutSlowIn`,
/// `material.dart:521`).
pub(super) const CHIP_SHAPE_ANIMATION_SECS: f32 = 0.075;

/// Straight (non-premultiplied) sRGB mix, mirroring Dart's `Color.lerp`
/// (`BorderSide.lerp` lerps its colour this way): a transition between
/// a transparent side and an opaque one passes through colours darker
/// than both endpoints, which is exactly the mid-toggle border tone
/// Flutter paints.
fn straight_mix(from: Color, to: Color, t: f32) -> Color {
    use bevy::color::Alpha as _;
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    let from = from.to_srgba();
    let to = to.to_srgba();
    let mix = |a: f32, b: f32| a.mul_add(1.0 - t, b * t);
    Color::Srgba(Srgba::new(
        mix(from.red, to.red).clamp(0.0, 1.0),
        mix(from.green, to.green).clamp(0.0, 1.0),
        mix(from.blue, to.blue).clamp(0.0, 1.0),
        mix(from.alpha(), to.alpha()).clamp(0.0, 1.0),
    ))
}

/// In-flight shape-side colour transition of one chip, started by the
/// visuals sync when a selection flip changes the resolved border
/// colour. Lives on the chip root; paints the foreground border
/// overlay until it settles, then removes itself and restores the
/// overlay's theme binding.
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3ChipBorderTransition {
    /// Border colour at the start of the transition.
    pub(super) from: Color,
    /// Border colour the transition heads towards.
    pub(super) to: Color,
    /// Seconds elapsed in the current transition.
    pub(super) elapsed_secs: f32,
    /// Foreground overlay entity whose `BorderColor` is painted.
    pub(super) target: Entity,
    /// Effective colour under the animated border: the target side
    /// composited over the fill (see [`chip_border_backdrop`]), used
    /// as the backdrop for solving the straight-lerped colour into
    /// Bevy's linear blend. The kit's foreground overlay paints over
    /// the ink splash like Flutter's foreground border, but the
    /// solve assumes the splash-free stack (the splash lies between
    /// the Ink decoration and the foreground border in Flutter too).
    pub(super) backdrop: Color,
    /// Theme role to rebind on the target at settle (`None` for a direct
    /// colour with no binding).
    pub(super) border_token: Option<crate::foundations::color::SemanticToken>,
}

/// The effective backdrop under a chip's animated foreground border.
///
/// Flutter paints the outline twice during the shape animation: the
/// `Ink` decoration (`chip.dart:1470-1472`) paints the *new* shape
/// including its side at once, and the `Material`'s animated shape
/// (`chip.dart:1446-1447`, 75 ms) then paints the lerped side over
/// it. So on deselecting, the fading side composites over the
/// finished side over the fill — `c·(1−p) + c·p·p` per channel with
/// the straight lerp from transparent — not over the fill alone.
/// On selecting the new side is transparent and the backdrop is the
/// fill unchanged (elevated chips likewise have no side).
#[must_use]
pub(super) fn chip_border_backdrop(fill: Color, to_side: Color) -> Color {
    use bevy::color::Alpha as _;
    let alpha = to_side.alpha();
    if alpha >= 1.0 {
        to_side
    } else if alpha <= 0.0 {
        fill
    } else {
        bevy_ui_foundation::srgb_blended_color(to_side, fill, alpha)
    }
}

impl Md3ChipBorderTransition {
    /// Creates a transition from `from` to `to` on `target`.
    pub(super) const fn new(
        from: Color,
        to: Color,
        target: Entity,
        backdrop: Color,
        border_token: Option<crate::foundations::color::SemanticToken>,
    ) -> Self {
        Self {
            from,
            to,
            elapsed_secs: 0.0,
            target,
            backdrop,
            border_token,
        }
    }

    /// Advances the transition by `delta_secs` and returns the blended
    /// colour to paint (`to` once settled).
    pub(super) fn advance(&mut self, delta_secs: f32) -> Color {
        if delta_secs.is_finite() && delta_secs > 0.0 {
            self.elapsed_secs = (self.elapsed_secs + delta_secs).min(CHIP_SHAPE_ANIMATION_SECS);
        }
        let t = crate::foundations::motion::FAST_OUT_SLOW_IN;
        let progress = bevy_ui_foundation::numeric::cubic_bezier_ease_const(
            t[0],
            t[1],
            t[2],
            t[3],
            (self.elapsed_secs / CHIP_SHAPE_ANIMATION_SECS).clamp(0.0, 1.0),
        );
        if progress >= 1.0 {
            self.to
        } else {
            straight_mix(self.from, self.to, progress)
        }
    }

    /// Returns `true` once the transition reached its target colour.
    pub(super) fn is_settled(&self) -> bool {
        self.elapsed_secs >= CHIP_SHAPE_ANIMATION_SECS
    }
}

/// Advances chip border transitions after the chip state sync wrote the
/// new selection's palette: paints each in-flight overlay border with
/// the straight-lerped colour and settles it onto its target (then the
/// theme binding is restored). Reduced Motion snaps in one frame, like
/// every other chip controller here.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export in the private toggles module (toggles/mod.rs); pub(crate) on the definition keeps the effective ceiling at that re-export, pub would expose the system in the public API"
)]
pub(crate) fn advance_chip_border_transition_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut transitions: Query<(Entity, &mut Md3ChipBorderTransition)>,
    mut borders: Query<&mut bevy::ui::BorderColor>,
    mut commands: bevy::ecs::system::Commands,
) {
    use bevy::color::Alpha as _;
    let delta = time.map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.is_some_and(|theme| theme.reduced_motion);
    for (entity, mut transition) in &mut transitions {
        let painted = if reduced_motion {
            transition.to
        } else {
            let lerped = transition.advance(delta);
            // Bevy blends the border in linear space; solve the
            // straight-lerped colour so the blend over the fill
            // lands on Flutter's sRGB-blended result. At settle the
            // authored target paints verbatim.
            if transition.is_settled() || lerped.alpha() >= 1.0 {
                lerped
            } else {
                bevy_ui_foundation::srgb_exact_color(lerped, transition.backdrop, lerped.alpha())
            }
        };
        let settled = reduced_motion || transition.is_settled();
        if let Ok(mut border) = borders.get_mut(transition.target) {
            let color = painted;
            let expected = bevy::ui::BorderColor::all(color);
            if *border != expected {
                *border = expected;
            }
        }
        if settled {
            if let Some(token) = transition.border_token {
                commands
                    .entity(transition.target)
                    .insert(crate::foundations::theme::ThemeBorderColor::new(token));
            }
            commands.entity(entity).remove::<Md3ChipBorderTransition>();
        }
    }
}

/// Marker on a chip paint surface whose shadow suppression is deferred
/// until its elevation transition settles at 0: losing cast status at
/// a selection flip must not drop the shadow in one frame while the
/// press elevation is still animating back down (Flutter lerps both
/// elevation and shadow colour over the same 75 ms,
/// `chip.dart:999,1408`). Carries the scheme shadow colour being
/// faded to transparent by the suppression system.
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3ChipShadowPendingSuppression {
    /// Scheme shadow colour at full alpha (the fade's start point).
    pub(super) shadow: Color,
}

/// Suppresses deferred chip shadows once the painted elevation has
/// settled at level 0: inserts the transparent `ThemeShadowColor` the
/// visuals sync held off, then removes the marker. Runs after the
/// ripple update advanced the elevation transition this frame.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by selection/runtime.rs through the pub(in crate::components::selection) re-export in the private toggles module (toggles/mod.rs); pub(crate) on the definition keeps the effective ceiling at that re-export, pub would expose the system in the public API"
)]
pub(crate) fn advance_chip_shadow_suppression_system(
    mut pending: Query<(Entity, &Md3ChipShadowPendingSuppression, &ChildOf)>,
    elevations: Query<&crate::foundations::elevation::ThemeElevation>,
    transitions: Query<&crate::effects::ripple::Md3ElevationTransition>,
    shadow_overrides: Query<&crate::foundations::elevation::ThemeShadowColor>,
    mut commands: bevy::ecs::system::Commands,
) {
    use bevy::color::{Alpha as _, Color};
    for (paint, marker, parent) in &mut pending {
        let level_settled = elevations.get(paint).is_ok_and(|elevation| {
            elevation.level == crate::foundations::elevation::ElevationLevel::Level0
        });
        let transition = transitions.get(parent.parent()).ok();
        let transition_settled = transition.is_none_or(|transition| !transition.is_active());
        if level_settled && transition_settled {
            commands
                .entity(paint)
                .insert(crate::foundations::elevation::ThemeShadowColor::new(
                    Color::NONE,
                ))
                .remove::<Md3ChipShadowPendingSuppression>();
            continue;
        }
        // Fade the shadow colour with the elevation itself: Flutter
        // lerps elevation and shadow colour over the same tween, so
        // the cast shadow darkens by (dp fraction) x (colour alpha
        // fraction), not by dp alone.
        let factor = transition.map_or(1.0, |transition| {
            if transition.from_dp > f32::EPSILON {
                (transition.current_dp() / transition.from_dp).clamp(0.0, 1.0)
            } else {
                1.0
            }
        });
        let faded = marker.shadow.with_alpha(marker.shadow.alpha() * factor);
        let current = shadow_overrides.get(paint).ok().map(|over| over.0);
        if current != Some(faded) {
            commands
                .entity(paint)
                .insert(crate::foundations::elevation::ThemeShadowColor::new(faded));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::transition::CHIP_SELECT_SECS;
    use super::Md3ChipSelectionAnimation;

    /// Advances `animation` in 10 ms frames for `millis` and returns it.
    fn run(mut animation: Md3ChipSelectionAnimation, millis: u32) -> Md3ChipSelectionAnimation {
        for _ in 0..(millis / 10) {
            animation.advance(0.010, false);
        }
        animation
    }

    #[test]
    fn drawer_and_checkmark_follow_separate_controllers() {
        // Flutter (`chip.dart:1034-1081`): at 100 ms of the 195 ms select
        // run the 150 ms drawer controller is ~93 % open while the
        // checkmark's 150 ms interval tail is only ~57 % through; the
        // shared single-progress model reported both at ~57 %.
        let mut animation = Md3ChipSelectionAnimation::settled(false, false, CHIP_SELECT_SECS);
        animation.retarget(true, true, CHIP_SELECT_SECS);
        let mid = run(animation, 100);
        assert!(
            mid.drawer_value() > 0.85,
            "drawer ~93% open at 100 ms, got {}",
            mid.drawer_value()
        );
        assert!(
            mid.checkmark_value() > 0.4 && mid.checkmark_value() < 0.75,
            "checkmark tail ~57% at 100 ms, got {}",
            mid.checkmark_value()
        );
        assert!(mid.drawer_value() > mid.checkmark_value() + 0.2);

        // At 30 ms the checkmark interval has not started (it begins at
        // 45 ms into the select run) but the drawer already opened.
        let mut early = Md3ChipSelectionAnimation::settled(false, false, CHIP_SELECT_SECS);
        early.retarget(true, true, CHIP_SELECT_SECS);
        let early = run(early, 30);
        assert_eq!(early.checkmark_value(), 0.0);
        assert!(
            early.drawer_value() > 0.1,
            "drawer at 30 ms: {}",
            early.drawer_value()
        );

        // Settled selected rests at exactly 1 on both.
        let done = run(mid, 200);
        assert!(done.is_settled());
        assert_eq!(done.checkmark_value(), 1.0);
        assert_eq!(done.drawer_value(), 1.0);
    }

    #[test]
    fn border_backdrop_is_the_target_side_over_the_fill() {
        use super::{chip_border_backdrop, straight_mix};
        use bevy::color::{Alpha as _, Color};
        // Flutter paints the new shape (with its side) in the Ink
        // decoration first, then the animated foreground side over
        // it (`chip.dart:1446-1447,1470-1472`). At 30 ms of the
        // 75 ms shape animation progress is fastOutSlowIn(0.4) =
        // 0.61, and the deselecting border lands on
        // c·(1−p) + c·p·p per channel: (56,53,59) dark against the
        // recorded (56,53,60), (154,149,158) light against the
        // recorded (151–153,148–150,154–156) (the few levels' gap
        // there is the splash between the two paint layers).
        let painted_at_30ms = |fill: Color, to: Color| {
            let backdrop = chip_border_backdrop(fill, to);
            let t = crate::foundations::motion::FAST_OUT_SLOW_IN;
            let p = bevy_ui_foundation::numeric::cubic_bezier_ease_const(
                t[0],
                t[1],
                t[2],
                t[3],
                30.0 / 75.0,
            );
            let lerped = straight_mix(Color::NONE, to, p);
            let solved = bevy_ui_foundation::srgb_exact_color(lerped, backdrop, lerped.alpha());
            // Bevy's linear blend of the solved colour over the backdrop.
            let fg = solved.to_linear();
            let bg = backdrop.to_linear();
            let a = solved.alpha();
            let bytes = |f: f32, b: f32| {
                let linear = a.mul_add(f - b, b);
                let srgb = if linear <= 0.003_130_8 {
                    linear * 12.92
                } else {
                    1.055_f32.mul_add(linear.powf(1.0 / 2.4), -0.055)
                };
                (srgb.clamp(0.0, 1.0) * 255.0).round()
            };
            [
                bytes(fg.red, bg.red),
                bytes(fg.green, bg.green),
                bytes(fg.blue, bg.blue),
            ]
        };
        let dark = painted_at_30ms(Color::srgb_u8(20, 18, 24), Color::srgb_u8(73, 69, 78));
        assert!(
            (dark[0] - 56.0).abs() <= 1.0
                && (dark[1] - 53.0).abs() <= 1.0
                && (dark[2] - 59.0).abs() <= 1.5,
            "dark deselect border at 30 ms: {dark:?}, want about (56, 53, 59)"
        );
        let light = painted_at_30ms(Color::srgb_u8(253, 247, 255), Color::srgb_u8(202, 196, 207));
        assert!(
            (light[0] - 154.0).abs() <= 2.0
                && (light[1] - 149.0).abs() <= 2.0
                && (light[2] - 158.0).abs() <= 2.0,
            "light deselect border at 30 ms: {light:?}, want about (154, 149, 158)"
        );
        // Selecting (target side transparent) keeps the fill backdrop.
        assert_eq!(
            chip_border_backdrop(Color::srgb_u8(20, 18, 24), Color::NONE),
            Color::srgb_u8(20, 18, 24)
        );
    }

    #[test]
    fn stroke_placements_follow_the_flutter_path_over_time() {
        use super::chip_checkmark_placements;
        // At the 20 dp avatar box: check size 15 dp inset 2.5 dp,
        // points start (4.75, 9.25), mid (8.5, 13.0), end (15.25, 6.25)
        // (`chip.dart:2191-2193,2224-2228`), stroke 2 * 20 / 24 dp.
        let at_zero = chip_checkmark_placements(20.0, 0.0);
        assert_eq!(at_zero[0].2, 0.0, "nothing drawn at t=0 (short)");
        assert_eq!(at_zero[1].2, 0.0, "nothing drawn at t=0 (long)");

        let at_quarter = chip_checkmark_placements(20.0, 0.25);
        // Short leg half drawn: hypot(3.75, 3.75) / 2, no joint extension.
        assert!(
            (at_quarter[0].2 - 2.6517).abs() < 0.001,
            "short leg at t=0.25: {}",
            at_quarter[0].2
        );
        assert_eq!(at_quarter[1].2, 0.0, "long leg not started at t=0.25");

        let at_half = chip_checkmark_placements(20.0, 0.5);
        let full_short = 3.75_f32.hypot(3.75);
        assert!(
            (at_half[0].2 - full_short).abs() < 0.001,
            "short leg complete at t=0.5: {}",
            at_half[0].2
        );
        assert_eq!(at_half[1].2, 0.0, "long leg starts after t=0.5");

        let full = chip_checkmark_placements(20.0, 1.0);
        let extend = 2.0 * 20.0 / 24.0 / 2.0;
        assert!(
            (full[0].2 - (full_short + extend)).abs() < 0.001,
            "short leg extends past the joint at t=1: {}",
            full[0].2
        );
        assert!(
            (full[1].2 - (6.75_f32.hypot(6.75) - extend)).abs() < 0.001,
            "long leg starts half a stroke past the joint at t=1: {}",
            full[1].2
        );
        // Just past t=0.5 the long leg is shorter than the half-stroke
        // offset and collapses to width 0 instead of going negative.
        let just_past = chip_checkmark_placements(20.0, 0.51);
        assert_eq!(
            just_past[1].2, 0.0,
            "tiny long leg collapses, no negative width"
        );
        // Angles: short leg down-right, long leg up-right.
        assert!((full[0].3 - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        assert!((full[1].3 + std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        // Stroke width scales with the avatar height (`chip.dart:2179`).
        assert!((super::chip_checkmark_stroke_dp(24.0) - 2.0).abs() < 1e-6);
        assert!((super::chip_checkmark_stroke_dp(48.0) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn stroke_rectangles_do_not_overlap_at_the_joint() {
        use super::chip_checkmark_placements;
        // A translucent stroke would paint twice wherever the two
        // rectangles overlap. The legs are perpendicular, so they
        // tile exactly: sample the plate densely and count doubly
        // covered points at several draw progresses.
        let height = super::chip_checkmark_stroke_dp(20.0);
        let inside = |placement: &(f32, f32, f32, f32), x: f32, y: f32| {
            let (left, top, width, angle) = *placement;
            if width <= 0.0 {
                return false;
            }
            let centre = (left + width / 2.0, top + height / 2.0);
            let dir = (angle.cos(), angle.sin());
            let rel = (x - centre.0, y - centre.1);
            rel.0.mul_add(dir.0, rel.1 * dir.1).abs() <= width / 2.0 + 1e-4
                && rel.1.mul_add(dir.0, -rel.0 * dir.1).abs() <= height / 2.0 + 1e-4
        };
        for t in [0.55_f32, 0.75, 1.0] {
            let placements = chip_checkmark_placements(20.0, t);
            let mut both = 0_u32;
            for row in 0_u16..400 {
                for col in 0_u16..400 {
                    let (x, y) = (f32::from(col) * 0.05, f32::from(row) * 0.05);
                    if inside(&placements[0], x, y) && inside(&placements[1], x, y) {
                        both += 1;
                    }
                }
            }
            assert_eq!(both, 0, "rectangles overlap at t={t}: {both} samples");
        }
    }

    #[test]
    fn stroke_colour_fades_through_the_transparent_tween_solved_to_srgb() {
        use super::chip_stroke_color;
        use bevy::color::{Alpha as _, Color};
        let paint = Color::srgb(0.2, 0.15, 0.3);
        let backdrop = Color::WHITE;
        // Forward at rest: opaque paint verbatim.
        assert_eq!(chip_stroke_color(paint, backdrop, false, 1.0, false), paint);
        assert_eq!(
            chip_stroke_color(paint, backdrop, false, 1.0, true),
            paint,
            "pre-solved paints verbatim"
        );
        // Reverse at v: Dart lerps transparent -> paint per channel,
        // so rgb and alpha both scale by v; solved against white the
        // linear blend must land on Flutter's sRGB blend of that
        // faded colour.
        let v = 0.59;
        let solved = chip_stroke_color(paint, backdrop, true, v, false);
        let lin = |c: Color, a: f32, bg: Color| {
            let f = c.to_linear();
            let b = bg.to_linear();
            let mix = |x: f32, y: f32| a.mul_add(x - y, y);
            [
                mix(f.red, b.red),
                mix(f.green, b.green),
                mix(f.blue, b.blue),
            ]
        };
        let painted = lin(solved, solved.alpha(), backdrop);
        let painted_srgb = Color::LinearRgba(bevy::color::LinearRgba::new(
            painted[0], painted[1], painted[2], 1.0,
        ))
        .to_srgba();
        let paint_srgb = paint.to_srgba();
        let faded = [
            paint_srgb.red * v,
            paint_srgb.green * v,
            paint_srgb.blue * v,
        ];
        let faded_alpha = v;
        let want: Vec<f32> = faded
            .iter()
            .map(|c| (faded_alpha.mul_add(c - 1.0, 1.0) * 255.0).round())
            .collect();
        for (got, want) in [painted_srgb.red, painted_srgb.green, painted_srgb.blue]
            .iter()
            .zip(want.iter())
        {
            let byte = (*got * 255.0).round();
            assert!(
                (byte - want).abs() <= 1.0,
                "solved blend {byte} vs Flutter {want} (painted {painted:?})"
            );
        }
        // Endpoints: v=0 is transparent, and a translucent forward
        // paint is solved rather than painted nominally.
        assert_eq!(
            chip_stroke_color(paint, backdrop, true, 0.0, false),
            Color::NONE
        );
        let translucent = paint.with_alpha(0.5);
        let solved_fwd = chip_stroke_color(translucent, backdrop, false, 1.0, false);
        assert_ne!(
            solved_fwd.alpha(),
            0.5,
            "forward translucent paint is re-solved"
        );
    }

    #[test]
    fn reverse_keeps_full_check_fading_while_drawer_lags() {
        // Settled selected, then deselect: Flutter fades the full-size
        // checkmark over the 50 ms reverse tail while the drawer closes
        // over its own 150 ms controller with the 100 ms reverse
        // interval, so at 30 ms the drawer is still ~90 % open and the
        // checkmark alpha sits near ~59 % (`chip.dart:1064-1080,2134-2150`).
        let mut animation = Md3ChipSelectionAnimation::settled(true, true, CHIP_SELECT_SECS);
        animation.retarget(false, false, CHIP_SELECT_SECS);
        let mid = run(animation, 30);
        assert!(mid.select_reverse_running());
        assert!(
            mid.drawer_value() > 0.8,
            "drawer still ~90% open at 30 ms reverse, got {}",
            mid.drawer_value()
        );
        assert!(
            mid.checkmark_value() > 0.45 && mid.checkmark_value() < 0.75,
            "reverse fade ~59% at 30 ms, got {}",
            mid.checkmark_value()
        );

        // At 100 ms reverse the drawer controller (150 ms) has crossed
        // the reverse interval begin (100/195 of the select run read on
        // the drawer controller), so the drawer is fully closed.
        let late = run(mid, 70);
        assert_eq!(late.drawer_value(), 0.0);
        assert_eq!(late.checkmark_value(), 0.0);
    }

    #[test]
    fn idle_chips_are_not_marked_changed_muted_or_not() {
        // A settled chip must stay untouched on idle frames: calling
        // `advance` through the query `Mut` marks the component changed
        // even when nothing moves, which the muted-ticker branch used
        // to do for every settled chip on every frame.
        use bevy::app::{App, Update};
        use bevy::ecs::change_detection::DetectChanges as _;
        use bevy::ecs::entity::Entity;
        use bevy::ecs::hierarchy::ChildOf;
        use bevy_ui_foundation::TickerModeNode;

        use super::super::Md3ChipState;

        let mut app = App::new();
        app.add_systems(Update, super::advance_chip_selection_system);
        let settled = Md3ChipSelectionAnimation::settled(false, false, CHIP_SELECT_SECS);
        let muted = app
            .world_mut()
            .spawn((
                settled,
                Md3ChipState::default(),
                TickerModeNode { enabled: false },
            ))
            .id();
        let idle = app
            .world_mut()
            .spawn((settled, Md3ChipState::default()))
            .id();
        for chip in [muted, idle] {
            app.world_mut().spawn((ChildOf(chip),));
        }
        app.update();

        let tick_of = |app: &App, chip: Entity| {
            app.world()
                .entity(chip)
                .get_ref::<Md3ChipSelectionAnimation>()
                .map_or(0, |animation| animation.last_changed().get())
        };
        assert!(
            app.world()
                .entity(muted)
                .get_ref::<Md3ChipSelectionAnimation>()
                .is_some()
        );
        let muted_tick = tick_of(&app, muted);
        let idle_tick = tick_of(&app, idle);
        app.update();
        app.update();
        app.update();
        assert_eq!(
            tick_of(&app, muted),
            muted_tick,
            "muted settled chip must not be marked changed"
        );
        assert_eq!(
            tick_of(&app, idle),
            idle_tick,
            "settled chip must not be marked changed"
        );
    }
}
