//! Stepper scroll container and default continue/cancel controls.
//!
//! Flutter lays the vertical steps out in a `ListView`
//! (`stepper.dart:844-876`) and the horizontal panels plus one controls
//! row in a vertical `ListView` (`stepper.dart:956-970`), both driven by
//! `widget.physics`. The default controls are a `48 dp` row (top padding
//! `16`, horizontal button padding `16`, radius `2`, cancel start gap
//! `8`) whose Continue/Cancel buttons fire `onStepContinue` /
//! `onStepCancel` (`stepper.dart:600-678`).
//!
//! This module spawns the foundation scroll bundle both axes share (the
//! same assembly the drawer list and the tab strip use: `ScrollViewState` +
//! `ScrollPosition` + `ScrollConfig` + drag observers, never the stock
//! `ScrollArea` wheel path).
//!
//! It also spawns the default controls row, whose buttons move the stepper
//! state and emit `Md3StepContinue` / `Md3StepCancelled` through the
//! observer in `transition.rs`.

use super::state::{
    Md3StepControlButton, Md3StepControlKind, Md3StepperScrollView,
    STEPPER_CONTROLS_BUTTON_HEIGHT_DP, STEPPER_CONTROLS_BUTTON_PADDING_DP, STEPPER_CONTROLS_GAP_DP,
    STEPPER_CONTROLS_HEIGHT_DP, STEPPER_CONTROLS_RADIUS_DP, step_control_disabled,
};
use super::transition::on_md3_step_control_activated;
use crate::components::containment::{spawn_text, spawn_text_tinted};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::Md3ScrollViewport;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{
    DISABLED_CONTENT_OPACITY, disabled_color, disabled_color_for,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::foundations::typography::{Md3TextColorExplicit, TypeScaleToken};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::hover::PickingInteraction;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, InteractionDisabled, JustifyContent,
    Node, Overflow, RelativeCursorPosition, ScrollPosition, UiRect, Val,
};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::{
    ScrollAxis, ScrollPhysics, ScrollViewState, register_scroll_drag_observers,
};

/// Spawns the stepper's vertical scroll container under `parent` and
/// returns its entity.
///
/// The container carries the foundation scroll bundle with the
/// builder's `physics` materialised on the `ScrollConfig`, the
/// `ScrollViewState`, and the viewport bounce flag (spawn-time only,
/// like every other Md3 scroll root).
///
/// `flex_grow: 1` with a zero minimum height mirrors Flutter's
/// `shrinkWrap: true` list: natural height in an unconstrained column,
/// bounded (and scrolling) in a sized stage.
pub(super) fn spawn_stepper_scroll_view(
    parent: &mut ChildSpawnerCommands<'_>,
    physics: ScrollPhysics,
) -> Entity {
    let mut scroll_config = crate::md3_scroll_config(physics == ScrollPhysics::Bouncing);
    scroll_config.physics = physics;
    let mut scroll_view = ScrollViewState::default();
    scroll_view.axis = ScrollAxis::Vertical;
    scroll_view.auto_measure = false;
    scroll_view.apply_effective_physics(&scroll_config.effective_physics());
    let mut wrapper = parent.spawn((
        Md3StepperScrollView,
        Md3ScrollViewport {
            bounce: physics == ScrollPhysics::Bouncing,
            ..Md3ScrollViewport::default()
        },
        ScrollPosition(Vec2::ZERO),
        scroll_view,
        scroll_config,
        RelativeCursorPosition::default(),
        Node {
            width: Val::Percent(100.0),
            flex_grow: 1.0,
            min_height: Val::Px(0.0),
            overflow: Overflow::scroll_y(),
            flex_direction: FlexDirection::Column,
            ..Node::default()
        },
    ));
    let wrapper_id = wrapper.id();
    register_scroll_drag_observers(wrapper.commands_mut(), wrapper_id);
    wrapper_id
}

/// Mounts a host-supplied custom-controls entity under `parent_entity`
/// (the `controlsBuilder` slot, `stepper.dart:600-611`).
///
/// A single pre-spawned entity can only mount once: vertical steppers
/// place it in the spawn-active step's body, horizontal steppers in the
/// single controls row below the panels. Its inner buttons are the
/// host's own; drive the stepper through `Md3StepperState` writes.
///
/// In a vertical stepper the transition system re-parents the entity
/// into the active step's body on every step change (WP-25-4, NAV-12),
/// the way Flutter rebuilds `controlsBuilder` for each step
/// (`stepper.dart:830`); the horizontal row is shared and stays put.
pub(super) fn mount_custom_controls(
    parent: &mut ChildSpawnerCommands<'_>,
    parent_entity: Entity,
    controls: Entity,
) {
    parent
        .commands()
        .entity(controls)
        .insert(ChildOf(parent_entity));
}

/// Spawns the default Continue/Cancel controls row (`stepper.dart:627-677`).
///
/// Continue is disabled on the last step and Cancel on the first, the
/// mirror of Flutter leaving the corresponding callback `null` (a
/// disabled `TextButton`), derived by [`step_control_disabled`].
///
/// The transition system re-derives the horizontal stepper's single
/// shared row live on step changes (WP-25-4, NAV-12; `stepper.dart:967`
/// rebuilds it with `widget.currentStep`); the vertical per-body rows
/// are spawned with their own body's index, which never changes, so
/// they stay correct without a repaint.
pub(super) fn spawn_default_step_controls(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    index: usize,
    step_count: usize,
    wrapper_padding: UiRect,
) {
    let scheme = theme.color_scheme();
    let dark = scheme.is_dark;
    let continue_label = md3_builtin_label(&theme.locale, Md3BuiltInLabel::Continue).to_owned();
    let cancel_label = md3_builtin_label(&theme.locale, Md3BuiltInLabel::Cancel).to_owned();
    let continue_background = if dark {
        Color::NONE
    } else {
        scheme.color(SemanticToken::Primary)
    };
    let continue_foreground = if dark {
        SemanticToken::OnSurface
    } else {
        SemanticToken::OnPrimary
    };
    // Cancel ink at Flutter's nominal alpha, re-solved so Bevy's
    // linear blend over the surface equals Flutter's sRGB blend
    // (`stepper.dart:613-616`).
    let cancel_color = if dark {
        disabled_color_for(&scheme, Color::WHITE, 0.70)
    } else {
        disabled_color_for(&scheme, Color::BLACK, 0.54)
    };
    let mut wrapper = parent.spawn(Node {
        flex_direction: FlexDirection::Column,
        // The caller supplies the start inset: vertical rows sit inside
        // a body that already carries the 60 dp content start padding
        // (top padding only), horizontal rows share the body's start
        // inset so Continue aligns with the panel text (audit X13-2).
        padding: wrapper_padding,
        ..Node::default()
    });
    wrapper.with_children(|row_parent| {
        let mut row = row_parent.spawn(Node {
            height: Val::Px(STEPPER_CONTROLS_HEIGHT_DP),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            ..Node::default()
        });
        row.with_children(|buttons| {
            spawn_control_button(
                buttons,
                theme,
                owner,
                Md3StepControlKind::Continue,
                &continue_label,
                step_control_disabled(Md3StepControlKind::Continue, index, step_count),
                continue_background,
                ControlForeground::Token(continue_foreground),
                Val::ZERO,
            );
            spawn_control_button(
                buttons,
                theme,
                owner,
                Md3StepControlKind::Cancel,
                &cancel_label,
                step_control_disabled(Md3StepControlKind::Cancel, index, step_count),
                Color::NONE,
                ControlForeground::Tinted(cancel_color),
                Val::Px(STEPPER_CONTROLS_GAP_DP),
            );
        });
    });
}

/// How a controls button's label is painted: a semantic token for
/// Continue (primary/on-primary per brightness), an explicit tint for
/// Cancel (`black54` light / `white70` dark, `stepper.dart:613-616`).
enum ControlForeground {
    /// Label painted from a semantic colour token.
    Token(SemanticToken),
    /// Label painted with an explicit colour.
    Tinted(Color),
}

/// Spawns one default controls button mirroring Flutter's `TextButton`
/// box (`height: 48`, horizontal padding `16`, radius `2`,
/// `stepper.dart:622-625, 629-631`).
#[allow(
    clippy::too_many_arguments,
    reason = "control button spawn mirrors the Flutter TextButton recipe (owner/kind/label/state/colours/gap)"
)]
fn spawn_control_button(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    owner: Entity,
    kind: Md3StepControlKind,
    label: &str,
    disabled: bool,
    background: Color,
    foreground: ControlForeground,
    margin_left: Val,
) {
    let scheme = theme.color_scheme();
    // A disabled step control paints no background and the disabled
    // ink (`onSurface` 38 %), like Flutter's disabled `TextButton`
    // (`stepper.dart:636-657`).
    let background = if disabled { Color::NONE } else { background };
    let foreground = if disabled {
        ControlForeground::Tinted(disabled_color(&scheme, DISABLED_CONTENT_OPACITY))
    } else {
        foreground
    };
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(label.to_owned());
    if disabled {
        a11y = a11y.with_disabled();
    }
    let mut button = parent.spawn((
        Md3StepControlButton { owner, kind },
        a11y,
        Button,
        PickingInteraction::default(),
        Md3InteractionState {
            disabled,
            ..Md3InteractionState::default()
        },
        BackgroundColor(background),
        Node {
            // The M3 button visual is 40 dp high inside the 48 dp
            // tap-target row (`stepper.dart:627-677` paints a
            // `TextButton` in a `SizedBox(height: 48)` whose button
            // surface is the standard 40 dp M3 height).
            height: Val::Px(STEPPER_CONTROLS_BUTTON_HEIGHT_DP),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            padding: UiRect::axes(Val::Px(STEPPER_CONTROLS_BUTTON_PADDING_DP), Val::ZERO),
            margin: UiRect::new(margin_left, Val::ZERO, Val::Px(4.0), Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(STEPPER_CONTROLS_RADIUS_DP)),
            flex_shrink: 0.0,
            ..Node::default()
        },
    ));
    if disabled {
        button.insert((Md3Disabled, InteractionDisabled));
    } else {
        button.insert((TabIndex(0), Md3FocusRing::new()));
        // Bind an enabled light-scheme Continue background to its
        // token so the stepper cross-fade's `ThemeColorAlpha` can
        // fade it with the rest of the body.
        if kind == Md3StepControlKind::Continue
            && background == scheme.color(SemanticToken::Primary)
        {
            button.insert(ThemeBackgroundColor::new(SemanticToken::Primary));
        }
    }
    button.observe(on_md3_step_control_activated);
    button.with_children(|content| match foreground {
        ControlForeground::Token(token) => {
            spawn_text(
                content,
                theme,
                label.to_owned(),
                token,
                TypeScaleToken::LabelLarge,
            );
        }
        ControlForeground::Tinted(color) => {
            let entity = spawn_text_tinted(
                content,
                theme,
                label.to_owned(),
                color,
                TypeScaleToken::LabelLarge,
            );
            // Protect the deliberate tint from the typography sync's
            // slot-colour write (the cross-fade walk rewrites this
            // TextColor every frame during step changes).
            content
                .commands()
                .entity(entity)
                .insert(Md3TextColorExplicit);
        }
    });
}
