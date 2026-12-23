//! Material Design 3 expansion tiles.
//!
//! [`Md3ExpansionTile`] is a single-line header with a rotating trailing chevron
//! that reveals or hides a body of child content. The implementation follows
//! Flutter's `ExpansionTile`:
//!
//! * Expanding and collapsing animate the body height factor over `200 ms` with
//!   `Curves.easeIn`; the chevron rotates by half a turn and the header/icon
//!   colours cross-fade on the same curve, while the background and the
//!   top/bottom divider borders use `Curves.easeOut`
//!   (`expansion_tile.dart:27, 283-292, 696-717, 814-900`).
//! * The header is a Material `ListTile` with an `onSurface` title, an
//!   `onSurfaceVariant` subtitle, and an `onSurfaceVariant → primary` chevron.
//!   The default tile padding is `EdgeInsets.symmetric(horizontal: 16)` and the
//!   header height is `56 dp` (`48 dp` when dense)
//!   (`expansion_tile.dart:1000-1110`, `list_tile.dart:1816-1847`).
//! * Reduced Motion snaps the state to its end value in the first frame. The
//!   animation is driven by the headless [`TimedCurve`] primitive, so it also
//!   runs without a renderer.
//! * `maintainState` defaults to `false` (WP-21-4/E1,
//!   `expansion_tile.dart:132`): a settled collapse discards the whole
//!   body subtree and the next expansion rebuilds it from the retained
//!   recipe (string rows and/or [`Md3ExpansionTile::content_builder`]).
//!
//! The runtime state lives in [`Md3ExpansionTileState`]; the visual nodes are
//! referenced by [`Md3ExpansionTileParts`] so hosts and tests can drive the
//! tile without recomputing the entity tree.

use crate::u32_to_f32;
use bevy::color::{Alpha, Color, Mix};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Rot2;
use bevy::prelude::EntityEvent;
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, Display, FlexDirection, Node, UiRect, UiTransform,
    Val,
};
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::{EasingCurve, TickerGate, TimedCurve};

use super::expansion_slots::{expansion_slot_plan, reparent_expansion_slots};
use super::expansion_spawn::{
    expansion_border_radius, lerp_expansion_radii, rebuild_expansion_header,
    resolve_expansion_shape_radii, shape_radii_uniform, spawn_expansion_body,
    spawn_expansion_header, toggle_expansion_tile,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::events::Activate;
use crate::core::layout::{Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3ExpansionTileThemeData;
use crate::foundations::motion::{DurationToken, MotionTokens};
use crate::foundations::state_layer::DISABLED_CONTENT_OPACITY;
use crate::foundations::theme::Md3Theme;
use std::sync::Arc;

/// Duration of the expand/collapse animation in milliseconds.
///
/// Source: Flutter `const Duration _kExpand = Duration(milliseconds: 200)`
/// (`expansion_tile.dart:27`).
pub const EXPANSION_TILE_DURATION_MS: u32 = 200;

/// Height of an expansion-tile header in density-independent pixels.
pub const EXPANSION_TILE_HEADER_HEIGHT_DP: f32 = 56.0;

/// Height of a dense expansion-tile header in density-independent pixels.
pub const EXPANSION_TILE_DENSE_HEADER_HEIGHT_DP: f32 = 48.0;

/// Height of an expansion-tile header with a subtitle (two-line tier).
///
/// Source: the `ListTile` height tiers (normal 56/72/88, dense 48/64/76 by
/// line count, `list_tile.dart:1497-1499`); an `ExpansionTile` header is a
/// `ListTile`, so a subtitle raises its minimum height from 56 to 72 dp.
pub const EXPANSION_TILE_SUBTITLE_HEADER_HEIGHT_DP: f32 = 72.0;

/// Height of a dense expansion-tile header with a subtitle (two-line tier).
pub const EXPANSION_TILE_DENSE_SUBTITLE_HEADER_HEIGHT_DP: f32 = 64.0;

/// Returns the header minimum height for `dense` / subtitle presence,
/// mirroring the `ListTile` tiers (`list_tile.dart:1497-1499`, F50).
#[must_use]
pub const fn expansion_header_height_dp(dense: bool, has_subtitle: bool) -> f32 {
    match (dense, has_subtitle) {
        (true, true) => EXPANSION_TILE_DENSE_SUBTITLE_HEADER_HEIGHT_DP,
        (true, false) => EXPANSION_TILE_DENSE_HEADER_HEIGHT_DP,
        (false, true) => EXPANSION_TILE_SUBTITLE_HEADER_HEIGHT_DP,
        (false, false) => EXPANSION_TILE_HEADER_HEIGHT_DP,
    }
}

/// Horizontal tile padding of the header in density-independent pixels.
///
/// Flutter's `ExpansionTile.tilePadding` defaults to
/// `EdgeInsets.symmetric(horizontal: 16.0)` (`expansion_tile.dart:224-235`).
pub const EXPANSION_TILE_PADDING_DP: f32 = 16.0;

/// Trailing inset of the rotating chevron in density-independent pixels.
///
/// Flutter pads the `ExpandIcon` by `EdgeInsetsDirectional.only(end: 8.0)` on
/// top of the tile's own trailing padding (`expansion_tile.dart:404-410`).
pub const EXPANSION_TILE_ICON_INSET_DP: f32 = 8.0;

/// Gap between the leading slot, the title, and the chevron.
///
/// Flutter's `ListTile.horizontalTitleGap` defaults to `16.0`
/// (`list_tile.dart:1030-1035`).
pub const EXPANSION_TILE_TITLE_GAP_DP: f32 = 16.0;

/// Edge length of the expansion chevron in density-independent pixels.
pub const EXPANSION_TILE_ICON_SIZE_DP: f32 = 24.0;

/// Fraction of a full turn the chevron rotates while expanding.
///
/// Source: Flutter `_halfTween = Tween<double>(begin: 0.0, end: 0.5)`
/// (`expansion_tile.dart:499`).
pub const EXPANSION_TILE_ICON_TURNS: f32 = 0.5;

/// Thickness of the top/bottom divider border in density-independent pixels.
pub const EXPANSION_TILE_BORDER_THICKNESS_DP: f32 = 1.0;

/// Returns the localised semantics hint for an expansion tile state.
///
/// Mirrors Flutter's `expansion_tile.dart:552-554,635-643`: an expanded
/// tile hints "Expanded" (`collapsedHint`), a collapsed tile hints
/// "Collapsed" (`expandedHint`).
fn expansion_hint(locale: &bevy_ui_foundation::date::Locale, expanded: bool) -> &'static str {
    md3_builtin_label(
        locale,
        if expanded {
            Md3BuiltInLabel::ExpansionTileExpandedHint
        } else {
            Md3BuiltInLabel::ExpansionTileCollapsedHint
        },
    )
}

/// Runtime state of a spawned [`Md3ExpansionTile`].
///
/// The state owns the animated height factor; the frame system
/// [`step_md3_expansion_tiles_system`] advances it and mirrors it into the
/// body height, the chevron rotation, and the interpolated colours.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ExpansionTileState {
    /// Whether the tile is expanded or expanding.
    pub expanded: bool,
    /// Eased `0.0..=1.0` height factor of the body.
    pub factor: TimedCurve,
    /// Duration of one expand or collapse transition in seconds.
    pub duration_secs: f32,
    /// Curve used while expanding.
    pub expand_curve: EasingCurve,
    /// Curve used while collapsing.
    pub collapse_curve: EasingCurve,
    /// Measured or explicitly configured body height in density-independent
    /// pixels.
    ///
    /// `0.0` means the body has not been measured yet; the animation then
    /// keeps the body clipped until layout provides a height.
    pub content_height_dp: f32,
}

impl Md3ExpansionTileState {
    /// Creates a settled state for a tile that starts expanded or collapsed.
    #[must_use]
    pub fn new(expanded: bool) -> Self {
        Self::with_duration(expanded, EXPANSION_TILE_DURATION_MS)
    }

    /// Creates a settled state with an explicit transition duration.
    #[must_use]
    pub fn with_duration(expanded: bool, duration_ms: u32) -> Self {
        let value = if expanded { 1.0 } else { 0.0 };
        let duration_secs = u32_to_f32(duration_ms) / 1000.0;
        Self {
            expanded,
            factor: TimedCurve::new(value, value, duration_secs, EasingCurve::EaseIn),
            duration_secs,
            expand_curve: EasingCurve::EaseIn,
            collapse_curve: EasingCurve::EaseIn,
            content_height_dp: 0.0,
        }
    }

    /// Returns `true` while the tile is expanded or expanding.
    #[must_use]
    pub const fn is_expanded(self) -> bool {
        self.expanded
    }

    /// Current eased height factor in `0.0..=1.0`.
    #[must_use]
    pub fn height_factor(self) -> f32 {
        self.factor.value().clamp(0.0, 1.0)
    }

    /// Current chevron rotation as a fraction of a full turn.
    ///
    /// Flutter rotates `Icons.expand_more` by half a turn while expanding
    /// (`expansion_tile.dart:283-292`).
    #[must_use]
    pub fn icon_turns(self) -> f32 {
        self.height_factor() * EXPANSION_TILE_ICON_TURNS
    }

    /// Current chevron rotation in radians.
    #[must_use]
    pub fn icon_rotation(self) -> Rot2 {
        Rot2::radians(self.icon_turns() * std::f32::consts::TAU)
    }

    /// Returns `true` when a transition is still in flight.
    #[must_use]
    pub fn is_animating(self) -> bool {
        (self.factor.value() - self.factor.to).abs() > 1e-4
    }

    /// Requests `expanded` and starts the matching transition.
    ///
    /// Retargeting mid-flight continues from the current rendered factor, so a
    /// second tap never makes the body jump.
    pub fn set_expanded(&mut self, expanded: bool) {
        if self.expanded == expanded {
            return;
        }
        self.expanded = expanded;
        self.factor.full_duration_secs = self.duration_secs.max(0.0);
        self.factor.curve = if expanded {
            self.expand_curve
        } else {
            self.collapse_curve
        };
        self.factor.set_target(if expanded { 1.0 } else { 0.0 });
    }

    /// Flips the expanded state.
    pub fn toggle(&mut self) {
        self.set_expanded(!self.expanded);
    }

    /// Advances the transition by `dt_secs` and reports whether the factor
    /// changed.
    ///
    /// With `reduced_motion` the factor snaps to its target in the first frame,
    /// mirroring `MediaQuery.disableAnimations`.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.factor.step(dt_secs, reduced_motion)
    }

    /// Accrues muted elapsed time without completing (WP-27-3/
    /// C-L16, ANIM-15): the factor's clock keeps running while the
    /// `TickerMode` gate is disabled; the step system suppresses
    /// every write for the tile until re-enabled, when the body
    /// height/chevron jump to the wall-clock factor.
    pub fn advance_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        self.factor
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
    }
}

impl Default for Md3ExpansionTileState {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Semantic colours of an expansion tile.
///
/// Flutter's Material 3 defaults are `textColor = onSurface`,
/// `collapsedTextColor = onSurface`, `iconColor = primary`, and
/// `collapsedIconColor = onSurfaceVariant` (`expansion_tile.dart:1140-1160`),
/// with a transparent background and an `outlineVariant` top/bottom border in
/// the expanded shape (`expansion_tile.dart:1146-1175`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3ExpansionTileStyle {
    /// Chevron role while expanded.
    pub icon_color: SemanticToken,
    /// Chevron role while collapsed.
    pub collapsed_icon_color: SemanticToken,
    /// Header title role while expanded.
    pub text_color: SemanticToken,
    /// Header title role while collapsed.
    pub collapsed_text_color: SemanticToken,
    /// Background role while expanded, or `None` for transparent.
    pub background: Option<SemanticToken>,
    /// Background role while collapsed, or `None` for transparent.
    pub collapsed_background: Option<SemanticToken>,
    /// Role of the top/bottom divider border shown while expanded.
    pub border_color: SemanticToken,
}

impl Default for Md3ExpansionTileStyle {
    fn default() -> Self {
        Self {
            icon_color: SemanticToken::Primary,
            collapsed_icon_color: SemanticToken::OnSurfaceVariant,
            text_color: SemanticToken::OnSurface,
            collapsed_text_color: SemanticToken::OnSurface,
            background: None,
            collapsed_background: None,
            border_color: SemanticToken::OutlineVariant,
        }
    }
}

/// Entity references of one spawned expansion tile.
///
/// The tile root owns this component, which also acts as the marker the frame
/// system keys on.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3ExpansionTileParts {
    /// Clickable header row.
    pub header: Entity,
    /// Clipped body wrapper whose height is animated.
    pub body: Entity,
    /// Auto-height column that holds the children.
    pub content: Entity,
    /// Rotating chevron, when one is shown.
    pub icon: Option<Entity>,
    /// Title text node.
    pub title_text: Option<Entity>,
    /// Subtitle text node.
    pub subtitle_text: Option<Entity>,
    /// Header label column holding the title/subtitle pair or, with a
    /// header builder, the builder output (WP-21-4/E2).
    pub header_label: Entity,
    /// Host entity reparented into the header's leading slot (SURF-01),
    /// when [`Md3ExpansionTile::leading_entity`] was used.
    pub leading_entity: Option<Entity>,
    /// Host entity reparented into the header's trailing slot (SURF-01),
    /// when [`Md3ExpansionTile::trailing_entity`] was used.
    pub trailing_entity: Option<Entity>,
}

/// Re-runnable body-content recipe of an expansion tile (WP-21-4/E1/E2).
///
/// Flutter rebuilds the `children` widget list from the widget tree on
/// every expansion; the ECS equivalent is this closure, re-invoked
/// whenever a `maintain_state: false` body is rebuilt after a settled
/// collapse discarded the previous subtree.
///
/// Stored as an `Arc<dyn Fn>` (the foundation `OverlayChildBuilder`
/// precedent) so builders and the runtime config stay `Clone`.
#[derive(Clone)]
pub struct Md3ExpansionContentBuilder(
    pub Arc<dyn Fn(&mut ChildSpawnerCommands<'_>, &Md3Theme) + Send + Sync>,
);

impl std::fmt::Debug for Md3ExpansionContentBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Md3ExpansionContentBuilder")
            .finish_non_exhaustive()
    }
}

impl Md3ExpansionContentBuilder {
    /// Runs the recipe into `child`.
    pub fn spawn_into(&self, child: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
        (self.0)(child, theme);
    }
}

/// Re-runnable header recipe of an expansion tile (WP-21-4/E2).
///
/// Mirrors Flutter's `ExpansionPanelHeaderBuilder`
/// (`expansion_panel.dart:59`): called with the current `isExpanded`
/// state whenever the header is (re)built — at spawn and on every
/// toggle, including programmatic ones.
#[derive(Clone)]
pub struct Md3ExpansionHeaderBuilder(
    pub Arc<dyn Fn(bool, &mut ChildSpawnerCommands<'_>, &Md3Theme) + Send + Sync>,
);

impl std::fmt::Debug for Md3ExpansionHeaderBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Md3ExpansionHeaderBuilder")
            .finish_non_exhaustive()
    }
}

impl Md3ExpansionHeaderBuilder {
    /// Runs the recipe into `child` for the `expanded` state.
    pub fn spawn_into(
        &self,
        expanded: bool,
        child: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
    ) {
        (self.0)(expanded, child, theme);
    }
}

/// Runtime behaviour configuration of an expansion tile.
///
/// Installed on the tile root at spawn; the header/icon observers and the
/// frame system read it to implement `canTapOnHeader` (F55) and
/// `maintainState` (F52/WP-21-4/E1).
///
/// The body recipe (rows and/or content builder) is retained here only when
/// `maintain_state` is `false`, so a collapsed tile can rebuild its whole
/// body subtree on the next expansion exactly like Flutter recreates the
/// child subtree.
///
/// The header builder is always retained because the header rebuilds on
/// every toggle regardless of `maintain_state`.
#[derive(Component, Debug, Clone)]
pub struct Md3ExpansionTileConfig {
    /// Whether tapping the header toggles (icon-only when `false`).
    pub can_tap_on_header: bool,
    /// Whether body state survives collapse (Flutter `maintainState`).
    pub maintain_state: bool,
    /// Whether the trailing slot is a host glyph instead of the chevron.
    pub custom_trailing: bool,
    /// Tile-owned body rows, retained for rebuilds under `maintain_state: false`.
    pub body_rows: Vec<String>,
    /// Gap between body rows, for rebuilds.
    pub children_gap_dp: f32,
    /// Body-content recipe, retained for rebuilds under
    /// `maintain_state: false` (WP-21-4/E1).
    pub content_builder: Option<Md3ExpansionContentBuilder>,
    /// Header recipe, re-run on every expanded-state change (WP-21-4/E2).
    pub header_builder: Option<Md3ExpansionHeaderBuilder>,
    /// Expanded-state corner radii `[tl, tr, br, bl]` in dp
    /// (WP-27-2/F27, Flutter `shape`): the frame system lerps the
    /// root radius from [`Self::collapsed_shape_radii`] to these over
    /// the `easeOut` background/border tween
    /// (`expansion_tile.dart:703-717,816-830`).
    pub shape_radii: [f32; 4],
    /// Collapsed-state corner radii `[tl, tr, br, bl]` in dp
    /// (WP-27-2/F27, Flutter `collapsedShape`); defaults to the
    /// square tile (`[0; 4]`) like Flutter's transparent-border
    /// default shape.
    pub collapsed_shape_radii: [f32; 4],
    /// Header ink splash colour (WP-27-2/F27, Flutter
    /// `ExpansionTile.splashColor`, `expansion_tile.dart:433,653`):
    /// bound onto the header's pressed tint at spawn.
    pub splash_color: Option<Color>,
}

/// Marks the clickable header row of an expansion tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionTileHeader;

/// Marks the clipped body wrapper of an expansion tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionTileBody;

/// Marks the auto-height content column of an expansion tile.
///
/// Hosts attach custom children to this entity.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionTileContent;

/// Marks the rotating chevron of an expansion tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionTileIcon;

/// Marks an animatable text node of an expansion tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ExpansionTileText;

/// Emitted when an expansion tile starts expanding or collapsing.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3ExpansionChanged {
    /// The expansion-tile root entity.
    pub entity: Entity,
    /// The new expanded state.
    pub expanded: bool,
}

/// Builder for a Material Design 3 expansion tile.
///
/// ```ignore
/// Md3ExpansionTile::new("Details")
///     .subtitle("Tap to expand")
///     .child("First row")
///     .child("Second row")
///     .spawn(parent, theme);
/// ```
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3ExpansionTile {
    title: String,
    subtitle: Option<String>,
    leading: Option<String>,
    children: Vec<String>,
    initially_expanded: bool,
    show_trailing_icon: bool,
    icon_leading: bool,
    dense: bool,
    disabled: bool,
    tile_padding: Md3EdgeInsets,
    children_padding: Md3EdgeInsets,
    children_gap_dp: f32,
    duration_ms: u32,
    expand_curve: EasingCurve,
    collapse_curve: Option<EasingCurve>,
    pub(super) style: Md3ExpansionTileStyle,
    pub(super) style_explicit: bool,
    /// Whether the expanded background was set directly (wins over
    /// theme data; WP-27-2/F27 direct setters).
    pub(super) background_explicit: bool,
    /// Whether the collapsed background was set directly.
    pub(super) collapsed_background_explicit: bool,
    /// Expanded corner radii from `shape_dp`/`shape` (WP-27-2/F27).
    pub(super) shape_radii: Option<[f32; 4]>,
    /// Collapsed corner radii from `collapsed_shape_dp`/
    /// `collapsed_shape` (WP-27-2/F27).
    pub(super) collapsed_shape_radii: Option<[f32; 4]>,
    /// Header splash colour from `splash_color` (WP-27-2/F27).
    pub(super) splash_color: Option<Color>,
    theme_data: Option<Md3ExpansionTileThemeData>,
    content_height_dp: Option<f32>,
    can_tap_on_header: bool,
    maintain_state: bool,
    min_tile_height_dp: Option<f32>,
    expanded_alignment: Option<(f32, f32)>,
    expanded_cross_axis_alignment: Md3Align,
    trailing_glyph: Option<String>,
    pub(super) corner_radius_dp: Option<f32>,
    header_builder: Option<Md3ExpansionHeaderBuilder>,
    content_builder: Option<Md3ExpansionContentBuilder>,
    pub(super) leading_entity: Option<Entity>,
    pub(super) trailing_entity: Option<Entity>,
}

impl Md3ExpansionTile {
    /// Creates a collapsed expansion tile with a `56 dp` header.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            leading: None,
            children: Vec::new(),
            initially_expanded: false,
            show_trailing_icon: true,
            icon_leading: false,
            dense: false,
            disabled: false,
            tile_padding: Md3EdgeInsets::axes(0.0, EXPANSION_TILE_PADDING_DP),
            children_padding: Md3EdgeInsets::ZERO,
            // F51: Flutter's expanded body is an `Align(center)` with no
            // invented gap (`expansion_tile.dart:680-692`).
            children_gap_dp: 0.0,
            duration_ms: EXPANSION_TILE_DURATION_MS,
            expand_curve: EasingCurve::EaseIn,
            collapse_curve: None,
            style: Md3ExpansionTileStyle::default(),
            style_explicit: false,
            background_explicit: false,
            collapsed_background_explicit: false,
            shape_radii: None,
            collapsed_shape_radii: None,
            splash_color: None,
            theme_data: None,
            content_height_dp: None,
            can_tap_on_header: true,
            // WP-21-4/E1: Flutter's `ExpansionTile.maintainState`
            // defaults to `false` (`expansion_tile.dart:132`).
            maintain_state: false,
            min_tile_height_dp: None,
            expanded_alignment: None,
            expanded_cross_axis_alignment: Md3Align::Center,
            trailing_glyph: None,
            corner_radius_dp: None,
            header_builder: None,
            content_builder: None,
            leading_entity: None,
            trailing_entity: None,
        }
    }

    /// Sets the supporting subtitle below the title.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets the leading slot content.
    ///
    /// Flutter replaces the rotating chevron with a caller-supplied leading
    /// widget depending on `controlAffinity` (`expansion_tile.dart:1000-1030`).
    #[must_use]
    pub fn leading(mut self, leading: impl Into<String>) -> Self {
        self.leading = Some(leading.into());
        self
    }

    /// Appends one text row to the expandable body.
    #[must_use]
    pub fn child(mut self, child: impl Into<String>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Appends several text rows to the expandable body.
    #[must_use]
    pub fn children<I, S>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.children.extend(children.into_iter().map(Into::into));
        self
    }

    /// Sets the initial expanded state (`initiallyExpanded`, default `false`).
    #[must_use]
    pub const fn initially_expanded(mut self, initially_expanded: bool) -> Self {
        self.initially_expanded = initially_expanded;
        self
    }

    /// Shows or hides the default trailing chevron (`showTrailingIcon`).
    #[must_use]
    pub const fn show_trailing_icon(mut self, show_trailing_icon: bool) -> Self {
        self.show_trailing_icon = show_trailing_icon;
        self
    }

    /// Moves the default chevron to the leading edge (`controlAffinity`).
    #[must_use]
    pub const fn icon_leading(mut self, icon_leading: bool) -> Self {
        self.icon_leading = icon_leading;
        self
    }

    /// Uses the dense `48 dp` header height.
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Marks the tile as disabled.
    ///
    /// A disabled tile keeps its state machine but ignores pointer and keyboard
    /// activation, matching Flutter's `ListTile(enabled: false)`
    /// (`expansion_tile.dart:958-962`).
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the header padding (`tilePadding`).
    #[must_use]
    pub const fn tile_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.tile_padding = padding;
        self
    }

    /// Sets the padding around the expanded children (`childrenPadding`).
    #[must_use]
    pub const fn children_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.children_padding = padding;
        self
    }

    /// Sets the gap between expanded children in density-independent pixels.
    #[must_use]
    pub const fn children_gap(mut self, gap_dp: f32) -> Self {
        self.children_gap_dp = gap_dp;
        self
    }

    /// Overrides the expand/collapse duration in milliseconds.
    #[must_use]
    pub const fn duration_ms(mut self, duration_ms: u32) -> Self {
        self.duration_ms = duration_ms;
        self
    }

    /// Overrides the animation duration with a Material motion token.
    #[must_use]
    pub const fn duration_token(mut self, token: DurationToken) -> Self {
        self.duration_ms = token.millis();
        self
    }

    /// Sets the expand curve (`expansionAnimationStyle.curve`).
    ///
    /// Flutter defaults to `Curves.easeIn` (`expansion_tile.dart:283`,
    /// `_updateHeightFactorCurve`).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.expand_curve = curve;
        self
    }

    /// Sets a separate collapse curve (`reverseCurve`).
    #[must_use]
    pub const fn reverse_curve(mut self, curve: EasingCurve) -> Self {
        self.collapse_curve = Some(curve);
        self
    }

    /// Replaces the semantic colour roles.
    ///
    /// An explicit style wins over both the builder theme and
    /// `Md3Theme::expansion_tile_theme` as a whole (the style struct
    /// has no per-field optionality to fill).
    #[must_use]
    pub const fn style(mut self, style: Md3ExpansionTileStyle) -> Self {
        self.style = style;
        self.style_explicit = true;
        self
    }

    /// Sets the component-theme overrides (`ExpansionTileThemeData`,
    /// WP-24-5) resolved over `Md3Theme::expansion_tile_theme` and
    /// under an explicit [`Self::style`].
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3ExpansionTileThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Overrides the measured body height, for headless hosts without layout.
    #[must_use]
    pub const fn content_height(mut self, height_dp: f32) -> Self {
        self.content_height_dp = Some(height_dp);
        self
    }

    /// Sets whether tapping the header toggles the tile
    /// (`ExpansionPanelList.canTapOnHeader`, `expansion_panel.dart:395-469`).
    ///
    /// When `false`, only the trailing chevron button toggles; header
    /// activation is ignored (the chevron becomes its own button).
    #[must_use]
    pub const fn can_tap_on_header(mut self, can_tap: bool) -> Self {
        self.can_tap_on_header = can_tap;
        self
    }

    /// Sets whether body state survives collapse (`maintainState`,
    /// `expansion_tile.dart:132,872`).
    ///
    /// Defaults to `false`, like Flutter: once a collapse fully settles the
    /// *entire* body subtree is discarded — tile-owned rows and any
    /// host-attached or builder-spawned children alike — and rebuilt from the
    /// retained recipe (rows and/or [`Self::content_builder`]) on the next
    /// expansion (`expansible.dart:500-517`).
    ///
    /// Host-attached children without a recipe are not recreated. `true` keeps
    /// the subtree alive (hidden) across collapse.
    #[must_use]
    pub const fn maintain_state(mut self, maintain: bool) -> Self {
        self.maintain_state = maintain;
        self
    }

    /// Sets the header's target height in dp (`minTileHeight`,
    /// `expansion_tile.dart:663`).
    ///
    /// An explicit positive finite value replaces the subtitle/dense tier
    /// entirely (Flutter
    /// `_targetTileHeight = _minTileHeight ?? _defaultTileHeight`,
    /// `list_tile.dart:1503`), exactly like the crate's `ListTile` spec
    /// (`target_height_dp`).
    ///
    /// Taller content still grows the header past it because the header node
    /// carries it as a minimum height.
    #[must_use]
    pub const fn min_tile_height(mut self, height_dp: f32) -> Self {
        self.min_tile_height_dp = Some(height_dp);
        self
    }

    /// Sets the expanded body's alignment within the tile as a normalised
    /// `(x, y)` pair in `-1.0..=1.0` (`expandedAlignment`,
    /// `expansion_tile.dart`); the horizontal component places the body
    /// wrapper (`Start`/`Center`/`End` self-alignment).
    #[must_use]
    pub const fn expanded_alignment(mut self, alignment: (f32, f32)) -> Self {
        self.expanded_alignment = Some(alignment);
        self
    }

    /// Sets how body children align on the cross axis while expanded
    /// (`expandedCrossAxisAlignment`); defaults to `Center` (F51).
    #[must_use]
    pub const fn expanded_cross_axis_alignment(mut self, align: Md3Align) -> Self {
        self.expanded_cross_axis_alignment = align;
        self
    }

    /// Replaces the trailing chevron glyph with a host glyph string
    /// (custom trailing widget slot); the glyph does not rotate.
    #[must_use]
    pub fn trailing_glyph(mut self, glyph: impl Into<String>) -> Self {
        self.trailing_glyph = Some(glyph.into());
        self
    }

    /// Sets the tile corner radius in dp, applied to the root surface in
    /// both states (legacy unified `shape`/`collapsedShape` radius
    /// field; WP-27-2/F27 supersedes it for split radii — calling
    /// this last resets both states to the uniform radius).
    #[must_use]
    pub const fn corner_radius_dp(mut self, radius_dp: f32) -> Self {
        self.corner_radius_dp = Some(radius_dp);
        self.shape_radii = Some(shape_radii_uniform(radius_dp));
        self.collapsed_shape_radii = Some(shape_radii_uniform(radius_dp));
        self
    }

    /// Sets the body-content recipe (WP-21-4/E1/E2), replacing the
    /// string [`Self::child`] rows.
    ///
    /// The closure runs into the tile's content column at spawn (when the
    /// body is materialized) and again on every rebuild after a
    /// `maintain_state: false` collapse discarded the previous subtree,
    /// mirroring Flutter recreating `children` from the widget tree.
    ///
    /// It must therefore be re-runnable (`Fn`, not `FnOnce`); capturing
    /// builders work because it is stored as an `Arc<dyn Fn>`.
    #[must_use]
    pub fn content_builder<F>(mut self, builder: F) -> Self
    where
        F: Fn(&mut ChildSpawnerCommands<'_>, &Md3Theme) + Send + Sync + 'static,
    {
        self.content_builder = Some(Md3ExpansionContentBuilder(Arc::new(builder)));
        self
    }

    /// Installs a pre-wrapped content builder (panel-list path).
    pub(crate) fn content_builder_arc(mut self, builder: Md3ExpansionContentBuilder) -> Self {
        self.content_builder = Some(builder);
        self
    }

    /// Sets the header-content recipe (WP-21-4/E2), replacing the
    /// title/subtitle pair in the header label column.
    ///
    /// Mirrors Flutter's `ExpansionPanelHeaderBuilder`
    /// (`expansion_panel.dart:59,395`): the closure receives the current
    /// expanded state and runs at spawn and on every toggle (including
    /// programmatic ones). The builder's [`Md3A11yMeta`] label still
    /// comes from the title string given to [`Self::new`].
    #[must_use]
    pub fn header_builder<F>(mut self, builder: F) -> Self
    where
        F: Fn(bool, &mut ChildSpawnerCommands<'_>, &Md3Theme) + Send + Sync + 'static,
    {
        self.header_builder = Some(Md3ExpansionHeaderBuilder(Arc::new(builder)));
        self
    }

    /// Installs a pre-wrapped header builder (panel-list path).
    pub(crate) fn header_builder_arc(mut self, builder: Md3ExpansionHeaderBuilder) -> Self {
        self.header_builder = Some(builder);
        self
    }

    /// Returns the configured initial expanded state.
    #[must_use]
    pub const fn is_initially_expanded(&self) -> bool {
        self.initially_expanded
    }

    /// Spawns the tile as a child of `parent` and returns its root entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            title,
            subtitle,
            leading,
            children,
            initially_expanded,
            show_trailing_icon,
            icon_leading,
            dense,
            disabled,
            tile_padding,
            children_padding,
            children_gap_dp,
            duration_ms,
            expand_curve,
            collapse_curve,
            style,
            style_explicit,
            background_explicit,
            collapsed_background_explicit,
            shape_radii: shape_radii_field,
            collapsed_shape_radii: collapsed_shape_radii_field,
            splash_color: splash_color_field,
            theme_data,
            content_height_dp,
            can_tap_on_header,
            maintain_state,
            min_tile_height_dp,
            expanded_alignment,
            expanded_cross_axis_alignment,
            trailing_glyph,
            corner_radius_dp,
            header_builder,
            content_builder,
            leading_entity,
            trailing_entity,
        } = self;

        let collapse_curve = collapse_curve.unwrap_or(expand_curve);
        // WP-24-5: unless the host replaced the whole style, the
        // effective theme fields stamp the style copy the spawn
        // attaches (builder theme over `Md3Theme` field).
        let mut style = style;
        // WP-27-2/F27: theme shapes/splash capture + direct-setter
        // backgrounds win over the filled theme slots.
        let (theme_shape, theme_collapsed_shape, theme_splash_color) = if style_explicit {
            (None, None, None)
        } else {
            let theme_data = theme_data
                .unwrap_or_default()
                .filled_from_opt(theme.expansion_tile_theme.as_ref());
            if let Some(token) = theme_data.icon_color {
                style.icon_color = token;
            }
            if let Some(token) = theme_data.collapsed_icon_color {
                style.collapsed_icon_color = token;
            }
            if let Some(token) = theme_data.text_color {
                style.text_color = token;
            }
            if let Some(token) = theme_data.collapsed_text_color {
                style.collapsed_text_color = token;
            }
            if !background_explicit && let Some(token) = theme_data.background_color {
                style.background = Some(token);
            }
            if !collapsed_background_explicit
                && let Some(token) = theme_data.collapsed_background_color
            {
                style.collapsed_background = Some(token);
            }
            (
                theme_data.shape,
                theme_data.collapsed_shape,
                theme_data.splash_color,
            )
        };
        let splash_color = splash_color_field.or(theme_splash_color);
        let (shape_radii, collapsed_shape_radii) = resolve_expansion_shape_radii(
            shape_radii_field,
            collapsed_shape_radii_field,
            corner_radius_dp,
            theme_shape,
            theme_collapsed_shape,
        );
        let scheme = theme.color_scheme();
        let disabled_ink = scheme.on_surface.with_alpha(DISABLED_CONTENT_OPACITY);
        let mut state = Md3ExpansionTileState::with_duration(initially_expanded, duration_ms);
        state.expand_curve = expand_curve;
        state.collapse_curve = collapse_curve;
        state.factor.curve = expand_curve;
        state.content_height_dp = content_height_dp.unwrap_or(0.0).max(0.0);

        // The header height follows the ListTile tiers (subtitle-aware,
        // F50) unless an explicit `min_tile_height` replaces the tier
        // (`_targetTileHeight = _minTileHeight ?? _defaultTileHeight`,
        // `list_tile.dart:1503`); non-positive or non-finite overrides
        // fall back to the tier, mirroring the ListTile spec repair.
        let header_height = if let Some(min_height) = min_tile_height_dp
            && min_height.is_finite()
            && min_height > 0.0
        {
            min_height
        } else {
            expansion_header_height_dp(dense, subtitle.is_some())
        };

        let a11y = Md3A11yMeta::new(Md3A11yRole::Button)
            .with_label(title.clone())
            .with_expanded(initially_expanded)
            .with_description(expansion_hint(&theme.locale, initially_expanded));

        let mut root = parent.spawn((
            state,
            style,
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                // Flutter always draws a 1 dp transparent border in the
                // collapsed shape, so the border never changes the layout
                // height (`expansion_tile.dart:1146-1175`): the shape carries
                // top and bottom borders only (no side borders), and the
                // border-box height stacks header + borders (56 + 1 + 1 =
                // 58 dp collapsed), matching Flutter's tile height.
                border: UiRect::new(
                    Val::ZERO,
                    Val::ZERO,
                    Val::Px(EXPANSION_TILE_BORDER_THICKNESS_DP),
                    Val::Px(EXPANSION_TILE_BORDER_THICKNESS_DP),
                ),
                // WP-27-2/F27: the spawn-state shape (expanded or
                // collapsed radii per corner); the frame system
                // lerps between the two on every toggle.
                border_radius: expansion_border_radius(if initially_expanded {
                    shape_radii
                } else {
                    collapsed_shape_radii
                }),
                ..Node::default()
            },
            Md3LayoutSpec {
                width: Md3SizeMode::Percent(100.0),
                direction: Md3Direction::Column,
                align: Md3Align::Stretch,
                ..Md3LayoutSpec::default()
            },
        ));

        let root_entity = root.id();
        let mut header = Entity::PLACEHOLDER;
        let mut body = Entity::PLACEHOLDER;
        let mut content = Entity::PLACEHOLDER;
        let mut header_label = Entity::PLACEHOLDER;
        let mut icon = None;
        let mut title_text = None;
        let mut subtitle_text = None;

        // SURF-01: entity slots win over the string slots and the chevron
        // in their position (`expansion_slots::expansion_slot_plan`).
        let plan = expansion_slot_plan(
            icon_leading,
            show_trailing_icon,
            leading_entity.is_some(),
            trailing_entity.is_some(),
        );
        let eff_leading = plan
            .use_leading_text
            .then_some(leading.as_deref())
            .flatten();
        let eff_trailing = plan
            .use_trailing_glyph
            .then_some(trailing_glyph.as_deref())
            .flatten();

        root.with_children(|child| {
            let (header_entity, icon_entity, title_entity, subtitle_entity, header_label_entity) =
                spawn_expansion_header(
                    child,
                    theme,
                    a11y,
                    disabled,
                    disabled_ink,
                    header_height,
                    tile_padding,
                    plan.icon_leading,
                    eff_leading,
                    &title,
                    subtitle.as_deref(),
                    plan.show_trailing_icon,
                    style.text_color,
                    can_tap_on_header,
                    eff_trailing,
                    header_builder.as_ref(),
                    initially_expanded,
                    splash_color,
                );
            header = header_entity;
            header_label = header_label_entity;
            icon = icon_entity;
            title_text = title_entity;
            subtitle_text = subtitle_entity;

            reparent_expansion_slots(
                child,
                header_entity,
                leading_entity,
                trailing_entity,
                plan,
                eff_leading.is_some(),
            );

            // F52/WP-21-4/E1: with `maintain_state: false` (the Flutter
            // default) a collapsed tile materializes no body content yet;
            // the expand observer rebuilds it from the config recipe
            // retained below.
            let spawn_rows = maintain_state || initially_expanded;
            let (body_entity, content_entity) = spawn_expansion_body(
                child,
                theme,
                initially_expanded,
                children_gap_dp,
                children_padding,
                &children,
                spawn_rows,
                expanded_cross_axis_alignment,
                expanded_alignment,
                content_builder.as_ref(),
            );
            body = body_entity;
            content = content_entity;
        });

        root.insert(Md3ExpansionTileParts {
            header,
            body,
            content,
            icon,
            title_text,
            subtitle_text,
            header_label,
            leading_entity,
            trailing_entity,
        });
        root.insert(Md3ExpansionTileConfig {
            can_tap_on_header,
            maintain_state,
            // Only a spawned chevron carrying a host glyph is custom; an
            // entity slot suppresses that icon, so it stays rotatable.
            custom_trailing: icon.is_some() && eff_trailing.is_some(),
            body_rows: if maintain_state {
                Vec::new()
            } else {
                children.clone()
            },
            children_gap_dp,
            content_builder: if maintain_state {
                None
            } else {
                content_builder.clone()
            },
            header_builder: header_builder.clone(),
            shape_radii,
            collapsed_shape_radii,
            splash_color,
        });

        if disabled {
            root.insert(Md3Disabled);
        }

        root_entity
    }
}

/// Observer that toggles the owning tile when its header is activated.
///
/// With `can_tap_on_header: false` header activation is ignored; only the
/// chevron button ([`on_md3_expansion_icon_activated`]) toggles (F55).
pub(super) fn on_md3_expansion_tile_activated(
    activate: On<Activate>,
    headers: Query<&Md3ExpansionTileHeader>,
    parents: Query<&ChildOf>,
    tiles: Query<&mut Md3ExpansionTileState>,
    configs: Query<&Md3ExpansionTileConfig>,
    parts: Query<&Md3ExpansionTileParts>,
    contents: Query<&Children>,
    disabled: Query<(), With<Md3Disabled>>,
    theme: Option<Res<Md3Theme>>,
    commands: Commands,
) {
    let header = activate.entity;
    if headers.get(header).is_err() || disabled.contains(header) {
        return;
    }
    let Ok(parent) = parents.get(header) else {
        return;
    };
    let tile = parent.parent();
    if let Ok(config) = configs.get(tile)
        && !config.can_tap_on_header
    {
        return;
    }
    toggle_expansion_tile(
        tile,
        tiles,
        configs,
        parts,
        contents,
        theme.as_deref(),
        commands,
    );
}

/// Observer that toggles the owning tile when its chevron button is
/// activated (the `can_tap_on_header: false` path, F55).
pub(super) fn on_md3_expansion_icon_activated(
    activate: On<Activate>,
    icons: Query<&Md3ExpansionTileIcon>,
    parents: Query<&ChildOf>,
    tiles: Query<&mut Md3ExpansionTileState>,
    configs: Query<&Md3ExpansionTileConfig>,
    parts: Query<&Md3ExpansionTileParts>,
    contents: Query<&Children>,
    disabled: Query<(), With<Md3Disabled>>,
    theme: Option<Res<Md3Theme>>,
    commands: Commands,
) {
    let icon = activate.entity;
    if icons.get(icon).is_err() {
        return;
    }
    // Icon -> header -> tile root.
    let Ok(header_parent) = parents.get(icon) else {
        return;
    };
    let Ok(tile_parent) = parents.get(header_parent.parent()) else {
        return;
    };
    let tile = tile_parent.parent();
    if disabled.contains(tile) {
        return;
    }
    toggle_expansion_tile(
        tile,
        tiles,
        configs,
        parts,
        contents,
        theme.as_deref(),
        commands,
    );
}

/// Advances every expansion tile and mirrors its state into the node tree.
///
/// The measured body height comes from the previous layout pass's
/// `ComputedNode` (this system runs in `Update`, before layout), so a
/// content resize is picked up one frame later — the same lag every
/// `ComputedNode` reader in the crate has. Moving this step to a
/// post-layout schedule is a core scheduling decision.
///
/// The body height follows the measured content height times the eased factor;
/// once fully expanded the wrapper switches back to `Val::Auto` so late content
/// changes stay visible. Under Reduced Motion the factor snaps in the first
/// frame and the body collapses to `Display::None` immediately.
///
/// `TickerMode` gate (WP-27-3/C-L16, ANIM-15): tiles under a
/// disabled gate accrue their factor without any node writes
/// (including the maintain-state body discard) and jump to the
/// wall-clock factor on re-enable.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "frame system over the tile subtree plus maintain-state cleanup queries"
)]
pub fn step_md3_expansion_tiles_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut tiles: Query<(
        Entity,
        &mut Md3ExpansionTileState,
        &Md3ExpansionTileParts,
        &Md3ExpansionTileStyle,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
        Option<&Md3Disabled>,
        Option<&Md3ExpansionTileConfig>,
    )>,
    mut bodies: Query<&mut Node, (With<Md3ExpansionTileBody>, Without<Md3ExpansionTileParts>)>,
    mut icons: Query<
        (&mut UiTransform, &mut TextColor),
        (With<Md3ExpansionTileIcon>, Without<Md3ExpansionTileText>),
    >,
    mut texts: Query<&mut TextColor, (With<Md3ExpansionTileText>, Without<Md3ExpansionTileIcon>)>,
    mut a11y: Query<&mut Md3A11yMeta>,
    computed: Query<&bevy::ui::ComputedNode>,
    contents: Query<&Children>,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let dt = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let settle_epsilon = 1e-4;

    for (entity, mut state, parts, style, mut background, mut border, mut node, disabled, config) in
        &mut tiles
    {
        // `TickerMode` gate (WP-27-3/C-L16, ANIM-15): accrue the
        // height factor's clock, but write nothing (body height,
        // chevron, colours, maintain-state cleanup) until
        // re-enabled — the resume frame paints the wall-clock
        // factor in one step.
        if !ticker_gate.allows(entity) {
            state.advance_muted(dt, reduced_motion);
            continue;
        }
        let _ = state.advance(dt, reduced_motion);
        if let Ok(measured) = computed.get(parts.content) {
            let height = measured.size().y * measured.inverse_scale_factor();
            if height > 0.0 {
                state.content_height_dp = height;
            }
        }

        let factor = state.height_factor();
        let expanded = state.expanded;

        // WP-27-2/F27: lerp the root corner radii between the
        // collapsed and expanded shapes on the same `easeOut` leg
        // as the background/border tween
        // (`expansion_tile.dart:703-717`); pure geometry, so it
        // runs even disabled or without a theme resource.
        if let Some(config) = config {
            let eased_out = EasingCurve::EaseOut.ease(factor);
            let next_radius = expansion_border_radius(lerp_expansion_radii(
                config.collapsed_shape_radii,
                config.shape_radii,
                eased_out,
            ));
            if node.border_radius != next_radius {
                node.border_radius = next_radius;
            }
        }

        if let Ok(mut body) = bodies.get_mut(parts.body) {
            if factor <= settle_epsilon && !expanded {
                if body.display != Display::None {
                    body.display = Display::None;
                }
                if body.height != Val::Px(0.0) {
                    body.height = Val::Px(0.0);
                }
            } else {
                if body.display != Display::Flex {
                    body.display = Display::Flex;
                }
                let next = if factor >= 1.0 - settle_epsilon {
                    Val::Auto
                } else {
                    Val::Px((state.content_height_dp * factor).max(0.0))
                };
                if body.height != next {
                    body.height = next;
                }
            }
        }

        // F52/WP-21-4/E1: with `maintain_state: false`, the *entire* body
        // subtree is discarded once the collapse settles — tile-owned
        // rows, builder output, and host-attached children alike
        // (`expansible.dart:500-517` removes the body when closed). The
        // toggle observer rebuilds from the retained recipe on the
        // next expansion; host-attached children without a recipe are
        // not recreated.
        if !expanded
            && factor <= settle_epsilon
            && config.is_some_and(|config| !config.maintain_state)
            && let Ok(children) = contents.get(parts.content)
        {
            for child in children.iter().copied() {
                commands.entity(child).despawn();
            }
        }

        // A disabled tile keeps Flutter's dimmed `onSurface` 38 % content and
        // never animates to the enabled roles.
        if disabled.is_none()
            && let Some(scheme) = scheme
        {
            if let Some(icon) = parts.icon
                && let Ok((mut transform, mut color)) = icons.get_mut(icon)
            {
                // A host trailing glyph does not rotate like the chevron.
                if !config.is_some_and(|config| config.custom_trailing) {
                    let rotation = state.icon_rotation();
                    if transform.rotation != rotation {
                        transform.rotation = rotation;
                    }
                }
                let expected = scheme
                    .color(style.collapsed_icon_color)
                    .mix(&scheme.color(style.icon_color), factor);
                if color.0 != expected {
                    color.0 = expected;
                }
            }

            if let Some(entity) = parts.title_text {
                let expected = scheme
                    .color(style.collapsed_text_color)
                    .mix(&scheme.color(style.text_color), factor);
                if let Ok(mut color) = texts.get_mut(entity)
                    && color.0 != expected
                {
                    color.0 = expected;
                }
            }
            if let Some(entity) = parts.subtitle_text {
                let expected = scheme.color(SemanticToken::OnSurfaceVariant);
                if let Ok(mut color) = texts.get_mut(entity)
                    && color.0 != expected
                {
                    color.0 = expected;
                }
            }

            // Flutter tweens the background and the top/bottom border with
            // `Curves.easeOut` (`expansion_tile.dart:696-717`).
            let eased_out = EasingCurve::EaseOut.ease(factor);
            let from = style
                .collapsed_background
                .map_or(Color::NONE, |token| scheme.color(token));
            let to = style
                .background
                .map_or(Color::NONE, |token| scheme.color(token));
            let next_background = from.mix(&to, eased_out);
            if background.0 != next_background {
                background.0 = next_background;
            }
            let next_border = Color::NONE.mix(&scheme.color(style.border_color), eased_out);
            if border.top != next_border || border.bottom != next_border {
                border.top = next_border;
                border.bottom = next_border;
                border.left = Color::NONE;
                border.right = Color::NONE;
            }
        }

        if let Ok(mut meta) = a11y.get_mut(parts.header)
            && meta.expanded != Some(expanded)
        {
            meta.expanded = Some(expanded);
            // F53: keep the localised semantics hint in step with the state.
            if let Some(theme) = theme.as_deref() {
                meta.description = Some(expansion_hint(&theme.locale, expanded).to_owned());
                // WP-21-4/E2: a header builder re-runs on every
                // expanded-state change (Flutter invokes
                // `headerBuilder(context, isExpanded)` on each build,
                // `expansion_panel.dart:395`). Keying on the semantics
                // meta covers programmatic toggles (radio siblings,
                // direct state mutation) that never pass the observers.
                if let Some(builder) = config.and_then(|config| config.header_builder.as_ref()) {
                    let old_children: Vec<Entity> = contents.get(parts.header_label).map_or_else(
                        |_| Vec::new(),
                        |children| children.iter().copied().collect(),
                    );
                    rebuild_expansion_header(
                        &mut commands,
                        parts.header_label,
                        builder,
                        expanded,
                        theme,
                        &old_children,
                    );
                }
            }
        }
    }
}

/// Emits [`Md3ExpansionChanged`] for `entity` after a programmatic toggle.
///
/// Observing the event is enough for hosts that update their own state: the
/// function only forwards the notification and never mutates the tile.
pub fn notify_expansion(commands: &mut Commands, entity: Entity, expanded: bool) {
    commands.trigger(Md3ExpansionChanged { entity, expanded });
}

/// Spawns a collapsed expansion tile with the default Material configuration.
#[must_use]
pub fn md_expansion_tile(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    title: impl Into<String>,
) -> Entity {
    Md3ExpansionTile::new(title).spawn(parent, theme)
}

/// Resolves the transition duration of an expansion tile under Reduced Motion.
///
/// Flutter's `MediaQuery.disableAnimations` collapses the animation; the crate
/// additionally resolves the token so a host can render an immediate state.
#[must_use]
pub const fn expansion_duration_seconds(reduced_motion: bool) -> f32 {
    MotionTokens::effective_secs(DurationToken::Short4, reduced_motion)
}

// The panel list lives in `expansion_panel_list`; re-exported here so the
// historical `expansion::*` paths for its public types keep working.
pub use super::expansion_panel_list::{
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING, EXPANSION_PANEL_GAP_DP, Md3ExpansionPanel,
    Md3ExpansionPanelGap, Md3ExpansionPanelGroup, Md3ExpansionPanelHeaderPadding,
    Md3ExpansionPanelIdentity, Md3ExpansionPanelList, md_expansion_panel_list,
    sync_expansion_panel_gaps_system,
};
