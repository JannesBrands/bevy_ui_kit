//! Feedback surfaces: snackbars and tooltips.

use bevy::color::Color;
use bevy::ecs::component::Component;

use crate::foundations::color::{Md3ColorScheme, SemanticToken};

use super::snackbar::fast_out_slow_in;
use super::tooltip::Md3TooltipTriggerMode;
use bevy_ui_foundation::numeric::{fraction_or, positive_or};

/// Default hover delay before a tooltip appears, in seconds.
///
/// Both references the gallery builds against default to zero:
/// Flutter's `Tooltip` resolves `waitDuration ?? _tooltipTheme.waitDuration ??
/// _defaultWaitDuration` with `_defaultWaitDuration = Duration.zero`
/// (`material/tooltip.dart:394,550`), and `package:material_ui` 1.12.0 does
/// the same (`lib/src/tooltip.dart:431,627`), mapping it onto
/// `RawTooltip.hoverDelay`.
///
/// A host that wants the 500 ms dwell the gallery's communication demo
/// passes explicitly (`waitDuration: _wait`, 500 ms) opts in with
/// `Md3Tooltip::with_hover_delay`; action tooltips on icon buttons and FABs
/// already pass `0.0` explicitly and are unaffected.
pub const DEFAULT_TOOLTIP_HOVER_DELAY_SECS: f32 = 0.0;

/// Default long-press delay before a tooltip appears, in seconds.
pub const DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS: f32 = 0.5;

/// Default touch visible duration after the press ends, in seconds
/// (Flutter's `_defaultShowDuration = Duration(milliseconds: 1500)`,
/// `material/tooltip.dart:395`, mapped onto `RawTooltip.touchDelay`).
pub const DEFAULT_TOOLTIP_SHOW_DURATION_SECS: f32 = 1.5;

/// Default exit delay before a tooltip is removed, in seconds.
pub const DEFAULT_TOOLTIP_EXIT_DURATION_SECS: f32 = 0.1;

/// Fade-in duration of a tooltip surface, in seconds.
pub const TOOLTIP_ENTER_FADE_SECS: f32 = 0.15;

/// Fade-out duration of a tooltip surface, in seconds.
pub const TOOLTIP_EXIT_FADE_SECS: f32 = 0.075;

/// Desktop plain-tooltip minimum height in `dp`
/// (`material/tooltip.dart` › `_getDefaultTooltipHeight`, desktop branch).
pub const TOOLTIP_DESKTOP_MIN_HEIGHT_DP: f32 = 24.0;

/// Touch plain-tooltip minimum height in `dp`
/// (`material/tooltip.dart` › `_getDefaultTooltipHeight`, mobile branch:
/// Android/iOS/Fuchsia `32.0`).
pub const TOOLTIP_TOUCH_MIN_HEIGHT_DP: f32 = 32.0;

/// Desktop plain-tooltip horizontal padding in `dp`
/// (`material/tooltip.dart` › `_getDefaultPadding`, desktop branch).
pub const TOOLTIP_DESKTOP_HORIZONTAL_PADDING_DP: f32 = 8.0;

/// Touch plain-tooltip horizontal padding in `dp`
/// (`material/tooltip.dart` › `_getDefaultPadding`, mobile branch:
/// symmetric `16.0` horizontally).
pub const TOOLTIP_TOUCH_HORIZONTAL_PADDING_DP: f32 = 16.0;

/// Plain-tooltip vertical padding in `dp` for both profiles
/// (`material/tooltip.dart` › `_getDefaultPadding`: `4.0` vertically on
/// desktop and mobile alike).
pub const TOOLTIP_VERTICAL_PADDING_DP: f32 = 4.0;

/// Desktop plain-tooltip font size in `sp`
/// (`material/tooltip.dart` › `_getDefaultFontSize`, desktop branch).
pub const TOOLTIP_DESKTOP_FONT_SIZE_SP: f32 = 12.0;

/// Touch plain-tooltip font size in `sp`
/// (`material/tooltip.dart` › `_getDefaultFontSize`, mobile branch: `14.0`).
pub const TOOLTIP_TOUCH_FONT_SIZE_SP: f32 = 14.0;

/// Viewport margin kept around a flipped tooltip surface in `dp`
/// (`painting/geometry.dart` › `positionDependentBox` `margin` default).
pub const TOOLTIP_VIEWPORT_MARGIN_DP: f32 = 10.0;

/// Resolves the effective plain-tooltip profile from an explicit
/// per-tooltip choice and a caller-supplied hint.
///
/// Flutter derives the profile from `ThemeData.platform`
/// (`material/tooltip.dart:426-448`: desktop `24 dp`/`8 dp`/`12 sp`, mobile
/// `32 dp`/`16 dp`/`14 sp`), so the spawn path passes the host hint
/// ([`Md3Theme::preferred_touch_profile`](crate::foundations::theme::Md3Theme::preferred_touch_profile)
/// when set, else the effective target platform's touch profile) as
/// `theme_hint`; resolution is `explicit > theme_hint > desktop`.
#[must_use]
pub const fn resolve_touch_profile(explicit: Option<bool>, theme_hint: Option<bool>) -> bool {
    match explicit {
        Some(touch) => touch,
        None => match theme_hint {
            Some(touch) => touch,
            None => false,
        },
    }
}

/// Returns the portal main-axis offset that places a tooltip surface at
/// Flutter's `verticalOffset` from the trigger's centre, expressed in the
/// foundation portal's edge-based terms.
///
/// Flutter's `positionDependentBox` (`painting/geometry.dart:42-72`) takes
/// the target's *centre* (`raw_tooltip.dart` builds it from
/// `childSize.center(Offset.zero)`): below, the surface top sits at
/// `centre + vertical_offset`; above, its bottom sits at
/// `centre - vertical_offset`. The foundation anchor placement instead
/// measures from the anchor's bottom (`Below`) or top (`Above`) edge, so
/// the offset handed to it is `vertical_offset - anchor_height / 2` below
/// and `anchor_height / 2 - vertical_offset` above. A zero or invalid
/// anchor height keeps the plain edge gap until layout resolves.
#[must_use]
pub const fn tooltip_portal_main_axis_offset(
    prefer_below: bool,
    vertical_offset_dp: f32,
    anchor_height_dp: f32,
) -> f32 {
    let offset = positive_or(vertical_offset_dp, 0.0);
    let half_height = positive_or(anchor_height_dp, 0.0) * 0.5;
    if prefer_below {
        offset - half_height
    } else {
        half_height - offset
    }
}

/// Alpha of the plain-tooltip default decoration, matching Flutter's
/// `Color.withOpacity(0.9)` (`material/tooltip.dart` › `TooltipState.build`;
/// `package:material_ui` 1.12.0 `lib/src/tooltip.dart:562-578`).
///
/// Flutter
/// quantises that to ARGB alpha `0xE6` (230/255), which is what
/// [`Md3TooltipState::surface_color`] paints.
pub const TOOLTIP_BACKGROUND_ALPHA: f32 = 0.9;

/// Light-mode plain-tooltip fill before alpha: `Colors.grey[700]`
/// (`0xFF616161`).
///
/// Flutter's default `BoxDecoration` colour in light brightness
/// (`material/tooltip.dart:511`; the same value pinned by
/// Flutter's own `Material3 - Does tooltip end up with the right default
/// size, shape, and color` test as `Color(0xe6616161)`).
pub const TOOLTIP_LIGHT_BACKGROUND: Color = Color::srgb_u8(0x61, 0x61, 0x61);

/// Dark-mode plain-tooltip fill before alpha: `Colors.white`, Flutter's
/// default `BoxDecoration` colour in dark brightness
/// (`material/tooltip.dart:496`).
pub const TOOLTIP_DARK_BACKGROUND: Color = Color::srgb_u8(0xFF, 0xFF, 0xFF);

/// Content of a [`Md3TooltipState`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3TooltipContent {
    /// Single-line tooltip without a heading.
    Plain {
        /// Supporting text shown to the user.
        text: String,
    },
    /// Expressive tooltip with optional heading and supporting text.
    Rich {
        /// Optional heading.
        title: Option<String>,
        /// Supporting text shown below the heading.
        supporting_text: String,
    },
    /// Flutter-parity rich message: multi-line text painted in the plain
    /// tooltip decoration (`material/tooltip.dart` › `richMessage` also
    /// uses the plain grey-700/white decoration, not a container surface).
    ///
    /// Unlike the [`Self::Rich`] Expressive variant this carries no heading
    /// stack and no action links: the primary text plus an optional
    /// secondary paragraph render as one wrapped paragraph in the plain
    /// decoration. Per-span styling of a Flutter `TextSpan` tree is not
    /// modelled; both paragraphs share the plain text style.
    PlainRich {
        /// Primary message text.
        text: String,
        /// Optional secondary paragraph shown on the following line(s).
        secondary_text: Option<String>,
    },
}

impl Default for Md3TooltipContent {
    fn default() -> Self {
        Self::Plain {
            text: String::new(),
        }
    }
}

/// One action link inside a rich tooltip.
///
/// Rich surfaces paint at most two actions; see `Md3Tooltip::add_action`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3TooltipAction {
    /// Visible label of the link or button.
    pub label: String,
}

impl Md3TooltipAction {
    /// Creates an action link with `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// Timer and visibility state of a plain or rich tooltip.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter properties"
)]
pub struct Md3TooltipState {
    /// Plain or rich content.
    pub content: Md3TooltipContent,
    /// Action links shown at the bottom of a rich tooltip.
    pub actions: Vec<Md3TooltipAction>,
    /// Hover delay before the tooltip appears, in seconds.
    pub hover_delay_secs: f32,
    /// Long-press delay before the tooltip appears, in seconds.
    pub long_press_delay_secs: f32,
    /// How long a touch tooltip stays visible after the press ends, in
    /// seconds (Flutter's `touchDelay`, default `1500 ms`:
    /// `widgets/raw_tooltip.dart:250,746,762-767`).
    ///
    /// Hover tooltips ignore this value: a hovered tooltip stays visible
    /// until the pointer leaves (`raw_tooltip.dart:778-807` schedules no
    /// auto-hide for the hovering mouse path).
    pub show_duration_secs: f32,
    /// Exit delay before the tooltip is removed, in seconds.
    pub exit_duration_secs: f32,
    /// Whether the tooltip prefers to paint below its target.
    ///
    /// Flutter's `Tooltip.preferBelow` default is `true`. Spawned surfaces
    /// anchor absolutely below (or above) their parent trigger using this
    /// flag; see `Md3Tooltip::spawn`.
    pub prefer_below: bool,
    /// Gap between the target and the tooltip in device-independent pixels.
    ///
    /// Flutter's `_defaultVerticalOffset` is `24.0`. Spawned surfaces apply
    /// it as the margin between the anchor edge and the overlay.
    pub vertical_offset_dp: f32,
    /// Whether the tooltip is currently visible.
    pub visible: bool,
    /// Painted opacity of the surface in `0.0..=1.0`.
    ///
    /// This is the *eased* value, `fastOutSlowIn(fade_progress)`; hosts should
    /// treat it as derived and write [`Self::fade_progress`] (or use
    /// [`Self::show`]/[`Self::hide`]) instead of assigning it directly.
    pub fade: f32,
    /// Raw tooltip `AnimationController` value in `0.0..=1.0`, advancing
    /// linearly over the enter (`150 ms`) and exit (`75 ms`) durations.
    ///
    /// Flutter paints `CurvedAnimation(curve: fastOutSlowIn)` over the raw
    /// value in both directions (`widgets/raw_tooltip.dart:27-31`), so the
    /// painted opacity is `fastOutSlowIn(fade_progress)` whether the tooltip
    /// is fading in or out.
    pub fade_progress: f32,
    /// Elapsed hover time in seconds.
    pub hover_elapsed_secs: f32,
    /// Elapsed long-press time in seconds.
    pub long_press_elapsed_secs: f32,
    /// Elapsed touch-hold time in seconds, driving `showDuration` while
    /// [`Self::touch_hold`] is set.
    pub visible_elapsed_secs: f32,
    /// Remaining exit delay before the fade-out starts, in seconds.
    pub exit_pending_secs: f32,
    /// Whether the current hover was already dismissed (tap-to-dismiss or
    /// displaced by another tooltip) and must not re-show until the pointer
    /// leaves and enters again.
    pub hover_dismissed: bool,
    /// Whether the tooltip is in its post-release touch hold: the press
    /// ended while visible, so [`Self::visible_elapsed_secs`] counts toward
    /// [`Self::show_duration_secs`] instead of the hover path owning it.
    pub touch_hold: bool,
    /// Gesture that may show the tooltip through a press.
    pub trigger_mode: Md3TooltipTriggerMode,
    /// Whether the tooltip message is excluded from the accessibility tree.
    pub exclude_from_semantics: bool,
    /// Explicit plain-surface profile choice, or `None` to defer to the
    /// theme hint ([`Md3Theme::preferred_touch_profile`](crate::foundations::theme::Md3Theme::preferred_touch_profile)).
    ///
    /// `Some(true)` selects the touch profile (Flutter's mobile branch:
    /// `32 dp` minimum height, `16 dp` horizontal padding, `14 sp` font,
    /// `material/tooltip.dart:426-448`); `Some(false)` selects the desktop
    /// defaults (`24 dp` / `8 dp` / `12 sp`) even on a touch host.
    ///
    /// Resolve the effective profile with [`Self::effective_touch_profile`];
    /// the crate never sniffs the host OS itself.
    pub touch_profile: Option<bool>,
    /// Whether showing the tooltip through a tap or long press requests
    /// platform feedback (Flutter's `enableFeedback`, default `true`:
    /// `material/tooltip.dart:397,548-549`, `widgets/raw_tooltip.dart:361-374`).
    ///
    /// When `true`, the communication runtime emits
    /// [`Md3TooltipFeedbackRequested`](super::tooltip::Md3TooltipFeedbackRequested)
    /// on the hidden-to-visible tap/long-press transition and hosts map it
    /// to their platform sound/haptics (Bevy has no feedback engine).
    ///
    /// Hover shows never request feedback, matching Flutter's
    /// `Feedback.forTap`/`forLongPress` call sites
    /// (`widgets/raw_tooltip.dart:736-760`).
    pub enable_feedback: bool,
    /// Whether a press on an already-visible tooltip dismisses it
    /// (Flutter's `enableTapToDismiss`, default `true`:
    /// `material/tooltip.dart:131`, `widgets/raw_tooltip.dart:345-350,726-734`).
    pub enable_tap_to_dismiss: bool,
    /// Uniform outer margin in `dp` kept between the tooltip surface and
    /// the viewport edges when its portal flips/clamps to fit.
    ///
    /// Flutter's `Tooltip.margin` is an `EdgeInsetsGeometry` around the
    /// tooltip container (default `EdgeInsets.zero`,
    /// `material/tooltip.dart:179-194,391`); this crate collapses it to a
    /// uniform `dp` value (like [`Self::padding_dp`]'s horizontal-only
    /// override).
    ///
    /// `0.0` (the default) keeps Flutter's `positionDependentBox` viewport
    /// margin of [`TOOLTIP_VIEWPORT_MARGIN_DP`]; a positive value replaces it
    /// through [`Self::effective_flip_margin_dp`].
    pub margin_dp: f32,
    /// Minimum width constraint in `dp` for the spawned surface
    /// (Flutter's `Tooltip.constraints` minimum width,
    /// `material/tooltip.dart:165-171`); `None` leaves it unconstrained.
    pub min_width_dp: Option<f32>,
    /// Maximum width constraint in `dp` for the spawned surface
    /// (Flutter's `Tooltip.constraints` maximum width); `None` leaves it
    /// unconstrained.
    pub max_width_dp: Option<f32>,
    /// Minimum height constraint in `dp`, overriding the profile minimum
    /// height (Flutter's default `BoxConstraints(minHeight:)` is the
    /// profile height, `material/tooltip.dart:516-518`); `None` keeps the
    /// profile height.
    pub min_height_dp: Option<f32>,
    /// Maximum height constraint in `dp` for the spawned surface
    /// (Flutter's `Tooltip.constraints` maximum height); `None` leaves it
    /// unconstrained.
    pub max_height_dp: Option<f32>,
    /// Whether the surface flips to the opposite side of its anchor when
    /// the preferred side does not fit (Flutter's `positionDependentBox`).
    pub flip_to_fit: bool,
    /// Horizontal padding override in `dp` for the plain surface; `None`
    /// keeps the profile padding. The vertical padding stays at
    /// [`TOOLTIP_VERTICAL_PADDING_DP`].
    pub padding_dp: Option<f32>,
    /// Background colour override for the surface; `None` keeps the Flutter
    /// default decoration (plain) or the expressive surface token (rich).
    pub background_color_override: Option<Color>,
    /// Text colour token override for the message text; `None` keeps the
    /// default token of the variant.
    pub text_token_override: Option<SemanticToken>,
}

impl Default for Md3TooltipState {
    fn default() -> Self {
        Self {
            content: Md3TooltipContent::default(),
            actions: Vec::new(),
            hover_delay_secs: DEFAULT_TOOLTIP_HOVER_DELAY_SECS,
            long_press_delay_secs: DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS,
            show_duration_secs: DEFAULT_TOOLTIP_SHOW_DURATION_SECS,
            exit_duration_secs: DEFAULT_TOOLTIP_EXIT_DURATION_SECS,
            prefer_below: true,
            vertical_offset_dp: 24.0,
            visible: false,
            fade: 0.0,
            fade_progress: 0.0,
            hover_elapsed_secs: 0.0,
            long_press_elapsed_secs: 0.0,
            visible_elapsed_secs: 0.0,
            exit_pending_secs: 0.0,
            hover_dismissed: false,
            touch_hold: false,
            trigger_mode: Md3TooltipTriggerMode::LongPress,
            exclude_from_semantics: false,
            touch_profile: None,
            enable_feedback: true,
            enable_tap_to_dismiss: true,
            margin_dp: 0.0,
            min_width_dp: None,
            max_width_dp: None,
            min_height_dp: None,
            max_height_dp: None,
            flip_to_fit: true,
            padding_dp: None,
            background_color_override: None,
            text_token_override: None,
        }
    }
}

impl Md3TooltipState {
    /// Returns `true` for an expressive rich tooltip.
    #[must_use]
    pub const fn is_rich(&self) -> bool {
        matches!(&self.content, Md3TooltipContent::Rich { .. })
    }

    /// Returns `true` for a Flutter-parity plain-rich tooltip (multi-line
    /// text in the plain decoration).
    #[must_use]
    pub const fn is_plain_rich(&self) -> bool {
        matches!(&self.content, Md3TooltipContent::PlainRich { .. })
    }

    /// Returns the rich tooltip heading, or `None` for plain tooltips and
    /// untitled rich tooltips.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        match &self.content {
            Md3TooltipContent::Plain { .. } | Md3TooltipContent::PlainRich { .. } => None,
            Md3TooltipContent::Rich { title, .. } => title.as_deref(),
        }
    }

    /// Returns the main text for plain tooltips and the supporting text for
    /// rich tooltips.
    #[must_use]
    pub const fn supporting_text(&self) -> &str {
        match &self.content {
            Md3TooltipContent::Plain { text } | Md3TooltipContent::PlainRich { text, .. } => {
                text.as_str()
            }
            Md3TooltipContent::Rich {
                supporting_text, ..
            } => supporting_text.as_str(),
        }
    }

    /// Returns the secondary paragraph of a plain-rich tooltip, or `None`
    /// for every other variant and for a plain-rich tooltip without one.
    #[must_use]
    pub fn secondary_text(&self) -> Option<&str> {
        match &self.content {
            Md3TooltipContent::PlainRich { secondary_text, .. } => {
                secondary_text.as_deref().filter(|text| !text.is_empty())
            }
            _ => None,
        }
    }

    /// Resolves the effective touch profile for this tooltip against a
    /// host theme hint: explicit [`Self::touch_profile`] wins, then the
    /// hint, then the desktop profile (see [`resolve_touch_profile`]).
    #[must_use]
    pub const fn effective_touch_profile(&self, theme_hint: Option<bool>) -> bool {
        resolve_touch_profile(self.touch_profile, theme_hint)
    }

    /// Returns the plain surface's profile minimum height in `dp` for a
    /// resolved profile, honouring the [`Self::min_height_dp`] constraint
    /// override when set (Flutter's `BoxConstraints(minHeight:)`,
    /// `material/tooltip.dart:516-518`).
    #[must_use]
    pub const fn plain_min_height_for_touch(&self, touch_profile: bool) -> f32 {
        match self.min_height_dp {
            Some(min_height) => min_height,
            None => {
                if touch_profile {
                    TOOLTIP_TOUCH_MIN_HEIGHT_DP
                } else {
                    TOOLTIP_DESKTOP_MIN_HEIGHT_DP
                }
            }
        }
    }

    /// Returns the plain surface's horizontal padding in `dp` for a
    /// resolved profile: the [`Self::padding_dp`] override when set,
    /// otherwise the profile padding (Flutter's `_getDefaultPadding`).
    #[must_use]
    pub const fn plain_horizontal_padding_for_touch(&self, touch_profile: bool) -> f32 {
        match self.padding_dp {
            Some(padding) => padding,
            None => {
                if touch_profile {
                    TOOLTIP_TOUCH_HORIZONTAL_PADDING_DP
                } else {
                    TOOLTIP_DESKTOP_HORIZONTAL_PADDING_DP
                }
            }
        }
    }

    /// Returns the plain surface's minimum height in `dp` for the active
    /// profile (Flutter's `_getDefaultTooltipHeight`), resolving an unset
    /// [`Self::touch_profile`] as desktop; pass the theme hint through
    /// [`Self::plain_min_height_for_touch`] for the spawn-time resolution.
    #[must_use]
    pub const fn plain_min_height_dp(&self) -> f32 {
        self.plain_min_height_for_touch(resolve_touch_profile(self.touch_profile, None))
    }

    /// Returns the plain surface's horizontal padding in `dp`: the
    /// [`Self::padding_dp`] override when set, otherwise the profile
    /// padding (Flutter's `_getDefaultPadding`), resolving an unset
    /// [`Self::touch_profile`] as desktop.
    #[must_use]
    pub const fn plain_horizontal_padding_dp(&self) -> f32 {
        self.plain_horizontal_padding_for_touch(resolve_touch_profile(self.touch_profile, None))
    }

    /// Returns the viewport margin in `dp` the portal keeps when flipping
    /// or clamping the surface: a positive [`Self::margin_dp`] replaces
    /// Flutter's `positionDependentBox` default
    /// ([`TOOLTIP_VIEWPORT_MARGIN_DP`], `painting/geometry.dart:42-72`);
    /// zero or invalid values keep the default.
    #[must_use]
    pub const fn effective_flip_margin_dp(&self) -> f32 {
        positive_or(self.margin_dp, TOOLTIP_VIEWPORT_MARGIN_DP)
    }

    /// Returns the action links in declaration order.
    #[must_use]
    pub const fn actions(&self) -> &[Md3TooltipAction] {
        self.actions.as_slice()
    }

    /// Returns `true` while the tooltip is visible.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns the painted (eased) opacity in `0.0..=1.0`.
    #[must_use]
    pub const fn fade(&self) -> f32 {
        self.fade
    }

    /// Returns the painted opacity in `0.0..=1.0` (same value as
    /// [`Self::fade`], named for the opacity the sync system writes).
    #[must_use]
    pub const fn painted_opacity(&self) -> f32 {
        self.fade
    }

    /// Returns the raw controller progress in `0.0..=1.0` behind
    /// [`Self::fade`]: the painted value is `fastOutSlowIn(fade_progress)`.
    #[must_use]
    pub const fn raw_fade_progress(&self) -> f32 {
        self.fade_progress
    }

    /// Returns `true` when the surface should still be rendered.
    ///
    /// The node stays mounted while the exit fade runs, so the tooltip fades
    /// out instead of disappearing on the first hidden frame.
    #[must_use]
    pub const fn is_painted(&self) -> bool {
        self.visible || self.fade > 0.0
    }

    /// Advances the enter/exit fade towards the current visibility target.
    ///
    /// The raw controller value ([`Self::fade_progress`]) moves linearly over
    /// [`TOOLTIP_ENTER_FADE_SECS`] on entry and [`TOOLTIP_EXIT_FADE_SECS`] on
    /// exit (Flutter's `150 ms`/`75 ms` `_kDefaultAnimationStyle`), and the
    /// painted opacity is `fastOutSlowIn(raw)` in both directions.
    ///
    /// That is the same `CurvedAnimation` Flutter applies while the controller
    /// reverses, so a mid-fade reversal stays continuous.
    ///
    /// A pending `exitDuration` delay holds the current opacity before the
    /// fade-out starts, mirroring Flutter's `_mouseExitTimer`. Reduced Motion
    /// jumps straight to the end state, matching Flutter's
    /// `AccessibilityFeatures.disableAnimations` handling.
    pub fn advance_fade(&mut self, delta_secs: f32, reduced_motion: bool) {
        let mut remaining = delta_secs;
        if self.exit_pending_secs > 0.0 && !self.visible {
            if reduced_motion {
                self.exit_pending_secs = 0.0;
            } else if delta_secs.is_finite() && delta_secs > 0.0 {
                let consumed = self.exit_pending_secs.min(delta_secs);
                self.exit_pending_secs -= consumed;
                remaining -= consumed;
            }
            if self.exit_pending_secs > 0.0 {
                return;
            }
        }
        let target = if self.visible { 1.0 } else { 0.0 };
        if reduced_motion {
            self.fade_progress = target;
            self.fade = target;
            return;
        }
        if !remaining.is_finite() || remaining <= 0.0 {
            return;
        }
        let raw = fraction_or(self.fade_progress, 0.0);
        let duration = if target > raw {
            TOOLTIP_ENTER_FADE_SECS
        } else {
            TOOLTIP_EXIT_FADE_SECS
        };
        if duration <= 0.0 {
            self.fade_progress = target;
        } else {
            let step = remaining / duration;
            self.fade_progress = if target > raw {
                (raw + step).min(target)
            } else {
                (raw - step).max(target)
            };
        }
        self.fade = fast_out_slow_in(self.fade_progress);
    }

    /// Resets the hover timer without hiding a visible tooltip.
    ///
    /// A fresh hover also takes ownership back from a touch hold: the
    /// hovering pointer keeps the tooltip alive until it leaves, like
    /// Flutter's `_activeHoveringPointerDevices` keeping a tap-shown
    /// tooltip past its `touchDelay` (`raw_tooltip.dart:746`).
    pub const fn begin_hover(&mut self) {
        self.hover_elapsed_secs = 0.0;
        self.hover_dismissed = false;
        self.exit_pending_secs = 0.0;
        self.touch_hold = false;
        // Flutter cancels a pending dismissal and forwards immediately while
        // the controller is still active (exit delay or reverse fade running);
        // only a fully dismissed tooltip waits out `hoverDelay` again.
        // Re-entering the painted surface (e.g. moving from the trigger onto
        // a rich tooltip's action links) therefore resumes the shown tooltip
        // instead of restarting the hover delay while the exit fade finishes.
        if self.fade > 0.0 {
            self.visible = true;
        }
    }

    /// Ends the hover gesture and starts the `exitDuration` delay.
    ///
    /// The logical visibility ends immediately, but the painted surface keeps
    /// its opacity until [`Self::advance_fade`] drains
    /// [`Self::exit_pending_secs`], then fades out. Flutter's `_mouseExitTimer`
    /// behaves the same way.
    pub const fn end_hover(&mut self) {
        self.hover_elapsed_secs = 0.0;
        self.hover_dismissed = false;
        self.touch_hold = false;
        if self.visible || self.fade > 0.0 {
            self.exit_pending_secs = self.exit_duration_secs;
        }
        self.visible = false;
    }

    /// Advances the hover timer and returns the new visibility.
    ///
    /// The tooltip becomes visible once the accumulated hover time reaches
    /// [`Self::hover_delay_secs`]. A zero delay shows it immediately.
    ///
    /// Once visible it stays visible for as long as the pointer hovers:
    /// Flutter's mouse path schedules no auto-hide (`_handleMouseEnter` in
    /// `widgets/raw_tooltip.dart:778-800` only schedules the show; the hide
    /// comes from `_handleMouseExit`).
    ///
    /// [`Self::show_duration_secs`] is the *touch* delay and never dismisses
    /// a hovered tooltip. A hover that was dismissed by tap-to-dismiss or
    /// displaced by another tooltip stays hidden until the pointer leaves and
    /// enters again.
    #[must_use]
    pub const fn advance_hover(&mut self, delta_secs: f32) -> bool {
        let positive = delta_secs.is_finite() && delta_secs > 0.0;
        if !self.visible && !self.hover_dismissed && positive {
            self.hover_elapsed_secs += delta_secs;
        }
        if !self.visible
            && !self.hover_dismissed
            && self.hover_elapsed_secs >= self.hover_delay_secs
        {
            self.visible = true;
            self.visible_elapsed_secs = 0.0;
            self.touch_hold = false;
        }
        self.visible
    }

    /// Resets the long-press timer for a new press.
    ///
    /// Beginning a press on an already-visible (hover-shown) tooltip
    /// dismisses it, mirroring `RawTooltip`'s tap-to-dismiss path.
    ///
    /// For a hovering (mouse) pointer the long-press recognizer only accepts
    /// non-hovering devices, so a primary pointer-down is not a trigger
    /// gesture and `_handleTapToDismiss` runs instead
    /// (`widgets/raw_tooltip.dart:672-746`, gated on `enableTapToDismiss`,
    /// default `true`, `material/tooltip.dart:155` in `material_ui`).
    ///
    /// The dismissal latches `hover_dismissed` so the same held press does
    /// not re-show the tooltip through the long-press timer; a press that
    /// starts while hidden (the touch long-press path) is unaffected.
    pub const fn begin_long_press(&mut self) {
        // A state seeded with the delay already elapsed (a surface spawned
        // mid-press by a lazy host) keeps its elapsed time; every other
        // press edge starts from the zero `end_long_press` left behind.
        if self.long_press_elapsed_secs < self.long_press_delay_secs {
            self.long_press_elapsed_secs = 0.0;
        }
        // Flutter's `_handleTapToDismiss` returns at once when
        // `enableTapToDismiss` is false (`widgets/raw_tooltip.dart:728-734`).
        if self.enable_tap_to_dismiss && (self.visible || self.fade > 0.0) {
            self.end_hover();
            // Tap-to-dismiss reverses at once (`_handleTapToDismiss`
            // schedules with no delay, `widgets/raw_tooltip.dart:726-734`);
            // the exit delay belongs to the mouse-exit path only.
            self.exit_pending_secs = 0.0;
            self.hover_dismissed = true;
        }
    }

    /// Ends the long-press gesture.
    ///
    /// A tooltip shown by the press does not hide on release: it enters the
    /// touch hold and stays visible for [`Self::show_duration_secs`]
    /// (Flutter's `touchDelay`, `_handlePressUp` in
    /// `widgets/raw_tooltip.dart:762-767` schedules the dismiss with that
    /// delay instead of reversing at once), then hides through
    /// [`Self::advance_touch_hold`].
    ///
    /// A non-positive `show_duration_secs` hides immediately, and a press
    /// that never showed the tooltip simply resets the long-press timer.
    pub const fn end_long_press(&mut self) {
        self.long_press_elapsed_secs = 0.0;
        if !self.visible {
            self.touch_hold = false;
            return;
        }
        if self.show_duration_secs.is_finite() && self.show_duration_secs > 0.0 {
            self.touch_hold = true;
            self.visible_elapsed_secs = 0.0;
        } else {
            // Flutter `_handlePressUp` schedules the dismiss with
            // `touchDelay` directly (`raw_tooltip.dart:762-767`): a zero
            // touch delay reverses at once. The `exitDuration`
            // (`dismissDelay`) applies only to mouse exit
            // (`_handleMouseExit`), never to the touch path.
            self.touch_hold = false;
            self.exit_pending_secs = 0.0;
            self.visible = false;
        }
    }

    /// Advances the post-release touch hold and returns the new visibility.
    ///
    /// While [`Self::touch_hold`] is set, elapsed time counts toward
    /// [`Self::show_duration_secs`]; reaching it hides the tooltip and the
    /// exit fade starts immediately through [`Self::advance_fade`]:
    /// Flutter's `_handlePressUp` schedules the reverse after `touchDelay`
    /// with no further `dismissDelay` (that delay is mouse-exit only, see
    /// [`Self::end_hover`]). Outside a touch hold this is a no-op returning
    /// the current visibility, so the drive system may call it every frame.
    #[must_use]
    pub const fn advance_touch_hold(&mut self, delta_secs: f32) -> bool {
        if !self.touch_hold {
            return self.visible;
        }
        if !self.visible {
            self.touch_hold = false;
            return false;
        }
        if delta_secs.is_finite() && delta_secs > 0.0 {
            self.visible_elapsed_secs += delta_secs;
        }
        if self.visible_elapsed_secs >= self.show_duration_secs {
            self.touch_hold = false;
            self.visible = false;
            self.visible_elapsed_secs = 0.0;
            // No exit delay on the touch path (see the doc above): the
            // reverse fade starts on this frame.
            self.exit_pending_secs = 0.0;
        }
        self.visible
    }

    /// Advances the long-press timer and returns the new visibility.
    ///
    /// This is the touch equivalent of [`Self::advance_hover`] and uses
    /// [`Self::long_press_delay_secs`].
    #[must_use]
    pub const fn advance_long_press(&mut self, delta_secs: f32) -> bool {
        // A hover dismissal latched by the press-down that began this press
        // (tap-to-dismiss, see [`Self::begin_long_press`]) must not be
        // undone by the long-press timer of the same held press.
        if self.hover_dismissed {
            return self.visible;
        }
        if !self.visible && delta_secs.is_finite() && delta_secs > 0.0 {
            self.long_press_elapsed_secs += delta_secs;
        }
        if !self.visible && self.long_press_elapsed_secs >= self.long_press_delay_secs {
            self.visible = true;
        }
        self.visible
    }

    /// Makes the tooltip visible immediately, skipping the enter fade.
    pub const fn show(&mut self) {
        self.visible = true;
        self.fade = 1.0;
        self.fade_progress = 1.0;
        self.visible_elapsed_secs = 0.0;
        self.exit_pending_secs = 0.0;
        self.hover_dismissed = false;
        self.touch_hold = false;
    }

    /// Hides the tooltip immediately and resets both timers.
    ///
    /// The fading path uses [`Self::end_hover`] /
    /// [`Self::end_long_press`]; this method is the hard hide for programmatic
    /// teardown.
    pub const fn hide(&mut self) {
        self.visible = false;
        self.fade = 0.0;
        self.fade_progress = 0.0;
        self.hover_elapsed_secs = 0.0;
        self.long_press_elapsed_secs = 0.0;
        self.visible_elapsed_secs = 0.0;
        self.exit_pending_secs = 0.0;
        self.hover_dismissed = false;
        self.touch_hold = false;
    }

    /// Resolves the plain tooltip's painted surface colour.
    ///
    /// This is Flutter's default plain-`Tooltip` decoration, not a scheme
    /// role: `Colors.grey[700]` at `0.9` alpha in light brightness and
    /// `Colors.white` at `0.9` alpha in dark brightness
    /// (`material/tooltip.dart:496-512`, `package:material_ui` 1.12.0
    /// `lib/src/tooltip.dart:562-578`; Flutter quantises `withOpacity(0.9)`
    /// to ARGB alpha `0xE6`).
    ///
    /// The M3 `inverseSurface` token is deliberately *not* used here:
    /// Flutter's framework and `material_ui` tooltips never adopted it, and
    /// painting the opaque token rendered the bubble far darker and fully
    /// opaque next to Flutter's translucent grey.
    ///
    /// The rich M3 Expressive surface uses [`SemanticToken::SurfaceContainer`]
    /// directly and is unaffected.
    #[must_use]
    pub const fn surface_color(scheme: &Md3ColorScheme) -> Color {
        if scheme.is_dark {
            Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xE6)
        } else {
            Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)
        }
    }

    /// Resolves the plain tooltip bubble colour actually painted.
    ///
    /// Alias of [`Self::surface_color`] named for the paint path (the plain
    /// spawn and the action-bubble repaint in `sync_tooltip_nodes_system`):
    /// Flutter's grey-700/white decoration at `0.9` alpha per brightness.
    #[must_use]
    pub const fn plain_background_color(scheme: &Md3ColorScheme) -> Color {
        Self::surface_color(scheme)
    }

    /// Resolves the plain tooltip message colour.
    ///
    /// Flutter's default plain text style is `bodyMedium` recoloured
    /// `Colors.white` in light brightness and `Colors.black` in dark
    /// (`material/tooltip.dart` › `TooltipState.build`), not a scheme
    /// role: painting the `inverseOnSurface` token instead measured
    /// (253,247,255) against Flutter's (255,255,255) in the parity test.
    /// An explicit text token override (see
    /// [`Self::text_token_override`]) replaces this default at spawn.
    #[must_use]
    pub const fn text_color(scheme: &Md3ColorScheme) -> Color {
        if scheme.is_dark {
            Color::BLACK
        } else {
            Color::WHITE
        }
    }

    /// Resolves the supporting text role.
    #[must_use]
    pub const fn supporting_text_color(scheme: &Md3ColorScheme) -> Color {
        scheme.on_surface_variant
    }

    /// Resolves the action link role.
    #[must_use]
    pub const fn action_color(scheme: &Md3ColorScheme) -> Color {
        scheme.primary
    }

    /// Returns the tooltip surface token.
    #[must_use]
    pub const fn surface_token() -> SemanticToken {
        SemanticToken::SurfaceContainer
    }

    /// Returns the tooltip text token.
    #[must_use]
    pub const fn text_token() -> SemanticToken {
        SemanticToken::OnSurface
    }

    /// Returns the supporting text token.
    #[must_use]
    pub const fn supporting_text_token() -> SemanticToken {
        SemanticToken::OnSurfaceVariant
    }

    /// Returns the action link token.
    #[must_use]
    pub const fn action_token() -> SemanticToken {
        SemanticToken::Primary
    }
}
