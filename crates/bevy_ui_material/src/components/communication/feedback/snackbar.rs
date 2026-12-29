//! Feedback surfaces: snackbars and tooltips.

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, JustifyContent, Node, Overflow,
    UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    DISMISS_THRESHOLD, DismissDirection, DismissibleContent, DismissibleDismissed,
    DismissibleState, UiOpacity, numeric::interval_progress, on_dismissible_cancel,
    on_dismissible_drag, on_dismissible_drag_end, on_dismissible_drag_start, tap_target_inner_node,
    tap_target_outer_node,
};

use crate::components::actions::buttons::footprint::{
    resolve_tap_target_size, standard_tap_footprint_dp, tap_footprint_dp,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing, Md3LiveRegion};
use crate::core::assets::Md3ButtonIcon;
use crate::core::assets::Md3IconId;
use crate::core::interaction::{Md3InteractionState, Md3PointerCursor, Md3TouchGestureState};
use crate::core::layout::Md3EdgeInsets;
use crate::core::states::Md3Disabled;
use crate::effects::ripple::{Md3RipplePaintTarget, Md3RippleState};
use crate::effects::state_layer::Md3StateLayerFade;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3SnackBarThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::motion::sample_cubic;
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, srgb_matched_color};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};

use crate::core::events::{Activate, DismissReason, Md3Dismissed};

use super::snackbar_queue::{
    Md3SnackbarActionButton, Md3SnackbarBehaviorTag, Md3SnackbarClipContent,
    Md3SnackbarClipWrapper, Md3SnackbarCloseButton, Md3SnackbarEntry, Md3SnackbarQueue,
    Md3SnackbarTrailingRow, Md3SnackbarTransition, Md3StandaloneDismissed, Md3StandaloneSnackbar,
};
use super::tooltip::sanitize_duration;

/// Default visible duration of a snackbar in seconds.
pub const DEFAULT_SNACKBAR_DURATION_SECS: f32 = 4.0;

/// Duration of a snackbar entrance or exit transition in seconds.
///
/// Flutter's `_snackBarTransitionDuration` is `250 ms`
/// (`material/snack_bar.dart:28`), and the display duration is `4000 ms`
/// (`snack_bar.dart:29`, [`DEFAULT_SNACKBAR_DURATION_SECS`]).
pub const SNACKBAR_TRANSITION_DURATION_SECS: f32 = 0.25;

/// Flutter's `Curves.easeInOutQuart`, the M3 snackbar height curve
/// (`Cubic(0.77, 0.0, 0.175, 1.0)`, `snack_bar.dart:31`).
pub const SNACKBAR_HEIGHT_CURVE: [f32; 4] = [0.77, 0.0, 0.175, 1.0];

/// Flutter's `Curves.easeInCirc`, the curve inside the M3 snackbar fade-in
/// interval (`Cubic(0.6, 0.04, 0.98, 0.335)`, `snack_bar.dart:34`).
pub const SNACKBAR_FADE_IN_CURVE: [f32; 4] = [0.6, 0.04, 0.98, 0.335];

/// Flutter's `Curves.fastOutSlowIn` (`Cubic(0.4, 0.0, 0.2, 1.0)`), used by the
/// snackbar fade-out interval (`snack_bar.dart:35`) and by tooltips
/// (`widgets/raw_tooltip.dart:27-31`).
///
/// This is also
/// [`EasingToken::Legacy`](crate::foundations::motion::EasingToken::Legacy);
/// the explicit control points keep the Flutter source visible at call sites.
pub const FAST_OUT_SLOW_IN_CURVE: [f32; 4] = crate::foundations::motion::FAST_OUT_SLOW_IN;

/// Evaluates Flutter's `Curves.fastOutSlowIn` at normalized time `t`.
///
/// Values outside `0.0..=1.0` are clamped and the endpoints map to `0.0`/`1.0`,
/// matching Flutter's `Cubic.transform`.
///
/// The evaluation delegates to the canonical foundation `fast_out_slow_in`
/// (the same `cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, …)` solver
/// `sample_cubic` routed through).
///
/// The `t.clamp(0.0, 1.0)` pre-clamp is kept because it is part of this
/// helper's historical edge semantics: it maps `+∞` to `1.0`, where the
/// foundation solver alone maps every non-finite `t` to `0.0`, while `NaN`
/// still propagates through the clamp to the solver's `0.0`.
#[must_use]
pub fn fast_out_slow_in(t: f32) -> f32 {
    bevy_ui_foundation::scroll::fast_out_slow_in(t.clamp(0.0, 1.0))
}

/// Applies a cubic `Interval(begin, end, curve)` to normalized progress.
///
/// Mirrors Flutter's `Interval.transformInternal`: progress is clamped into
/// the interval, remapped to `0.0..=1.0`, then run through `curve`.
///
/// The remap delegates to the foundation [`interval_progress`] primitive
/// (MD3-07), which is total: degenerate intervals act as a step at `end`
/// and indeterminate ratios (e.g. a `NaN` interval bound) map to `0.0`.
///
/// A non-finite `t` keeps this helper's historical snackbar semantics
/// (`NaN`/`±∞` → `0.0`, before the curve) instead of the foundation's
/// endpoint clamping for infinities, so callers feeding an unbounded
/// clock-accumulated `t` still see the pre-animation value.
pub(super) fn interval_cubic(t: f32, begin: f32, end: f32, curve: [f32; 4]) -> f32 {
    if !t.is_finite() {
        return 0.0;
    }
    sample_cubic(curve, interval_progress(t, begin, end))
}

/// Evaluates Flutter's `Threshold(0.0)` curve.
///
/// `Threshold.transformInternal` returns `0.0` below the threshold and `1.0`
/// at or above it, while `Curve.transform` shortcuts the exact endpoints.
pub(super) fn threshold_zero(t: f32) -> f32 {
    if t <= 0.0 { 0.0 } else { 1.0 }
}

/// Corner radius of a snackbar surface in device-independent pixels.
///
/// The M3 `SnackbarDefaultsM3.shape` is a `RoundedRectangleBorder` with a
/// `4 dp` radius.
pub const SNACKBAR_CORNER_RADIUS_DP: f32 = 4.0;

/// Horizontal content padding of a fixed snackbar in device-independent
/// pixels.
pub const SNACKBAR_FIXED_HORIZONTAL_PADDING_DP: f32 = 24.0;

/// Horizontal content padding of a floating snackbar in device-independent
/// pixels.
pub const SNACKBAR_FLOATING_HORIZONTAL_PADDING_DP: f32 = 16.0;

/// Vertical content padding of a snackbar in device-independent pixels.
///
/// Flutter's `_singleLineVerticalPadding` is `14.0`
/// (`material/snack_bar.dart:27`).
///
/// The SDK applies it to the *content* (`snack_bar.dart:771-774`: the padded
/// `Expanded` message inside the row), not to the bar itself. With the
/// default (null) `padding` the bar's own vertical padding is `0`, the
/// one-line message footprint is `20 + 2 × 14 = 48 dp`, and a trailing
/// action/close control keeps its 40 dp painted height inside a 48 dp padded
/// tap footprint (`snack_bar.dart:745-759`, `button_style_button.dart` ›
/// `_InputPadding`).
///
/// Putting the 14 dp on the bar instead stacked it on top of the 40 dp
/// controls and painted a 68 dp bar wherever an action or close icon was
/// present.
pub const SNACKBAR_VERTICAL_PADDING_DP: f32 = 14.0;

/// Minimum width of the snackbar action button in device-independent pixels.
///
/// The action is a stock `TextButton` (`material/snack_bar.dart:206-213`),
/// whose M3 defaults carry `minimumSize: Size(64.0, 40.0)` (`material/
/// text_button.dart:554-555`): a short label still paints (and is hit-tested)
/// 64 dp wide, however narrow its text plus padding would be.
pub const SNACKBAR_ACTION_MIN_WIDTH_DP: f32 = 64.0;

/// Painted height of the snackbar action button, in dp.
///
/// The `40.0` of the M3 `minimumSize` (`material/text_button.dart:554-555`);
/// the padded tap target around it is 48 dp (`_InputPadding`), never painted.
pub const SNACKBAR_ACTION_PAINTED_HEIGHT_DP: f32 = 40.0;

/// Default floating-snackbar inset `(left, right, top, bottom)` in `dp`.
///
/// `SnackbarDefaultsM3.insetPadding` is `EdgeInsets.fromLTRB(15, 5, 15, 10)`.
pub const SNACKBAR_FLOATING_INSET_DP: (f32, f32, f32, f32) = (15.0, 15.0, 5.0, 10.0);

/// Close glyph of the snackbar close affordance.
///
/// Material Symbols `close` (`Icons.close`), the icon Flutter's `IconButton`
/// would paint.
pub const SNACKBAR_CLOSE_GLYPH: &str = "\u{E5CD}";

/// Optional action button shown inside a snackbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3SnackbarAction {
    /// Visible label of the action; keep it to a single short word.
    pub label: String,
    /// Whether the action can be activated (Flutter `SnackBarAction` is
    /// disabled when its callback is null-ish; M06).
    pub enabled: bool,
}

impl Md3SnackbarAction {
    /// Creates an enabled action with `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
        }
    }

    /// Sets whether the action is disabled (dimmed, not focusable, no activation).
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }
}

/// Swipe-to-dismiss direction of a snackbar (Flutter `dismissDirection`).
///
/// Maps 1:1 onto the foundation `Dismissible` directions: the spawned
/// surface carries a `DismissibleState` with the mapped direction, and
/// the foundation drag runtime owns slop, threshold, fling, axis-arena
/// and settle behaviour (Flutter wraps the bar in a `Dismissible`,
/// `material/snack_bar.dart:834-848`).
///
/// The Flutter default for snackbars is `down` (`snack_bar.dart:799-800`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SnackbarDismissDirection {
    /// Swipe down dismisses (Flutter default for snackbars).
    #[default]
    Down,
    /// Swipe up dismisses.
    Up,
    /// Swipe either horizontally (left or right) dismisses.
    Horizontal,
    /// Swipe either vertically (up or down) dismisses.
    Vertical,
    /// No swipe dismissal.
    None,
}

impl Md3SnackbarDismissDirection {
    /// Returns `true` when the foundation swipe runtime is installed on
    /// the spawned surface (every direction except [`Self::None`]).
    #[must_use]
    pub const fn allows_swipe(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Maps this direction onto the foundation [`DismissDirection`] the
    /// surface's `DismissibleState` carries (1:1, including RTL-aware
    /// `constrain_for` handling inside the foundation runtime).
    #[must_use]
    pub const fn foundation_direction(self) -> DismissDirection {
        match self {
            Self::Down => DismissDirection::Down,
            Self::Up => DismissDirection::Up,
            Self::Horizontal => DismissDirection::Horizontal,
            Self::Vertical => DismissDirection::Vertical,
            Self::None => DismissDirection::None,
        }
    }
}

/// Placement and sizing behaviour of an [`Md3Snackbar`].
///
/// Flutter's `SnackBarBehavior`:
/// * [`Self::Fixed`] pins the bar to the bottom edge and spans the window,
/// * [`Self::Floating`] insets it with [`SNACKBAR_FLOATING_INSET_DP`] and can
///   pin an explicit width.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SnackbarBehavior {
    /// Bottom-anchored, full-width bar (Flutter's default).
    #[default]
    Fixed,
    /// Inset, optionally width-constrained bar.
    Floating,
}

impl Md3SnackbarBehavior {
    /// Returns the horizontal content padding in device-independent pixels.
    #[must_use]
    pub const fn horizontal_padding_dp(self) -> f32 {
        match self {
            Self::Fixed => SNACKBAR_FIXED_HORIZONTAL_PADDING_DP,
            Self::Floating => SNACKBAR_FLOATING_HORIZONTAL_PADDING_DP,
        }
    }

    /// Returns `true` for [`Self::Floating`].
    #[must_use]
    pub const fn is_floating(self) -> bool {
        matches!(self, Self::Floating)
    }
}

/// Builder for a single snackbar entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3Snackbar {
    message: String,
    action: Option<Md3SnackbarAction>,
    dismissive: bool,
    duration_secs: Option<f32>,
    persist: Option<bool>,
    entity: Option<Entity>,
    behavior: Md3SnackbarBehavior,
    show_close_icon: bool,
    width_dp: Option<f32>,
    background_color: Option<Color>,
    foreground_color: Option<Color>,
    padding_override: Option<Md3EdgeInsets>,
    elevation: Option<ElevationLevel>,
    shape_radius_override: Option<f32>,
    dismiss_direction: Md3SnackbarDismissDirection,
    bottom_inset_dp: f32,
    theme_data: Option<Md3SnackBarThemeData>,
}

impl Md3Snackbar {
    /// Creates a dismissive snackbar with the default duration.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            action: None,
            dismissive: true,
            duration_secs: Some(DEFAULT_SNACKBAR_DURATION_SECS),
            persist: None,
            entity: None,
            behavior: Md3SnackbarBehavior::Fixed,
            show_close_icon: false,
            width_dp: None,
            background_color: None,
            foreground_color: None,
            padding_override: None,
            elevation: None,
            shape_radius_override: None,
            dismiss_direction: Md3SnackbarDismissDirection::Down,
            bottom_inset_dp: 0.0,
            theme_data: None,
        }
    }

    /// Adds an action button with `label`.
    ///
    /// Like Flutter's `SnackBar`, a snackbar with an action persists until
    /// the action is used or the snackbar is dismissed — `persist`
    /// defaults to `action != null` (`material/snack_bar.dart:303`).
    /// `persist` and the visibility duration are independent parameters
    /// in Flutter, so adding an action never discards a previously set
    /// duration (and a later [`Self::with_duration`] never clears the
    /// persist default); call [`Self::persist`] to override either way.
    #[must_use]
    pub fn with_action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(Md3SnackbarAction::new(label));
        self
    }

    /// Makes the snackbar dismissive (swipe dismiss enabled).
    #[must_use]
    pub const fn dismissive(mut self) -> Self {
        self.dismissive = true;
        self
    }

    /// Makes the snackbar non-dismissive while keeping its visibility timer.
    #[must_use]
    pub const fn non_dismissive(mut self) -> Self {
        self.dismissive = false;
        self
    }

    /// Sets the visible duration in seconds.
    ///
    /// A duration of `0.0` expires on the next update. Non-finite or negative
    /// values make the snackbar persistent.
    #[must_use]
    pub const fn with_duration(mut self, seconds: f32) -> Self {
        self.duration_secs = sanitize_duration(seconds);
        self
    }

    /// Makes the snackbar stay until dismissed by setting `persist`
    /// (Flutter `SnackBar.persist`): its visibility timer never runs,
    /// while the configured duration is retained but inert.
    #[must_use]
    pub const fn persistent(mut self) -> Self {
        self.persist = Some(true);
        self
    }

    /// Sets whether the snackbar persists until dismissed (Flutter
    /// `SnackBar.persist`, `material/snack_bar.dart:291,303`).
    ///
    /// Unset (the default), persistence resolves at build time to
    /// `action != null`; an explicit value wins regardless of builder
    /// call order. A persistent snackbar's duration timer never runs.
    #[must_use]
    pub const fn persist(mut self, persist: bool) -> Self {
        self.persist = Some(persist);
        self
    }

    /// Associates the snackbar with the entity that should observe
    /// [`Md3Dismissed`].
    #[must_use]
    pub const fn for_entity(mut self, entity: Entity) -> Self {
        self.entity = Some(entity);
        self
    }

    /// Selects the fixed or floating placement.
    #[must_use]
    pub const fn with_behavior(mut self, behavior: Md3SnackbarBehavior) -> Self {
        self.behavior = behavior;
        self
    }

    /// Shorthand for [`Md3SnackbarBehavior::Floating`].
    #[must_use]
    pub const fn floating(mut self) -> Self {
        self.behavior = Md3SnackbarBehavior::Floating;
        self
    }

    /// Shorthand for [`Md3SnackbarBehavior::Fixed`].
    #[must_use]
    pub const fn fixed(mut self) -> Self {
        self.behavior = Md3SnackbarBehavior::Fixed;
        self
    }

    /// Shows or hides the trailing close affordance.
    ///
    /// Flutter defaults `showCloseIcon` to `false`; enabling it makes the
    /// snackbar dismissible without an action button.
    #[must_use]
    pub const fn show_close_icon(mut self, visible: bool) -> Self {
        self.show_close_icon = visible;
        self
    }

    /// Adds the trailing close affordance.
    #[must_use]
    pub const fn with_close_icon(mut self) -> Self {
        self.show_close_icon = true;
        self
    }

    /// Enables or disables the action added by [`Self::with_action`]
    /// (call after `with_action`; a disabled action is dimmed and inert,
    /// mirroring a null `SnackBarAction.onPressed`).
    #[must_use]
    pub const fn action_enabled(mut self, enabled: bool) -> Self {
        if let Some(action) = &mut self.action {
            action.enabled = enabled;
        }
        self
    }

    /// Overrides the content padding (Flutter `SnackBar.padding`).
    #[must_use]
    pub const fn padding_override(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding_override = Some(padding);
        self
    }

    /// Overrides the surface elevation level (Flutter `SnackBar.elevation`,
    /// mapped onto the level-based [`ThemeElevation`] system).
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Overrides the surface corner radius in dp (Flutter `SnackBar.shape`
    /// rounded-rectangle radius). Non-finite or negative values are ignored.
    #[must_use]
    pub const fn shape_radius_override(mut self, radius_dp: f32) -> Self {
        if radius_dp.is_finite() && radius_dp >= 0.0 {
            self.shape_radius_override = Some(radius_dp);
        }
        self
    }

    /// Sets the swipe-to-dismiss direction (Flutter `dismissDirection`;
    /// every direction except [`Md3SnackbarDismissDirection::None`]
    /// activates the foundation swipe runtime on the surface).
    #[must_use]
    pub const fn dismiss_direction(mut self, direction: Md3SnackbarDismissDirection) -> Self {
        self.dismiss_direction = direction;
        self
    }

    /// Adds an extra bottom inset (dp) to the floating margin, e.g. a
    /// standalone host's safe-area bottom. Scaffold-hosted snackbars get
    /// the inset from the scaffold host, so leave this at 0 there.
    #[must_use]
    pub const fn bottom_inset_dp(mut self, inset_dp: f32) -> Self {
        self.bottom_inset_dp = positive_or(inset_dp, 0.0);
        self
    }

    /// Constrains the floating snackbar width in device-independent pixels.
    ///
    /// Flutter asserts that `width` and `margin` are mutually exclusive and
    /// only allows `width` when floating (`snack_bar.dart:297`): a set width
    /// zeroes the floating margin, and the width is ignored for fixed bars.
    #[must_use]
    pub fn with_width(mut self, width_dp: f32) -> Self {
        self.width_dp = if width_dp.is_finite() && width_dp > 0.0 {
            Some(width_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the snackbar fill colour, like Flutter's `backgroundColor`.
    ///
    /// Without an override the surface paints
    /// [`SemanticToken::InverseSurface`]. An explicit colour detaches the node
    /// from the theme binding so the override is not overwritten each frame.
    #[must_use]
    pub const fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the component-theme overrides (`SnackBarThemeData`,
    /// WP-24-5) resolved under the widget colour/elevation/shape
    /// parameters and over `Md3Theme::snack_bar_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3SnackBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Overrides the foreground colour of the message text and the action
    /// label (WP-14; Flutter `SnackBarAction.textColor`,
    /// `material/snack_bar.dart:93,107-118`).
    ///
    /// Without an override the message paints
    /// [`SemanticToken::InverseOnSurface`] and the action label
    /// [`SemanticToken::InversePrimary`].
    ///
    /// An explicit colour detaches both texts from their theme bindings so the
    /// override is not overwritten each frame; a disabled action keeps its muted
    /// disabled colour.
    ///
    /// With custom content from [`Self::spawn_with_content`] the override still
    /// reaches the action label — the closure's own widgets paint themselves.
    #[must_use]
    pub const fn with_foreground_color(mut self, color: Color) -> Self {
        self.foreground_color = Some(color);
        self
    }

    /// Builds a standalone entry with id `0`.
    #[must_use]
    pub fn build(self) -> Md3SnackbarEntry {
        self.into_entry(0)
    }

    /// Builds an entry with the queue-assigned `id`.
    pub(super) fn into_entry(self, id: u64) -> Md3SnackbarEntry {
        // Flutter resolves `persist ??= action != null`
        // (`material/snack_bar.dart:303`) once, at construction; the
        // fluent builder resolves the same default here so the result
        // never depends on setter call order.
        let persist = self.persist.unwrap_or_else(|| self.action.is_some());
        Md3SnackbarEntry {
            id,
            message: self.message,
            action: self.action,
            // Filled in by the spawn path once the button entity exists.
            action_entity: None,
            dismissive: self.dismissive,
            duration_secs: self.duration_secs,
            persist,
            elapsed_secs: 0.0,
            entity: self.entity,
            behavior: self.behavior,
            show_close_icon: self.show_close_icon,
            width_dp: self.width_dp,
            background_color: self.background_color,
            foreground_color: self.foreground_color,
            padding_override: self.padding_override,
            elevation: self.elevation,
            shape_radius_override: self.shape_radius_override,
            dismiss_direction: self.dismiss_direction,
            bottom_inset_dp: self.bottom_inset_dp,
            theme_data: self.theme_data,
        }
    }

    /// Spawns the snackbar as a child of `parent`.
    ///
    /// The surface uses [`SemanticToken::InverseSurface`] at elevation level 3
    /// with a `4 dp` corner radius. The message is announced politely through
    /// the status role, and an optional action button paints its label in
    /// [`SemanticToken::InversePrimary`].
    ///
    /// Using the action emits [`Activate`], removes the matching
    /// [`Md3SnackbarQueue`] entry, and reports [`Md3Dismissed`] with
    /// [`DismissReason::Action`], matching Flutter's `SnackBar` action
    /// completing the snackbar.
    ///
    /// The spawned surface's [`Md3SnackbarEntry::action_entity`] carries the
    /// action button entity (WP-14), so hosts can observe [`Activate`] on it
    /// themselves — the ECS-native equivalent of Flutter's
    /// `SnackBarAction.onPressed` (`material/snack_bar.dart:96,137`); the
    /// internal dismissal above still runs.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let entity = Self::spawn_entry_inner(
            self.build(),
            commands,
            parent,
            theme,
            None::<fn(&mut ChildSpawnerCommands<'_>)>,
        );
        // Standalone lifecycle contract: a surface spawned without a queue
        // owns its own teardown. The marker identifies it as standalone;
        // its surface observer arms the teardown (`Md3StandaloneDismissed`)
        // when its own `Md3Dismissed` starts the exit, and the despawn
        // system removes it once that exit completes (queued surfaces are
        // despawned by the messenger/queue sync instead, so they never
        // carry this marker).
        commands.entity(entity).insert(Md3StandaloneSnackbar);
        entity
    }

    /// Spawns the snackbar with caller-provided rich content (WP-14).
    ///
    /// Identical to [`Self::spawn`] except `content` replaces the default
    /// message `Text` node inside the snackbar's content row (Flutter's
    /// `SnackBar.content` widget, `material/snack_bar.dart:306-310`).
    ///
    /// The bar frame, the optional action and close affordances, the swipe
    /// runtime and the dismissal semantics are unchanged, so the closure
    /// typically spawns a text/icon row with its own `Node` sizing (the row
    /// keeps the 48 dp minimum height; the default message's 14 dp vertical
    /// padding is the closure's responsibility).
    ///
    /// The builder's message string is not painted, but it stays on the entry
    /// as the surface's accessibility label and queue-matching text.
    ///
    /// This direct-spawn variant is the only rich-content path: a one-shot
    /// closure cannot be stored in the `Clone` [`Md3SnackbarQueue`] entry, so
    /// queued/messenger snackbars remain string-based (see
    /// [`Md3SnackbarQueue`]). Hosts observe the action through
    /// [`Md3SnackbarEntry::action_entity`] on the returned surface, exactly as
    /// with [`Self::spawn`].
    #[must_use]
    pub fn spawn_with_content<F>(
        self,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        let entity = Self::spawn_entry_inner(self.build(), commands, parent, theme, Some(content));
        commands.entity(entity).insert(Md3StandaloneSnackbar);
        entity
    }

    /// Spawns a pre-built queue `entry` as a child of `parent`.
    ///
    /// Identical to [`Self::spawn`] except the surface carries the entry's
    /// queue id (instead of the standalone `0` from [`Self::build`]), which
    /// is what the scaffold messenger needs to track the hosted surface
    /// against its queue front.
    #[must_use]
    pub(crate) fn spawn_entry(
        entry: Md3SnackbarEntry,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        Self::spawn_entry_inner(
            entry,
            commands,
            parent,
            theme,
            None::<fn(&mut ChildSpawnerCommands<'_>)>,
        )
    }

    /// Shared body of [`Self::spawn`], [`Self::spawn_with_content`] and
    /// [`Self::spawn_entry`].
    ///
    /// `custom_content`, when present, replaces the default message node
    /// in the content row. The entry component is inserted last, once
    /// the action button entity (if any) is known, so the surface entry
    /// can expose it through [`Md3SnackbarEntry::action_entity`].
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    fn spawn_entry_inner<F>(
        mut entry: Md3SnackbarEntry,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
        custom_content: Option<F>,
    ) -> Entity
    where
        F: FnOnce(&mut ChildSpawnerCommands<'_>),
    {
        let scheme = theme.color_scheme();
        let background_override = entry.background_color;
        let foreground_override = entry.foreground_color;
        let message = entry.message.clone();
        let action = entry.action.clone();
        let behavior = entry.behavior;
        let has_close_icon = entry.show_close_icon;
        let width_dp = entry.width_dp;
        let has_trailing = action.is_some() || has_close_icon;
        let horizontal_padding = behavior.horizontal_padding_dp();
        let (start, end) = (
            horizontal_padding,
            if has_trailing {
                0.0
            } else {
                horizontal_padding
            },
        );
        let (left, right) = match theme.direction {
            crate::foundations::theme::LayoutDirection::Ltr => (start, end),
            crate::foundations::theme::LayoutDirection::Rtl => (end, start),
        };
        let (inset_left, inset_right, inset_top, inset_bottom) = SNACKBAR_FLOATING_INSET_DP;
        // F27: width applies only when floating, and a set width zeroes the
        // inset (Flutter asserts width/margin exclusivity). F26 (standalone
        // half): an explicit bottom inset adds to the floating bottom inset.
        // The inset rides as the clip wrapper's padding, mirroring Flutter's
        // `Padding(padding: margin, …)` inside its `ClipRect`
        // (`snack_bar.dart:818-823,880`): Bevy's overflow clip ends at the
        // padding box, so a margin would clip the floating bar's shadow off
        // entirely while padding keeps the inset area shadow-visible.
        let effective_width_dp = if behavior.is_floating() {
            width_dp
        } else {
            None
        };
        let clip_padding = if behavior.is_floating() && effective_width_dp.is_none() {
            UiRect::new(
                Val::Px(inset_left),
                Val::Px(inset_right),
                Val::Px(inset_top),
                Val::Px(inset_bottom + entry.bottom_inset_dp.max(0.0)),
            )
        } else {
            UiRect::all(Val::Px(0.0))
        };
        // WP-24-5: effective theme = entry clone filled from
        // `Md3Theme.snack_bar_theme`, under the entry parameters.
        let theme_data = entry
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.snack_bar_theme.as_ref());
        // F22: only floating bars get the 4 dp M3 radius; fixed bars are
        // square (Flutter fixed `shape: null`), unless overridden.
        let corner_radius_dp = entry
            .shape_radius_override
            .or(theme_data.shape_radius_dp)
            .unwrap_or_else(|| {
                if behavior.is_floating() {
                    SNACKBAR_CORNER_RADIUS_DP
                } else {
                    0.0
                }
            });

        let swipe_enabled = entry.dismissive && entry.dismiss_direction.allows_swipe();
        let dismiss_direction = entry.dismiss_direction;
        let elevation_level = entry
            .elevation
            .or(theme_data.elevation)
            .unwrap_or(ElevationLevel::Level3);
        let background_token = theme_data
            .background_color
            .unwrap_or(SemanticToken::InverseSurface);
        let padding_override = entry.padding_override;
        // The entry component is inserted at the end of the spawn (below),
        // once the optional action button entity is known.
        // Flutter wraps the bar in a `ClipRect` sized to the bar plus its
        // floating inset padding: the elevation shadow is clipped to that
        // rect, so a fixed bar shows no shadow above its top edge and a
        // floating bar's shadow stays visible inside the inset. The wrapper
        // carries the inset as padding plus the surface's width/placement
        // and clips the surface's shadow to the same rect (see
        // `Md3SnackbarClipWrapper`).
        let clip_wrapper = commands
            .spawn((
                Md3SnackbarClipWrapper,
                ChildOf(parent),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    overflow: Overflow::clip(),
                    padding: clip_padding,
                    width: effective_width_dp.map_or(Val::Auto, Val::Px),
                    align_self: if effective_width_dp.is_some() {
                        bevy::ui::AlignSelf::Center
                    } else {
                        bevy::ui::AlignSelf::Auto
                    },
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                Pickable::IGNORE,
            ))
            .id();
        let entity = commands
            .spawn((
                Md3SnackbarTransition::default(),
                Md3SnackbarBehaviorTag::new(behavior),
                Md3A11yMeta::new(Md3A11yRole::Status)
                    .with_label(message.clone())
                    .with_live(Md3LiveRegion::Polite),
                ChildOf(clip_wrapper),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    // The surface is the clip container for the height
                    // reveal: its explicit height animates and the
                    // full-height content wrapper below is clipped
                    // (Flutter `Align(heightFactor:)`).
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(Val::Px(corner_radius_dp)),
                    ..Node::default()
                },
                BackgroundColor(
                    background_override.unwrap_or_else(|| scheme.color(background_token)),
                ),
                ThemeElevation::new(elevation_level),
                UiOpacity(0.0),
                UiTransform::default(),
                Pickable::IGNORE,
            ))
            .id();

        if background_override.is_none() {
            commands
                .entity(entity)
                .insert(ThemeBackgroundColor::new(background_token));
        }

        // F25/WP-13: a dismissive snackbar swipes to dismiss through the
        // foundation `Dismissible` runtime (Flutter wraps the bar in a
        // `Dismissible` with the configured direction and
        // `resizeDuration: null`, `snack_bar.dart:834-848`). The surface
        // carries the `DismissibleState` plus the foundation drag
        // observers instead of a snackbar-local tracker: the runtime owns
        // hit slop, the 0.4 threshold, flings, axis-arena rejection
        // against enclosing scroll views, and the 200 ms movement settle
        // (`widgets/dismissible.dart:112-114`). It writes its travel to
        // the surface `Node.left`/`Node.top` (released back to `Auto` on
        // snap-back), which never collides with the snackbar's own
        // `Node.height` reveal or `UiTransform`: with
        // `resize_duration_ms = 0` the foundation resize phase — the only
        // writer of `Node.width`/`Node.height` — is skipped entirely, and
        // completion arrives as `DismissibleDismissed`, translated below
        // into the snackbar exit + queue dismissal. The surface becomes
        // pickable (non-blocking, like the former tracker path) so drags
        // starting on the message area track. Semantics custom actions
        // are not modelled (the a11y meta has none), so the pointer path
        // is the swipe surface.
        if swipe_enabled {
            let dismiss_state = DismissibleState {
                direction: dismiss_direction.foundation_direction(),
                dismiss_threshold: SNACKBAR_SWIPE_THRESHOLD_FRACTION,
                movement_duration_ms: SNACKBAR_SWIPE_MOVEMENT_DURATION_MS,
                // Flutter's SnackBar passes `resizeDuration: null`
                // (`snack_bar.dart:837`): dismissal completes right after
                // the movement animation, so the foundation resize phase
                // (its only `Node.width`/`height` writes) never runs and
                // cannot fight the snackbar height reveal.
                resize_duration_ms: 0.0,
                ..DismissibleState::default()
            };
            commands.entity(entity).insert((
                dismiss_state,
                Pickable {
                    should_block_lower: false,
                    is_hoverable: true,
                },
            ));
            commands.entity(entity).observe(on_dismissible_drag_start);
            commands.entity(entity).observe(on_dismissible_drag);
            commands.entity(entity).observe(on_dismissible_drag_end);
            commands.entity(entity).observe(on_dismissible_cancel);
            commands
                .entity(entity)
                .observe(on_snackbar_dismissible_dismissed);
        }

        // Standalone lifecycle: this surface's own `Md3Dismissed` (whose
        // `entity` is the surface itself) starts the exit transition, the
        // same funnel the dialog dismissal observer uses. Queued surfaces
        // are unaffected beyond the idempotent `begin_exit` guard: their
        // dismissal targets the associated entity and the messenger sync
        // owns their despawn.
        commands.entity(entity).observe(on_snackbar_self_dismissed);

        // Full-height content row clipped by the surface above; it never
        // shrinks, so its laid-out height is the bar's natural height.
        let content = commands
            .spawn((
                Md3SnackbarClipContent,
                ChildOf(entity),
                Node {
                    min_height: Val::Px(48.0),
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    // The SDK's default bar padding is horizontal-only
                    // (`snack_bar.dart:688-694`); the 14 dp vertical inset
                    // lives on the message content below, so trailing
                    // 40 dp controls stay inside the 48 dp bar instead of
                    // stacking under a second 28 dp of padding. An explicit
                    // `padding_override` (Flutter `SnackBar.padding`)
                    // replaces this computed padding wholesale.
                    padding: padding_override.map_or_else(
                        || UiRect::new(Val::Px(left), Val::Px(right), Val::ZERO, Val::ZERO),
                        |insets| {
                            UiRect::new(
                                Val::Px(insets.left.max(0.0)),
                                Val::Px(insets.right.max(0.0)),
                                Val::Px(insets.top.max(0.0)),
                                Val::Px(insets.bottom.max(0.0)),
                            )
                        },
                    ),
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
            ))
            .id();

        // The clip-content row is the surface's dismissible *content*: the
        // foundation slot sync treats every unmarked direct child of a
        // `DismissibleState` parent as a background slot and absolute-fills
        // (100% x 100%, `Visibility::Hidden` at rest) it, which took the
        // row out of flow so the `Auto`-height surface laid out at 0px
        // after the entrance (C07-1/C08-1). Marking it as content keeps it
        // in flow; the swipe travel itself still lands on the surface
        // `Node` (the stepper's `offset_root` path, since
        // `DismissibleState::content` stays `None`), and the transition
        // sync re-asserts the in-flow offsets before layout.
        if swipe_enabled {
            commands.entity(content).insert(DismissibleContent);
        }

        // WP-14: custom content replaces the default message node inside
        // the content row (Flutter's `SnackBar.content` widget,
        // `material/snack_bar.dart:306-310`); the closure's widgets are
        // children of the same row, ahead of the trailing controls.
        if let Some(custom_content) = custom_content {
            commands
                .entity(content)
                .with_children(|row| custom_content(row));
        } else {
            let message_style = TypeScaleToken::BodyMedium.style();
            let message_entity = commands
                .spawn((
                    Text::new(message),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(message_style.size_sp)),
                        ..TextFont::default()
                    },
                    TextColor(
                        foreground_override
                            .unwrap_or_else(|| scheme.color(SemanticToken::InverseOnSurface)),
                    ),
                    ThemeTypography::new(TypeScaleToken::BodyMedium),
                    Node {
                        flex_grow: 1.0,
                        // `_singleLineVerticalPadding` on the content
                        // (`snack_bar.dart:771-774`): the message footprint is
                        // `20 + 2 × 14 = 48 dp` for one line, which is also the
                        // bar's minimum height.
                        padding: UiRect::vertical(Val::Px(SNACKBAR_VERTICAL_PADDING_DP)),
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(content),
                ))
                .id();
            if foreground_override.is_none() {
                commands
                    .entity(message_entity)
                    .insert(ThemeTextColor::new(SemanticToken::InverseOnSurface));
            }
        }

        // The trailing controls share one sub-row, mirroring Flutter's
        // `maybeActionAndIcon` row (`snack_bar.dart:745-759,765-787`): it
        // sits beside the message in the one-line layout, and the overflow
        // sync end-aligns the whole row under the message when the action
        // overflows instead of stacking action and close on separate lines.
        let trailing_row = has_trailing.then(|| {
            commands
                .spawn((
                    Md3SnackbarTrailingRow,
                    ChildOf(content),
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ))
                .id()
        });

        let mut action_entity: Option<Entity> = None;
        if let Some(action) = action {
            let action_enabled = action.enabled;
            // `actionHorizontalMargin` (`snack_bar.dart:695-696`): half of a
            // custom padding's right edge, else half the behavior padding.
            let action_horizontal_margin =
                padding_override.map_or(horizontal_padding, |insets| insets.right.max(0.0)) / 2.0;
            let mut action_a11y =
                Md3A11yMeta::new(Md3A11yRole::Button).with_label(action.label.clone());
            if !action_enabled {
                action_a11y = action_a11y.with_disabled();
            }
            // Outer footprint node + inner painted surface, mirroring
            // Flutter's `Padding(actionHorizontalMargin)` around the stock
            // `TextButton` (`snack_bar.dart:744-751`) whose painted
            // `Material` sits inside `_InputPadding`
            // (`button_style_button.dart:578-589,735-749`): the 40 dp tall
            // painted box is centred in the padded 48 dp tap target and the
            // whole footprint answers pointer input, while the
            // `actionHorizontalMargin` strip *outside* the button stays
            // dead. The previous single node reserved the vertical 4 dp as
            // `margin`, which Bevy picking never hit-tests (measured at the
            // parity pointer (300, 100): Flutter paints its 40 dp hover
            // oval from y=100dp, the kit painted none there).
            let action_footprint_dp = tap_footprint_dp(theme, resolve_tap_target_size(theme, None));
            let mut action_outer_node = tap_target_outer_node(
                action_footprint_dp,
                SNACKBAR_ACTION_MIN_WIDTH_DP,
                SNACKBAR_ACTION_PAINTED_HEIGHT_DP,
            );
            action_outer_node.margin = UiRect::new(
                Val::Px(action_horizontal_margin),
                Val::Px(action_horizontal_margin),
                Val::ZERO,
                Val::ZERO,
            );
            action_outer_node.flex_shrink = 0.0;
            let button = commands
                .spawn((
                    UiWidgetButton,
                    Md3PointerCursor,
                    PickingInteraction::default(),
                    Md3SnackbarActionButton,
                    action_a11y,
                    ChildOf(trailing_row.unwrap_or(content)),
                    action_outer_node,
                    BackgroundColor(Color::NONE),
                ))
                .id();
            action_entity = Some(button);
            // The painted `Material`: 64x40 dp minimum (`minimumSize`,
            // `text_button.dart:554-555`) with the theme padding of the full
            // horizontal padding per side (`snack_bar.dart:746-751`). Not
            // pickable — pointer input belongs to the footprint root.
            let action_painted = commands
                .spawn((
                    tap_target_inner_node(Node {
                        min_width: Val::Px(SNACKBAR_ACTION_MIN_WIDTH_DP),
                        min_height: Val::Px(SNACKBAR_ACTION_PAINTED_HEIGHT_DP),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(Val::Px(horizontal_padding)),
                        ..Node::default()
                    }),
                    BackgroundColor(Color::NONE),
                    Pickable::IGNORE,
                    ChildOf(button),
                ))
                .id();

            if action_enabled {
                // Flutter's `SnackBarAction` is a `TextButton` whose
                // `overlayColor` is its resolved foreground colour
                // (`snack_bar.dart:206-214`, default `inversePrimary`): the
                // button carries the ripple/state-layer runtime with that
                // role as the state-layer tint (an explicit foreground
                // override rides the fade's tint instead), a transparent
                // base (the ink blends over the snackbar surface, which
                // `backdrop_color` finds as the first opaque background
                // under the button), and a 20dp corner radius matching the
                // 40dp painted height. Without these components the stock
                // button activated but painted no hover/press feedback.
                let mut action_fade = Md3StateLayerFade::default();
                if let Some(color) = foreground_override {
                    action_fade.tint = Some(color);
                }
                let action_ripple = Md3RippleState {
                    base_alpha: 0.0,
                    ..Md3RippleState::new(SemanticToken::InverseSurface)
                        .with_state_layer(SemanticToken::InversePrimary)
                }
                .with_corner_radii_array([20.0; 4]);
                commands.entity(button).insert((
                    TabIndex(0),
                    Md3FocusRing::new(),
                    Md3InteractionState::new(),
                    Md3TouchGestureState::default(),
                    action_ripple,
                    action_fade,
                    // Ink clips to the painted 40 dp surface inside the
                    // 48 dp footprint, like Flutter's `Material` inside
                    // `_InputPadding`.
                    Md3RipplePaintTarget(action_painted),
                ));
                // M3 expects a snackbar to close once its action is used
                // (`snack_bar.dart` wires the action to `hideCurrentSnackBar`).
                // The stock button path only emits `Activate`, so the observer
                // removes the matching queued entry and emits `Md3Dismissed`.
                commands.entity(button).observe(on_snackbar_action_activate);
            } else {
                commands
                    .entity(button)
                    .insert((Md3Disabled, bevy::ui::InteractionDisabled));
            }

            let action_style = TypeScaleToken::LabelLarge.style();
            let action_text = commands
                .spawn((
                    Text::new(action.label),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(action_style.size_sp)),
                        ..TextFont::default()
                    },
                    TextColor(
                        foreground_override
                            .unwrap_or_else(|| scheme.color(SemanticToken::InversePrimary)),
                    ),
                    ThemeTypography::new(TypeScaleToken::LabelLarge),
                    Pickable::IGNORE,
                    ChildOf(action_painted),
                ))
                .id();
            if foreground_override.is_none() {
                commands
                    .entity(action_text)
                    .insert(ThemeTextColor::new(SemanticToken::InversePrimary));
            }
            if !action_enabled {
                // Disabled action label: inverse-on-surface at 38 %
                // (M3 disabled content), detached from the theme binding.
                // Re-solved over the snack-bar surface (`inverseSurface`
                // by default): the nominal 38 % would overshoot in
                // Bevy's linear blend of the light ink over the dark bar.
                let disabled_color = srgb_matched_color(
                    scheme.color(SemanticToken::InverseOnSurface),
                    scheme.color(background_token),
                    DISABLED_CONTENT_OPACITY,
                );
                commands
                    .entity(action_text)
                    .remove::<ThemeTextColor>()
                    .insert(TextColor(disabled_color));
            }
        }

        if has_close_icon {
            // `SnackBar.showCloseIcon` adds a 24 dp `Icons.close` IconButton in
            // `onInverseSurface`; the observer reports the close with
            // `DismissReason::Action` (Flutter's `SnackBarClosedReason.dismiss`).
            // Same footprint/painted split as the action: the `IconButton`
            // (`snack_bar.dart:700-707,758-759`) paints a 40 dp surface
            // centred in its 48 dp padded tap target (standard density is
            // pinned by the M3 icon-button defaults), wrapped in the
            // horizontal-only `iconHorizontalMargin` padding (one twelfth
            // of the content padding). The old single node reserved the
            // vertical 4 dp as margin, outside the pick rect.
            let close_footprint_dp =
                standard_tap_footprint_dp(resolve_tap_target_size(theme, None));
            let mut close_outer_node = tap_target_outer_node(close_footprint_dp, 40.0, 40.0);
            close_outer_node.margin = UiRect::new(
                Val::Px(horizontal_padding / 12.0),
                Val::Px(horizontal_padding / 12.0),
                Val::ZERO,
                Val::ZERO,
            );
            close_outer_node.flex_shrink = 0.0;
            let close = commands
                .spawn((
                    UiWidgetButton,
                    Md3PointerCursor,
                    PickingInteraction::default(),
                    TabIndex(0),
                    Md3FocusRing::new(),
                    Md3InteractionState::new(),
                    Md3TouchGestureState::default(),
                    Md3A11yMeta::new(Md3A11yRole::Button)
                        .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Close)),
                    Md3SnackbarCloseButton,
                    ChildOf(trailing_row.unwrap_or(content)),
                    close_outer_node,
                    BackgroundColor(Color::NONE),
                ))
                .id();
            let close_painted = commands
                .spawn((
                    tap_target_inner_node(Node {
                        width: Val::Px(40.0),
                        height: Val::Px(40.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(Val::Px(20.0)),
                        ..Node::default()
                    }),
                    BackgroundColor(Color::NONE),
                    Pickable::IGNORE,
                    ChildOf(close),
                ))
                .id();
            // Flutter's close affordance is an `IconButton`
            // (`snack_bar.dart:700-707`): same ripple/state-layer runtime
            // as the action, tinted by its foreground role
            // (`onInverseSurface`, the close glyph colour) over a
            // transparent base, clipped to the 40dp circle.
            commands.entity(close).insert((
                Md3RippleState {
                    base_alpha: 0.0,
                    ..Md3RippleState::new(SemanticToken::InverseSurface)
                        .with_state_layer(SemanticToken::InverseOnSurface)
                }
                .with_corner_radii_array([20.0; 4]),
                Md3StateLayerFade::default(),
                Md3RipplePaintTarget(close_painted),
            ));
            commands.entity(close).observe(on_snackbar_close_activate);
            commands.spawn((
                Md3ButtonIcon {
                    icon: Md3IconId::Close,
                },
                Text::new(SNACKBAR_CLOSE_GLYPH),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(24.0)),
                    ..TextFont::default()
                },
                TextColor(scheme.color(SemanticToken::InverseOnSurface)),
                ThemeTextColor::new(SemanticToken::InverseOnSurface),
                // Explicit 24 dp box (mirrors `spawn_action_icon`) so the flex
                // row cannot squeeze the glyph below its icon size.
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(24.0),
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(close_painted),
            ));
        }

        // WP-14: the entry lands last, carrying the action button entity
        // so hosts can observe `Activate` on it (see
        // `Md3SnackbarEntry::action_entity`).
        entry.action_entity = action_entity;
        commands.entity(entity).insert(entry);

        entity
    }
}

/// Walks up from `start` to the snackbar surface carrying the queue entry.
///
/// The action/close buttons sit inside the clip-content wrapper, so the
/// surface is found by climbing ancestors (bounded at 8 levels, like the
/// tooltip ancestor resolution) instead of assuming a fixed depth.
fn find_snackbar_surface(
    start: Entity,
    parents: &Query<&ChildOf>,
    entries: &Query<&Md3SnackbarEntry>,
) -> Option<Entity> {
    let mut current = start;
    for _ in 0..8 {
        let parent = parents.get(current).ok()?;
        current = parent.parent();
        if entries.get(current).is_ok() {
            return Some(current);
        }
    }
    None
}

/// Resolves the dismissal of `entry` against messenger then legacy queue.
///
/// A messenger-hosted surface carries its queue id, so the messenger's own
/// queue is consulted first; the legacy queue resource path keeps manually
/// spawned snackbars working (matched by associated entity when set,
/// otherwise by the visible entry's message).
///
/// Returns the entity the [`Md3Dismissed`] report targets: the removed
/// entry's associated entity, else `entry.entity`, else the surface itself.
fn resolve_snackbar_dismissal(
    entry: &Md3SnackbarEntry,
    surface: Entity,
    queue: &mut Option<ResMut<Md3SnackbarQueue>>,
    messenger: &mut Option<
        ResMut<crate::components::navigation::scaffold_messenger::Md3ScaffoldMessenger>,
    >,
) -> Entity {
    let mut removed = messenger
        .as_mut()
        .and_then(|messenger| messenger.dismiss_for_entry(entry.id, &entry.message));
    if removed.is_none() {
        removed = queue.as_mut().and_then(|queue| {
            if let Some(entity) = entry.entity {
                queue.dismiss_for_entity(entity)
            } else if queue
                .current()
                .is_some_and(|current| current.message == entry.message)
            {
                queue.dismiss_current()
            } else {
                None
            }
        });
    }
    removed
        .and_then(|removed| removed.entity)
        .or(entry.entity)
        .unwrap_or(surface)
}

/// Starts the exit transition when a snackbar surface dismisses itself.
///
/// Contract (standalone lifecycle): a surface spawned through
/// [`Md3Snackbar::spawn`] is not owned by any queue, so its own
/// [`Md3Dismissed`] — the event whose `entity` field is this surface —
/// must start the exit here; the despawn system then removes the marked
/// standalone surface once the exit completes.
///
/// Dismissals targeting an associated host entity never reach this
/// entity-scoped observer, so queued/messenger lifecycles (which begin the
/// exit in their own observers and despawn from the messenger sync) are
/// unchanged.
///
/// Only the dismissal that itself starts the exit arms the teardown
/// ([`Md3StandaloneDismissed`], and only on [`Md3StandaloneSnackbar`]
/// surfaces): when the swipe-dismissal observer has already begun the exit
/// before reporting `Md3Dismissed`, this observer is a no-op and the surface
/// keeps its host-owned lifetime, as do surfaces whose exit a host posed
/// directly via [`Md3SnackbarTransition::begin_exit`].
fn on_snackbar_self_dismissed(
    dismissed: On<Md3Dismissed>,
    mut transitions: Query<&mut Md3SnackbarTransition>,
    standalone: Query<(), With<Md3StandaloneSnackbar>>,
    mut commands: Commands,
) {
    if let Ok(mut transition) = transitions.get_mut(dismissed.entity)
        && !transition.exiting
    {
        transition.begin_exit();
        if standalone.get(dismissed.entity).is_ok() {
            commands
                .entity(dismissed.entity)
                .insert(Md3StandaloneDismissed);
        }
    }
}

/// Closes the snackbar whose action button emitted [`Activate`].
///
/// Flutter's `SnackBar` action calls `ScaffoldMessenger.hideCurrentSnackBar`
/// after the callback returns; the crate mirrors that by removing the matching
/// [`Md3SnackbarQueue`] entry and emitting [`Md3Dismissed`] with
/// [`DismissReason::Action`].
///
/// An entry associated through [`Md3Snackbar::for_entity`] is matched by that
/// entity; otherwise the visible entry is removed when its message matches the
/// clicked snackbar.
fn on_snackbar_action_activate(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    entries: Query<&Md3SnackbarEntry>,
    mut queue: Option<ResMut<Md3SnackbarQueue>>,
    mut messenger: Option<
        ResMut<crate::components::navigation::scaffold_messenger::Md3ScaffoldMessenger>,
    >,
    mut commands: Commands,
) {
    let Some(snackbar) = find_snackbar_surface(activate.entity, &parents, &entries) else {
        return;
    };
    let Ok(entry) = entries.get(snackbar) else {
        return;
    };
    let target = resolve_snackbar_dismissal(entry, snackbar, &mut queue, &mut messenger);

    // Flutter sets `SnackBarAction.onPressed` to null after the first press
    // (`_handlePressed` sets `_haveTriggeredAction`), so the action cannot fire
    // twice. Removing the stock button drops the activation path entirely.
    commands
        .entity(activate.entity)
        .remove::<UiWidgetButton>()
        .insert(Md3Disabled);
    commands.trigger(Md3Dismissed {
        entity: target,
        reason: DismissReason::Action,
    });
}

/// Closes the snackbar when its trailing close affordance is activated.
///
/// Flutter's close `IconButton` calls `hideCurrentSnackBar` with
/// `SnackBarClosedReason.dismiss`; the crate reports the same component action
/// as [`DismissReason::Action`].
fn on_snackbar_close_activate(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    entries: Query<&Md3SnackbarEntry>,
    mut queue: Option<ResMut<Md3SnackbarQueue>>,
    mut messenger: Option<
        ResMut<crate::components::navigation::scaffold_messenger::Md3ScaffoldMessenger>,
    >,
    mut commands: Commands,
) {
    let Some(snackbar) = find_snackbar_surface(activate.entity, &parents, &entries) else {
        return;
    };
    let Ok(entry) = entries.get(snackbar) else {
        return;
    };
    let target = resolve_snackbar_dismissal(entry, snackbar, &mut queue, &mut messenger);

    // Deliberate drift from the action observer, kept as a differing step:
    // the action additionally inserts `Md3Disabled` because Flutter nulls
    // `SnackBarAction.onPressed` after the first press, so the action must
    // never fire twice. The close affordance has no callback to protect —
    // hiding the snackbar is idempotent — so it only drops the stock
    // button, exactly as before the dedup.
    commands.entity(activate.entity).remove::<UiWidgetButton>();
    commands.trigger(Md3Dismissed {
        entity: target,
        reason: DismissReason::Action,
    });
}

/// Fraction of the surface extent a swipe must travel before it dismisses
/// (Flutter `Dismissible` threshold `0.4`, `widgets/dismissible.dart:359`).
///
/// This is the foundation runtime's [`DISMISS_THRESHOLD`]; the snackbar
/// spawn seeds it onto the surface `DismissibleState` so the two values
/// can never drift apart.
pub const SNACKBAR_SWIPE_THRESHOLD_FRACTION: f32 = DISMISS_THRESHOLD;

/// Movement animation duration of the swipe settle in milliseconds
/// (Flutter `Dismissible.movementDuration` default `200 ms`,
/// `widgets/dismissible.dart:114`), seeded onto the surface
/// `DismissibleState` at spawn.
const SNACKBAR_SWIPE_MOVEMENT_DURATION_MS: f32 = 200.0;

/// Translates a completed foundation swipe dismissal into the snackbar
/// exit.
///
/// The foundation runtime fires [`DismissibleDismissed`] exactly once,
/// after the movement animation reaches the dismissal offset (with
/// `resizeDuration: null` there is no resize phase,
/// `snack_bar.dart:837`).
///
/// This observer mirrors Flutter's `onDismissed`
/// (`snack_bar.dart:843-845`): start the bar's exit transition, drop the
/// queue entry (messenger first, then the legacy queue — the messenger
/// sync then despawns the surface and advances the FIFO), and report
/// [`Md3Dismissed`] with [`DismissReason::Swipe`] for the entry's
/// associated entity.
fn on_snackbar_dismissible_dismissed(
    dismissed: On<DismissibleDismissed>,
    mut transitions: Query<&mut Md3SnackbarTransition>,
    entries: Query<&Md3SnackbarEntry>,
    mut queue: Option<ResMut<Md3SnackbarQueue>>,
    mut messenger: Option<
        ResMut<crate::components::navigation::scaffold_messenger::Md3ScaffoldMessenger>,
    >,
    mut commands: Commands,
) {
    let surface = dismissed.event().entity;
    if let Ok(mut transition) = transitions.get_mut(surface)
        && !transition.exiting
    {
        transition.begin_exit();
    }
    let entry = entries.get(surface).ok().cloned();
    let target = entry.as_ref().map_or(surface, |entry| {
        resolve_snackbar_dismissal(entry, surface, &mut queue, &mut messenger)
    });
    commands.trigger(Md3Dismissed {
        entity: target,
        reason: DismissReason::Swipe,
    });
}

#[cfg(test)]
mod tests {
    use super::{FAST_OUT_SLOW_IN_CURVE, interval_cubic};

    #[test]
    fn snackbar_interval_cubic_handles_degenerate_interval() {
        let val = interval_cubic(0.5, 0.5, 0.5, FAST_OUT_SLOW_IN_CURVE);
        assert!(val.is_finite());
        assert_eq!(val, 1.0);
        assert_eq!(interval_cubic(0.25, 0.5, 0.5, FAST_OUT_SLOW_IN_CURVE), 0.0);
        assert!(interval_cubic(0.5, f32::NAN, 1.0, FAST_OUT_SLOW_IN_CURVE).is_finite());
        assert!(interval_cubic(0.5, 0.0, f32::NAN, FAST_OUT_SLOW_IN_CURVE).is_finite());
        // A healthy interval still evaluates the curve.
        let mid = interval_cubic(0.5, 0.0, 1.0, FAST_OUT_SLOW_IN_CURVE);
        assert!(mid.is_finite() && mid > 0.0 && mid < 1.0);
    }

    #[test]
    fn snackbar_interval_cubic_maps_non_finite_t_to_zero() {
        // MD3-07: delegating to `interval_progress` must not change the
        // historical snackbar guard — any non-finite `t` (including
        // `+∞`, which the foundation primitive alone would clamp to
        // the interval end) still maps to `0.0` before the curve.
        for t in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(interval_cubic(t, 0.0, 1.0, FAST_OUT_SLOW_IN_CURVE), 0.0);
            assert_eq!(interval_cubic(t, 0.25, 0.75, FAST_OUT_SLOW_IN_CURVE), 0.0);
        }
        // Finite endpoints of a healthy interval still hit the curve
        // endpoints exactly.
        assert_eq!(interval_cubic(0.0, 0.0, 1.0, FAST_OUT_SLOW_IN_CURVE), 0.0);
        assert_eq!(interval_cubic(1.0, 0.0, 1.0, FAST_OUT_SLOW_IN_CURVE), 1.0);
    }
}

#[cfg(test)]
mod property_tests {
    use super::{
        FAST_OUT_SLOW_IN_CURVE, SNACKBAR_FADE_IN_CURVE, SNACKBAR_HEIGHT_CURVE, interval_cubic,
    };
    use crate::components::test_strategies::{any_f32, finite_f32};
    use proptest::prelude::*;

    fn non_finite_f32() -> impl Strategy<Value = f32> {
        prop_oneof![Just(f32::NAN), Just(f32::INFINITY), Just(f32::NEG_INFINITY),]
    }

    fn non_nan_f32() -> impl Strategy<Value = f32> {
        prop_oneof![Just(f32::INFINITY), Just(f32::NEG_INFINITY), finite_f32(),]
    }

    fn unit_fraction() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(0.0_f32),
            Just(1.0_f32),
            Just(0.5_f32),
            Just(f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            0.0_f32..=1.0_f32,
        ]
    }

    fn curve_from_tuple(points: (f32, f32, f32, f32)) -> [f32; 4] {
        points.into()
    }

    fn any_curve() -> impl Strategy<Value = [f32; 4]> {
        (any_f32(), any_f32(), any_f32(), any_f32()).prop_map(curve_from_tuple)
    }

    fn bounded_curve() -> impl Strategy<Value = [f32; 4]> {
        prop_oneof![
            Just(SNACKBAR_HEIGHT_CURVE),
            Just(SNACKBAR_FADE_IN_CURVE),
            Just(FAST_OUT_SLOW_IN_CURVE),
            (any_f32(), unit_fraction(), any_f32(), unit_fraction()).prop_map(curve_from_tuple),
        ]
    }

    fn degenerate_bounds() -> impl Strategy<Value = (f32, f32)> {
        (non_nan_f32(), non_nan_f32()).prop_map(|(a, b)| if b <= a { (a, b) } else { (b, a) })
    }

    fn nan_bound_pair() -> impl Strategy<Value = (f32, f32)> {
        prop_oneof![
            Just((f32::NAN, f32::NAN)),
            finite_f32().prop_map(|end| (f32::NAN, end)),
            finite_f32().prop_map(|begin| (begin, f32::NAN)),
        ]
    }

    fn ordered_finite_bounds() -> impl Strategy<Value = (f32, f32)> {
        (finite_f32(), finite_f32()).prop_map(|(a, b)| if a <= b { (a, b) } else { (b, a) })
    }

    proptest! {
        #[test]
        fn interval_cubic_non_finite_t_is_zero(
            t in non_finite_f32(),
            begin in any_f32(),
            end in any_f32(),
            curve in any_curve(),
        ) {
            let result = interval_cubic(t, begin, end, curve);
            prop_assert_eq!(result.to_bits(), 0.0_f32.to_bits());
        }

        #[test]
        fn interval_cubic_bounded_curves_stay_finite_and_bounded(
            t in any_f32(),
            begin in any_f32(),
            end in any_f32(),
            curve in bounded_curve(),
        ) {
            let result = interval_cubic(t, begin, end, curve);
            prop_assert!(
                result.is_finite(),
                "result={result} t={t} begin={begin} end={end} curve={curve:?}"
            );
            prop_assert!(
                (-1.0e-4..=1.0 + 1.0e-4).contains(&result),
                "result={result} t={t} begin={begin} end={end} curve={curve:?}"
            );
        }

        #[test]
        fn interval_cubic_degenerate_interval_is_a_step_at_end(
            t in finite_f32(),
            (begin, end) in degenerate_bounds(),
            curve in any_curve(),
        ) {
            let result = interval_cubic(t, begin, end, curve);
            let expected = if t >= end { 1.0_f32 } else { 0.0_f32 };
            prop_assert_eq!(result.to_bits(), expected.to_bits(), "t={} begin={} end={} curve={:?}", t, begin, end, curve);
        }

        #[test]
        fn interval_cubic_nan_bounds_make_progress_zero(
            t in finite_f32(),
            (begin, end) in nan_bound_pair(),
            curve in any_curve(),
        ) {
            let result = interval_cubic(t, begin, end, curve);
            prop_assert_eq!(result.to_bits(), 0.0_f32.to_bits(), "t={} begin={} end={} curve={:?}", t, begin, end, curve);
        }

        #[test]
        fn interval_cubic_healthy_interval_endpoints_are_exact_for_arbitrary_curves(
            (begin, end) in ordered_finite_bounds(),
            curve in any_curve(),
        ) {
            if begin < end && (end - begin).is_finite() {
                let low = interval_cubic(begin, begin, end, curve);
                let high = interval_cubic(end, begin, end, curve);
                prop_assert_eq!(low.to_bits(), 0.0_f32.to_bits(), "begin={} end={} curve={:?}", begin, end, curve);
                prop_assert_eq!(high.to_bits(), 1.0_f32.to_bits(), "begin={} end={} curve={:?}", begin, end, curve);
            }
        }

        #[test]
        fn interval_cubic_is_total_and_deterministic_for_arbitrary_inputs(
            t in any_f32(),
            begin in any_f32(),
            end in any_f32(),
            curve in any_curve(),
        ) {
            let first = interval_cubic(t, begin, end, curve);
            let second = interval_cubic(t, begin, end, curve);
            prop_assert_eq!(first.to_bits(), second.to_bits());
        }
    }
}
