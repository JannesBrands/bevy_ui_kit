//! Dialog builder, surface, and dismissal handling.

use super::dialog_actions::{Md3DialogAction, Md3DialogActionsConfig};
use super::dialog_sections::{Md3DialogPaddingOverrides, dialog_padding_scale_factor};
use super::dialog_surface::spawn_dialog_surface;
use super::dialog_viewport::Md3DialogAlignment;
use super::scrim::{
    DIALOG_BARRIER_ALPHA, DIALOG_BARRIER_REVERSED_POINTS, Md3ModalScrim, Md3ScrimFade,
    md3_dialog_barrier_fade, md3_dialog_fade, md3_dialog_scrim_entry_fade, md3_scrim_visibility,
    nearest_modal_scrim,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3EdgeInsets, Md3Overflow};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3DialogThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::Md3Theme;
use bevy::camera::visibility::Visibility;
use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::math::Vec2;
use bevy::prelude::EntityEvent;
use bevy::ui::{BackgroundColor, Display, Node, Overflow};
use bevy::ui_widgets::{Dialog, ModalDialog, ModalDialogBarrier};
use bevy_ui_foundation::{
    AnimatedOpacityState, AnimatedPrimitiveCompleted, AnimatedVisibilityState,
    AnimatedVisibilityTimed, EasingCurve, MainAxisAlignment, OverflowBarAlignment, UiOpacity,
    VerticalDirection,
};

/// Corner radius of Material Design 3 basic dialogs.
pub const DIALOG_CORNER_RADIUS_DP: f32 = 28.0;

/// Recommended maximum width of a basic dialog in density-independent
/// pixels (opt-in cap, not a spawn default).
///
/// Flutter only *recommends* 560 dp as the M3 maximum (`dialog.dart:49-57`);
/// the default constraint is loose (`minWidth: 280`, no tight width and no
/// maximum, `dialog.dart:275`), so a basic dialog may grow past 560 dp.
///
/// Hosts that want the recommended cap pass this constant to
/// [`Md3Dialog::max_width`]. The scrim inset padding keeps the surface
/// inside the viewport on small windows regardless of the cap.
pub const DIALOG_BASIC_MAX_WIDTH_DP: f32 = 560.0;

/// Legacy alias for [`DIALOG_BASIC_MAX_WIDTH_DP`].
///
/// Kept for source compatibility: despite the name it is neither spawned
/// as a tight width nor applied as a default cap.
pub const DIALOG_BASIC_WIDTH_DP: f32 = DIALOG_BASIC_MAX_WIDTH_DP;

/// Maximum width of a basic dialog as a percentage of its parent (legacy).
///
/// Retained for source compatibility; the spawn imposes no default cap
/// (neither this percentage nor [`DIALOG_BASIC_MAX_WIDTH_DP`] pixels) —
/// hosts opt in to a pixel cap via [`Md3Dialog::max_width`].
pub const DIALOG_BASIC_MAX_WIDTH_PERCENT: f32 = 92.0;

/// Horizontal surface padding of a basic dialog at text scale 1.0.
pub const DIALOG_HORIZONTAL_PADDING_DP: f32 = 24.0;

/// Returns the horizontal dialog padding for an effective text scale.
///
/// Mirrors Flutter's `_scalePadding` (`dialog.dart:1891-1896`): the scale is
/// clamped to `1.0..=2.0` and the padding factor lerps from `1.0` down to
/// `1/3`, so 24 dp shrinks to 8 dp at text scale 2.0 and stays there above.
#[must_use]
pub const fn scaled_dialog_horizontal_padding_dp(text_scale: f32) -> f32 {
    DIALOG_HORIZONTAL_PADDING_DP * dialog_padding_scale_factor(text_scale)
}

/// Minimum width of a basic dialog in density-independent pixels.
///
/// Source: Flutter `Dialog` constraints default to
/// `BoxConstraints(minWidth: 280.0)` (`dialog.dart`).
pub const DIALOG_BASIC_MIN_WIDTH_DP: f32 = 280.0;

/// Default inset padding of a basic dialog.
///
/// Source: Flutter `Dialog.insetPadding` defaults to
/// `EdgeInsets.symmetric(horizontal: 40.0, vertical: 24.0)` (`dialog.dart`).
pub const DIALOG_INSET_PADDING: Md3EdgeInsets = Md3EdgeInsets::axes(24.0, 40.0);

/// Whether a dialog uses the basic or the full-screen layout.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DialogKind {
    /// Centered decision surface with the standard 28 dp corner radius.
    #[default]
    Basic,
    /// Edge-to-edge surface that fills the whole viewport.
    FullScreen,
}

impl Md3DialogKind {
    /// Every dialog kind in stable order.
    pub const ALL: [Self; 2] = [Self::Basic, Self::FullScreen];

    /// Returns `true` for [`Self::FullScreen`].
    #[must_use]
    pub const fn is_full_screen(self) -> bool {
        matches!(self, Self::FullScreen)
    }
}

/// How a dialog clips content that overflows its shape.
///
/// Mirrors Flutter's `Dialog.clipBehavior` (`dialog.dart:80,213-223`):
/// the M3 defaults are `Clip.none` for both kinds
/// (`_DialogDefaultsM3.clipBehavior`, `dialog.dart:1967`;
/// `_DialogFullscreenDefaultsM3`, `dialog.dart:1942`), so
/// [`Self::Visible`] is the default here too.
///
/// The clipping variants bound the surface with `Overflow::clip()` and paint
/// foundation corner-cutout occluders along the shape arc against the scrim
/// colour, mirroring `Material.clipBehavior`'s shape clip.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DialogClipBehavior {
    /// Clip content to the dialog shape with a hard edge (Flutter
    /// `Clip.hardEdge`).
    HardEdge,
    /// Clip content to the dialog shape with anti-aliased edges
    /// (Flutter `Clip.antiAlias`); the occluder shader already blends
    /// its arc edge over one pixel, so this paints the same as
    /// [`Self::HardEdge`] today and is kept distinct for parity.
    AntiAlias,
    /// Let content paint outside the dialog bounds (Flutter
    /// `Clip.none`, the default).
    #[default]
    Visible,
}

impl Md3DialogClipBehavior {
    /// Returns `true` when content is clipped to the dialog shape.
    #[must_use]
    pub const fn clips(self) -> bool {
        matches!(self, Self::HardEdge | Self::AntiAlias)
    }

    /// `bevy_ui` overflow value for this behaviour.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::HardEdge | Self::AntiAlias => Overflow::clip(),
            Self::Visible => Overflow::visible(),
        }
    }

    /// Backend-neutral overflow value for this behaviour.
    #[must_use]
    pub const fn layout_overflow(self) -> Md3Overflow {
        match self {
            Self::HardEdge | Self::AntiAlias => Md3Overflow::Clip,
            Self::Visible => Md3Overflow::Visible,
        }
    }
}

/// Runtime state attached to a spawned dialog.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "dismissal gates mirror independent Flutter options (open/barrier/escape)"
)]
pub struct Md3DialogState {
    /// Layout kind of the dialog.
    pub kind: Md3DialogKind,
    /// Whether the dialog is currently presented.
    pub open: bool,
    /// Whether tapping the scrim (barrier) may dismiss the dialog.
    ///
    /// Mirrors Flutter's `barrierDismissible` (`routes.dart:1717-1722`): it
    /// gates only the barrier tap, not Escape.
    pub barrier_dismissible: bool,
    /// Whether Escape may dismiss the dialog.
    pub escape_dismissible: bool,
}

impl Md3DialogState {
    /// Creates an open, dismissible basic dialog state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kind: Md3DialogKind::Basic,
            open: true,
            barrier_dismissible: true,
            escape_dismissible: true,
        }
    }

    /// Creates an open, dismissible full-screen dialog state.
    #[must_use]
    pub const fn full_screen() -> Self {
        Self {
            kind: Md3DialogKind::FullScreen,
            open: true,
            barrier_dismissible: true,
            escape_dismissible: true,
        }
    }

    /// Returns `true` when both dismissal paths are open:
    /// `barrier_dismissible && escape_dismissible`.
    ///
    /// This replaces the former stored `dismissible` field, which could go
    /// stale when a host mutated only that field at runtime (the dismissal
    /// paths never consulted it).
    ///
    /// The two gates remain the single source of truth; this aggregate is
    /// derived from them on every read.
    #[must_use]
    pub const fn dismissible(&self) -> bool {
        self.barrier_dismissible && self.escape_dismissible
    }

    /// Returns `true` when `reason` may dismiss the dialog.
    ///
    /// Barrier taps consult [`Self::barrier_dismissible`], Escape consults
    /// [`Self::escape_dismissible`]; every other reason (programmatic,
    /// action activation routed as programmatic) is always allowed so hosts
    /// can close a blocking dialog through their own actions.
    #[must_use]
    pub const fn can_dismiss_for(self, reason: DismissReason) -> bool {
        match reason {
            DismissReason::OutsideClick => self.barrier_dismissible,
            DismissReason::Escape => self.escape_dismissible,
            _ => true,
        }
    }

    /// Returns `true` when the dialog is presented.
    #[must_use]
    pub const fn is_open(self) -> bool {
        self.open
    }

    /// Closes the dialog and emits [`Md3Dismissed`].
    ///
    /// The shared dismissal observer (`on_md3_dialog_dismissed`) animates
    /// the surface and its modal scrim out over the 150 ms `Curves.easeOut`
    /// fade before the surface collapses to [`Display::None`], mirroring
    /// Flutter's `DialogRoute` reverse transition. Under Reduced Motion the
    /// fade snaps in the first frame.
    pub fn dismiss(&mut self, commands: &mut Commands, entity: Entity, reason: DismissReason) {
        self.open = false;
        dismiss(commands, entity, reason);
    }
}

impl super::scrim::Md3ModalState for Md3DialogState {
    fn modal_is_present(&self) -> bool {
        self.open
    }

    fn modal_can_dismiss(&self, reason: DismissReason) -> bool {
        self.can_dismiss_for(reason)
    }
}

impl Default for Md3DialogState {
    fn default() -> Self {
        Self::new()
    }
}

/// Portable dialog semantics carrier (SURF-02).
///
/// Holds the explicit `AlertDialog.semanticLabel`
/// (`dialog.dart:447,738`) and the barrier on-tap hint (Flutter's
/// `ModalBarrier` semantics on-tap hint, `routes.dart` /
/// `bottom_sheet.dart:1194` precedent).
///
/// Installed on the dialog surface at spawn only when at least one of
/// the two builder options is set, so unset dialogs keep their exact
/// historical component set. The same values are mirrored onto the
/// surface's [`Md3A11yMeta`] (label / description) at spawn, which is
/// the facade the a11y projection reads today.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3DialogSemantics {
    /// Explicit semantic label overriding the content-derived label.
    pub semantic_label: Option<String>,
    /// Hint announced for a barrier tap (dismiss action).
    pub barrier_on_tap_hint: Option<String>,
}

/// Builder for a modal Material Design 3 dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3Dialog {
    state: Md3DialogState,
    width_dp: Option<f32>,
    max_width_dp: Option<f32>,
    min_width_dp: Option<f32>,
    min_height_dp: Option<f32>,
    max_height_dp: Option<f32>,
    surface_tint_color: Option<Color>,
    clip_behavior: Option<Md3DialogClipBehavior>,
    padding_overrides: Md3DialogPaddingOverrides,
    actions_config: Md3DialogActionsConfig,
    inset_padding: Option<Md3EdgeInsets>,
    title: Option<String>,
    supporting: Option<String>,
    icon: Option<Md3IconId>,
    actions: Vec<Md3DialogAction>,
    scrollable: bool,
    barrier_color: Option<Color>,
    alignment: Md3DialogAlignment,
    use_safe_area: bool,
    inset_animation_duration_secs: Option<f32>,
    inset_animation_curve: Option<EasingCurve>,
    shadow_color: Option<Color>,
    background_token: Option<SemanticToken>,
    elevation: Option<ThemeElevation>,
    shape: Option<ShapeSpec>,
    theme_data: Option<Md3DialogThemeData>,
    barrier_label: Option<String>,
    semantic_label: Option<String>,
    barrier_on_tap_hint: Option<String>,
    anchor_point: Option<Vec2>,
    traversal_edge_behavior: Option<bevy_ui_foundation::TraversalEdgeBehavior>,
}

impl Md3Dialog {
    /// Creates an open, dismissible basic dialog with loose width constraints
    /// (`Auto`, min 280 dp, no maximum; see [`DIALOG_BASIC_MIN_WIDTH_DP`]).
    ///
    /// Defaults mirror Flutter: centred alignment (`dialog.dart:1964`),
    /// `useSafeArea: true` (`dialog.dart:1827`), a 100 ms
    /// `Curves.decelerate` inset animation (`dialog.dart:77-78`), and the
    /// M3 transparent shadow colour (`dialog.dart:1981`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Md3DialogState::new(),
            width_dp: None,
            max_width_dp: None,
            min_width_dp: None,
            min_height_dp: None,
            max_height_dp: None,
            surface_tint_color: None,
            clip_behavior: None,
            padding_overrides: Md3DialogPaddingOverrides {
                icon: None,
                title: None,
                content: None,
                actions: None,
            },
            actions_config: Md3DialogActionsConfig {
                alignment: None,
                overflow_alignment: None,
                overflow_direction: None,
                overflow_spacing_dp: None,
                button_padding: None,
            },
            inset_padding: None,
            title: None,
            supporting: None,
            icon: None,
            actions: Vec::new(),
            scrollable: false,
            barrier_color: None,
            alignment: Md3DialogAlignment::Center,
            use_safe_area: true,
            inset_animation_duration_secs: None,
            inset_animation_curve: None,
            shadow_color: None,
            background_token: None,
            elevation: None,
            shape: None,
            theme_data: None,
            barrier_label: None,
            semantic_label: None,
            barrier_on_tap_hint: None,
            anchor_point: None,
            traversal_edge_behavior: None,
        }
    }

    /// Selects the dialog kind.
    #[must_use]
    pub const fn kind(mut self, kind: Md3DialogKind) -> Self {
        self.state.kind = kind;
        self
    }

    /// Switches to the basic layout.
    #[must_use]
    pub const fn basic(mut self) -> Self {
        self.state.kind = Md3DialogKind::Basic;
        self
    }

    /// Switches to the full-screen layout.
    #[must_use]
    pub const fn full_screen(mut self) -> Self {
        self.state.kind = Md3DialogKind::FullScreen;
        self
    }

    /// Sets whether the dialog is initially open.
    #[must_use]
    pub const fn open(mut self, open: bool) -> Self {
        self.state.open = open;
        self
    }

    /// Sets whether the dialog is dismissible by barrier tap and Escape.
    ///
    /// Sets both the barrier and the Escape gates (the historical behaviour);
    /// use [`Self::barrier_dismissible`] / [`Self::escape_dismissible`] to
    /// split them.
    #[must_use]
    pub const fn dismissible(mut self, dismissible: bool) -> Self {
        self.state.barrier_dismissible = dismissible;
        self.state.escape_dismissible = dismissible;
        self
    }

    /// Sets whether tapping the scrim (barrier) dismisses the dialog,
    /// mirroring Flutter's `barrierDismissible`.
    #[must_use]
    pub const fn barrier_dismissible(mut self, dismissible: bool) -> Self {
        self.state.barrier_dismissible = dismissible;
        self
    }

    /// Sets whether the Escape key dismisses the dialog.
    #[must_use]
    pub const fn escape_dismissible(mut self, dismissible: bool) -> Self {
        self.state.escape_dismissible = dismissible;
        self
    }

    /// Sets an explicit tight width for a basic dialog in density-independent
    /// pixels (still bounded below by the 280 dp minimum; uncapped above
    /// unless [`Self::max_width`] is also set).
    ///
    /// Without this call the width is loose (`Auto`) like Flutter's default
    /// `BoxConstraints(minWidth: 280.0)` (`dialog.dart:255-275`), which
    /// carries no maximum either — an explicit width above the M3
    /// recommended 560 dp is therefore honoured as-is.
    #[must_use]
    pub const fn width(mut self, width_dp: f32) -> Self {
        self.width_dp = Some(width_dp);
        self
    }

    /// Sets an explicit maximum width for a basic dialog in
    /// density-independent pixels.
    ///
    /// Flutter imposes no default maximum (`dialog.dart:275` only sets
    /// `minWidth: 280.0`); the 560 dp in [`DIALOG_BASIC_MAX_WIDTH_DP`] is
    /// merely the M3 recommendation (`dialog.dart:49-57`). Pass it here —
    /// `.max_width(DIALOG_BASIC_MAX_WIDTH_DP)` — to opt in to that cap.
    /// Non-finite values are ignored at spawn (the dialog stays uncapped),
    /// and full-screen dialogs fill the viewport regardless of this call.
    #[must_use]
    pub const fn max_width(mut self, max_width_dp: f32) -> Self {
        self.max_width_dp = Some(max_width_dp);
        self
    }

    /// Sets the minimum width of a basic dialog in density-independent
    /// pixels (Flutter `BoxConstraints.minWidth`; default 280 dp,
    /// `dialog.dart:275`). Wins over [`Md3DialogThemeData::min_width_dp`];
    /// non-finite values are ignored at spawn and full-screen dialogs
    /// fill the viewport regardless.
    #[must_use]
    pub const fn min_width_dp(mut self, min_width_dp: f32) -> Self {
        self.min_width_dp = Some(min_width_dp);
        self
    }

    /// Sets the minimum height of a basic dialog in density-independent
    /// pixels (Flutter `BoxConstraints.minHeight`, `dialog.dart:259-275`).
    ///
    /// Written to both the surface `Node.min_height` and its
    /// [`Md3LayoutSpec::min_height`](crate::core::layout::Md3LayoutSpec);
    /// unset, a basic dialog keeps the internal `0` floor that lets it
    /// shrink to the scrim cap. Wins over the theme's `min_height_dp`;
    /// non-finite values are ignored at spawn.
    #[must_use]
    pub const fn min_height_dp(mut self, min_height_dp: f32) -> Self {
        self.min_height_dp = Some(min_height_dp);
        self
    }

    /// Sets the maximum height of a basic dialog in density-independent
    /// pixels (Flutter `BoxConstraints.maxHeight`, `dialog.dart:259-275`).
    ///
    /// Written to both the surface `Node.max_height` and its
    /// `Md3LayoutSpec.max_height`; unset, the internal scrim-content
    /// `Percent(100)` cap applies instead. Wins over the theme's
    /// `max_height_dp`; non-finite values are ignored at spawn.
    #[must_use]
    pub const fn max_height_dp(mut self, max_height_dp: f32) -> Self {
        self.max_height_dp = Some(max_height_dp);
        self
    }

    /// Overrides the surface tint colour composited over the fill at
    /// the elevation-derived opacity (Flutter `surfaceTintColor`,
    /// `dialog.dart:185,293-297`; the M3 default is transparent, i.e.
    /// no tint). Wins over [`Md3DialogThemeData::surface_tint_color`];
    /// full-screen dialogs stay untinted (their elevation is 0).
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.surface_tint_color = Some(color);
        self
    }

    /// Sets how content overflowing the dialog shape is clipped
    /// (Flutter `clipBehavior`, `dialog.dart:223,297`; the M3 default
    /// is [`Md3DialogClipBehavior::Visible`], `Clip.none`). Wins over
    /// the theme's `clip_behavior`; clipping variants cut content
    /// along the shape arc against the scrim colour.
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: Md3DialogClipBehavior) -> Self {
        self.clip_behavior = Some(clip_behavior);
        self
    }

    /// Overrides the padding around the icon section (Flutter
    /// `AlertDialog.iconPadding`, `dialog.dart:428,539-543`): replaces
    /// the computed default before the `_scalePadding` rule runs
    /// (L/R/T scale, bottom never does). No effect without an icon.
    #[must_use]
    pub const fn icon_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding_overrides.icon = Some(padding);
        self
    }

    /// Overrides the padding around the title section (Flutter
    /// `AlertDialog.titlePadding`, `dialog.dart:431,558-561`): replaces
    /// the computed default before the `_scalePadding` rule runs
    /// (L/R scale, top only without an icon, bottom never).
    #[must_use]
    pub const fn title_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding_overrides.title = Some(padding);
        self
    }

    /// Overrides the padding around the supporting-text content
    /// section (Flutter `AlertDialog.contentPadding`,
    /// `dialog.dart:434,588-596`): replaces the computed default
    /// before the `_scalePadding` rule runs (L/R scale, top only at
    /// the very top of the stack, bottom never).
    ///
    /// An explicit override also pads a custom `spawn_with_content` subtree
    /// in the same content wrapper, mirroring Flutter padding every `content`
    /// widget (`dialog.dart:863-878`); without the override custom content
    /// stays unpadded like a Flutter `Dialog` child.
    #[must_use]
    pub const fn content_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding_overrides.content = Some(padding);
        self
    }

    /// Overrides the padding around the actions row (Flutter
    /// `AlertDialog.actionsPadding`, `dialog.dart:437,623-646`; never
    /// scaled, M3 default L/R/B 24 dp). Wins over the theme's
    /// `actions_padding`.
    #[must_use]
    pub const fn actions_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding_overrides.actions = Some(padding);
        self
    }

    /// Sets the padding around each action button (Flutter
    /// `AlertDialog.buttonPadding`, `dialog.dart:442,704-711`).
    ///
    /// Like Flutter's build, only the horizontal extent reaches the
    /// layout: the `OverflowBar` row spacing derives as
    /// `(left + right) / 2` (default `(16) / 2 = 8` dp,
    /// `dialog.dart:882,892`).
    #[must_use]
    pub const fn button_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.actions_config.button_padding = Some(padding);
        self
    }

    /// Sets the horizontal layout of the actions row (Flutter
    /// `AlertDialog.actionsAlignment`, `dialog.dart:438,648-655`;
    /// default `MainAxisAlignment.end`).
    #[must_use]
    pub const fn actions_alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.actions_config.alignment = Some(alignment);
        self
    }

    /// Sets the horizontal alignment of the actions in their vertical
    /// overflow layout (Flutter `AlertDialog.actionsOverflowAlignment`,
    /// `dialog.dart:439,657-670`; default `OverflowBarAlignment.end`).
    #[must_use]
    pub const fn actions_overflow_alignment(mut self, alignment: OverflowBarAlignment) -> Self {
        self.actions_config.overflow_alignment = Some(alignment);
        self
    }

    /// Sets the vertical ordering of overflowing actions (Flutter
    /// `AlertDialog.actionsOverflowDirection`, `dialog.dart:440,672-686`;
    /// default `VerticalDirection.down`).
    #[must_use]
    pub const fn actions_overflow_direction(mut self, direction: VerticalDirection) -> Self {
        self.actions_config.overflow_direction = Some(direction);
        self
    }

    /// Sets the spacing between actions in the vertical overflow
    /// layout (Flutter `AlertDialog.actionsOverflowButtonSpacing`,
    /// `dialog.dart:441,688-702`; default `0`).
    #[must_use]
    pub const fn actions_overflow_button_spacing_dp(mut self, spacing_dp: f32) -> Self {
        self.actions_config.overflow_spacing_dp = Some(spacing_dp);
        self
    }

    /// Overrides the barrier (scrim) colour.
    ///
    /// The default is Flutter's M3 `showDialog` barrier:
    /// `ColorScheme.scrim` at 32 % nominal opacity
    /// ([`DIALOG_BARRIER_ALPHA`], `dialog.dart:1733-1739`,
    /// `generated/dialog_defaults_m3.g.dart:36`), re-solved against the
    /// scheme surface so it composites like Flutter's sRGB blend. An
    /// explicit colour here always wins over the default and keeps its
    /// authored alpha verbatim.
    #[must_use]
    pub const fn barrier_color(mut self, color: Color) -> Self {
        self.barrier_color = Some(color);
        self
    }

    /// Adds the `AlertDialog` icon section above the title.
    ///
    /// The glyph is painted in the `secondary` role at 24 dp, mirroring
    /// Flutter's M3 dialog defaults (`dialog.dart` `_DialogDefaultsM3.iconColor`).
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the `AlertDialog` action buttons, rendered in an `OverflowBar`
    /// row at the bottom of the surface (Flutter `actions`, `dialog.dart`).
    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = Md3DialogAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Sets whether title/content scroll when they overflow (Flutter
    /// `scrollable`, `dialog.dart:902-920`): the text sections are wrapped
    /// in a scroll viewport while actions stay pinned below them.
    #[must_use]
    pub const fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Sets the inset padding between the dialog and the viewport edges.
    ///
    /// Flutter's `Dialog.insetPadding` defaults to
    /// [`DIALOG_INSET_PADDING`] for basic dialogs and [`Md3EdgeInsets::ZERO`]
    /// for full-screen dialogs; an explicit value applies to both.
    ///
    /// The value is the *base* inset: at runtime the viewport sync adds the
    /// system view insets (and the safe area behind
    /// [`Self::use_safe_area`]) on top, mirroring
    /// `MediaQuery.viewInsetsOf(context) + insetPadding`
    /// (`dialog.dart:268`).
    #[must_use]
    pub const fn inset_padding(mut self, inset_padding: Md3EdgeInsets) -> Self {
        self.inset_padding = Some(inset_padding);
        self
    }

    /// Sets where the surface aligns inside the scrim.
    ///
    /// Mirrors Flutter's `Dialog.alignment` (`dialog.dart:82,234-240`;
    /// default `Alignment.center`, `dialog.dart:1964`), reduced to the
    /// nine placements a flex scrim can express (see
    /// [`Md3DialogAlignment`]).
    ///
    /// Full-screen dialogs fill the scrim, so the placement has no visible
    /// effect for them — like Flutter, where the full-screen constructor
    /// pins `alignment = null`.
    #[must_use]
    pub const fn alignment(mut self, alignment: Md3DialogAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets whether the dialog keeps clear of the safe area.
    ///
    /// Mirrors `DialogRoute.useSafeArea` (default `true`,
    /// `dialog.dart:1827`): when on, the viewport's safe-area insets are
    /// added to the effective inset padding on top of the always-applied
    /// view insets (`dialog.dart:268,1844-1846`).
    ///
    /// The runtime sync runs from
    /// [`Md3ViewportContext`](crate::Md3ViewportContext); without a viewport
    /// resource the authored inset stands unchanged.
    #[must_use]
    pub const fn use_safe_area(mut self, use_safe_area: bool) -> Self {
        self.use_safe_area = use_safe_area;
        self
    }

    /// Sets the inset-animation duration in seconds.
    ///
    /// Mirrors Flutter's `Dialog.insetAnimationDuration`
    /// (`dialog.dart:77`: 100 ms basic, `Duration.zero` full-screen,
    /// `dialog.dart:95`). Without this call the kind default applies;
    /// non-finite or negative values collapse to 0 (snap).
    #[must_use]
    pub const fn inset_animation_duration_secs(mut self, duration_secs: f32) -> Self {
        self.inset_animation_duration_secs = Some(duration_secs);
        self
    }

    /// Sets the inset-animation curve.
    ///
    /// Mirrors Flutter's `Dialog.insetAnimationCurve` (`dialog.dart:78`,
    /// default `Curves.decelerate` for both kinds, `dialog.dart:96`).
    #[must_use]
    pub const fn inset_animation_curve(mut self, curve: EasingCurve) -> Self {
        self.inset_animation_curve = Some(curve);
        self
    }

    /// Sets the shadow colour painted under the surface.
    ///
    /// Mirrors Flutter's `Dialog.shadowColor` (`dialog.dart`): the M3
    /// default is `Colors.transparent` (`dialog.dart:1981`), so a basic
    /// dialog keeps its 6 dp elevation (`ElevationLevel::Level3`) but
    /// paints no shadow; pass an opaque colour to restore one.
    ///
    /// Full-screen dialogs stay at elevation 0 either way
    /// (`dialog.dart:99`).
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Overrides the surface fill with a semantic colour token
    /// (`Dialog.backgroundColor`, resolved through the theme).
    ///
    /// Wins over [`Self::theme_data`]'s background; unset, basic dialogs
    /// keep `surfaceContainerHigh` and full-screen dialogs `surface`.
    #[must_use]
    pub const fn background_token(mut self, token: SemanticToken) -> Self {
        self.background_token = Some(token);
        self
    }

    /// Overrides the surface elevation level (`Dialog.elevation`).
    ///
    /// Wins over [`Self::theme_data`]'s elevation; unset, basic dialogs
    /// keep level 3 (6 dp, `_DialogDefaultsM3.elevation`) and
    /// full-screen dialogs level 0.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Overrides the surface elevation with a continuous height in
    /// density-independent pixels (Flutter `Dialog.elevation` is a
    /// free `double`).
    ///
    /// Wins over [`Self::elevation`] / theme data when called last;
    /// non-finite or negative values collapse to 0 dp. The M3 default
    /// transparent shadow colour still suppresses the painted shadow
    /// unless [`Self::shadow_color`] overrides it.
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Sets the barrier accessibility label (`showDialog(barrierLabel:)`,
    /// `dialog.dart:1628`).
    ///
    /// Replaces the scrim node's localised `Md3A11yMeta` label (the
    /// stock `ModalDialogBarrier` carries the route's barrier label as
    /// its semantics label in Flutter); unset keeps the localised
    /// dialog-scrim label.
    #[must_use]
    pub fn barrier_label(mut self, label: impl Into<String>) -> Self {
        self.barrier_label = Some(label.into());
        self
    }

    /// Sets the explicit dialog semantic label (`AlertDialog.semanticLabel` /
    /// `Dialog.semanticLabel`, `dialog.dart:447,738`; SURF-02).
    ///
    /// At spawn it replaces the surface's `Md3A11yMeta` label, overriding
    /// the content-derived label (title text, else the localised alert
    /// label, else none for full-screen dialogs). Unset keeps the
    /// content-derived label exactly as before.
    #[must_use]
    pub fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.semantic_label = Some(label.into());
        self
    }

    /// Sets the barrier on-tap hint (SURF-02; Flutter's `ModalBarrier`
    /// semantics on-tap hint for the dismiss action).
    ///
    /// Exposed portably on the surface's [`Md3DialogSemantics`] carrier
    /// and mirrored onto the surface `Md3A11yMeta` description (the
    /// facade has no dedicated on-tap-hint field). Unset keeps the
    /// historical semantics untouched.
    #[must_use]
    pub fn barrier_on_tap_hint(mut self, hint: impl Into<String>) -> Self {
        self.barrier_on_tap_hint = Some(hint.into());
        self
    }

    /// Sets the route anchor point (`showDialog(anchorPoint:)`,
    /// `dialog.dart:1630`).
    ///
    /// The point selects the display sub-screen the dialog occupies
    /// (Flutter's `DisplayFeatureSubScreen` around the route,
    /// `dialog.dart:1830`, ADAPT-29): the route's Foundation
    /// `DisplayFeatureSubScreen` wrapper pads to the sub-screen closest
    /// to the anchor and publishes the reduced child media query that
    /// feeds the dialog's insets.
    ///
    /// Without an anchor the wrapper follows the theme direction (LTR
    /// top-left, RTL top-right); without obstructing display features it is
    /// a zero-padding passthrough.
    #[must_use]
    pub const fn anchor_point(mut self, anchor_point: Vec2) -> Self {
        self.anchor_point = Some(anchor_point);
        self
    }

    /// Overrides the surface corner geometry (`Dialog.shape`).
    ///
    /// Wins over [`Self::theme_data`]'s shape; unset, basic dialogs keep
    /// the 28 dp radius and full-screen dialogs stay square.
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Sets the route traversal edge behaviour
    /// (`showDialog(traversalEdgeBehavior:)`, `dialog.dart:1551-1553,1631`;
    /// WP-27-3/F36, WP-29-1/F36).
    ///
    /// Carried on the dialog surface next to its modal `TabGroup`
    /// ([`Md3TraversalEdgeBehavior`](crate::components::containment::Md3TraversalEdgeBehavior))
    /// and published into the foundation focus scope while the dialog
    /// route is open; unset keeps Flutter's `closedLoop` default
    /// (`dialog.dart:1665`).
    ///
    /// Dismissing removes the carrier and reopening restores it.
    #[must_use]
    pub const fn traversal_edge_behavior(
        mut self,
        behavior: bevy_ui_foundation::TraversalEdgeBehavior,
    ) -> Self {
        self.traversal_edge_behavior = Some(behavior);
        self
    }

    /// Sets the component-theme overrides (`DialogThemeData`,
    /// `dialog_theme.dart:355-393`) resolved under every explicit
    /// builder parameter (`widget > theme > M3 defaults`, WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3DialogThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Adds a headline text child using the headline-small type scale.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Adds a supporting text child using the body-medium type scale.
    #[must_use]
    pub fn supporting_text(mut self, supporting: impl Into<String>) -> Self {
        self.supporting = Some(supporting.into());
        self
    }

    /// Spawns the modal scrim and the dialog inside it.
    ///
    /// Returns the dialog surface entity. The scrim is available through its
    /// [`Md3ModalScrim`] component.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_with_content_inner(parent, theme, false, |_, _| {})
    }

    /// Spawns the dialog like [`Self::spawn`] and additionally runs
    /// `content` inside the surface, after the icon/title/supporting
    /// sections and before the actions row.
    ///
    /// This is the generic-child path behind Flutter's `Dialog(child:)`
    /// (`dialog.dart:83`): the closure receives the surface's child
    /// spawner plus the surface entity itself, so hosts can spawn custom
    /// content and wire observers that need the dialog entity (the
    /// [`Md3SimpleDialog`](super::simple_dialog::Md3SimpleDialog) options
    /// list is built exactly this way).
    ///
    /// The custom content counts as the dialog's content section for the
    /// section-padding table (a title above it ends flush,
    /// `dialog.dart:825-832`), but — like a Flutter `Dialog` child — it
    /// receives no padding of its own unless the builder set an explicit
    /// [`Self::content_padding`] override. With that override the subtree
    /// rides in the same padded content wrapper as the supporting-text
    /// section (`dialog.dart:863-878`; a full-screen page without it
    /// therefore stays edge-to-edge).
    ///
    /// With `scrollable(true)` the sections and the custom content scroll
    /// together while actions stay pinned.
    #[must_use]
    pub fn spawn_with_content<F>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
    {
        self.spawn_with_content_inner(parent, theme, true, content)
    }

    /// Shared spawn body for [`Self::spawn`] / [`Self::spawn_with_content`]:
    /// one scrim spawn, then the surface with its sections, the custom
    /// content closure, and the actions row.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the scrim, surface, sections and observers"
    )]
    fn spawn_with_content_inner<F>(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        has_custom_content: bool,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
    {
        let Self {
            state,
            width_dp,
            max_width_dp,
            min_width_dp,
            min_height_dp,
            max_height_dp,
            surface_tint_color,
            clip_behavior,
            padding_overrides,
            actions_config,
            inset_padding,
            title,
            supporting,
            icon,
            actions,
            scrollable,
            barrier_color,
            alignment,
            use_safe_area,
            inset_animation_duration_secs,
            inset_animation_curve,
            shadow_color,
            background_token,
            elevation,
            shape,
            theme_data,
            barrier_label,
            semantic_label,
            barrier_on_tap_hint,
            anchor_point,
            traversal_edge_behavior,
        } = self;

        // WP-20-1/F03 + WP-24-5: widget parameter > builder theme >
        // `Md3Theme.dialog_theme` > kind default (`DialogThemeData`,
        // `dialog_theme.dart:355-393`).
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.dialog_theme.as_ref());
        let inset_padding = inset_padding
            .or(theme_data.inset_padding)
            .unwrap_or_else(|| {
                if state.kind.is_full_screen() {
                    Md3EdgeInsets::ZERO
                } else {
                    DIALOG_INSET_PADDING
                }
            });
        // Barrier resolution mirrors `showDialog` (`dialog.dart:1733-1739`):
        // explicit widget colour > theme colour > M3 default
        // `ColorScheme.scrim` at 32 % nominal. The default's painted
        // alpha is solved against the scheme surface (see
        // `Md3ScrimFade`); an explicit colour is verbatim.
        let explicit_barrier = barrier_color.or(theme_data.barrier_color);
        let scheme = theme.color_scheme();
        let (barrier_foreground, nominal_alpha, explicit) = explicit_barrier.map_or_else(
            || {
                (
                    scheme.color(SemanticToken::Scrim),
                    DIALOG_BARRIER_ALPHA,
                    false,
                )
            },
            |color| (color, color.alpha(), true),
        );
        let scrim_fade = md3_dialog_scrim_entry_fade(
            state.open,
            theme.reduced_motion,
            barrier_foreground,
            scheme.surface,
            nominal_alpha,
            explicit,
        );
        // Settled colour: the default solved against the surface, an
        // explicit override verbatim. The entry fade restamps it from
        // factor 0 in the sync system (and once below for frame one).
        let scrim_color = scrim_fade.color_at(1.0);
        let shadow_color = shadow_color.or(theme_data.shadow_color);
        let background_token = background_token.or_else(|| {
            resolve_state_property(
                None,
                theme_data.background_color.as_ref(),
                Md3InteractionState::new(),
            )
            .copied()
        });
        // WP-27-2/F30: the continuous theme double wins over its
        // level alias inside the filled theme.
        let elevation = elevation
            .or_else(|| theme_data.elevation_dp.map(ThemeElevation::at_dp))
            .or_else(|| theme_data.elevation.map(ThemeElevation::new));
        let shape = shape.or(theme_data.shape);
        // WP-27-1/F06+F07+F08: tint/clip/constraints and the actions
        // padding resolve widget > builder theme > `Md3Theme.dialog_theme`
        // > Flutter defaults, like every other Dialog slot above.
        let surface_tint_color = surface_tint_color.or(theme_data.surface_tint_color);
        let clip_behavior = clip_behavior
            .or(theme_data.clip_behavior)
            .unwrap_or_default();
        let min_width_dp = min_width_dp.or(theme_data.min_width_dp);
        let min_height_dp = min_height_dp.or(theme_data.min_height_dp);
        let max_height_dp = max_height_dp.or(theme_data.max_height_dp);
        let mut padding_overrides = padding_overrides;
        if padding_overrides.actions.is_none() {
            padding_overrides.actions = theme_data.actions_padding;
        }

        // SURF-02: explicit semantics, resolved before the surface spawn
        // moves `title`/`icon`/`actions`. The role/label derivation
        // replicates `spawn_dialog_surface` (alert-shaped dialogs take
        // the AlertDialog role; label = title, else the localised alert
        // label, else none full-screen) so an explicit semantic label
        // overrides exactly that content-derived label, and the barrier
        // hint mirrors onto the meta description.
        let dialog_semantics =
            (semantic_label.is_some() || barrier_on_tap_hint.is_some()).then(|| {
                let role = if icon.is_some() || !actions.is_empty() {
                    Md3A11yRole::AlertDialog
                } else {
                    Md3A11yRole::Dialog
                };
                let derived_label = title.clone().or_else(|| {
                    (!state.kind.is_full_screen()).then_some(
                        md3_builtin_label(&theme.locale, Md3BuiltInLabel::AlertDialog).to_owned(),
                    )
                });
                let mut meta = Md3A11yMeta::new(role);
                if let Some(label) = semantic_label.clone().or(derived_label) {
                    meta = meta.with_label(label);
                }
                if let Some(hint) = &barrier_on_tap_hint {
                    meta = meta.with_description(hint.clone());
                }
                (
                    Md3DialogSemantics {
                        semantic_label: semantic_label.clone(),
                        barrier_on_tap_hint: barrier_on_tap_hint.clone(),
                    },
                    meta,
                )
            });

        // Flutter `Dialog.alignment` (default `Alignment.center`,
        // `dialog.dart:1964`) reduced to the scrim's flex axes. The scrim
        // spawn + observer trio is shared with modal sheets through
        // `spawn_modal_scrim::<Md3DialogState>` (see `scrim.rs`).
        let (surface, scrim) = super::scrim::spawn_modal_scrim::<Md3DialogState, _>(
            parent,
            state.open,
            md3_scrim_visibility(state.open),
            inset_padding,
            alignment.justify_content(),
            alignment.align_items(),
            scrim_color,
            barrier_label.unwrap_or_else(|| {
                md3_builtin_label(&theme.locale, Md3BuiltInLabel::DialogScrim).to_owned()
            }),
            anchor_point,
            theme.direction,
            super::scrim::Md3RouteLayout::dialog(
                alignment.justify_content(),
                alignment.align_items(),
            ),
            |child| {
                spawn_dialog_surface(
                    child,
                    theme,
                    state,
                    width_dp,
                    max_width_dp,
                    inset_padding,
                    title,
                    supporting,
                    icon,
                    actions,
                    scrollable,
                    use_safe_area,
                    inset_animation_duration_secs,
                    inset_animation_curve,
                    shadow_color,
                    background_token,
                    elevation,
                    shape,
                    surface_tint_color,
                    clip_behavior,
                    scrim_color,
                    min_width_dp,
                    min_height_dp,
                    max_height_dp,
                    padding_overrides,
                    actions_config,
                    traversal_edge_behavior,
                    has_custom_content,
                    content,
                )
            },
        );
        // The dialog scrim fades by background alpha (`Md3ScrimFade`),
        // not node opacity: the scrim is the surface's ancestor, so a
        // fading `UiOpacity` here would multiply the surface fade a
        // second time. Restamp the shared spawn's settled opacity
        // components away (the entry factor below paints frame one).
        parent
            .commands()
            .entity(scrim)
            .remove::<(AnimatedOpacityState, UiOpacity)>()
            .insert((scrim_fade, BackgroundColor(scrim_fade.color())));
        // SURF-02: stamp the explicit semantics over the surface spawn's
        // content-derived meta (queued after its inserts, so it wins);
        // unset leaves that meta and component set untouched.
        if let Some((semantics, meta)) = dialog_semantics {
            parent.commands().entity(surface).insert((semantics, meta));
        }
        surface
    }
}

impl Default for Md3Dialog {
    fn default() -> Self {
        Self::new()
    }
}

/// Applies a dismissal to the dialog surface and its modal scrim.
///
/// Flutter's `DialogRoute` animates surface and barrier out together over
/// 150 ms with `Curves.easeOut` (`dialog.dart:1852-1865`) before the route
/// leaves the tree. The observer therefore retargets both timed fades onto
/// the same clock instead of hiding the surface immediately.
///
/// The primitives step collapses the surface node when its fade reaches
/// zero, the scrim completion observer does the same for the barrier, and
/// [`on_md3_dialog_transition_completed`] then applies the
/// `Visibility::Hidden` guard. Under Reduced Motion the durations collapse
/// to zero and both nodes hide in the dismissal frame.
pub(super) fn on_md3_dialog_dismissed(
    dismissed: On<Md3Dismissed>,
    mut commands: Commands,
    mut dialogs: Query<&mut Md3DialogState>,
    mut nodes: Query<&mut Node>,
    mut visibilities: Query<&mut Visibility>,
    parents: Query<&ChildOf>,
    scrims: Query<&Md3ModalScrim>,
    mut animations: Query<&mut AnimatedVisibilityState>,
    mut timed: Query<&mut AnimatedVisibilityTimed>,
    mut scrim_fades: Query<&mut Md3ScrimFade>,
    theme: Option<Res<Md3Theme>>,
) {
    let dialog = dismissed.entity;
    if let Ok(mut state) = dialogs.get_mut(dialog) {
        state.open = false;
    }
    // The modal registration ends with the dismissal (the exit fade
    // keeps painting from the surface/scrim nodes); `open_dialog`
    // reinstalls the pair. Removing here also drops the focus trap as
    // soon as the route starts closing.
    commands
        .entity(dialog)
        .remove::<ModalDialog>()
        .remove::<TabGroup>();
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let (duration_secs, curve) = md3_dialog_fade(reduced_motion);
    if let Ok(mut timed) = timed.get_mut(dialog) {
        let current = timed.value().unwrap_or(1.0);
        timed.set_visible(false, current, duration_secs, curve);
    }
    if let Ok(mut animation) = animations.get_mut(dialog) {
        animation.set_visible(false);
    } else if let Ok(mut node) = nodes.get_mut(dialog) {
        // Hosts that assemble a dialog surface without the motion primitive
        // keep the immediate cut used before the transition existed.
        node.display = Display::None;
    }
    if reduced_motion {
        if let Ok(mut node) = nodes.get_mut(dialog) {
            node.display = Display::None;
        }
        if let Ok(mut visibility) = visibilities.get_mut(dialog) {
            *visibility = Visibility::Hidden;
        }
    }
    // Only a modal route has an Md3ModalScrim ancestor; a surface
    // assembled directly in a host layout must never be faded or
    // collapsed here.
    if let Some(scrim) = nearest_modal_scrim(dialog, &parents, &scrims) {
        commands.entity(scrim).remove::<ModalDialogBarrier>();
        // Barrier exit replays `Curves.ease` over the falling route
        // controller (flipped cubic), not the entry shape mirrored.
        let (barrier_duration, _) = md3_dialog_barrier_fade(reduced_motion);
        if let Ok(mut fade) = scrim_fades.get_mut(scrim) {
            fade.retarget(
                0.0,
                barrier_duration,
                EasingCurve::Cubic(DIALOG_BARRIER_REVERSED_POINTS),
            );
        }
        if reduced_motion && let Ok(mut node) = nodes.get_mut(scrim) {
            node.display = Display::None;
        }
    }
}

/// Emitted when a dismissed dialog should animate back into view.
///
/// Mirrors the sheet reopen path ([`open_dialog`]): the surface and barrier
/// fade in over the same 150 ms `Curves.easeOut` clock Flutter's
/// `DialogRoute` uses for entry, restarting from the current (zero) fade.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DialogOpened {
    /// The dialog entity that should open.
    pub entity: Entity,
}

/// Requests that a hidden dialog animates back open.
///
/// Companion to [`dismiss`]: hosts trigger [`Md3DialogOpened`] instead of
/// re-spawning the surface, so the dialog keeps its content and identity. An
/// already open dialog is left untouched.
pub fn open_dialog(commands: &mut Commands, entity: Entity) {
    commands.trigger(Md3DialogOpened { entity });
}

/// Restores a dismissed dialog and restarts its entry fade.
///
/// The inverse of [`on_md3_dialog_dismissed`]: the state returns to open,
/// the surface and scrim become visible again, and both timed fades retarget
/// from their current value to opaque over 150 ms `Curves.easeOut`.
pub(super) fn on_md3_dialog_opened(
    opened: On<Md3DialogOpened>,
    mut commands: Commands,
    mut dialogs: Query<&mut Md3DialogState>,
    mut nodes: Query<&mut Node>,
    mut visibilities: Query<&mut Visibility>,
    parents: Query<&ChildOf>,
    scrims: Query<&Md3ModalScrim>,
    mut animations: Query<&mut AnimatedVisibilityState>,
    mut timed: Query<&mut AnimatedVisibilityTimed>,
    mut scrim_fades: Query<&mut Md3ScrimFade>,
    theme: Option<Res<Md3Theme>>,
) {
    let dialog = opened.entity;
    let Ok(mut state) = dialogs.get_mut(dialog) else {
        return;
    };
    if state.open {
        return;
    }
    state.open = true;
    // Reinstall the modal registration the closed spawn (or the
    // dismissal) withheld; the stock `ModalDialog` add observer then
    // schedules the focus move into the reopened surface. The
    // `Dialog` remove/reinsert pair first deregisters the closed
    // surface from Bevy's floating-dialog stack (a closed spawn has
    // `Dialog` without `ModalDialog`): without it the stale stack
    // entry would later write `GlobalZIndex` onto the despawned
    // entity. Reinserting in the same flush, with `ModalDialog`
    // present, does not re-register it as floating.
    commands.entity(dialog).remove::<Dialog>();
    commands.entity(dialog).insert((
        Dialog,
        TabGroup {
            order: 0,
            modal: true,
        },
        ModalDialog,
    ));
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let (duration_secs, curve) = md3_dialog_fade(reduced_motion);
    if let Ok(mut visibility) = visibilities.get_mut(dialog) {
        *visibility = Visibility::Visible;
    }
    if let Ok(mut node) = nodes.get_mut(dialog) {
        node.display = Display::Flex;
    }
    if let Ok(mut timed) = timed.get_mut(dialog) {
        let current = timed.value().unwrap_or(0.0);
        timed.set_visible(true, current, duration_secs, curve);
    }
    if let Ok(mut animation) = animations.get_mut(dialog) {
        animation.set_visible(true);
    }
    if let Some(scrim) = nearest_modal_scrim(dialog, &parents, &scrims) {
        commands.entity(scrim).insert(ModalDialogBarrier);
        let (barrier_duration, barrier_curve) = md3_dialog_barrier_fade(reduced_motion);
        if let Ok(mut fade) = scrim_fades.get_mut(scrim) {
            fade.retarget(1.0, barrier_duration, barrier_curve);
        }
        if let Ok(mut node) = nodes.get_mut(scrim) {
            node.display = Display::Flex;
        }
    }
}

/// Applies the hidden guard once a dialog's exit fade completes.
///
/// The primitives step already collapsed the surface node to
/// `Display::None`; this observer additionally flips `Visibility` so the
/// layout bridge cannot re-show the closed surface on a later spec change.
pub(super) fn on_md3_dialog_transition_completed(
    completed: On<AnimatedPrimitiveCompleted>,
    dialogs: Query<&Md3DialogState>,
    timed: Query<&AnimatedVisibilityTimed>,
    mut visibilities: Query<&mut Visibility>,
) {
    let dialog = completed.entity;
    let Ok(state) = dialogs.get(dialog) else {
        return;
    };
    if state.open {
        return;
    }
    let faded = timed.get(dialog).is_ok_and(|timed| {
        timed
            .curve
            .as_ref()
            .is_some_and(|curve| curve.completed && curve.to <= f32::EPSILON)
    });
    if faded && let Ok(mut visibility) = visibilities.get_mut(dialog) {
        *visibility = Visibility::Hidden;
    }
}

/// Spawns a basic dialog with the default Material Design 3 configuration.
#[must_use]
pub fn md_dialog(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3Dialog::new().spawn(parent, theme)
}

/// Emits [`Md3Dismissed`] for `entity`.
///
/// Observing the event is enough to fully close a spawned [`Md3Dialog`] or
/// [`Md3BottomSheet`](crate::components::containment::sheets_carousel::Md3BottomSheet) /
/// [`Md3SideSheet`](crate::components::containment::sheets_carousel::Md3SideSheet):
/// their dismissal observers animate the surface out, move the state machine
/// to its closed detent, and fade the modal scrim on the same clock.
///
/// This makes the helper equivalent to the component-level `dismiss` methods
/// instead of a bare notification.
pub fn dismiss(commands: &mut Commands, entity: Entity, reason: DismissReason) {
    commands.trigger(Md3Dismissed { entity, reason });
}
