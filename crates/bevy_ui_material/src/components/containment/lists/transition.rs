//! List item text colour selection transition and its frame system.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::text::TextColor;
use bevy::time::Time;
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::{EasingCurve, TickerGate, TimedColor};

use super::item::{Md3ListItemHeadlineText, Md3ListItemSlotText, Md3ListItemSupportingText};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeTextColor, ThemeTextColorAnimated};

/// Duration of Flutter's list-tile selection colour animation
/// (`kThemeAnimationDuration` = 200 ms, `list_tile.dart:916`).
const LIST_SELECTION_COLOR_SECS: f32 = 0.200;

/// Per-text colour transition of a list item selection change.
///
/// Flutter animates `ListTile` text styles with an
/// `AnimatedDefaultTextStyle` over `kThemeAnimationDuration` (200 ms) on
/// selection changes (`list_tile.dart:916`). The activation observer plants
/// one transition on every repainted headline/supporting/slot text;
/// [`animate_md3_list_item_text_colors_system`] lerps its [`TextColor`] on
/// `fastOutSlowIn` and removes the component at the target colour. Reduced
/// Motion resolves the lerp in one step.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ListItemTextColorTransition {
    /// Foundation timed colour transition driving the lerp.
    color: TimedColor,
}

impl Md3ListItemTextColorTransition {
    /// Creates a transition from `from` to `to` at progress zero.
    #[must_use]
    pub const fn new(from: Color, to: Color) -> Self {
        Self {
            color: TimedColor {
                from,
                to,
                elapsed_secs: 0.0,
                duration_secs: LIST_SELECTION_COLOR_SECS,
                full_duration_secs: LIST_SELECTION_COLOR_SECS,
                curve: EasingCurve::FastOutSlowIn,
                completed: false,
            },
        }
    }

    /// Returns the linear transition progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.color.progress()
    }

    /// Returns the colour the transition started from.
    #[must_use]
    pub const fn from_color(&self) -> Color {
        self.color.from
    }

    /// Returns the colour the transition settles at.
    #[must_use]
    pub const fn to_color(&self) -> Color {
        self.color.to
    }

    /// Returns the eased (`fastOutSlowIn`) transition progress.
    #[must_use]
    pub fn eased_progress(&self) -> f32 {
        self.color.curve.ease(self.color.progress())
    }

    /// Returns the interpolated colour at the current progress.
    #[must_use]
    pub fn current_color(&self) -> Color {
        self.color.value()
    }
}

/// Advances every list-item text colour transition.
///
/// Each frame the interpolated colour (200 ms `fastOutSlowIn`) overwrites
/// the [`TextColor`] the theme mirror just resolved, so the run order must
/// stay after `sync_theme_colors_system`; at completion the transition
/// component is removed and the theme mirror owns the settled colour.
/// Reduced Motion snaps to the target colour in one step.
pub fn animate_md3_list_item_text_colors_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    ticker_gate: TickerGate,
    mut transitions: Query<(Entity, &mut Md3ListItemTextColorTransition, &mut TextColor)>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    for (entity, mut transition, mut color) in &mut transitions {
        // `TickerMode` gate (ANIM-15/MOT-01): muted list-tile text accrues
        // wall time without rewriting `TextColor` or removing the
        // transition; the resume frame paints the accrued position.
        if !ticker_gate.allows(entity) {
            transition
                .color
                .accrue_muted(delta_secs, reduced_motion, ReducedMotionStyle::Snap);
            continue;
        }
        // `TimedColor::step` snaps to the target under Reduced Motion and
        // otherwise advances the same 200 ms `fastOutSlowIn` lerp the
        // hand-rolled counter ran, so a repaint mid-flight still restarts
        // from the currently rendered colour (see `repaint_item_text`).
        let _ = transition.color.step(delta_secs, reduced_motion);
        color.0 = transition.current_color();
        if transition.color.is_complete() {
            commands
                .entity(entity)
                .remove::<(Md3ListItemTextColorTransition, ThemeTextColorAnimated)>();
        }
    }
}

/// Repaints the headline, supporting, and slot texts of one list item.
///
/// The theme token flips immediately (so the settled colour tracks theme
/// switches), but the rendered [`TextColor`] cross-fades over 200 ms through
/// a [`Md3ListItemTextColorTransition`] planted on each repainted text,
/// mirroring Flutter's `AnimatedDefaultTextStyle` (`list_tile.dart:916`).
pub(super) fn repaint_item_text(
    entity: Entity,
    selected: bool,
    scheme: &crate::foundations::color::Md3ColorScheme,
    children: &Query<&Children>,
    texts: &mut Query<(
        &mut TextColor,
        &mut ThemeTextColor,
        Option<&Md3ListItemHeadlineText>,
        Option<&Md3ListItemSupportingText>,
        Option<&Md3ListItemSlotText>,
    )>,
    commands: &mut Commands,
) {
    if let Ok((mut color, mut theme_color, headline, supporting, slot)) = texts.get_mut(entity) {
        // Selection tints only the headline and supporting text with
        // `primary` (the demo's explicit `titleColor`/`supportingColor`,
        // `containment.dart:1394-1403`); the leading/trailing slots keep
        // `onSurfaceVariant` (the demo's explicit `slotColor`), and the
        // tile background is never repainted on selection.
        let token = if slot.is_some() {
            Some(SemanticToken::OnSurfaceVariant)
        } else if selected {
            if headline.is_some() || supporting.is_some() {
                Some(SemanticToken::Primary)
            } else {
                None
            }
        } else if headline.is_some() {
            Some(SemanticToken::OnSurface)
        } else if supporting.is_some() {
            Some(SemanticToken::OnSurfaceVariant)
        } else {
            None
        };
        if let Some(token) = token {
            theme_color.0 = token;
            let target = scheme.color(token);
            let current = color.0;
            if current == target {
                color.0 = target;
                commands
                    .entity(entity)
                    .remove::<(Md3ListItemTextColorTransition, ThemeTextColorAnimated)>();
            } else {
                commands.entity(entity).insert((
                    Md3ListItemTextColorTransition::new(current, target),
                    ThemeTextColorAnimated,
                ));
            }
        }
    }
    if let Ok(descendants) = children.get(entity) {
        for descendant in descendants.iter().copied() {
            repaint_item_text(descendant, selected, scheme, children, texts, commands);
        }
    }
}
