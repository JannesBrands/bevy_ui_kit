//! Text-field decoration model (md-inputs WP-4: T1–T6, T12).
//!
//! Flutter separates `filled` from the border type
//! (`input_decorator.dart:2127-2134,2252-2278`): a field can be filled
//! with an underline, outlined and unfilled, or have no border at all.
//!
//! The legacy [`Md3TextFieldVariant`](super::markers::Md3TextFieldVariant)
//! enum conflates the two axes, so the state keeps `variant` as the
//! compatibility source and gains independent overrides resolved by
//! `effective_filled()` / `effective_border()` on the state.

use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, Local, Query};
use bevy::ui::{BorderColor, BorderRadius, JustifyContent, Node, UiRect, Val};
use bevy_ui_foundation::date::Locale;

use crate::core::a11y::Md3LiveRegion;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};

use super::labels::md3_remaining_character_count;
use super::markers::{
    Md3TextFieldCounterText, Md3TextFieldFooterRow, Md3TextFieldHoverLayer, Md3TextFieldLabelText,
    Md3TextFieldNotchSegment, Md3TextFieldPlaceholderText, Md3TextFieldShellStyle,
    Md3TextFieldSupportingText,
};
use super::motion::label_is_floating;
use super::outlined_sync::px_of;
use super::text_state::Md3TextFieldState;

/// Border type of a text field, independent of `filled` (WP-4/T1;
/// canonical home is the foundation layer since WP-27-1, where the
/// input-decoration theme names it).
pub use crate::foundations::input_decoration_theme::Md3InputBorder;

/// When the floating label is drawn above the value (WP-4/T3;
/// canonical home is the foundation layer since WP-27-1).
pub use crate::foundations::input_decoration_theme::Md3FloatingLabelBehavior;

/// How the character counter behaves at the limit (WP-4/T4, WP-5/T10).
///
/// Mirrors Flutter's `maxLengthEnforcement` modes
/// (`services/text_formatter.dart:55-68`): [`Self::Limit`] is
/// `enforced` (the crate default, also the Android/Windows platform
/// default), [`Self::EnforcementNone`] is `none` (user edits may exceed
/// the limit; the counter turns error-coloured).
///
/// [`Self::TruncateAfterCompositionEnds`] is the iOS/web/desktop
/// default (a composition may exceed the limit and is truncated when
/// it commits).
///
/// `None` on the Flutter side (`maxLengthEnforcement`
/// unset) resolves through
/// `LengthLimitingTextInputFormatter.getDefaultMaxLengthEnforcement`
/// (`text_field.dart:1156-1158`); this crate has no platform source on
/// the state, so the default stays `Limit` (= enforced) and hosts on
/// truncate-after-composition platforms opt in explicitly.
///
/// The enforcement applies to user edits (typing, paste, `IME`
/// commits, native-buffer pulls) resolved through
/// `Md3TextFieldState::effective_max_chars`;
/// programmatic `set_value` writes stay truncating in every mode
/// (the documented WP-5/T10 simplification).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CounterMode {
    /// Shows `count/max` when a limit is set and rejects edits past
    /// it (crate default; Flutter `enforced`).
    #[default]
    Limit,
    /// Shows the bare count even without a limit (count-only;
    /// Flutter `maxLength == TextField.noMaxLength`).
    CountOnly,
    /// Shows `count/max`; user edits may exceed the limit and the
    /// counter turns error-coloured past it (Flutter `none`,
    /// host-side enforcement).
    EnforcementNone,
    /// A composition may exceed the limit while it is composing and
    /// is truncated when it commits (Flutter
    /// `truncateAfterCompositionEnds`).
    TruncateAfterCompositionEnds,
}

/// Container border colour for the shell plan: notch shells keep
/// full border widths but leave the top transparent, since the corner
/// pieces paint the top edge around the label gap.
pub(super) fn notch_color(
    color: BorderColor,
    style: Option<&Md3TextFieldShellStyle>,
) -> BorderColor {
    if style.is_some_and(|style| style.has_notch) {
        BorderColor {
            top: bevy::color::Color::NONE,
            ..color
        }
    } else {
        color
    }
}

/// A theme colour binding component wrapping one [`SemanticToken`].
pub(super) trait TokenBinding: Component {
    /// The bound token.
    fn token(&self) -> SemanticToken;
    /// The bound token, mutably.
    fn token_mut(&mut self) -> &mut SemanticToken;
    /// A binding for `token`.
    fn new_token(token: SemanticToken) -> Self;
}

impl TokenBinding for ThemeBorderColor {
    fn token(&self) -> SemanticToken {
        self.0
    }

    fn token_mut(&mut self) -> &mut SemanticToken {
        &mut self.0
    }

    fn new_token(token: SemanticToken) -> Self {
        Self::new(token)
    }
}

impl TokenBinding for ThemeBackgroundColor {
    fn token(&self) -> SemanticToken {
        self.0
    }

    fn token_mut(&mut self) -> &mut SemanticToken {
        &mut self.0
    }

    fn new_token(token: SemanticToken) -> Self {
        Self::new(token)
    }
}

/// Syncs one theme colour binding to its desired token: updates the
/// wrapped token, inserts the binding, or removes it, matching the
/// shell plan of the text-field visual sync.
pub(super) fn sync_token_binding<T: TokenBinding>(
    commands: &mut Commands,
    entity: Entity,
    desired: Option<SemanticToken>,
    binding: Option<Mut<'_, T>>,
) {
    match (desired, binding) {
        (Some(token), Some(mut binding)) => {
            if binding.token() != token {
                *binding.token_mut() = token;
            }
        }
        (Some(token), None) => {
            commands.entity(entity).insert(T::new_token(token));
        }
        (None, Some(_binding)) => {
            commands.entity(entity).remove::<T>();
        }
        (None, None) => {}
    }
}

/// Resolves the `(token, width)` border side for a field state.
///
/// The single internal resolver for state borders (WP-4/T1): enabled
/// resting `onSurfaceVariant` (filled/underline) or `outline`
/// (outlined) at 1 dp; focused `primary` at 2 dp.
///
/// Error is `error` at
/// 2 dp while focused and at the implicit `BorderSide` width of 1 dp
/// while unfocused (hovered unfocused error `onErrorContainer`, also
/// 1 dp; md-inputs WP-4/T16); disabled is `onSurface` at 1 dp with the
/// alpha tint applied by callers (`input_decorator.dart:5966-6009`,
/// `_InputDecoratorDefaultsM3`).
///
/// The focus input is explicit so
/// callers can compare the resting and focused borders of one state
/// (ring suppression) without mutating it.
#[must_use]
pub(super) const fn state_border_for(
    state: &Md3TextFieldState,
    disabled: bool,
    hovered: bool,
    focused: bool,
) -> (SemanticToken, f32) {
    if disabled {
        (SemanticToken::OnSurface, 1.0)
    } else if state.is_error() {
        if focused {
            (SemanticToken::Error, 2.0)
        } else if hovered {
            (SemanticToken::OnErrorContainer, 1.0)
        } else {
            (SemanticToken::Error, 1.0)
        }
    } else if focused {
        (SemanticToken::Primary, 2.0)
    } else if hovered {
        (SemanticToken::OnSurface, 1.0)
    } else if state.effective_border().is_outline() {
        (SemanticToken::Outline, 1.0)
    } else {
        (SemanticToken::OnSurfaceVariant, 1.0)
    }
}

/// Resolves the themed state border (WP-27-1/MAT-01-Rest): the M3
/// [`state_border_for`] defaults overridden per field by the effective
/// input-decoration theme's spec for the current state
/// (`InputDecorationThemeData.borderFor`, Flutter
/// `input_decorator.dart:2358-2365`).
///
/// The spec colour role wins over
/// the default token, the spec side width over the default width,
/// the spec kind over the state's border type, and the spec shape
/// rides along for the outline radius.
///
/// The legacy subset
/// `border_color` property resolves *under* the spec colour and over
/// the M3 default, exactly like the WP-24-5 visual sync did.
#[must_use]
pub(super) const fn themed_state_border(
    state: &Md3TextFieldState,
    disabled: bool,
    hovered: bool,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> (
    SemanticToken,
    f32,
    Md3InputBorder,
    Option<crate::foundations::shape::ShapeSpec>,
) {
    themed_state_border_for(state, disabled, hovered, state.focused, theme_data)
}

/// [`themed_state_border`] with an explicit focus input, so callers can
/// compare the resting and focused borders of one state (ring
/// suppression) without cloning or mutating the field state.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the focused variant mirrors the themed resolver inputs plus the simulated focus flag; grouping them would invent a throwaway config type used once"
)]
pub(super) const fn themed_state_border_for(
    state: &Md3TextFieldState,
    disabled: bool,
    hovered: bool,
    focused: bool,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> (
    SemanticToken,
    f32,
    Md3InputBorder,
    Option<crate::foundations::shape::ShapeSpec>,
) {
    let (mut token, mut width) = state_border_for(state, disabled, hovered, focused);
    let mut kind = state.effective_border();
    let mut shape = None;
    if let Some(theme_data) = theme_data {
        let interaction = Md3InteractionState {
            disabled,
            hovered,
            focused,
            error: state.is_error(),
            ..Md3InteractionState::new()
        };
        if let Some(spec) = theme_data.border_for(disabled, focused, state.is_error()) {
            if let Some(kind_override) = spec.kind {
                kind = kind_override;
            }
            if let Some(color) = spec.color {
                token = color;
            } else if let Some(property) = theme_data.border_color.as_ref()
                && let Some(resolved) = property.resolve(interaction)
            {
                token = *resolved;
            }
            width = spec.width_dp_or(width);
            shape = spec.shape;
        } else if let Some(property) = theme_data.border_color.as_ref()
            && let Some(resolved) = property.resolve(interaction)
        {
            token = *resolved;
        }
        if shape.is_none() {
            shape = theme_data.shape;
        }
    }
    // Borderless hosts (the time picker's tiles) still paint the
    // focused/error 2dp outline, like Flutter's time-input
    // decoration (`focusedBorder`/`errorBorder`).
    if matches!(kind, Md3InputBorder::None) && !disabled && (focused || state.is_error()) {
        kind = Md3InputBorder::Outline;
        width = 2.0;
        token = if state.is_error() {
            SemanticToken::Error
        } else {
            SemanticToken::Primary
        };
    }
    (token, width, kind, shape)
}

/// Resolves the spawn border triple (WP-27-1 split for the line
/// limit): the themed state token plus the `Node` border rect and
/// corner radii for the resolved kind.
#[must_use]
pub(super) fn themed_spawn_border(
    state: &Md3TextFieldState,
    disabled: bool,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    filled: bool,
    outline_radius_dp: f32,
) -> (SemanticToken, UiRect, BorderRadius) {
    let (token, width, kind, shape) = themed_state_border(state, disabled, false, theme_data);
    let radius = shape.map_or(outline_radius_dp, |shape| shape.clamped_to(56.0).top_left);
    let (border, border_radius) = match kind {
        Md3InputBorder::Outline => (
            UiRect::all(Val::Px(width)),
            BorderRadius::all(Val::Px(radius)),
        ),
        Md3InputBorder::Underline => (
            UiRect::bottom(Val::Px(width)),
            BorderRadius::px(4.0, 4.0, 0.0, 0.0),
        ),
        Md3InputBorder::None => {
            if filled {
                (UiRect::ZERO, BorderRadius::px(4.0, 4.0, 0.0, 0.0))
            } else {
                (UiRect::ZERO, BorderRadius::ZERO)
            }
        }
    };
    (token, border, border_radius)
}

/// Applies a decoration density's vertical adjustment to a content
/// padding (WP-27-1).
///
/// Flutter adjusts the vertical aspect of
/// `contentPadding` by `visualDensity` — compact lowers it by 8 dp,
/// comfortable by 4 dp (`input_decorator.dart:5354-5366`) — clamped
/// at zero per edge; horizontal edges are exempt.
#[must_use]
pub(super) const fn apply_density_padding(
    padding: UiRect,
    density: crate::foundations::visual_density::Md3VisualDensity,
) -> UiRect {
    let delta = density.vertical_padding_delta_dp();
    UiRect::new(
        padding.left,
        padding.right,
        Val::Px((px_of(padding.top) + delta).max(0.0)),
        Val::Px((px_of(padding.bottom) + delta).max(0.0)),
    )
}

/// Splits the vertical padding evenly: Flutter centres the text of an
/// outlined field in the box and ignores an uneven `contentPadding`
/// (`input_decorator.dart:1156-1175`).
const fn centre_vertical_padding(padding: UiRect) -> UiRect {
    let (Val::Px(top), Val::Px(bottom)) = (padding.top, padding.bottom) else {
        return padding;
    };
    let edge = Val::Px(f32::midpoint(top, bottom));
    UiRect {
        top: edge,
        bottom: edge,
        ..padding
    }
}

/// Resolves a themed text-style font size (WP-27-1): a set, sanitised
/// `size_sp` patch field wins (scaled by `text_scale`, like every
/// other `PartialTypeStyle` size), otherwise the builder's scaled
/// `fallback_dp` stands.
#[must_use]
pub(super) fn styled_font_size(
    style: Option<&crate::foundations::text_theme::PartialTypeStyle>,
    fallback_dp: f32,
    text_scale: f32,
) -> f32 {
    match style.and_then(|style| style.size_sp) {
        Some(size) if size.is_finite() && size > 0.0 => size * text_scale,
        _ => fallback_dp,
    }
}

/// Flutter's `_kInputExtraPadding` (4 dp, `input_decorator.dart:49`):
/// the extra inset between the container edge and the content on top
/// of `contentPadding` in Material 3.
pub(super) const INPUT_GAP_DP: f32 = 4.0;

/// Returns Flutter's `inputGap` for a field (M3): the outline border's
/// `gapPadding` (default 4 dp, `input_border.dart:334`) for outlined
/// borders, [`INPUT_GAP_DP`] for filled ones, and `0.0` otherwise
/// (`input_decorator.dart:2636-2640`). The label, the input, and the
/// hint all start at `contentPadding.start + inputGap`, so an inline
/// or floated label of a filled/outlined field sits 16 dp from the
/// container's outer start edge with the default 12 dp padding.
#[must_use]
pub(super) const fn input_gap_dp(filled: bool, border: Md3InputBorder) -> f32 {
    if border.is_outline() || filled {
        INPUT_GAP_DP
    } else {
        0.0
    }
}

/// Resolves the effective `filled` flag at spawn (WP-27-1): the
/// widget override wins, then the themed `filled`, then the legacy
/// variant derivation.
#[must_use]
pub(super) fn resolve_filled(
    state: &Md3TextFieldState,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> bool {
    state.filled_override.unwrap_or_else(|| {
        theme_data
            .and_then(|theme_data| theme_data.filled)
            .unwrap_or_else(|| state.effective_filled())
    })
}

/// Resolves the effective border type at spawn (WP-27-1): the widget
/// override wins, then the themed generic border kind, then the
/// legacy variant derivation.
#[must_use]
pub(super) fn resolve_border_type(
    state: &Md3TextFieldState,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> Md3InputBorder {
    state.border.unwrap_or_else(|| {
        theme_data
            .and_then(|theme_data| theme_data.border.as_ref())
            .and_then(|spec| spec.kind)
            .unwrap_or_else(|| state.effective_border())
    })
}

/// Resolves the floating-label behaviour at spawn (WP-27-1): the
/// themed behaviour fills the builder's `Auto` default; an explicit
/// builder behaviour other than `Auto` wins.
#[must_use]
pub(super) const fn themed_floating_behavior(
    current: Md3FloatingLabelBehavior,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> Md3FloatingLabelBehavior {
    match (current, theme_data) {
        (Md3FloatingLabelBehavior::Auto, Some(theme_data)) => {
            match theme_data.floating_label_behavior {
                Some(behavior) => behavior,
                None => current,
            }
        }
        _ => current,
    }
}

/// Shell layout resolved at spawn (WP-27-1 split for the line limit).
pub(super) struct Md3ShellLayout {
    /// Content padding (density-adjusted when a themed density set).
    pub(super) padding: UiRect,
    /// Shell minimum width override.
    pub(super) min_width_dp: Option<f32>,
    /// Shell maximum width override.
    pub(super) max_width_dp: Option<f32>,
    /// Shell minimum height value.
    pub(super) min_height: Val,
    /// Shell maximum height value.
    pub(super) max_height: Val,
}

/// Resolves the shell layout at spawn (WP-27-1): builder dense/
/// collapsed flags OR with the themed ones (the builder bools have
/// no unset state), builder padding wins over themed
/// `contentPadding`, an explicit themed density adjusts the vertical
/// padding, and themed `constraints` fill the unset builder bounds.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "spawn inputs are independent builder/theme values (filled/dense/collapsed/label-empty mirror independent Flutter decoration flags); grouping them would invent a throwaway config type used once"
)]
pub(super) fn shell_layout(
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    filled: bool,
    border_type: Md3InputBorder,
    builder_dense: bool,
    builder_collapsed: bool,
    builder_padding: Option<UiRect>,
    builder_min_width: Option<f32>,
    builder_max_width: Option<f32>,
    label_empty: bool,
) -> Md3ShellLayout {
    let dense =
        builder_dense || theme_data.is_some_and(|theme_data| theme_data.is_dense.unwrap_or(false));
    let collapsed = builder_collapsed
        || theme_data.is_some_and(|theme_data| theme_data.is_collapsed.unwrap_or(false));
    let mut padding = decoration_padding(
        filled,
        border_type,
        dense,
        collapsed,
        builder_padding.or_else(|| theme_data.and_then(|theme_data| theme_data.content_padding)),
    );
    if let Some(density) = theme_data.and_then(|theme_data| theme_data.visual_density) {
        padding = apply_density_padding(padding, density);
    }
    if border_type.is_outline() {
        padding = centre_vertical_padding(padding);
    }
    let constraints = theme_data
        .and_then(|theme_data| theme_data.constraints)
        .map(crate::foundations::input_decoration_theme::Md3InputDecorationConstraints::sanitised);
    let min_width_dp = builder_min_width.or_else(|| constraints.and_then(|c| c.min_width_dp));
    let max_width_dp = builder_max_width.or_else(|| constraints.and_then(|c| c.max_width_dp));
    let base_min_height = if dense || collapsed {
        Val::Auto
    } else if label_empty && !border_type.is_outline() {
        Val::Px(48.0)
    } else {
        Val::Px(56.0)
    };
    let min_height = match (base_min_height, constraints.and_then(|c| c.min_height_dp)) {
        (Val::Px(base_px), Some(min_height)) => Val::Px(base_px.max(min_height)),
        (Val::Auto, Some(min_height)) => Val::Px(min_height),
        (other, _) => other,
    };
    Md3ShellLayout {
        padding,
        min_width_dp,
        max_width_dp,
        min_height,
        max_height: constraints
            .and_then(|c| c.max_height_dp)
            .map_or(Val::Auto, Val::Px),
    }
}

/// Replaces the start/end container padding with the icon box widths
/// for fields carrying a prefix/suffix icon: Flutter lays the icon
/// boxes flush with the container edges, replacing
/// `contentPadding` on those sides (`input_decorator.dart:1515-1519,
/// 1541-1545`). `None` widths leave their side untouched; RTL
/// mirrors the sides.
pub(super) const fn icon_side_padding(
    mut padding: UiRect,
    prefix_icon_width: Option<f32>,
    suffix_icon_width: Option<f32>,
    rtl: bool,
) -> UiRect {
    if let Some(width) = prefix_icon_width {
        if rtl {
            padding.right = Val::Px(width);
        } else {
            padding.left = Val::Px(width);
        }
    }
    if let Some(width) = suffix_icon_width {
        if rtl {
            padding.left = Val::Px(width);
        } else {
            padding.right = Val::Px(width);
        }
    }
    padding
}

/// Spawn-time affix resolution: the themed affix tokens and icon
/// minima ([`themed_affix`]) plus the container padding with any
/// prefix/suffix icon side replaced by its flush box width
/// ([`icon_side_padding`]). The `*_icon` flags are the caller's
/// decoration-gated presence facts.
#[allow(
    clippy::too_many_arguments,
    reason = "the inputs are independent spawn facts; grouping them would invent a throwaway config type used once"
)]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the flags are independent spawn facts (disabled, error, icon presence, direction) mirroring the Flutter decoration inputs"
)]
pub(super) fn affix_shell_padding(
    padding: UiRect,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    state: &Md3TextFieldState,
    disabled: bool,
    error: bool,
    prefix_icon: bool,
    suffix_icon: bool,
    rtl: bool,
) -> (UiRect, SemanticToken, SemanticToken, f32, f32) {
    let (prefix_token, suffix_token, prefix_w, suffix_w) =
        themed_affix(theme_data, state, disabled, error);
    let mut padding = icon_side_padding(
        padding,
        prefix_icon.then_some(prefix_w),
        suffix_icon.then_some(suffix_w),
        rtl,
    );
    // Flutter paints the border inside the container height; the
    // vertical padding gives back the focused widths (see
    // `focused_border_widths`).
    let (focused_top, focused_bottom) = focused_border_widths(state, theme_data);
    let shrink = |value: Val, by: f32| match value {
        Val::Px(px) => Val::Px((px - by).max(0.0)),
        other => other,
    };
    padding.top = shrink(padding.top, focused_top);
    padding.bottom = shrink(padding.bottom, focused_bottom);
    (padding, prefix_token, suffix_token, prefix_w, suffix_w)
}

/// Raises `shell`'s minimum height to the locked-multiline floor
/// (see [`multiline_shell_floor`]) when that exceeds the resolved
/// minimum.
pub(super) fn raise_multiline_floor(
    shell: &mut Md3ShellLayout,
    label_row_dp: f32,
    min_lines: usize,
    text_scale: f32,
) {
    let floor = multiline_shell_floor(shell.padding, label_row_dp, min_lines, text_scale);
    shell.min_height = match shell.min_height {
        Val::Px(px) => Val::Px(px.max(floor)),
        _ => Val::Px(floor),
    };
}

/// Shell-height floor for a locked multiline field: vertical padding
/// (measured from the outer edge) plus the label row plus one
/// 24 dp pitch per reserved line.
pub(super) fn multiline_shell_floor(
    padding: UiRect,
    label_row_dp: f32,
    min_lines: usize,
    text_scale: f32,
) -> f32 {
    let px_of = |value: Val| match value {
        Val::Px(px) => px,
        _ => 0.0,
    };
    let vertical = px_of(padding.top) + px_of(padding.bottom) + label_row_dp;
    super::motion::VALUE_ROW_HEIGHT_DP
        .mul_add(text_scale * crate::usize_to_f32(min_lines), vertical)
}

/// Shell padding compensated for animated border widths: each side
/// gives back the growth past its resting width, so the content box
/// keeps the resting inset (and size) while the border tweens
/// 1 dp -> 2 dp on focus. Flutter's insets are focus-invariant;
/// Bevy lays out inside the border box, so without this the content
/// (icons, text, hint, affixes) shifts by the border growth.
/// Non-px paddings pass through untouched.
pub(super) fn border_compensated_padding(base: UiRect, border: UiRect, rest: UiRect) -> UiRect {
    let px_of = |value: Val| match value {
        Val::Px(px) => px,
        _ => 0.0,
    };
    let adjust = |pad: Val, side: Val, resting: Val| match pad {
        Val::Px(px) => Val::Px((px - (px_of(side) - px_of(resting))).max(0.0)),
        other => other,
    };
    UiRect {
        left: adjust(base.left, border.left, rest.left),
        right: adjust(base.right, border.right, rest.right),
        top: adjust(base.top, border.top, rest.top),
        bottom: adjust(base.bottom, border.bottom, rest.bottom),
    }
}

/// Resting (unfocused) border widths for a border kind: the 1 dp
/// base the focus tween grows from (see
/// [`border_compensated_padding`]).
pub(super) const fn resting_border_widths(kind: Md3InputBorder) -> UiRect {
    match kind {
        Md3InputBorder::Outline => UiRect::all(Val::Px(1.0)),
        Md3InputBorder::Underline => UiRect::bottom(Val::Px(1.0)),
        Md3InputBorder::None => UiRect::ZERO,
    }
}

/// Focused (top, bottom) border widths in dp: Flutter paints the
/// border inside its (focus-invariant) container height, Bevy adds
/// it outside the content box, so the shell's vertical padding gives
/// back the focused widths and the total height stays constant
/// across focus.
pub(super) const fn focused_border_widths(
    state: &Md3TextFieldState,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> (f32, f32) {
    let (_, width, kind, _) = themed_state_border_for(state, false, false, true, theme_data);
    match kind {
        Md3InputBorder::Outline => (width, width),
        Md3InputBorder::Underline => (0.0, width),
        Md3InputBorder::None => (0.0, 0.0),
    }
}

/// Themed text-style font sizes resolved at spawn (WP-27-1 split).
pub(super) struct Md3ThemedFontSizes {
    /// Label size (floating style once floated, else label style).
    pub(super) label: f32,
    /// Hint size.
    pub(super) hint: f32,
    /// Prefix affix size.
    pub(super) prefix: f32,
    /// Suffix affix size.
    pub(super) suffix: f32,
    /// Supporting-text size (error style in error, else helper).
    pub(super) supporting: f32,
    /// Counter size.
    pub(super) counter: f32,
}

/// Resolves every themed text-style size at spawn (WP-27-1).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "size inputs are independent spawn values; grouping them would invent a throwaway config type used once"
)]
pub(super) fn themed_font_sizes(
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    error: bool,
    float: f32,
    font_size: f32,
    small_font_size: f32,
    label_base: f32,
    text_scale: f32,
) -> Md3ThemedFontSizes {
    let size = |style: Option<&crate::foundations::text_theme::PartialTypeStyle>, fallback: f32| {
        styled_font_size(style, fallback, text_scale)
    };
    let label_style = theme_data.and_then(|theme_data| {
        if float > 0.5 {
            theme_data
                .floating_label_style
                .as_ref()
                .or(theme_data.label_style.as_ref())
        } else {
            theme_data.label_style.as_ref()
        }
    });
    let hint_style = theme_data.and_then(|theme_data| theme_data.hint_style.as_ref());
    let helper_style = theme_data.and_then(|theme_data| theme_data.helper_style.as_ref());
    let counter_style = theme_data.and_then(|theme_data| theme_data.counter_style.as_ref());
    // Flutter merges: prefix/suffix use `prefixStyle ?? hintStyle`
    // (`input_decorator.dart:2420,2431`); counter merges
    // `_getHelperStyle().merge(counterStyle)` (`:2559-2562`), so an unset
    // counter size inherits the helper size (md-inputs WP-30-1/MAT-24).
    let valid_size = |style: Option<&crate::foundations::text_theme::PartialTypeStyle>| {
        style
            .and_then(|style| style.size_sp)
            .filter(|size| size.is_finite() && *size > 0.0)
    };
    let counter_size = valid_size(counter_style).or_else(|| valid_size(helper_style));
    Md3ThemedFontSizes {
        label: size(label_style, label_base),
        hint: size(hint_style, font_size),
        prefix: size(
            theme_data
                .and_then(|theme_data| theme_data.prefix_style.as_ref())
                .or(hint_style),
            font_size,
        ),
        suffix: size(
            theme_data
                .and_then(|theme_data| theme_data.suffix_style.as_ref())
                .or(hint_style),
            font_size,
        ),
        supporting: size(
            theme_data.and_then(|theme_data| {
                if error {
                    theme_data.error_style.as_ref()
                } else {
                    theme_data.helper_style.as_ref()
                }
            }),
            small_font_size,
        ),
        counter: counter_size.map_or(small_font_size, |size| size * text_scale),
    }
}

/// Returns a finite style colour from an input-decoration text-style
/// patch (md-inputs WP-29-1/MAT-12/MAT-24; `PartialTypeStyle.color`,
/// sanitised like [`crate::foundations::text_theme::PartialTypeStyle::sanitized`]).
#[must_use]
pub(super) fn partial_style_color(
    style: Option<&crate::foundations::text_theme::PartialTypeStyle>,
) -> Option<bevy::color::Color> {
    style.and_then(|style| style.color).filter(|color| {
        let srgba = color.to_srgba();
        srgba.red.is_finite()
            && srgba.green.is_finite()
            && srgba.blue.is_finite()
            && srgba.alpha.is_finite()
    })
}

/// Themed text-style colour overrides resolved at spawn and in the
/// visual sync (md-inputs WP-29-1/MAT-24): each decoration slot's
/// explicit `PartialTypeStyle.color` wins over the role token, while
/// `None` keeps the state-resolved `ThemeTextColor` binding.
pub(super) struct Md3ThemedTextColors {
    /// Label colour (floating style once floated, else label style; a
    /// floating error label falls back to `errorStyle.color` like Flutter
    /// `_getFloatingLabelStyle`, `input_decorator.dart:2209-2214`).
    pub(super) label: Option<bevy::color::Color>,
    /// Hint colour.
    pub(super) hint: Option<bevy::color::Color>,
    /// Prefix affix colour.
    pub(super) prefix: Option<bevy::color::Color>,
    /// Suffix affix colour.
    pub(super) suffix: Option<bevy::color::Color>,
    /// Supporting-text colour (error style in error, else helper).
    pub(super) supporting: Option<bevy::color::Color>,
    /// Counter colour.
    pub(super) counter: Option<bevy::color::Color>,
}

/// Resolves the themed text-style colour overrides for a field state
/// (md-inputs WP-29-1/MAT-12/MAT-24; Flutter `InputDecorator` style
/// merges, `input_decorator.dart:2177-2250,2540-2570`).
#[must_use]
pub(super) fn themed_text_colors(
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    error: bool,
    float: f32,
) -> Md3ThemedTextColors {
    let error_color =
        partial_style_color(theme_data.and_then(|theme_data| theme_data.error_style.as_ref()));
    let hint_color =
        partial_style_color(theme_data.and_then(|theme_data| theme_data.hint_style.as_ref()));
    let helper_color =
        partial_style_color(theme_data.and_then(|theme_data| theme_data.helper_style.as_ref()));
    let label_style = theme_data.and_then(|theme_data| {
        if float > 0.5 {
            theme_data
                .floating_label_style
                .as_ref()
                .or(theme_data.label_style.as_ref())
        } else {
            theme_data.label_style.as_ref()
        }
    });
    let label = partial_style_color(label_style).or(if error && float > 0.5 {
        error_color
    } else {
        None
    });
    let supporting = if error { error_color } else { helper_color };
    Md3ThemedTextColors {
        label,
        hint: hint_color,
        // Flutter merge chains (md-inputs WP-30-1/MAT-24): prefix/suffix
        // fall back to `hintStyle` (`input_decorator.dart:2420,2431`), and
        // counter inherits `helperStyle` under `counterStyle`
        // (`:2559-2562`).
        prefix: partial_style_color(
            theme_data.and_then(|theme_data| theme_data.prefix_style.as_ref()),
        )
        .or(hint_color),
        suffix: partial_style_color(
            theme_data.and_then(|theme_data| theme_data.suffix_style.as_ref()),
        )
        .or(hint_color),
        supporting,
        counter: partial_style_color(
            theme_data.and_then(|theme_data| theme_data.counter_style.as_ref()),
        )
        .or(helper_color),
    }
}

/// Resolves the themed affix colours and icon minima at spawn
/// (WP-27-1): `(prefix token, suffix token, prefix min width,
/// suffix min width)`; icon minima default to Flutter's 48 dp.
#[must_use]
pub(super) fn themed_affix(
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    state: &Md3TextFieldState,
    disabled: bool,
    error: bool,
) -> (SemanticToken, SemanticToken, f32, f32) {
    let interaction = Md3InteractionState {
        disabled,
        focused: state.focused,
        error,
        ..Md3InteractionState::new()
    };
    let resolve = |property: &Option<Md3StateProperty<SemanticToken>>| {
        property
            .as_ref()
            .and_then(|property| property.resolve(interaction))
            .copied()
    };
    let prefix_token = theme_data
        .and_then(|theme_data| resolve(&theme_data.prefix_icon_color))
        .unwrap_or_else(|| affix_token(state, disabled, false, false));
    let suffix_token = theme_data
        .and_then(|theme_data| resolve(&theme_data.suffix_icon_color))
        .unwrap_or_else(|| affix_token(state, disabled, false, true));
    let min_width = |constraints: Option<
        crate::foundations::input_decoration_theme::Md3InputDecorationConstraints,
    >| {
        constraints
            .map(crate::foundations::input_decoration_theme::Md3InputDecorationConstraints::sanitised)
            .and_then(|constraints| constraints.min_width_dp)
            .unwrap_or(48.0)
    };
    (
        prefix_token,
        suffix_token,
        min_width(theme_data.and_then(|theme_data| theme_data.prefix_icon_constraints)),
        min_width(theme_data.and_then(|theme_data| theme_data.suffix_icon_constraints)),
    )
}

/// Resolves the label text role for a field state (md-inputs WP-4/T16).
///
/// Mirrors the M3 `labelStyle` / `floatingLabelStyle` resolvers
/// (`input_decorator.dart:6037-6085`): disabled `onSurface` (callers
/// apply the 38 % alpha), error `error`.
///
/// A hovered unfocused
/// error label resolves to `onErrorContainer` (focus wins over
/// hover, as in the border resolver); focused is `primary`, and
/// `onSurfaceVariant` at rest (hovered or not).
#[must_use]
pub(super) const fn label_token(
    state: &Md3TextFieldState,
    disabled: bool,
    hovered: bool,
) -> SemanticToken {
    if disabled {
        SemanticToken::OnSurface
    } else if state.is_error() {
        if state.focused {
            SemanticToken::Error
        } else if hovered {
            SemanticToken::OnErrorContainer
        } else {
            SemanticToken::Error
        }
    } else if state.focused {
        SemanticToken::Primary
    } else {
        SemanticToken::OnSurfaceVariant
    }
}

/// Resolves a prefix/suffix affix role for a field state
/// (md-inputs WP-4/T16, `suffix` selects the affix side).
///
/// Mirrors the M3 `prefixIconColor` / `suffixIconColor` resolvers
/// (`input_decorator.dart:6015-6035`): disabled `onSurface` (callers
/// apply the 38 % alpha).
///
/// The suffix icon follows the error state
/// (`error`, or `onErrorContainer` while hovered — focus does not
/// take part in the suffix resolver), while the prefix icon has no
/// error/hover branch and stays `onSurfaceVariant`.
#[must_use]
pub(super) const fn affix_token(
    state: &Md3TextFieldState,
    disabled: bool,
    hovered: bool,
    suffix: bool,
) -> SemanticToken {
    if disabled {
        SemanticToken::OnSurface
    } else if suffix && state.is_error() {
        if hovered {
            SemanticToken::OnErrorContainer
        } else {
            SemanticToken::Error
        }
    } else {
        SemanticToken::OnSurfaceVariant
    }
}

/// Content padding table (WP-4/T2).
///
/// Flutter M3 defaults (`input_decorator.dart:2597-2630`):
/// filled `(12, 8, 12, 8)` (dense `(12, 4, 12, 4)`), underline unfilled
/// `(0, 8, 0, 8)`, outline `(12, 20, 12, 12)` (dense `(12, 16, 12, 8)`),
/// where the tuple order is `(start, top, end, bottom)`.
///
/// A custom
/// `content_padding` always wins; `collapsed` zeroes the padding
/// (`InputDecoration.collapsed`).
#[must_use]
pub(super) const fn decoration_padding(
    filled: bool,
    border: Md3InputBorder,
    dense: bool,
    collapsed: bool,
    custom: Option<UiRect>,
) -> UiRect {
    if let Some(custom) = custom {
        return custom;
    }
    if collapsed {
        return UiRect::ZERO;
    }
    let (start, top, end, bottom) = if border.is_outline() {
        if dense {
            (12.0, 16.0, 12.0, 8.0)
        } else {
            (12.0, 20.0, 12.0, 12.0)
        }
    } else if filled {
        if dense {
            (12.0, 4.0, 12.0, 4.0)
        } else {
            (12.0, 8.0, 12.0, 8.0)
        }
    } else if dense {
        (0.0, 4.0, 0.0, 4.0)
    } else {
        (0.0, 8.0, 0.0, 8.0)
    };
    UiRect::new(Val::Px(start), Val::Px(end), Val::Px(top), Val::Px(bottom))
}

/// Returns `true` when prefix/suffix affixes should be visible
/// (WP-4/T5): always without a label, otherwise once the label floats
/// or the field is focused (`input_decorator.dart:2406-2536`).
#[must_use]
pub(super) const fn affix_visible(state: &Md3TextFieldState) -> bool {
    state.label.is_empty() || state.focused || label_is_floating(state)
}

/// Resolves the filled container role at spawn (WP-24-5, WP-27-1
/// effective theme).
///
/// The effective input-decoration fill colour
/// over the M3 filled-container default
/// (`surfaceContainerHighest`, `_InputDecoratorDefaultsM3.fillColor`);
/// `None` for disabled/unfilled fields, which paint no semantic fill.
#[must_use]
pub(super) fn input_fill_token(
    theme: &Md3Theme,
    error: bool,
    filled_enabled: bool,
) -> Option<SemanticToken> {
    input_fill_token_from(
        theme.effective_input_decoration_theme().as_ref(),
        error,
        filled_enabled,
    )
}

/// [`input_fill_token`] over an already-resolved effective input
/// decoration theme (shared by spawn and the runtime visual sync).
#[must_use]
pub(super) fn input_fill_token_from(
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
    error: bool,
    filled_enabled: bool,
) -> Option<SemanticToken> {
    if !filled_enabled {
        return None;
    }
    let interaction = Md3InteractionState {
        error,
        ..Md3InteractionState::new()
    };
    let themed = theme_data
        .and_then(|theme_data| theme_data.fill_color)
        .and_then(|property| property.resolve(interaction).copied());
    Some(themed.unwrap_or(SemanticToken::SurfaceContainerHighest))
}

/// Resolves the outline corner radius in dp (WP-24-5, WP-27-1
/// effective theme): the input theme shape's top-left radius
/// against the 56 dp field height, else the M3 4 dp outline radius.
#[must_use]
pub(super) fn input_outline_radius_dp(theme: &Md3Theme) -> f32 {
    theme
        .effective_input_decoration_theme()
        .and_then(|theme_data| theme_data.shape)
        .map_or(4.0, |shape| shape.clamped_to(56.0).top_left)
}

/// Returns the counter text colour role (WP-4/T4, WP-5/T10): the
/// error role once an `EnforcementNone` /
/// `TruncateAfterCompositionEnds` counter is *past* its limit.
///
/// That is Flutter's intrinsic error, `length > maxLength`,
/// `text_field.dart:1180-1184` — sitting exactly at the limit is not
/// an error.
#[must_use]
pub(super) fn counter_token(state: &Md3TextFieldState, disabled: bool) -> SemanticToken {
    if disabled {
        SemanticToken::OnSurface
    } else if matches!(
        state.counter_mode,
        Md3CounterMode::EnforcementNone | Md3CounterMode::TruncateAfterCompositionEnds
    ) && state.is_over_limit()
    {
        SemanticToken::Error
    } else {
        SemanticToken::OnSurfaceVariant
    }
}

/// Returns the *semantics* counter text of a field in `locale`
/// (md-inputs WP-5/T32): Flutter's `semanticCounterText`, the
/// localized `remainingTextFieldCharacterCount` for the remaining
/// budget (`text_field.dart:1245-1252`).
///
/// The painted counter stays
/// the visual `count/max` from
/// [`Md3TextFieldState::counter_text`][super::text_state::Md3TextFieldState::counter_text];
/// only assistive technology hears the remaining text. `CountOnly`
/// fields (Flutter `noMaxLength`) keep the bare count.
#[must_use]
pub(super) fn semantic_counter_text(state: &Md3TextFieldState, locale: &Locale) -> Option<String> {
    // md-inputs WP-28-1/MAT-24: a host `counterText` override is
    // also what assistive technology hears (Flutter prefers the
    // decoration's counter text over the localized remaining text).
    if let Some(override_text) = &state.counter_text_override {
        return Some(override_text.clone());
    }
    if matches!(state.counter_mode, Md3CounterMode::CountOnly) {
        return state.counter_text();
    }
    state
        .remaining_chars()
        .map(|remaining| md3_remaining_character_count(locale, remaining))
        .or_else(|| state.counter_text())
}

/// Resolves the caret colour (and its scheme token, when the colour
/// is token-derived) for one field (md-inputs WP-28-1/MAT-12,
/// WP-29-1/MAT-12-Rest; Flutter `text_field.dart:674,1194-1202`).
///
/// In the error state the chain is `cursorErrorColor ??
/// errorStyle.color ?? scheme.error`, with the effective
/// `Md3InputDecorationThemeData.error_style` colour (finite-sanitised)
/// filling the middle slot since WP-29-1.
///
/// Outside error the chain is
/// the widget `cursorColor`, then the text-selection theme's
/// `cursorColor`, then the scheme `primary` role.
///
/// A `Some` token binds
/// the caret to the scheme so theme repaints follow it; an explicit
/// colour returns `None` and stays unbound (the caret paint pass
/// rewrites the binding live when the error state flips).
#[must_use]
pub(super) fn resolve_caret_color(
    state: &Md3TextFieldState,
    scheme: &crate::foundations::color::Md3ColorScheme,
    themed_cursor_color: Option<bevy::color::Color>,
    theme_data: Option<&crate::foundations::input_decoration_theme::Md3InputDecorationThemeData>,
) -> (bevy::color::Color, Option<SemanticToken>) {
    if state.is_error() {
        if let Some(color) = state.cursor_error_color {
            return (color, None);
        }
        if let Some(color) =
            partial_style_color(theme_data.and_then(|theme_data| theme_data.error_style.as_ref()))
        {
            return (color, None);
        }
        return (
            scheme.color(SemanticToken::Error),
            Some(SemanticToken::Error),
        );
    }
    if let Some(color) = state.cursor_color {
        return (color, None);
    }
    if let Some(color) = themed_cursor_color {
        return (color, None);
    }
    (
        scheme.color(SemanticToken::Primary),
        Some(SemanticToken::Primary),
    )
}

/// Returns the counter's live-region urgency (md-inputs WP-5/T32):
/// `Polite` while the field is focused and carries a limit, else
/// `None`.
///
/// Mirrors Flutter's counter `Semantics(liveRegion:
/// isFocused)` (`input_decorator.dart:2553-2564`). Single-node
/// boundary: the flag lands on the field's own a11y meta instead of
/// a dedicated counter node.
#[must_use]
pub(super) const fn counter_live_region(state: &Md3TextFieldState) -> Option<Md3LiveRegion> {
    if state.focused && state.max_chars.is_some() {
        Some(Md3LiveRegion::Polite)
    } else {
        None
    }
}

/// Keeps the decoration children in step with the runtime
/// `decoration_enabled` flag (md-inputs WP-28-1/MAT-24; Flutter's
/// `decoration: null`, `text_field.dart:421-428`).
///
/// The label, hint,
/// supporting/error text, counter, footer row, hover layer, and
/// outline notch segments hide while the decoration is disabled and
/// return when it is re-enabled.
///
/// The visual sync hides and re-binds
/// the root fill/border/shell padding/height/radius; affixes are owned
/// by the affix sync (they additionally follow the float state).
///
/// Spawn-shaped, documented boundary (md-inputs WP-30-1/MAT-24): a field
/// spawned with the decoration disabled never spawns these children, so
/// enabling the decoration at runtime only restores children that exist;
/// see [`Md3TextFieldState::decoration_enabled`] for the spawn-only
/// contract.
pub(super) fn sync_text_field_decoration_system(
    mut fields: Query<
        (Entity, &Md3TextFieldState, &Children),
        bevy::ecs::query::Changed<Md3TextFieldState>,
    >,
    children: Query<&Children>,
    mut decorations: Query<
        &mut Node,
        Or<(
            With<Md3TextFieldLabelText>,
            With<Md3TextFieldPlaceholderText>,
            With<Md3TextFieldSupportingText>,
            With<Md3TextFieldCounterText>,
            With<Md3TextFieldFooterRow>,
            With<Md3TextFieldHoverLayer>,
            With<Md3TextFieldNotchSegment>,
        )>,
    >,
    footers: Query<(), With<Md3TextFieldFooterRow>>,
    mut stack: Local<Vec<Entity>>,
) {
    for (entity, state, _children) in &mut fields {
        let display = if state.decoration_enabled {
            bevy::ui::Display::Flex
        } else {
            bevy::ui::Display::None
        };
        // B25-05: the footer row is spawned even while empty (so a
        // later validation error can render); it only shows while
        // supporting/error/counter text exists (or an empty error
        // decoration reserves the row, WP-1/T4).
        let supporting = if state.is_error() {
            state.error_text.as_str()
        } else {
            state.supporting_text.as_str()
        };
        let counter_present = state.counter_text().is_some();
        let footer_needed = !supporting.is_empty()
            || counter_present
            || (state.is_error() && state.error_decoration);
        let footer_display = if state.decoration_enabled && footer_needed {
            bevy::ui::Display::Flex
        } else {
            bevy::ui::Display::None
        };
        let footer_justify = if !supporting.is_empty() || counter_present {
            JustifyContent::SpaceBetween
        } else {
            JustifyContent::End
        };
        super::visual_sync::visit_descendants(entity, &children, &mut stack, |child| {
            if let Ok(mut node) = decorations.get_mut(child) {
                let (target_display, target_justify) = if footers.contains(child) {
                    (footer_display, Some(footer_justify))
                } else {
                    (display, None)
                };
                if node.display != target_display {
                    node.display = target_display;
                }
                if let Some(justify) = target_justify
                    && node.justify_content != justify
                {
                    node.justify_content = justify;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3CounterMode, Md3FloatingLabelBehavior, Md3InputBorder, affix_token, affix_visible,
        counter_live_region, counter_token, decoration_padding, input_gap_dp, label_token,
        semantic_counter_text, state_border_for,
    };
    use crate::components::text_inputs::markers::Md3TextFieldVariant;
    use crate::components::text_inputs::text_state::Md3TextFieldState;
    use crate::core::a11y::Md3LiveRegion;
    use crate::foundations::color::SemanticToken;
    use bevy::ui::{UiRect, Val};
    use bevy_ui_foundation::date::Locale;

    #[allow(
        clippy::panic,
        reason = "test helper; non-px padding is a test failure"
    )]
    fn padding_of(rect: UiRect) -> (f32, f32, f32, f32) {
        let px = |v: Val| match v {
            Val::Px(px) => px,
            other => panic!("expected px, got {other:?}"),
        };
        (px(rect.left), px(rect.top), px(rect.right), px(rect.bottom))
    }

    #[test]
    fn padding_table_matches_flutter_m3_defaults() {
        // `input_decorator.dart:2597-2630` (start, top, end, bottom).
        assert_eq!(
            padding_of(decoration_padding(
                true,
                Md3InputBorder::Underline,
                false,
                false,
                None
            )),
            (12.0, 8.0, 12.0, 8.0)
        );
        assert_eq!(
            padding_of(decoration_padding(
                true,
                Md3InputBorder::Underline,
                true,
                false,
                None
            )),
            (12.0, 4.0, 12.0, 4.0)
        );
        assert_eq!(
            padding_of(decoration_padding(
                false,
                Md3InputBorder::Outline,
                false,
                false,
                None
            )),
            (12.0, 20.0, 12.0, 12.0)
        );
        assert_eq!(
            padding_of(decoration_padding(
                false,
                Md3InputBorder::Outline,
                true,
                false,
                None
            )),
            (12.0, 16.0, 12.0, 8.0)
        );
        assert_eq!(
            decoration_padding(true, Md3InputBorder::Underline, false, true, None),
            UiRect::ZERO,
            "collapsed zeroes the padding"
        );
    }

    #[test]
    fn input_gap_matches_flutter_m3_defaults() {
        // `_kInputExtraPadding = 4` for filled fields and the outline
        // border's default `gapPadding = 4`; unfilled underline and
        // borderless fields get no extra inset
        // (`input_decorator.dart:49, 2636-2640`; `input_border.dart:334`).
        assert_eq!(input_gap_dp(true, Md3InputBorder::Underline), 4.0);
        assert_eq!(input_gap_dp(true, Md3InputBorder::None), 4.0);
        assert_eq!(input_gap_dp(false, Md3InputBorder::Outline), 4.0);
        assert_eq!(input_gap_dp(true, Md3InputBorder::Outline), 4.0);
        assert_eq!(input_gap_dp(false, Md3InputBorder::Underline), 0.0);
        assert_eq!(input_gap_dp(false, Md3InputBorder::None), 0.0);
    }

    #[test]
    fn state_border_tokens_and_widths_by_state() {
        let mut state = Md3TextFieldState::new();
        assert_eq!(
            state_border_for(&state, false, false, state.focused),
            (SemanticToken::OnSurfaceVariant, 1.0)
        );
        state.focused = true;
        assert_eq!(
            state_border_for(&state, false, false, state.focused),
            (SemanticToken::Primary, 2.0)
        );
        state.error_text = "bad".to_owned();
        assert_eq!(
            state_border_for(&state, false, false, state.focused),
            (SemanticToken::Error, 2.0),
            "focused error keeps the 2 dp indicator"
        );
        assert_eq!(
            state_border_for(&state, false, true, state.focused),
            (SemanticToken::Error, 2.0),
            "focused wins over hovered in the error border"
        );
        state.focused = false;
        assert_eq!(
            state_border_for(&state, false, false, state.focused),
            (SemanticToken::Error, 1.0),
            "unfocused error uses the implicit 1 dp BorderSide width (md-inputs WP-4/T16)"
        );
        assert_eq!(
            state_border_for(&state, false, true, state.focused),
            (SemanticToken::OnErrorContainer, 1.0),
            "hovered unfocused error uses onErrorContainer"
        );
        assert_eq!(
            state_border_for(&state, true, true, state.focused),
            (SemanticToken::OnSurface, 1.0),
            "disabled wins over every other state"
        );
        state.variant = Md3TextFieldVariant::Outlined;
        state.error_text.clear();
        assert_eq!(
            state_border_for(&state, false, false, state.focused),
            (SemanticToken::Outline, 1.0),
            "outlined resting border"
        );
    }

    #[test]
    fn label_and_affix_tokens_follow_hover_error_branches() {
        // Flutter M3 defaults (`input_decorator.dart:6037-6085` label,
        // `:6015-6035` prefix/suffix icons).
        let mut state = Md3TextFieldState::new();
        assert_eq!(
            label_token(&state, false, true),
            SemanticToken::OnSurfaceVariant,
            "hovered resting label stays onSurfaceVariant"
        );
        state.focused = true;
        assert_eq!(label_token(&state, false, false), SemanticToken::Primary);

        state.error_text = "bad".to_owned();
        state.focused = false;
        assert_eq!(label_token(&state, false, false), SemanticToken::Error);
        assert_eq!(
            label_token(&state, false, true),
            SemanticToken::OnErrorContainer,
            "hovered unfocused error label"
        );
        assert_eq!(
            affix_token(&state, false, false, true),
            SemanticToken::Error,
            "error suffix icon"
        );
        assert_eq!(
            affix_token(&state, false, true, true),
            SemanticToken::OnErrorContainer,
            "hovered error suffix icon"
        );
        assert_eq!(
            affix_token(&state, false, true, false),
            SemanticToken::OnSurfaceVariant,
            "prefix icon has no error/hover branch in Flutter"
        );

        // Focus wins for the label and the border, but the suffix icon
        // resolver has no focused branch.
        state.focused = true;
        assert_eq!(label_token(&state, false, true), SemanticToken::Error);
        assert_eq!(
            affix_token(&state, false, true, true),
            SemanticToken::OnErrorContainer
        );

        // Disabled wins over every other state for all three roles.
        assert_eq!(label_token(&state, true, true), SemanticToken::OnSurface);
        assert_eq!(
            affix_token(&state, true, true, true),
            SemanticToken::OnSurface
        );
        assert_eq!(
            affix_token(&state, true, true, false),
            SemanticToken::OnSurface
        );
    }

    #[test]
    fn effective_filled_and_border_resolve_overrides() {
        let mut state = Md3TextFieldState::new();
        assert!(state.effective_filled());
        assert_eq!(state.effective_border(), Md3InputBorder::Underline);
        state.filled_override = Some(false);
        state.border = Some(Md3InputBorder::Outline);
        assert!(!state.effective_filled());
        assert_eq!(state.effective_border(), Md3InputBorder::Outline);
        state.variant = Md3TextFieldVariant::Outlined;
        state.filled_override = None;
        state.border = None;
        assert!(!state.effective_filled(), "outlined variant is unfilled");
        assert_eq!(state.effective_border(), Md3InputBorder::Outline);
    }

    #[test]
    fn floating_and_counter_modes() {
        let mut state = Md3TextFieldState::new();
        state.label = "Name".to_owned();
        assert!(
            !affix_visible(&state),
            "inline label hides affixes when blurred empty"
        );
        state.focused = true;
        assert!(affix_visible(&state), "focused empty field shows affixes");

        state.counter_mode = Md3CounterMode::CountOnly;
        state.value = "abc".to_owned();
        assert_eq!(state.counter_text().as_deref(), Some("3"));
        state.counter_mode = Md3CounterMode::Limit;
        assert_eq!(
            state.counter_text(),
            None,
            "no limit, no counter in Limit mode"
        );
        state.set_max_chars(Some(3));
        assert_eq!(state.counter_text().as_deref(), Some("3/3"));
        state.counter_mode = Md3CounterMode::EnforcementNone;
        // WP-5/T10: Flutter's intrinsic error is `length > maxLength`
        // (`text_field.dart:1180-1184`) — exactly at the limit the
        // counter is not error-coloured yet.
        assert_eq!(
            counter_token(&state, false),
            SemanticToken::OnSurfaceVariant
        );
        state.value = "abcd".to_owned();
        assert_eq!(
            counter_token(&state, false),
            SemanticToken::Error,
            "past the limit the EnforcementNone counter turns error-coloured"
        );
        state.counter_mode = Md3CounterMode::TruncateAfterCompositionEnds;
        assert_eq!(
            counter_token(&state, false),
            SemanticToken::Error,
            "an over-limit truncate-after-composition value is error-coloured too"
        );
        state.counter_mode = Md3CounterMode::Limit;
        assert_eq!(
            counter_token(&state, false),
            SemanticToken::OnSurfaceVariant,
            "the enforced counter never paints the error role"
        );

        state.floating_label_behavior = Md3FloatingLabelBehavior::Never;
        state.value.clear();
        state.focused = true;
        assert!(!super::label_is_floating(&state), "Never never floats");

        // md-inputs WP-4/T17: the Auto withdraw rule is
        // `!isEmpty || (isFocused && enabled)`
        // (`input_decorator.dart:1964`) — a disabled non-empty field
        // still floats, a disabled empty focused field does not.
        state.floating_label_behavior = Md3FloatingLabelBehavior::Auto;
        state.enabled = false;
        state.value = "abc".to_owned();
        state.focused = false;
        assert!(
            super::label_is_floating(&state),
            "disabled + non-empty floats under Auto"
        );
        state.value.clear();
        state.focused = true;
        assert!(
            !super::label_is_floating(&state),
            "disabled + empty + focused stays inline under Auto"
        );
        state.enabled = true;
        assert!(
            super::label_is_floating(&state),
            "enabled + focused floats under Auto"
        );
    }

    /// md-inputs WP-5/T32: the semantics counter is Flutter's localized
    /// remaining text (`text_field.dart:1245-1252`) while the painted
    /// counter stays `count/max`; the live region is polite only
    /// focused with a limit (`input_decorator.dart:2553-2564`).
    #[test]
    fn semantic_counter_and_live_region_follow_focus_and_limit() {
        let mut state = Md3TextFieldState::new();
        state.value = "abc".to_owned();
        state.set_max_chars(Some(8));
        assert_eq!(
            semantic_counter_text(&state, &Locale::default()).as_deref(),
            Some("5 characters remaining")
        );
        assert_eq!(
            state.counter_text().as_deref(),
            Some("3/8"),
            "the visual counter stays count/max"
        );
        assert_eq!(counter_live_region(&state), None, "blurred: no live region");
        state.focused = true;
        assert_eq!(counter_live_region(&state), Some(Md3LiveRegion::Polite));

        // Singular remaining budget.
        state.value = "abcdefg".to_owned();
        assert_eq!(
            semantic_counter_text(&state, &Locale::default()).as_deref(),
            Some("1 character remaining")
        );
        // Over the limit the remaining budget floors at the zero form.
        state.value = "abcdefghi".to_owned();
        assert_eq!(
            semantic_counter_text(&state, &Locale::default()).as_deref(),
            Some("No characters remaining")
        );

        // No limit: no semantics counter and no live region even focused.
        state.set_max_chars(None);
        assert_eq!(semantic_counter_text(&state, &Locale::default()), None);
        assert_eq!(counter_live_region(&state), None);

        // CountOnly keeps the bare count as its semantics text.
        state.counter_mode = Md3CounterMode::CountOnly;
        assert_eq!(
            semantic_counter_text(&state, &Locale::default()).as_deref(),
            Some("9")
        );
    }

    /// MAT-24: a `counterText` override replaces the generated
    /// counter (visual and semantics), empty string included.
    #[test]
    fn counter_override_replaces_generated_counter() {
        use super::resolve_caret_color;
        use crate::foundations::color::Md3ColorScheme;
        use bevy::color::Color;

        let scheme = Md3ColorScheme::default_light();
        let plain = Color::srgb(0.1, 0.2, 0.3);
        let explicit_error = Color::srgb(0.9, 0.1, 0.1);
        let themed = Color::srgb(0.2, 0.3, 0.4);

        // MAT-12: no error -> primary token, themed colour beats
        // it, explicit widget colour beats the theme.
        let state = Md3TextFieldState::with_value("abc");
        assert_eq!(
            resolve_caret_color(&state, &scheme, None, None),
            (scheme.primary, Some(SemanticToken::Primary))
        );
        assert_eq!(
            resolve_caret_color(&state, &scheme, Some(themed), None),
            (themed, None)
        );
        let mut state = state;
        state.cursor_color = Some(plain);
        assert_eq!(
            resolve_caret_color(&state, &scheme, Some(themed), None),
            (plain, None)
        );

        // MAT-12: error defaults to the scheme error role (bound),
        // an explicit `cursor_error_color` wins unbound.
        state.error_text = "Invalid".to_owned();
        assert_eq!(
            resolve_caret_color(&state, &scheme, Some(themed), None),
            (scheme.error, Some(SemanticToken::Error)),
            "error caret defaults to scheme.error (text_field.dart:1199)"
        );
        state.cursor_error_color = Some(explicit_error);
        assert_eq!(
            resolve_caret_color(&state, &scheme, Some(themed), None),
            (explicit_error, None)
        );

        // MAT-24: the override wins over the generated counter and
        // over the localized remaining semantics text.
        state.cursor_error_color = None;
        state.counter_text_override = Some("custom".to_owned());
        assert_eq!(state.counter_text().as_deref(), Some("custom"));
        assert_eq!(
            semantic_counter_text(&state, &Locale::default()).as_deref(),
            Some("custom")
        );
        state.counter_text_override = Some(String::new());
        assert_eq!(state.counter_text().as_deref(), Some(""));
    }

    #[test]
    fn caret_error_style_chain_sanitises_non_finite_colors() {
        use super::resolve_caret_color;
        use crate::foundations::color::Md3ColorScheme;
        use crate::foundations::input_decoration_theme::Md3InputDecorationThemeData;
        use crate::foundations::text_theme::PartialTypeStyle;
        use bevy::color::Color;

        let scheme = Md3ColorScheme::default_light();
        let mut state = Md3TextFieldState::with_value("abc");
        state.error_text = "Invalid".to_owned();
        let style_color = Color::srgb(0.4, 0.5, 0.6);
        let data = Md3InputDecorationThemeData {
            error_style: Some(PartialTypeStyle::new().with_color(style_color)),
            ..Md3InputDecorationThemeData::default()
        };
        assert_eq!(
            resolve_caret_color(&state, &scheme, None, Some(&data)),
            (style_color, None),
            "errorStyle.color fills the middle chain slot unbound"
        );
        let corrupt = Md3InputDecorationThemeData {
            error_style: Some(PartialTypeStyle::new().with_color(Color::srgb(f32::NAN, 0.0, 0.0))),
            ..Md3InputDecorationThemeData::default()
        };
        assert_eq!(
            resolve_caret_color(&state, &scheme, None, Some(&corrupt)),
            (scheme.error, Some(SemanticToken::Error)),
            "a non-finite style colour falls through to scheme.error"
        );
    }
}
