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

use bevy::color::Alpha;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::math::Vec2;
use bevy::prelude::{Text, TextColor};
use bevy::time::Time;
use bevy::ui::{Display, Node, UiTransform, Val};
use bevy_ui_foundation::TickerGate;
use bevy_ui_foundation::motion::EasingCurve;

use super::super::common::CHECK_GLYPH;
use super::super::radio::Md3RadioDot;
use super::super::switch::{Md3SwitchThumb, Md3SwitchThumbIcon};
use super::{CHIP_AVATAR_DP, ChipLeading, Md3ChipAvatar, Md3ChipCheckmark, Md3ChipState};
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
        ),
    >,
    children: Query<'w, 's, &'static Children>,
    marks: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut Text,
            &'static mut TextColor,
            &'static Md3ChipCheckmark,
            &'static mut UiTransform,
        ),
        (
            With<Md3ChipCheckmark>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchThumbIcon>,
            Without<Md3RadioDot>,
            Without<Md3ChipAvatar>,
        ),
    >,
    avatars: Query<'w, 's, &'static mut Node, (With<Md3ChipAvatar>, Without<Md3ChipCheckmark>)>,
}

/// Advances the chip select/drawer controllers and writes their values
/// onto the checkmark slot, glyph, and avatar drawer.
///
/// Registered after the shared selection-transition system, whose chip
/// arm still writes the same nodes from its single eased progress; this
/// system runs last and overwrites them with the separate-controller
/// values while a run is in flight. Resting chips are never written.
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
        avatars,
    } = &mut queries;
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);

    for (entity, mut animation, root_children, state) in chips.iter_mut() {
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
        for child in candidates {
            if let Ok((mut node, mut text, mut color, mark, mut transform)) = marks.get_mut(child) {
                let shown = checkmark_allowed && (check > 0.0 || animation.select_target > 0.0);
                if shown {
                    node.display = Display::Flex;
                    if slot_capable {
                        node.width = Val::Px(mark.slot_width_dp * drawer);
                    }
                    if text.0.is_empty() {
                        CHECK_GLYPH.clone_into(&mut text.0);
                    }
                    if reversing {
                        // Flutter paints the full stroke path while the
                        // reverse fade runs (`chip.dart:2144,2150`): the
                        // glyph keeps full size and only its alpha follows
                        // the reverse interval value.
                        transform.scale = Vec2::ONE;
                        color.0 = color.0.with_alpha(mark.base_alpha * check);
                    } else {
                        // Forwards Flutter draws the stroke progressively
                        // at full alpha (`chip.dart:2153-2167`); the kit's
                        // font glyph approximates the growing path with a
                        // scale, keeping the full alpha.
                        transform.scale = Vec2::splat(check);
                        color.0 = color.0.with_alpha(mark.base_alpha);
                    }
                } else if slot_capable {
                    node.display = Display::Flex;
                    node.width = Val::Px(mark.slot_width_dp * drawer);
                    text.0.clear();
                    transform.scale = Vec2::ZERO;
                } else {
                    node.display = Display::None;
                    text.0.clear();
                    transform.scale = Vec2::ZERO;
                }
            }
            if let Ok(mut node) = avatars.get_mut(child) {
                // The avatar drawer yields to the checkmark reveal: the
                // avatar box closes over the checkmark value (the path
                // Flutter paints over the avatar with its selection
                // scrim, `chip.dart:2170-2195`).
                let width = if checkmark_allowed {
                    CHIP_AVATAR_DP * (1.0 - check)
                } else {
                    CHIP_AVATAR_DP
                };
                node.width = Val::Px(width);
                node.display = if width > 0.01 {
                    Display::Flex
                } else {
                    Display::None
                };
            }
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
