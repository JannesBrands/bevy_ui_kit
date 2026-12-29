//! Feedback surfaces: snackbars and tooltips.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query};
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::{Hovered, PickingInteraction};
use bevy::prelude::{EntityEvent, Text, TextColor, Visibility};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, GlobalZIndex, JustifyContent, Node,
    PositionType, UiRect, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::display::BaseBackgroundColor;
use bevy_ui_foundation::input::{
    AnchorAlign, AnchorSide, OverlayAnchorPlacement, OverlayFlipToFit, OverlayPortal,
};
use bevy_ui_foundation::numeric::{non_negative_or, positive_or};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::layout::Md3ZLayer;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3TooltipThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};

use crate::core::events::{Activate, DismissReason, Md3Dismissed};

use super::tooltip_state::{
    DEFAULT_TOOLTIP_EXIT_DURATION_SECS, DEFAULT_TOOLTIP_HOVER_DELAY_SECS,
    DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS, DEFAULT_TOOLTIP_SHOW_DURATION_SECS, Md3TooltipAction,
    Md3TooltipContent, Md3TooltipState, TOOLTIP_DESKTOP_FONT_SIZE_SP, TOOLTIP_TOUCH_FONT_SIZE_SP,
    TOOLTIP_VERTICAL_PADDING_DP,
};

/// Computes the foundation portal placement of a tooltip surface.
///
/// The surface is a child of its trigger and an [`OverlayPortal`] anchored
/// to it, centred on the anchor. Flutter's `positionDependentBox`
/// (`painting/geometry.dart:42-72`) measures `verticalOffset` from the
/// trigger's *centre* (the target is `childSize.center` in
/// `raw_tooltip.dart`), so the communication sync re-anchors this placement
/// every frame with the centre-based offset from
/// [`tooltip_portal_main_axis_offset`](super::tooltip_portal_main_axis_offset);
/// the placement computed here (offset from the anchor edge) only covers
/// the frames before the anchor's laid-out size is known.
///
/// The portal positioning system writes the absolute `left`/`top`; with
/// [`OverlayFlipToFit`] the side flips when the preferred side does not fit
/// inside the viewport (Flutter's `positionDependentBox`).
fn tooltip_anchor_placement(prefer_below: bool, vertical_offset_dp: f32) -> OverlayAnchorPlacement {
    let offset = positive_or(vertical_offset_dp, 0.0);
    let (side, main_axis_offset) = if prefer_below {
        (AnchorSide::Below, offset)
    } else {
        (AnchorSide::Above, -offset)
    };
    OverlayAnchorPlacement::new()
        .side(side)
        .align(AnchorAlign::Center)
        .offset(bevy::math::Vec2::new(0.0, main_axis_offset))
}

/// Marks a tooltip surface whose [`Visibility`] and [`UiOpacity`] follow the
/// owning [`Md3TooltipState`].
///
/// Gallery previews that build their own static surface deliberately do not
/// carry this marker, so they stay visible without a live hover gesture.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3TooltipSurface;

/// Input gesture that may show a tooltip.
///
/// Flutter's `TooltipTriggerMode` selects between a long press, a tap, and a
/// manual trigger. The crate always supports hover for a pointing device, and
/// this mode governs the press path.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TooltipTriggerMode {
    /// A press held for the long-press delay shows the tooltip.
    #[default]
    LongPress,
    /// A press shows the tooltip immediately, like Flutter's tap mode.
    Tap,
    /// Presses never show the tooltip; only an explicit
    /// [`Md3TooltipState::show`] call does.
    ///
    /// Hover still shows it: Flutter's `triggerMode` "does not affect mouse
    /// devices" and manual mode "will not prevent the tooltip from showing
    /// when the mouse cursor hovers over it"
    /// (`widgets/raw_tooltip.dart:352-358,700-702`).
    Manual,
}

/// Emitted when a tooltip transitions from hidden to visible.
///
/// This is the Bevy equivalent of Flutter's `Tooltip.onTriggered` callback: the
/// event is triggered on the tooltip entity exactly once per appearance.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TooltipTriggered {
    /// The tooltip that became visible.
    pub entity: Entity,
}

/// Requests platform feedback for a tooltip shown by a tap or long press.
///
/// This is the Bevy equivalent of Flutter's `Feedback.forTap` /
/// `Feedback.forLongPress` calls, which run when a tap/long-press gesture
/// creates the tooltip and `enableFeedback` is true
/// (`widgets/raw_tooltip.dart:736-760`).
///
/// Bevy has no haptic/sound engine, so the event is a no-op hook by default:
/// hosts observe it and map it to their platform feedback. Hover shows never
/// emit it, matching Flutter.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TooltipFeedbackRequested {
    /// The tooltip that was shown by the press gesture.
    pub entity: Entity,
}

/// Subtree-wide tooltip visibility switch (Flutter's `TooltipVisibility`).
///
/// `false` visually disables every tooltip: they do not show on hover,
/// tap, or long press, and a tooltip that is already visible is dismissed
/// (the communication drive system soft-hides it so the exit fade plays).
///
/// Semantics are unaffected, exactly like Flutter's inherited widget
/// (`material/tooltip_visibility.dart:21-48`: "This only visually disables
/// tooltips but continues to provide any semantic information").
///
/// The resource defaults to `true` and is registered by
/// `Md3CommunicationPlugin`; hosts steer it through
/// `world.resource_mut::<Md3TooltipVisibility>()`.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TooltipVisibility(pub bool);

impl Default for Md3TooltipVisibility {
    /// Tooltips are visible unless a host opts out (Flutter's
    /// `TooltipVisibility.of` fallback, `tooltip_visibility.dart:44-48`).
    fn default() -> Self {
        Self(true)
    }
}

impl Md3TooltipVisibility {
    /// Creates the visibility switch from its wrapped value.
    #[must_use]
    pub const fn new(visible: bool) -> Self {
        Self(visible)
    }
}

/// Builder for a [`Md3TooltipState`].
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder mirrors the independent Flutter-parity flags of Md3TooltipState"
)]
pub struct Md3Tooltip {
    content: Md3TooltipContent,
    actions: Vec<Md3TooltipAction>,
    hover_delay_secs: f32,
    long_press_delay_secs: f32,
    show_duration_secs: f32,
    exit_duration_secs: f32,
    prefer_below: bool,
    vertical_offset_dp: f32,
    trigger_mode: Md3TooltipTriggerMode,
    exclude_from_semantics: bool,
    touch_profile: Option<bool>,
    enable_feedback: bool,
    enable_tap_to_dismiss: bool,
    margin_dp: f32,
    min_width_dp: Option<f32>,
    max_width_dp: Option<f32>,
    min_height_dp: Option<f32>,
    max_height_dp: Option<f32>,
    flip_to_fit: bool,
    padding_dp: Option<f32>,
    background_color_override: Option<Color>,
    text_token_override: Option<SemanticToken>,
    theme_data: Option<Md3TooltipThemeData>,
}

impl Md3Tooltip {
    /// Creates a plain tooltip.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            content: Md3TooltipContent::Plain { text: text.into() },
            actions: Vec::new(),
            hover_delay_secs: DEFAULT_TOOLTIP_HOVER_DELAY_SECS,
            long_press_delay_secs: DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS,
            show_duration_secs: DEFAULT_TOOLTIP_SHOW_DURATION_SECS,
            exit_duration_secs: DEFAULT_TOOLTIP_EXIT_DURATION_SECS,
            prefer_below: true,
            vertical_offset_dp: 24.0,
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
            theme_data: None,
        }
    }

    /// Creates a Flutter-parity plain-rich tooltip: multi-line text painted
    /// in the plain decoration, like Flutter's `richMessage`
    /// (`material/tooltip.dart:486-528` renders even a rich message with the
    /// plain grey-700/white decoration at `0.9` alpha and radius `4`).
    ///
    /// Add a secondary paragraph with [`Self::plain_rich_secondary`]; the
    /// M3-Expressive [`Self::rich`] surface is unchanged.
    #[must_use]
    pub fn plain_rich(text: impl Into<String>) -> Self {
        Self {
            content: Md3TooltipContent::PlainRich {
                text: text.into(),
                secondary_text: None,
            },
            actions: Vec::new(),
            hover_delay_secs: DEFAULT_TOOLTIP_HOVER_DELAY_SECS,
            long_press_delay_secs: DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS,
            show_duration_secs: DEFAULT_TOOLTIP_SHOW_DURATION_SECS,
            exit_duration_secs: DEFAULT_TOOLTIP_EXIT_DURATION_SECS,
            prefer_below: true,
            vertical_offset_dp: 24.0,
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
            theme_data: None,
        }
    }

    /// Creates a rich tooltip with a heading and supporting text.
    #[must_use]
    pub fn rich(title: impl Into<String>, supporting_text: impl Into<String>) -> Self {
        Self::rich_impl(Some(title.into()), supporting_text.into())
    }

    /// Creates a rich tooltip without a heading.
    #[must_use]
    pub fn rich_without_title(supporting_text: impl Into<String>) -> Self {
        Self::rich_impl(None, supporting_text.into())
    }

    /// Creates a rich tooltip from an optional heading and supporting text.
    #[must_use]
    const fn rich_impl(title: Option<String>, supporting_text: String) -> Self {
        Self {
            content: Md3TooltipContent::Rich {
                title,
                supporting_text,
            },
            actions: Vec::new(),
            hover_delay_secs: DEFAULT_TOOLTIP_HOVER_DELAY_SECS,
            long_press_delay_secs: DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS,
            show_duration_secs: DEFAULT_TOOLTIP_SHOW_DURATION_SECS,
            exit_duration_secs: DEFAULT_TOOLTIP_EXIT_DURATION_SECS,
            prefer_below: true,
            vertical_offset_dp: 24.0,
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
            theme_data: None,
        }
    }

    /// Sets or replaces the heading, upgrading a plain tooltip to rich.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        let title = Some(title.into());
        let supporting_text = match self.content {
            Md3TooltipContent::Plain { text } | Md3TooltipContent::PlainRich { text, .. } => text,
            Md3TooltipContent::Rich {
                supporting_text, ..
            } => supporting_text,
        };
        self.content = Md3TooltipContent::Rich {
            title,
            supporting_text,
        };
        self
    }

    /// Appends an action link.
    ///
    /// Rich tooltip surfaces paint at most two actions (Flutter's rich
    /// tooltip layout); further actions stay in the state but are not
    /// spawned.
    #[must_use]
    pub fn add_action(mut self, label: impl Into<String>) -> Self {
        self.actions.push(Md3TooltipAction::new(label));
        self
    }

    /// Sets the hover delay in seconds.
    #[must_use]
    pub const fn with_hover_delay(mut self, seconds: f32) -> Self {
        self.hover_delay_secs = non_negative_or(seconds, 0.0);
        self
    }

    /// Sets the long-press delay in seconds.
    #[must_use]
    pub const fn with_long_press_delay(mut self, seconds: f32) -> Self {
        self.long_press_delay_secs = non_negative_or(seconds, 0.0);
        self
    }

    /// Sets how long a touch tooltip stays visible after the press ends,
    /// in seconds (Flutter's `showDuration` / `touchDelay`).
    #[must_use]
    pub const fn with_show_duration(mut self, seconds: f32) -> Self {
        self.show_duration_secs = non_negative_or(seconds, 0.0);
        self
    }

    /// Sets the exit delay before the tooltip is removed in seconds.
    #[must_use]
    pub const fn with_exit_duration(mut self, seconds: f32) -> Self {
        self.exit_duration_secs = non_negative_or(seconds, 0.0);
        self
    }

    /// Sets whether the tooltip prefers to paint below its target.
    #[must_use]
    pub const fn prefer_below(mut self, prefer_below: bool) -> Self {
        self.prefer_below = prefer_below;
        self
    }

    /// Sets the gap between the target and the tooltip in `dp`.
    #[must_use]
    pub const fn with_vertical_offset(mut self, offset_dp: f32) -> Self {
        self.vertical_offset_dp = non_negative_or(offset_dp, 0.0);
        self
    }

    /// Selects the gesture that may show the tooltip through a press.
    ///
    /// Hover stays available for every mode, including
    /// [`Md3TooltipTriggerMode::Manual`]: Flutter's `triggerMode` governs
    /// only the touch recognizers and "does not affect mouse devices"
    /// (`widgets/raw_tooltip.dart:352-358`).
    #[must_use]
    pub const fn with_trigger_mode(mut self, mode: Md3TooltipTriggerMode) -> Self {
        self.trigger_mode = mode;
        self
    }

    /// Excludes the tooltip message from the accessibility tree.
    ///
    /// This is Flutter's `excludeFromSemantics`: the tooltip is still painted
    /// for sighted users, but it is not announced as a separate node.
    #[must_use]
    pub const fn exclude_from_semantics(mut self, exclude: bool) -> Self {
        self.exclude_from_semantics = exclude;
        self
    }

    /// Adds (or replaces) the secondary paragraph of a plain-rich tooltip.
    ///
    /// A plain tooltip is upgraded to plain-rich keeping its text as the
    /// primary paragraph; an expressive rich tooltip is downgraded to the
    /// plain decoration keeping its supporting text as the primary
    /// paragraph (title and actions are dropped — use [`Self::rich`] when
    /// they matter).
    ///
    /// The secondary text renders on the following line(s) in the same plain
    /// text style with wrapping.
    #[must_use]
    pub fn plain_rich_secondary(mut self, secondary_text: impl Into<String>) -> Self {
        let secondary_text = Some(secondary_text.into());
        self.content = match self.content {
            Md3TooltipContent::Plain { text } | Md3TooltipContent::PlainRich { text, .. } => {
                Md3TooltipContent::PlainRich {
                    text,
                    secondary_text,
                }
            }
            Md3TooltipContent::Rich {
                supporting_text, ..
            } => Md3TooltipContent::PlainRich {
                text: supporting_text,
                secondary_text,
            },
        };
        self
    }

    /// Selects the touch profile for the plain surface explicitly.
    ///
    /// Touch (`true`) paints Flutter's mobile defaults — minimum height
    /// `32 dp`, horizontal padding `16 dp`, font `14 sp`
    /// (`material/tooltip.dart` › `_getDefaultTooltipHeight` /
    /// `_getDefaultPadding` / `_getDefaultFontSize`, Android/iOS branch);
    /// desktop (`false`) paints `24 dp` / `8 dp` / `12 sp`.
    ///
    /// An explicit choice always wins over the theme hint
    /// ([`Md3Theme::preferred_touch_profile`](crate::foundations::theme::Md3Theme::preferred_touch_profile)
    /// when set); without a hint, the theme's effective target platform
    /// decides, mirroring Flutter's `ThemeData.platform` switch — mobile
    /// platforms paint the touch profile, desktop platforms the desktop
    /// one. The expressive rich surface keeps its own sizes either way.
    #[must_use]
    pub const fn touch_profile(mut self, touch: bool) -> Self {
        self.touch_profile = Some(touch);
        self
    }

    /// Sets the explicit profile choice as an `Option`, including `None`
    /// to defer to the theme hint (see [`Self::touch_profile`]).
    #[must_use]
    pub const fn with_touch_profile(mut self, touch_profile: Option<bool>) -> Self {
        self.touch_profile = touch_profile;
        self
    }

    /// Sets whether a tap/long-press show requests platform feedback
    /// (Flutter's `enableFeedback`, default `true`): the runtime then
    /// emits [`Md3TooltipFeedbackRequested`] on the press-triggered show
    /// transition (`widgets/raw_tooltip.dart:736-760`).
    #[must_use]
    pub const fn enable_feedback(mut self, enable_feedback: bool) -> Self {
        self.enable_feedback = enable_feedback;
        self
    }

    /// Sets whether a press on an already-visible tooltip dismisses it
    /// (Flutter's `enableTapToDismiss`, default `true`,
    /// `material/tooltip.dart:131`).
    #[must_use]
    pub const fn enable_tap_to_dismiss(mut self, enable_tap_to_dismiss: bool) -> Self {
        self.enable_tap_to_dismiss = enable_tap_to_dismiss;
        self
    }

    /// Sets the uniform viewport margin in `dp` (Flutter's `Tooltip.margin`
    /// collapsed to one value; `0.0`, the default, keeps the
    /// `positionDependentBox` margin of `10 dp`). A non-finite or negative
    /// value becomes `0.0`.
    #[must_use]
    pub const fn margin_dp(mut self, margin_dp: f32) -> Self {
        self.margin_dp = non_negative_or(margin_dp, 0.0);
        self
    }

    /// Alias of [`Self::margin_dp`], following Flutter's `Tooltip.margin`
    /// property name.
    #[must_use]
    pub const fn margin(self, margin_dp: f32) -> Self {
        self.margin_dp(margin_dp)
    }

    /// Sets the minimum width constraint in `dp` (Flutter's
    /// `Tooltip.constraints` minimum width). A non-finite or negative
    /// value becomes `0.0`.
    #[must_use]
    pub const fn min_width_dp(mut self, min_width_dp: f32) -> Self {
        self.min_width_dp = Some(non_negative_or(min_width_dp, 0.0));
        self
    }

    /// Sets the maximum width constraint in `dp` (Flutter's
    /// `Tooltip.constraints` maximum width). A non-finite or negative
    /// value becomes `0.0`.
    #[must_use]
    pub const fn max_width_dp(mut self, max_width_dp: f32) -> Self {
        self.max_width_dp = Some(non_negative_or(max_width_dp, 0.0));
        self
    }

    /// Sets the minimum height constraint in `dp`, overriding the profile
    /// minimum height (Flutter's default `BoxConstraints(minHeight:)`,
    /// `material/tooltip.dart:516-518`). A non-finite or negative value
    /// becomes `0.0`.
    #[must_use]
    pub const fn min_height_dp(mut self, min_height_dp: f32) -> Self {
        self.min_height_dp = Some(non_negative_or(min_height_dp, 0.0));
        self
    }

    /// Sets the maximum height constraint in `dp` (Flutter's
    /// `Tooltip.constraints` maximum height). A non-finite or negative
    /// value becomes `0.0`.
    #[must_use]
    pub const fn max_height_dp(mut self, max_height_dp: f32) -> Self {
        self.max_height_dp = Some(non_negative_or(max_height_dp, 0.0));
        self
    }

    /// Sets whether the surface flips to the opposite side of its anchor
    /// when the preferred side does not fit inside the viewport (keeping
    /// `10 dp` from the edges), like Flutter's
    /// `positionDependentBox` with its default `10 dp` margin.
    #[must_use]
    pub const fn flip_to_fit(mut self, flip: bool) -> Self {
        self.flip_to_fit = flip;
        self
    }

    /// Overrides the horizontal padding of the plain surface in `dp`
    /// (Flutter's `Tooltip.padding` horizontal component); the vertical
    /// padding stays at the profile's `4 dp`. A non-finite value becomes
    /// `0.0`.
    #[must_use]
    pub const fn padding_dp(mut self, padding_dp: f32) -> Self {
        self.padding_dp = Some(non_negative_or(padding_dp, 0.0));
        self
    }

    /// Overrides the painted background colour of the surface (Flutter's
    /// `Tooltip.decoration` colour component); on the plain surface the
    /// override also becomes the opacity-propagation base, so the fade
    /// keeps the authored hue instead of the grey-700/white default.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color_override = Some(color);
        self
    }

    /// Sets the component-theme overrides (`TooltipThemeData`,
    /// WP-24-5) resolved under the widget colour/padding parameters
    /// and over `Md3Theme::tooltip_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3TooltipThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Alias of [`Self::background_color`], following the `with_*` naming
    /// of the other Md3 builders.
    #[must_use]
    pub const fn with_background_color(self, color: Color) -> Self {
        self.background_color(color)
    }

    /// Overrides the message text colour token (Flutter's
    /// `Tooltip.textStyle` colour component, tokenised). Applies to the
    /// plain message and, on the expressive rich surface, to its title and
    /// supporting text; rich action links keep the primary role.
    #[must_use]
    pub const fn text_token(mut self, token: SemanticToken) -> Self {
        self.text_token_override = Some(token);
        self
    }

    /// Builds the tooltip state component.
    #[must_use]
    pub fn build(self) -> Md3TooltipState {
        Md3TooltipState {
            content: self.content,
            actions: self.actions,
            hover_delay_secs: self.hover_delay_secs,
            long_press_delay_secs: self.long_press_delay_secs,
            show_duration_secs: self.show_duration_secs,
            exit_duration_secs: self.exit_duration_secs,
            prefer_below: self.prefer_below,
            vertical_offset_dp: self.vertical_offset_dp,
            visible: false,
            fade: 0.0,
            fade_progress: 0.0,
            hover_elapsed_secs: 0.0,
            long_press_elapsed_secs: 0.0,
            visible_elapsed_secs: 0.0,
            exit_pending_secs: 0.0,
            hover_dismissed: false,
            touch_hold: false,
            trigger_mode: self.trigger_mode,
            exclude_from_semantics: self.exclude_from_semantics,
            touch_profile: self.touch_profile,
            enable_feedback: self.enable_feedback,
            enable_tap_to_dismiss: self.enable_tap_to_dismiss,
            margin_dp: self.margin_dp,
            min_width_dp: self.min_width_dp,
            max_width_dp: self.max_width_dp,
            min_height_dp: self.min_height_dp,
            max_height_dp: self.max_height_dp,
            flip_to_fit: self.flip_to_fit,
            padding_dp: self.padding_dp,
            background_color_override: self.background_color_override,
            text_token_override: self.text_token_override,
        }
    }

    /// Spawns the tooltip as a child of `parent`.
    ///
    /// A plain tooltip is a compact label painted with Flutter's default
    /// decoration colour ([`Md3TooltipState::plain_background_color`]: grey
    /// 700 at `0.9` alpha in light mode, white at `0.9` alpha in dark mode),
    /// deliberately without a `ThemeBackgroundColor` binding so theme sync
    /// cannot repaint it opaque.
    ///
    /// `sync_tooltip_nodes_system` repaints the exact colour when the
    /// brightness changes.
    ///
    /// A rich tooltip uses [`SemanticToken::SurfaceContainer`] at elevation
    /// level 2 and stacks an optional title, the supporting text, and at
    /// most two actions in [`SemanticToken::Primary`].
    ///
    /// The surface is an [`OverlayPortal`] child of `parent`, anchored to
    /// it (centred, below it by default or above it when
    /// [`Self::prefer_below`] is false) at the
    /// [`Md3TooltipState::vertical_offset_dp`] from the trigger's centre,
    /// like Flutter's `positionDependentBox`.
    ///
    /// The foundation portal system writes its absolute `left`/`top`,
    /// flipping to the opposite side and clamping with the effective viewport
    /// margin (`10 dp`, or [`Self::margin_dp`] when set) when the preferred
    /// side does not fit ([`OverlayFlipToFit`], unless
    /// [`Self::flip_to_fit`] is false).
    ///
    /// It never participates in the parent's flow layout, and the first
    /// positioning frame is masked by the surface starting hidden until its
    /// enter fade runs.
    ///
    /// Like Flutter's `Tooltip`, an empty message spawns no overlay: `parent`
    /// is returned unchanged and nothing is added to the world.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        // WP-24-5: effective theme = builder clone filled from
        // `Md3Theme.tooltip_theme`; widget overrides still win.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.tooltip_theme.as_ref());
        let mut state = self.build();
        let has_content = match &state.content {
            Md3TooltipContent::Plain { text } => !text.is_empty(),
            Md3TooltipContent::PlainRich {
                text,
                secondary_text,
            } => {
                !text.is_empty()
                    || secondary_text
                        .as_deref()
                        .is_some_and(|text| !text.is_empty())
            }
            Md3TooltipContent::Rich {
                title,
                supporting_text,
            } => {
                title.as_deref().is_some_and(|title| !title.is_empty())
                    || !supporting_text.is_empty()
                    || !state.actions.is_empty()
            }
        };
        if !has_content {
            return parent;
        }
        let scheme = theme.color_scheme();
        if state.background_color_override.is_none()
            && let Some(token) = theme_data.background_color
        {
            state.background_color_override = Some(scheme.color(token));
        }
        if state.text_token_override.is_none() {
            state.text_token_override = theme_data.text_color;
        }
        if state.padding_dp.is_none() {
            state.padding_dp = theme_data.padding_dp;
        }
        let portal = OverlayPortal {
            anchor: Some(parent),
            anchor_placement: Some(tooltip_anchor_placement(
                state.prefer_below,
                state.vertical_offset_dp,
            )),
            dismiss_on_scrim: false,
            dismiss_on_escape: false,
            open: true,
            maintain_state: false,
        };
        let flip_marker = state
            .flip_to_fit
            .then(|| OverlayFlipToFit::new(state.effective_flip_margin_dp()));
        // Profile resolution happens once at spawn (theme snapshot
        // contract): explicit builder choice wins, then the theme hint,
        // then the effective target platform — Flutter derives the profile
        // from `ThemeData.platform` (`material/tooltip.dart` ›
        // `_getDefaultTooltipHeight` platform switch).
        let resolved_touch = state.effective_touch_profile(
            theme
                .preferred_touch_profile
                .or_else(|| Some(theme.effective_target_platform().uses_touch_profile())),
        );
        let constraint_min_width = state.min_width_dp.map_or(Val::Auto, Val::Px);
        let constraint_max_width = state.max_width_dp.map_or(Val::Auto, Val::Px);
        let constraint_min_height = state.min_height_dp.map_or(Val::Auto, Val::Px);
        let constraint_max_height = state.max_height_dp.map_or(Val::Auto, Val::Px);
        // The surface is an absolutely positioned child of its trigger, so a
        // local z-index would only order it among the trigger's children. The
        // global tooltip layer lifts it above later page siblings (controls,
        // captions, scroll content).
        let tooltip_z_index = GlobalZIndex(Md3ZLayer::Tooltip.z_index());
        let is_rich = state.is_rich();
        let exclude_from_semantics = state.exclude_from_semantics;
        let title = state.title().map(str::to_owned);
        let supporting_text = state.supporting_text().to_owned();
        let plain_message = state.secondary_text().map_or_else(
            || supporting_text.clone(),
            |secondary| format!("{supporting_text}\n{secondary}"),
        );
        let actions = state.actions.clone();
        let title_style = TypeScaleToken::TitleSmall.style();
        let body_style = TypeScaleToken::BodyMedium.style();
        let action_style = TypeScaleToken::LabelLarge.style();
        // Plain profile: desktop paints BodySmall at 12 sp; the touch
        // profile paints BodyMedium at 14 sp (Flutter's mobile font size),
        // and the typography binding follows so theme sync keeps it.
        let plain_typography = if resolved_touch {
            TypeScaleToken::BodyMedium
        } else {
            TypeScaleToken::BodySmall
        };
        let plain_font_size_sp = if resolved_touch {
            TOOLTIP_TOUCH_FONT_SIZE_SP
        } else {
            TOOLTIP_DESKTOP_FONT_SIZE_SP
        };
        // Plain message colour: Flutter's default is bodyMedium in
        // white (light) / black (dark), not a scheme role; a token
        // override replaces it and keeps the theme binding.
        let plain_text_color = state.text_token_override.map_or_else(
            || Md3TooltipState::text_color(&scheme),
            |token| scheme.color(token),
        );
        let rich_text_token = state
            .text_token_override
            .unwrap_or(SemanticToken::OnSurfaceVariant);

        if is_rich {
            let mut a11y = Md3A11yMeta::new(Md3A11yRole::Tooltip);
            if let Some(title) = &title {
                a11y = a11y.with_label(title.clone());
            } else {
                a11y = a11y.with_label(supporting_text.clone());
            }

            let background_override = state.background_color_override;
            let mut entity = commands.spawn((
                state,
                Md3TooltipSurface,
                ChildOf(parent),
                portal,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    left: Val::Px(0.0),
                    min_width: constraint_min_width,
                    max_width: constraint_max_width,
                    min_height: constraint_min_height,
                    max_height: constraint_max_height,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Start,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..Node::default()
                },
                BackgroundColor(
                    background_override
                        .unwrap_or_else(|| scheme.color(SemanticToken::SurfaceContainer)),
                ),
                ThemeElevation::new(ElevationLevel::Level2),
                tooltip_z_index,
                // The drive system reads the surface's own picking state
                // first (falling back to its trigger parent), so carry the
                // component from spawn instead of relying on picking to
                // insert it.
                PickingInteraction::default(),
                // Descendant-inclusive hover: action buttons are pickable
                // children and block the surface's own hit, so the surface
                // still needs to know when one of them is hovered.
                Hovered(false),
                Visibility::Hidden,
                UiOpacity(0.0),
                Pickable {
                    should_block_lower: true,
                    is_hoverable: true,
                },
            ));
            // A background override owns the paint (seeded as the opacity
            // base, like the plain surface); without one the surface token
            // binding repaints on theme changes.
            match background_override {
                Some(override_color) => {
                    entity.insert(BaseBackgroundColor(override_color));
                }
                None => {
                    entity.insert(ThemeBackgroundColor::new(SemanticToken::SurfaceContainer));
                }
            }
            if let Some(marker) = flip_marker {
                entity.insert(marker);
            }
            if !exclude_from_semantics {
                entity.insert(a11y);
            }
            let entity = entity.id();

            if let Some(title) = title {
                commands.spawn((
                    Text::new(title),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(title_style.size_sp)),
                        ..TextFont::default()
                    },
                    TextColor(scheme.color(rich_text_token)),
                    ThemeTextColor::new(rich_text_token),
                    ThemeTypography::new(TypeScaleToken::TitleSmall),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ));
            }

            commands.spawn((
                Text::new(supporting_text),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(body_style.size_sp)),
                    ..TextFont::default()
                },
                TextColor(scheme.color(rich_text_token)),
                ThemeTextColor::new(rich_text_token),
                ThemeTypography::new(TypeScaleToken::BodyMedium),
                Pickable::IGNORE,
                ChildOf(entity),
            ));

            for action in actions.iter().take(2) {
                // Flutter's `Tooltip` ignores pointer input for a plain message
                // but not for a rich one (`ignorePointer ?? message != null`);
                // the rich surface therefore exposes its action links as real
                // buttons. Activating one emits `Activate` and closes the
                // tooltip with `DismissReason::Action`.
                let button = commands
                    .spawn((
                        UiWidgetButton,
                        PickingInteraction::default(),
                        TabIndex(0),
                        Md3FocusRing::new(),
                        Md3A11yMeta::new(Md3A11yRole::Button).with_label(action.label.clone()),
                        ChildOf(entity),
                        Node {
                            min_height: Val::Px(40.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(Val::Px(8.0)),
                            ..Node::default()
                        },
                    ))
                    .id();
                commands.entity(button).observe(on_tooltip_action_activate);
                commands.spawn((
                    Text::new(action.label.clone()),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(action_style.size_sp)),
                        ..TextFont::default()
                    },
                    TextColor(scheme.color(SemanticToken::Primary)),
                    ThemeTextColor::new(SemanticToken::Primary),
                    ThemeTypography::new(TypeScaleToken::LabelLarge),
                    Pickable::IGNORE,
                    ChildOf(button),
                ));
            }

            entity
        } else {
            let plain_min_height = state.plain_min_height_for_touch(resolved_touch);
            let plain_h_padding = state.plain_horizontal_padding_for_touch(resolved_touch);
            let plain_paint = state
                .background_color_override
                .unwrap_or_else(|| Md3TooltipState::plain_background_color(&scheme));
            let plain_text_token_override = state.text_token_override;
            let mut entity = commands.spawn((
                state,
                Md3TooltipSurface,
                ChildOf(parent),
                portal,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    left: Val::Px(0.0),
                    min_width: constraint_min_width,
                    max_width: constraint_max_width,
                    min_height: Val::Px(plain_min_height),
                    max_height: constraint_max_height,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(
                        Val::Px(plain_h_padding),
                        Val::Px(TOOLTIP_VERTICAL_PADDING_DP),
                    ),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..Node::default()
                },
                // Flutter's default plain decoration (grey 700 / white at
                // 0.9 alpha per brightness), painted directly: a
                // ThemeBackgroundColor binding would be reset to the opaque
                // token by theme sync every frame. The communication sync
                // repaints this exact colour on brightness changes. A
                // background override replaces the default paint here and in
                // the seeded base below.
                BackgroundColor(plain_paint),
                // Seeded authored base: opacity propagation captures the
                // base from BackgroundColor when absent, and the tooltip
                // sync's deferred insert can land after that capture has
                // already multiplied the fill by the zero enter fade.
                BaseBackgroundColor(plain_paint),
                tooltip_z_index,
                PickingInteraction::default(),
                Visibility::Hidden,
                UiOpacity(0.0),
                Pickable::IGNORE,
            ));
            if let Some(marker) = flip_marker {
                entity.insert(marker);
            }
            if !exclude_from_semantics {
                entity.insert(
                    Md3A11yMeta::new(Md3A11yRole::Tooltip).with_label(plain_message.clone()),
                );
            }
            let entity = entity.id();

            let mut text_entity = commands.spawn((
                Text::new(plain_message),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(plain_font_size_sp)),
                    ..TextFont::default()
                },
                TextColor(plain_text_color),
                ThemeTypography::new(plain_typography),
                Pickable::IGNORE,
                ChildOf(entity),
            ));
            if let Some(token) = plain_text_token_override {
                text_entity.insert(ThemeTextColor::new(token));
            }

            entity
        }
    }
}

/// Closes a rich tooltip when one of its action links is activated.
///
/// Flutter's rich tooltip keeps pointer events (`ignorePointer ?? message !=
/// null` is `false` for a rich message), so the action link is a real button.
/// Activating it emits the stock [`Activate`] event, hides the tooltip state,
/// and reports [`DismissReason::Action`].
fn on_tooltip_action_activate(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    mut tooltips: Query<&mut Md3TooltipState>,
    mut commands: Commands,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    let tooltip = parent.parent();
    let Ok(mut state) = tooltips.get_mut(tooltip) else {
        return;
    };
    state.hide();
    commands.trigger(Md3Dismissed {
        entity: tooltip,
        reason: DismissReason::Action,
    });
}

/// Emits [`Md3TooltipTriggered`] once per tooltip appearance.
///
/// The set of tooltips already reported is kept in a [`Local`], so the event
/// fires on the hidden-to-visible transition rather than every visible frame.
/// It is the Bevy equivalent of Flutter's `Tooltip.onTriggered` callback.
pub fn emit_tooltip_triggered_system(
    tooltips: Query<(Entity, &Md3TooltipState)>,
    mut reported: Local<Vec<Entity>>,
    mut visible: Local<Vec<Entity>>,
    mut commands: Commands,
) {
    visible.clear();
    for (entity, tooltip) in &tooltips {
        if !tooltip.is_visible() {
            continue;
        }
        visible.push(entity);
        if !reported.contains(&entity) {
            commands.trigger(Md3TooltipTriggered { entity });
        }
    }
    std::mem::swap(&mut *reported, &mut *visible);
}

/// Dismisses every currently visible tooltip, mirroring Flutter's
/// `RawTooltip.dismissAllToolTips()` (`widgets/raw_tooltip.dart:484-491`).
///
/// Each dismissed tooltip runs the soft-hide path
/// ([`Md3TooltipState::end_hover`], so the exit fade still plays) and is
/// latched with `hover_dismissed`, so a tooltip whose pointer is still
/// hovering does not re-show until the pointer leaves and enters again.
///
/// That is the same latch the drive system applies when one tooltip displaces
/// another; already-hidden tooltips are left untouched apart from the latch.
///
/// Like [`dismiss`](super::super::super::containment::surfaces::dismiss)
/// / `open_dialog`, this is a commands-side helper (no query parameter, no
/// return count): queue it from any system or observer and the dismissal
/// lands when the commands apply.
pub fn dismiss_all_tooltips(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        let mut tooltips = world.query::<&mut Md3TooltipState>();
        for mut tooltip in tooltips.iter_mut(world) {
            tooltip.end_hover();
            tooltip.hover_dismissed = true;
        }
    });
}

/// Clamps a snackbar duration to a finite, non-negative value.
pub(super) const fn sanitize_duration(seconds: f32) -> Option<f32> {
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    Some(seconds)
}
