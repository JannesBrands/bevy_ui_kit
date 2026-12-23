//! `AlertDialog` action row: `Vec<Md3DialogAction>` rendered as Flutter's
//! `OverflowBar` of text buttons (`dialog.dart:883-895`).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) helpers live in a private submodule and are consumed by the sibling dialog module"
)]

use crate::components::actions::buttons::{Md3ButtonVariant, Md3CommonButton};
use crate::components::containment::insets_to_rect;
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::theme::{LayoutDirection, Md3Theme};
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::Commands;
use bevy::prelude::EntityEvent;
use bevy::ui::{AlignItems, FlexDirection, Node, Val};
use bevy_ui_foundation::{
    MainAxisAlignment, OverflowBarAlignment, OverflowBarNode, TextDirection, VerticalDirection,
};

/// One action button of an `AlertDialog`.
///
/// Mirrors a Flutter `actions` entry: a labelled button (text variant by
/// default). Activating an enabled action emits
/// [`Md3DialogActionActivated`] on the host dialog (carrying
/// [`Self::id`] and the label) and — unless [`Self::closes_dialog`] is
/// `false` — then dismisses the dialog, mirroring `Navigator.pop` from a
/// Flutter action button.
///
/// The opt-out mirrors Flutter, where the action's `onPressed` decides
/// whether the route pops, stays, or returns a value (`dialog.dart:616`;
/// re-audit F04).
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::derive_partial_eq_without_eq,
    reason = "minimum_height_dp is an f32, so Eq cannot be derived"
)]
pub struct Md3DialogAction {
    /// Visible button label.
    pub label: String,
    /// Optional stable identity of the action, carried by
    /// [`Md3DialogActionActivated`] so hosts can tell which button fired
    /// without matching on the label text.
    pub id: Option<String>,
    /// Whether activating the action dismisses the host dialog after the
    /// [`Md3DialogActionActivated`] event. Defaults to `true` (the
    /// historical pop behaviour); set `false` to keep the dialog open and
    /// let the host decide, like a Flutter `onPressed` that does not pop.
    pub closes_dialog: bool,
    /// Visual emphasis; Flutter `AlertDialog` actions default to text buttons.
    pub variant: Md3ButtonVariant,
    /// Whether the action is disabled.
    pub disabled: bool,
    /// Optional painted minimum height override in dp (Flutter
    /// `ButtonStyle.minimumSize` height, e.g. the gallery's 48 dp style).
    pub minimum_height_dp: Option<f32>,
}

impl Md3DialogAction {
    /// Creates an enabled text action with `label` that closes the dialog
    /// when activated.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            id: None,
            closes_dialog: true,
            variant: Md3ButtonVariant::Text,
            disabled: false,
            minimum_height_dp: None,
        }
    }

    /// Sets the stable identity reported by [`Md3DialogActionActivated`].
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets whether activating the action dismisses the host dialog.
    ///
    /// The default (`true`) pops the dialog after emitting
    /// [`Md3DialogActionActivated`]; `false` keeps it open so the host's
    /// own observer decides (F04: Flutter actions are arbitrary widgets
    /// whose `onPressed` may pop, stay, or return a value).
    #[must_use]
    pub const fn closes_dialog(mut self, closes: bool) -> Self {
        self.closes_dialog = closes;
        self
    }

    /// Sets the visual emphasis of the action button.
    #[must_use]
    pub const fn variant(mut self, variant: Md3ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets whether the action is disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the painted minimum height override in dp.
    #[must_use]
    pub const fn minimum_height_dp(mut self, height_dp: f32) -> Self {
        self.minimum_height_dp = Some(height_dp);
        self
    }
}

/// `AlertDialog` actions-row configuration (`dialog.dart:438-442,498-502,891-895`).
///
/// Every field is `None` at the Flutter default:
///
/// - `actionsAlignment` defaults to `MainAxisAlignment.end`.
/// - `actionsOverflowAlignment` defaults to `OverflowBarAlignment.end`.
/// - `actionsOverflowDirection` defaults to `VerticalDirection.down`.
/// - `actionsOverflowButtonSpacing` defaults to `0`.
/// - The row spacing defaults to `(buttonPadding.horizontal ?? 16) / 2 = 8`
///   dp.
///
/// Flutter derives the `OverflowBar` spacing from the button padding
/// (`dialog.dart:882,892`), not directly from the button padding itself.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Md3DialogActionsConfig {
    /// `AlertDialog.actionsAlignment` (`MainAxisAlignment`).
    pub alignment: Option<MainAxisAlignment>,
    /// `AlertDialog.actionsOverflowAlignment` (`OverflowBarAlignment`).
    pub overflow_alignment: Option<OverflowBarAlignment>,
    /// `AlertDialog.actionsOverflowDirection` (`VerticalDirection`).
    pub overflow_direction: Option<VerticalDirection>,
    /// `AlertDialog.actionsOverflowButtonSpacing` in dp.
    pub overflow_spacing_dp: Option<f32>,
    /// `AlertDialog.buttonPadding`; only its horizontal extent feeds
    /// the row spacing (`dialog.dart:882`).
    pub button_padding: Option<Md3EdgeInsets>,
}

impl Md3DialogActionsConfig {
    /// Row spacing in dp: `(buttonPadding.horizontal) / 2`, defaulting
    /// to Flutter's `(16) / 2 = 8` dp (`dialog.dart:882,892`).
    /// Non-finite or negative horizontal extents collapse to `0.0`.
    #[must_use]
    pub(crate) fn spacing_dp(self) -> f32 {
        self.button_padding.map_or(8.0, |padding| {
            let horizontal = padding.left + padding.right;
            if horizontal.is_finite() {
                (horizontal / 2.0).max(0.0)
            } else {
                0.0
            }
        })
    }

    /// Overflow (vertical) spacing in dp, sanitised to a finite
    /// non-negative value (`actionsOverflowButtonSpacing ?? 0`).
    #[must_use]
    pub(crate) fn overflow_spacing_dp(self) -> f32 {
        self.overflow_spacing_dp
            .filter(|dp| dp.is_finite())
            .map_or(0.0, |dp| dp.max(0.0))
    }
}

/// Emitted on a dialog surface when one of its action buttons is activated.
///
/// Fired before the (optional) dismissal, so a host observer can read
/// [`Self::action_id`] / [`Self::label`] and decide the outcome — with
/// `Md3DialogAction::closes_dialog(false)` the dialog stays open for
/// exactly this decision (F04).
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3DialogActionActivated {
    /// The dialog surface entity that owns the action.
    pub entity: Entity,
    /// The [`Md3DialogAction::id`] of the activated action, if one was set.
    pub action_id: Option<String>,
    /// The visible label of the activated action.
    pub label: String,
}

/// Spawns the dialog action row under `parent` (the dialog surface).
///
/// The row is a foundation [`OverflowBarNode`]: actions lay out right-aligned
/// in a row and flip to a vertical stack (end-aligned, as in Flutter's
/// `OverflowBar` default `overflowAlignment: end`) when they overflow.
///
/// `padding` is the M3 actions padding from the section table
/// (`EdgeInsets.only(left: 24, right: 24, bottom: 24)`, `dialog.dart:1993`),
/// applied to the row node itself.
///
/// Activating an enabled action emits [`Md3DialogActionActivated`] on
/// `dialog` and, unless the action opted out via `closes_dialog(false)`,
/// dismisses it with [`DismissReason::Programmatic`]; hosts observe both on
/// the dialog entity.
///
/// Returns the row entity.
pub(crate) fn spawn_dialog_actions(
    commands: &mut Commands,
    parent: Entity,
    dialog: Entity,
    theme: &Md3Theme,
    padding: Md3EdgeInsets,
    config: Md3DialogActionsConfig,
    actions: &[Md3DialogAction],
) -> Entity {
    let text_direction = match theme.direction {
        LayoutDirection::Rtl => TextDirection::Rtl,
        LayoutDirection::Ltr => TextDirection::Ltr,
    };
    let alignment = config.alignment.unwrap_or(MainAxisAlignment::End);
    let row = commands
        .spawn((
            OverflowBarNode {
                // Flutter `OverflowBar` wiring (`dialog.dart:891-895`):
                // every slot falls back to its M3 default when unset.
                spacing: config.spacing_dp(),
                alignment: Some(alignment),
                overflow_spacing: config.overflow_spacing_dp(),
                overflow_alignment: config
                    .overflow_alignment
                    .unwrap_or(OverflowBarAlignment::End),
                overflow_direction: config.overflow_direction.unwrap_or(VerticalDirection::Down),
                text_direction,
                horizontal: true,
                width_is_runtime_fill: false,
            },
            Node {
                // The runtime `OverflowBar` system only rewrites the node
                // when the bar flips between row and column, so the spawn
                // has to carry the initial horizontal layout itself:
                // resolved main-axis alignment, centred cross axis, and the
                // RTL row direction (`apply_horizontal`).
                flex_direction: if text_direction == TextDirection::Rtl {
                    FlexDirection::RowReverse
                } else {
                    FlexDirection::Row
                },
                justify_content: alignment.justify_content(),
                align_items: AlignItems::Center,
                column_gap: Val::Px(config.spacing_dp()),
                width: Val::Auto,
                padding: insets_to_rect(padding),
                // WP-21-1/D3: the actions row is intrinsic in Flutter's
                // dialog column (`dialog.dart:920-931`); only the content
                // shrinks, so actions stay on-screen in a capped dialog.
                flex_shrink: 0.0,
                ..Node::default()
            },
            bevy::ecs::hierarchy::ChildOf(parent),
        ))
        .id();
    for action in actions {
        let mut builder = Md3CommonButton::new(action.label.clone())
            .variant(action.variant)
            .disabled(action.disabled);
        if let Some(height_dp) = action.minimum_height_dp {
            builder = builder.minimum_height_dp(height_dp);
        }
        let button = builder.spawn(commands, row, theme);
        if !action.disabled {
            let action_id = action.id.clone();
            let label = action.label.clone();
            let closes_dialog = action.closes_dialog;
            commands
                .entity(button)
                .observe(move |_: On<Activate>, mut commands: Commands| {
                    commands.trigger(Md3DialogActionActivated {
                        entity: dialog,
                        action_id: action_id.clone(),
                        label: label.clone(),
                    });
                    if closes_dialog {
                        commands.trigger(Md3Dismissed {
                            entity: dialog,
                            reason: DismissReason::Programmatic,
                        });
                    }
                });
        }
    }
    row
}
