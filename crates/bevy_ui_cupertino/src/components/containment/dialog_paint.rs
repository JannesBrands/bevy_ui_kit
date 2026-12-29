//! Alert-dialog spring paint system, split from [`super::dialog`] for
//! the file-size limit; registered by the containment plugin alongside
//! the dialog measurement step system.

use super::dialog::{
    CupertinoAlertDialogBarrier, CupertinoAlertDialogDismissed, CupertinoAlertDialogState,
};
use super::shared::{modal_dimmed_scaffold, step_timing};
use crate::foundations::theme::CupertinoThemeData;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, UiTransform};
use bevy_ui_foundation::{UiMotionConfig, UiOpacity};

/// Advances every alert dialog's spring and paints its appearance.
///
/// It paints the barrier, card scale, and opacity. It also
/// enforces the modal exit lifecycle.
///
/// While dismissing:
///
/// - the barrier wrapper is non-pickable, and
/// - the modal tab group is dropped.
///
/// That shutdown is issued once per exit via
/// `exit_interaction_off`. Re-presenting restores both.
///
/// [`CupertinoAlertDialogDismissed`] fires exactly once when the
/// reverse spring settles at zero. The `dismissed_reported` flag
/// tracks this.
#[allow(
    clippy::too_many_arguments,
    reason = "the spring paint reads the same root/barrier/surface queries the step system owns"
)]
/// The `UiOpacity` whose linear blend lands on Flutter's sRGB
/// `FadeTransition` result at `progress` for the dialog's dark
/// label ink over the barrier-dimmed scaffold backdrop.
///
/// Per-node opacity cannot reproduce a group fade for every pixel
/// colour at once; the label (the high-contrast ink) is the
/// representative, as in the button fade solve — at partial
/// progress the pale card fill follows within a few levels while
/// unsolved glyph cores measured 99 against Flutter's 30.
fn solved_dialog_fade(progress: f32, theme: Option<&CupertinoThemeData>) -> f32 {
    let nominal = progress.clamp(0.0, 1.0);
    if nominal <= 0.0 || nominal >= 1.0 {
        return nominal;
    }
    let Some(theme) = theme else {
        return nominal;
    };
    let backdrop = theme.resolved_color(&modal_dimmed_scaffold(theme, false));
    bevy_ui_foundation::srgb_matched_alpha(Color::BLACK, backdrop, nominal)
}

fn paint_dialog_springs(
    theme: Option<&CupertinoThemeData>,
    dialogs: &mut Query<(Entity, &mut CupertinoAlertDialogState, &mut BackgroundColor)>,
    barriers: &Query<&CupertinoAlertDialogBarrier>,
    root_tabs: &Query<Option<&TabGroup>>,
    parents: &Query<&ChildOf>,
    surfaces: &mut Query<(&mut UiTransform, &mut UiOpacity)>,
    dt: f32,
    reduced_motion: bool,
    commands: &mut Commands,
) {
    let mut painted: Vec<(Entity, f32, f32)> = Vec::new();
    for (root, mut state, mut background) in &mut *dialogs {
        let _ = state.advance(dt, reduced_motion);
        let barrier = state.barrier();
        if background.0 != barrier {
            background.0 = barrier;
        }
        painted.push((
            state.surface,
            state.scale(),
            solved_dialog_fade(state.opacity(), theme),
        ));
        // Presented mode only: the barrier wrapper is the root's
        // parent carrying the barrier marker. Inline previews have
        // no wrapper and skip the interaction shutdown entirely.
        let wrapper = parents
            .get(root)
            .ok()
            .map(ChildOf::parent)
            .filter(|parent| barriers.get(*parent).is_ok());
        if !state.presenting {
            if !state.exit_interaction_off {
                state.exit_interaction_off = true;
                commands.entity(root).remove::<TabGroup>();
                if let Some(wrapper) = wrapper {
                    commands.entity(wrapper).insert(Pickable::IGNORE);
                }
            }
            if !state.dismissed_reported && state.is_settled_closed() {
                state.dismissed_reported = true;
                commands.trigger(CupertinoAlertDialogDismissed { entity: root });
            }
        } else if wrapper.is_some() && root_tabs.get(root).is_ok_and(|tab| tab.is_none()) {
            // Re-presented after an exit shutdown (`present()` reset
            // `exit_interaction_off`; the missing tab group marks the
            // shutdown): restore the trap and the blocking barrier.
            commands.entity(root).insert(TabGroup::modal());
            if let Some(wrapper) = wrapper {
                commands.entity(wrapper).insert(Pickable {
                    should_block_lower: true,
                    is_hoverable: true,
                });
            }
        }
    }
    for (surface, scale, opacity) in painted {
        if let Ok((mut transform, mut surface_opacity)) = surfaces.get_mut(surface) {
            let scale = Vec2::splat(scale);
            if transform.scale != scale {
                transform.scale = scale;
            }
            if (surface_opacity.0 - opacity).abs() > f32::EPSILON {
                surface_opacity.0 = opacity;
            }
        }
    }
}

/// Paints every alert dialog's standard spring (see
/// `paint_dialog_springs`).
///
/// Covers the barrier background, card scale and opacity, plus the
/// settled-dismissal event and exit picking/tab-group withdrawal.
/// Split from the measurement system so both stay within Bevy's
/// system-parameter limit; the two touch disjoint queries and are
/// order-independent.
pub fn paint_cupertino_dialog_springs_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut dialogs: Query<(Entity, &mut CupertinoAlertDialogState, &mut BackgroundColor)>,
    barriers: Query<&CupertinoAlertDialogBarrier>,
    root_tabs: Query<Option<&TabGroup>>,
    parents: Query<&ChildOf>,
    mut surfaces: Query<(&mut UiTransform, &mut UiOpacity)>,
    mut commands: Commands,
) {
    let (dt, reduced_motion) = step_timing(time.as_deref(), theme.as_deref(), motion.as_deref());
    paint_dialog_springs(
        theme.as_deref(),
        &mut dialogs,
        &barriers,
        &root_tabs,
        &parents,
        &mut surfaces,
        dt,
        reduced_motion,
        &mut commands,
    );
}
