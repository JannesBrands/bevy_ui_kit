//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, JustifyContent, Node, PositionType, UiRect, Val,
};

use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::component_themes_more::Md3BadgeThemeData;
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_foundation::numeric::positive_or;

use super::constants::{
    BADGE_OFFSET_Y_COMPENSATION_DP, DEFAULT_BADGE_MAX_COUNT, LARGE_BADGE_OFFSET_DP,
    LARGE_BADGE_SIZE_DP, MAX_BADGE_LABEL_CHARS, SMALL_BADGE_DIAMETER_DP,
};

/// Directional corner a badge anchors to, mirroring Flutter's
/// `AlignmentDirectional` badge alignment (`badge.dart:132-154,225`).
///
/// Only the four corners are offered (the full nine-position Flutter
/// alignment geometry is not reproduced). [`Self::TopEnd`] is Flutter's
/// default.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3BadgeAlignment {
    /// Top corner on the reading-direction end side (Flutter default).
    #[default]
    TopEnd,
    /// Top corner on the reading-direction start side.
    TopStart,
    /// Bottom corner on the reading-direction end side.
    BottomEnd,
    /// Bottom corner on the reading-direction start side.
    BottomStart,
}

impl Md3BadgeAlignment {
    /// Every alignment in stable order.
    pub const ALL: [Self; 4] = [
        Self::TopEnd,
        Self::TopStart,
        Self::BottomEnd,
        Self::BottomStart,
    ];

    /// Returns `true` for the end-side corners.
    #[must_use]
    pub const fn is_end(self) -> bool {
        matches!(self, Self::TopEnd | Self::BottomEnd)
    }

    /// Returns `true` for the bottom corners.
    #[must_use]
    pub const fn is_bottom(self) -> bool {
        matches!(self, Self::BottomEnd | Self::BottomStart)
    }

    /// Resolves this directional alignment into a physical corner under
    /// `direction`: the end side is the right edge in LTR and the left edge
    /// in RTL.
    #[must_use]
    pub const fn resolve(self, direction: LayoutDirection) -> Md3BadgePhysicalCorner {
        let end_right = !direction.is_rtl();
        match (self.is_end(), self.is_bottom()) {
            (true, false) => {
                if end_right {
                    Md3BadgePhysicalCorner::TopRight
                } else {
                    Md3BadgePhysicalCorner::TopLeft
                }
            }
            (false, false) => {
                if end_right {
                    Md3BadgePhysicalCorner::TopLeft
                } else {
                    Md3BadgePhysicalCorner::TopRight
                }
            }
            (true, true) => {
                if end_right {
                    Md3BadgePhysicalCorner::BottomRight
                } else {
                    Md3BadgePhysicalCorner::BottomLeft
                }
            }
            (false, true) => {
                if end_right {
                    Md3BadgePhysicalCorner::BottomLeft
                } else {
                    Md3BadgePhysicalCorner::BottomRight
                }
            }
        }
    }
}

/// Physical corner of a resolved [`Md3BadgeAlignment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3BadgePhysicalCorner {
    /// Upper-left corner.
    TopLeft,
    /// Upper-right corner.
    TopRight,
    /// Lower-left corner.
    BottomLeft,
    /// Lower-right corner.
    BottomRight,
}

impl Md3BadgePhysicalCorner {
    /// Every physical corner in stable order.
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    /// Returns `true` for the right-edge corners.
    #[must_use]
    pub const fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }

    /// Returns `true` for the bottom corners.
    #[must_use]
    pub const fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight)
    }
}

/// Visual size of a [`Md3BadgeState`].
#[derive(Component, Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3BadgeState {
    /// Small dot without text, used for unread or presence signalling.
    #[default]
    Small,
    /// Large pill with a label shown verbatim.
    ///
    /// Only the count path truncates (see [`truncate_badge_label`]); a large
    /// label is an arbitrary Flutter widget and is never cut down here.
    Large(String),
}

impl Md3BadgeState {
    /// Creates a large badge with `label` shown verbatim.
    #[must_use]
    pub fn large(label: impl Into<String>) -> Self {
        Self::Large(label.into())
    }

    /// Returns `true` for the textless dot variant.
    #[must_use]
    pub const fn is_dot(&self) -> bool {
        matches!(self, Self::Small)
    }

    /// Returns the visible label, or `None` for a dot badge.
    #[must_use]
    pub const fn label(&self) -> Option<&str> {
        match self {
            Self::Small => None,
            Self::Large(label) => Some(label.as_str()),
        }
    }

    /// Returns the number of Unicode scalar values in the visible label.
    #[must_use]
    pub fn char_count(&self) -> usize {
        self.label().map_or(0, |label| label.chars().count())
    }

    /// Returns the badge diameter (dot) or minimum edge length (large) in `dp`.
    #[must_use]
    pub const fn diameter_dp(&self) -> f32 {
        match self {
            Self::Small => SMALL_BADGE_DIAMETER_DP,
            Self::Large(_) => LARGE_BADGE_SIZE_DP,
        }
    }

    /// Resolves the badge fill role, which is always the error role.
    #[must_use]
    pub const fn badge_color(scheme: &Md3ColorScheme) -> Color {
        scheme.error
    }

    /// Resolves the badge label role.
    #[must_use]
    pub const fn text_color(scheme: &Md3ColorScheme) -> Color {
        scheme.on_error
    }

    /// Returns the badge fill token.
    #[must_use]
    pub const fn badge_token() -> SemanticToken {
        SemanticToken::Error
    }

    /// Returns the badge label token.
    #[must_use]
    pub const fn text_token() -> SemanticToken {
        SemanticToken::OnError
    }
}

/// Builder for a [`Md3BadgeState`].
#[derive(Debug, Clone)]
pub struct Md3Badge {
    label: Option<String>,
    count: Option<u32>,
    max_count: u32,
    visible: bool,
    small_size_dp: f32,
    large_size_dp: f32,
    offset_dp: Vec2,
    alignment: Md3BadgeAlignment,
    padding_dp: Option<f32>,
    background_color: Option<Color>,
    text_color: Option<Color>,
    text_token: Option<SemanticToken>,
    theme_data: Option<Md3BadgeThemeData>,
}

impl Default for Md3Badge {
    fn default() -> Self {
        Self::small()
    }
}

impl Md3Badge {
    /// Creates a small dot badge.
    #[must_use]
    pub const fn small() -> Self {
        Self {
            label: None,
            count: None,
            max_count: DEFAULT_BADGE_MAX_COUNT,
            visible: true,
            small_size_dp: SMALL_BADGE_DIAMETER_DP,
            large_size_dp: LARGE_BADGE_SIZE_DP,
            offset_dp: Vec2::new(LARGE_BADGE_OFFSET_DP, -LARGE_BADGE_OFFSET_DP),
            alignment: Md3BadgeAlignment::TopEnd,
            padding_dp: None,
            background_color: None,
            text_color: None,
            text_token: None,
            theme_data: None,
        }
    }

    /// Creates a large badge with `label` shown verbatim.
    ///
    /// Unlike [`Self::count`], `large` never truncates: Flutter's label is
    /// an arbitrary widget painted as-is (`badge.dart:159-162`).
    #[must_use]
    pub fn large(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            ..Self::small()
        }
    }

    /// Creates a large badge for a numeric count.
    ///
    /// Counts above [`DEFAULT_BADGE_MAX_COUNT`] render as `999+`; smaller
    /// counts render as their decimal representation. Use
    /// [`Self::max_count`] to change the cap.
    #[must_use]
    pub const fn count(count: u32) -> Self {
        Self {
            label: None,
            count: Some(count),
            max_count: DEFAULT_BADGE_MAX_COUNT,
            visible: true,
            small_size_dp: SMALL_BADGE_DIAMETER_DP,
            large_size_dp: LARGE_BADGE_SIZE_DP,
            offset_dp: Vec2::new(LARGE_BADGE_OFFSET_DP, -LARGE_BADGE_OFFSET_DP),
            alignment: Md3BadgeAlignment::TopEnd,
            padding_dp: None,
            background_color: None,
            text_color: None,
            text_token: None,
            theme_data: None,
        }
    }

    /// Caps the displayed count at `max_count`, rendering `{max_count}+`
    /// above it.
    ///
    /// A `max_count` of `0` is raised to `1`, so an overflowing count always
    /// renders at least `1+`. Flutter's `Badge.count` asserts a positive
    /// `maxCount`; here the invalid value is repaired instead.
    #[must_use]
    pub const fn max_count(mut self, max_count: u32) -> Self {
        self.max_count = if max_count < 1 { 1 } else { max_count };
        self
    }

    /// Shows or hides the badge, like Flutter's `isLabelVisible`.
    ///
    /// A hidden badge spawns nothing and returns `parent` unchanged.
    #[must_use]
    pub const fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Sets the dot diameter in device-independent pixels.
    #[must_use]
    pub const fn with_small_size(mut self, diameter_dp: f32) -> Self {
        self.small_size_dp = positive_or(diameter_dp, SMALL_BADGE_DIAMETER_DP);
        self
    }

    /// Sets the large badge height and minimum edge length in `dp`.
    #[must_use]
    pub const fn with_large_size(mut self, size_dp: f32) -> Self {
        self.large_size_dp = positive_or(size_dp, LARGE_BADGE_SIZE_DP);
        self
    }

    /// Sets the large badge offset from the top-end corner in `dp`.
    ///
    /// Flutter defaults this to `(4, -4)`, which together with the badge height
    /// adjustment centres the pill on the child's corner.
    #[must_use]
    pub fn with_offset(mut self, offset_dp: Vec2) -> Self {
        if offset_dp.is_finite() {
            self.offset_dp = offset_dp;
        }
        self
    }

    /// Sets the corner the badge anchors to, like Flutter's `alignment`.
    ///
    /// Defaults to [`Md3BadgeAlignment::TopEnd`]; start/end resolve against
    /// the theme direction at spawn time.
    #[must_use]
    pub const fn alignment(mut self, alignment: Md3BadgeAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Alias of [`Self::alignment`].
    #[must_use]
    pub const fn with_alignment(self, alignment: Md3BadgeAlignment) -> Self {
        self.alignment(alignment)
    }

    /// Overrides the horizontal label padding in device-independent pixels.
    ///
    /// Mirrors Flutter's `Badge.padding` (default symmetric 4 dp). A
    /// negative or non-finite value keeps the default.
    #[must_use]
    pub const fn padding_dp(mut self, padding_dp: f32) -> Self {
        self.padding_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            Some(padding_dp)
        } else {
            None
        };
        self
    }

    /// Alias of [`Self::padding_dp`].
    #[must_use]
    pub const fn with_padding_dp(self, padding_dp: f32) -> Self {
        self.padding_dp(padding_dp)
    }

    /// Alias of [`Self::padding_dp`].
    #[must_use]
    pub const fn with_padding(self, padding_dp: f32) -> Self {
        self.padding_dp(padding_dp)
    }

    /// Selects the semantic token painting the label text.
    ///
    /// Without an override the label binds [`SemanticToken::OnError`]; an
    /// explicit [`Self::with_text_color`] colour wins over the token.
    #[must_use]
    pub const fn text_token(mut self, token: SemanticToken) -> Self {
        self.text_token = Some(token);
        self
    }

    /// Alias of [`Self::text_token`].
    #[must_use]
    pub const fn with_text_token(self, token: SemanticToken) -> Self {
        self.text_token(token)
    }

    /// Overrides the badge fill colour, like Flutter's `backgroundColor`.
    ///
    /// Without an override the badge paints [`SemanticToken::Error`]. An
    /// explicit colour detaches the node from the theme binding so the override
    /// is not overwritten each frame.
    #[must_use]
    pub const fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the badge label colour, like Flutter's `textColor`.
    ///
    /// Without an override the label paints [`SemanticToken::OnError`].
    #[must_use]
    pub const fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets the component-theme overrides (`BadgeThemeData`,
    /// WP-24-5) resolved under the explicit colour/token parameters
    /// and over `Md3Theme::badge_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3BadgeThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Builds the badge state component.
    ///
    /// A stored count is formatted against the current [`Self::max_count`];
    /// labels created with [`Self::large`] are used verbatim.
    #[must_use]
    pub fn build(self) -> Md3BadgeState {
        let label = match (self.label, self.count) {
            (Some(label), _) => Some(label),
            (None, Some(count)) => Some(truncate_badge_label(&badge_count_label_with_max(
                count,
                self.max_count,
            ))),
            (None, None) => None,
        };
        label.map_or(Md3BadgeState::Small, Md3BadgeState::Large)
    }

    /// Spawns the badge as an overlay on `parent`.
    ///
    /// A small badge is a [`SemanticToken::Error`] dot anchored at the
    /// configured corner ([`Md3BadgeAlignment::TopEnd`] by default). Its
    /// default diameter is `6 dp`.
    ///
    /// A large badge has a minimum edge length (default `16 dp`,
    /// `min_width`/`min_height`, so scaled text grows the pill past both),
    /// grows with its verbatim label, and paints the label in
    /// [`SemanticToken::OnError`] unless overridden.
    ///
    /// The placement mirrors Flutter's stacked `AlignmentDirectional` badge
    /// with its `(4, -4)` offset; the offset only applies to labelled badges
    /// (`badge.dart:243`). The badge root carries no accessibility role of
    /// its own — like Flutter, the label text node speaks for itself.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        if !self.visible {
            return parent;
        }
        let small = self.small_size_dp;
        let large = self.large_size_dp;
        let offset = self.offset_dp;
        let alignment = self.alignment;
        // WP-24-5: builder theme filled from `Md3Theme.badge_theme`,
        // under the explicit colour/token parameters.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.badge_theme.as_ref());
        let padding_dp = self.padding_dp.or(theme_data.padding_dp).unwrap_or(4.0);
        let background_override = self.background_color;
        let text_override = self.text_color;
        let text_token = self
            .text_token
            .or(theme_data.text_color)
            .unwrap_or(SemanticToken::OnError);
        let background_token = theme_data.background_color.unwrap_or(SemanticToken::Error);
        let state = self.build();
        let scheme = theme.color_scheme();
        let background = background_override.unwrap_or_else(|| scheme.color(background_token));
        let text_color = text_override.unwrap_or_else(|| scheme.color(text_token));
        let label = state.label().map(str::to_owned);
        let is_large = matches!(state, Md3BadgeState::Large(_));

        let (left, right, top, bottom, margin_left, margin_right) =
            badge_anchor(is_large, small, large, offset, alignment, theme.direction);

        let node = match &state {
            Md3BadgeState::Small => Node {
                position_type: PositionType::Absolute,
                left,
                right,
                top,
                bottom,
                margin: UiRect::new(margin_left, margin_right, Val::Px(0.0), Val::Px(0.0)),
                width: Val::Px(small),
                height: Val::Px(small),
                border_radius: BorderRadius::all(Val::Px(small / 2.0)),
                ..Node::default()
            },
            Md3BadgeState::Large(_) => Node {
                position_type: PositionType::Absolute,
                left,
                right,
                top,
                bottom,
                margin: UiRect::new(margin_left, margin_right, Val::Px(0.0), Val::Px(0.0)),
                min_width: Val::Px(large),
                // `min_height`, not a tight height: the stadium grows with
                // intrinsically taller (scaled) text
                // (`badge.dart:443-445`). The fixed pill radius stays
                // `large / 2` as a documented simplification.
                min_height: Val::Px(large),
                padding: UiRect::horizontal(Val::Px(padding_dp)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(large / 2.0)),
                ..Node::default()
            },
        };

        let entity = commands
            .spawn((
                state,
                ChildOf(parent),
                node,
                BackgroundColor(background),
                Pickable::IGNORE,
            ))
            .id();

        if background_override.is_none() {
            commands
                .entity(entity)
                .insert(ThemeBackgroundColor::new(background_token));
        }

        if let Some(label) = label {
            let style = TypeScaleToken::LabelSmall.style();
            let text = commands
                .spawn((
                    Text::new(label),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(style.size_sp)),
                        ..TextFont::default()
                    },
                    TextColor(text_color),
                    ThemeTypography::new(TypeScaleToken::LabelSmall),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            if text_override.is_none() {
                commands
                    .entity(text)
                    .insert(ThemeTextColor::new(text_token));
            }
        }

        entity
    }
}

/// Resolves the absolute anchor of a badge as `(left, right, top, bottom,
/// margin_left, margin_right)`.
///
/// Horizontal placement: the default `TopEnd` corner keeps the
/// percent-plus-negative-margin anchoring exactly; the other corners
/// resolve directionally to a physical corner first.
///
/// Vertical placement: `_RenderBadge` adds `(0, 8)` to the offset and
/// subtracts half the label height, so a `16 dp` badge at `(4, -4)` paints
/// at `top: -4` on a top corner; bottom corners mirror that against the
/// parent's bottom edge.
///
/// The offset is directional in Flutter (the RTL default mirrors x) and
/// only applies to labelled badges.
fn badge_anchor(
    is_large: bool,
    small: f32,
    large: f32,
    offset: Vec2,
    alignment: Md3BadgeAlignment,
    direction: LayoutDirection,
) -> (Val, Val, Val, Val, Val, Val) {
    let corner = alignment.resolve(direction);
    let offset_x = if is_large {
        if direction.is_rtl() {
            -offset.x
        } else {
            offset.x
        }
    } else {
        0.0
    };
    let width_offset = if is_large { large } else { small };
    let (left, right, margin_left, margin_right) = if alignment == Md3BadgeAlignment::TopEnd {
        let horizontal_margin = if is_large { large - offset.x } else { small };
        match direction {
            LayoutDirection::Ltr => (
                Val::Percent(100.0),
                Val::Auto,
                Val::Px(-horizontal_margin),
                Val::Px(0.0),
            ),
            LayoutDirection::Rtl => (
                Val::Auto,
                Val::Percent(100.0),
                Val::Px(0.0),
                Val::Px(-horizontal_margin),
            ),
        }
    } else if corner.is_right() {
        (
            Val::Percent(100.0),
            Val::Auto,
            Val::Px(-(width_offset - offset_x)),
            Val::Px(0.0),
        )
    } else {
        (Val::Px(offset_x), Val::Auto, Val::Px(0.0), Val::Px(0.0))
    };

    let (top, bottom) = if corner.is_bottom() {
        let bottom = if is_large {
            Val::Px(-large.mul_add(0.5, offset.y + BADGE_OFFSET_Y_COMPENSATION_DP))
        } else {
            Val::Px(-small)
        };
        (Val::Auto, bottom)
    } else if is_large {
        (
            Val::Px(large.mul_add(-0.5, offset.y + BADGE_OFFSET_Y_COMPENSATION_DP)),
            Val::Auto,
        )
    } else {
        (Val::Px(0.0), Val::Auto)
    };

    (left, right, top, bottom, margin_left, margin_right)
}

/// Truncates a badge label to [`MAX_BADGE_LABEL_CHARS`] characters.
///
/// Labels that exceed the limit lose their last characters and gain a trailing
/// `+`, so `"ABCDEF"` becomes `"ABC+"`. The result therefore never exceeds four
/// Unicode scalar values.
#[must_use]
pub fn truncate_badge_label(label: &str) -> String {
    let mut chars = label.chars();
    let mut truncated: String = chars.by_ref().take(MAX_BADGE_LABEL_CHARS).collect();
    if chars.next().is_some() {
        truncated.pop();
        truncated.push('+');
    }
    truncated
}

/// Formats a numeric badge count, capping the visible value at `999+`.
#[must_use]
pub fn badge_count_label(count: u32) -> String {
    badge_count_label_with_max(count, DEFAULT_BADGE_MAX_COUNT)
}

/// Formats a numeric badge count, capping the visible value at `{max}+`.
///
/// `max_count` of `0` is treated as `1`. The result is the decimal count while
/// it fits the cap, otherwise the cap followed by `+`, mirroring Flutter's
/// `Badge.count`.
#[must_use]
pub fn badge_count_label_with_max(count: u32, max_count: u32) -> String {
    let maximum = max_count.max(1);
    if count > maximum {
        format!("{maximum}+")
    } else {
        count.to_string()
    }
}
