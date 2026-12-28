//! Card variants and builder.

use crate::components::containment::{
    directional_padding, insets_to_rect, shape_to_border_radius, size_mode_to_val, spawn_text,
    spawn_text_tinted,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{
    Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3Overflow, Md3SizeMode,
};
use crate::core::states::Md3Disabled;
use crate::effects::state_layer::{INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3StateLayerFade};
use crate::effects::{Md3MaxSplashes, Md3RippleState, Md3StackedHighlights};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3CardThemeData;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::shape::{ShapeSpec, ThemeShape};
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color, srgb_matched_color,
};
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeContext};
use crate::foundations::typography::TypeScaleToken;
use bevy::color::Color;
use bevy::ecs::bundle::{Bundle, NoBundleEffect};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, BorderColor, FlexDirection, InteractionDisabled, Node,
    Overflow, PositionType, UiRect, Val,
};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::numeric::non_negative_or;

/// Corner radius of Material Design 3 cards.
pub const CARD_CORNER_RADIUS_DP: f32 = 12.0;

/// Outer margin around a Material Design 3 card.
const CARD_MARGIN_DP: f32 = 4.0;

/// Sanitises every edge of a directional card margin.
const fn sanitized_margin(margin: Md3EdgeInsets) -> Md3EdgeInsets {
    Md3EdgeInsets::new(
        non_negative_or(margin.top, 0.0),
        non_negative_or(margin.right, 0.0),
        non_negative_or(margin.bottom, 0.0),
        non_negative_or(margin.left, 0.0),
    )
}

/// Visual variant of a Material Design 3 card.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CardVariant {
    /// Raised card with a level-1 shadow and a low surface tier.
    #[default]
    Elevated,
    /// Filled card without a shadow and with the highest surface tier.
    Filled,
    /// Outlined card with a transparent interior and an outline border.
    Outlined,
}

impl Md3CardVariant {
    /// Every card variant in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Elevated, Self::Filled, Self::Outlined];

    /// Background role used by this variant.
    ///
    /// These are Flutter's exact M3 component defaults (`card.dart:304-383`):
    /// elevated `surfaceContainerLow`, filled `surfaceContainerHighest`,
    /// outlined `surface`.
    ///
    /// The spawn binds the role through the exact (non-escalating) token path
    /// (WP-21-1/D1), so the outlined card's `surface` is never raised to a
    /// container tier by the card's own [`ThemeContext::Card`].
    #[must_use]
    pub const fn background_token(self) -> SemanticToken {
        match self {
            Self::Elevated => SemanticToken::SurfaceContainerLow,
            Self::Filled => SemanticToken::SurfaceContainerHighest,
            Self::Outlined => SemanticToken::Surface,
        }
    }

    /// Elevation level used by this variant.
    #[must_use]
    pub const fn elevation(self) -> ElevationLevel {
        match self {
            Self::Elevated => ElevationLevel::Level1,
            Self::Filled | Self::Outlined => ElevationLevel::Level0,
        }
    }

    /// Border role used by this variant, or `None` when the variant is borderless.
    #[must_use]
    pub const fn border_token(self) -> Option<SemanticToken> {
        match self {
            Self::Outlined => Some(SemanticToken::OutlineVariant),
            Self::Elevated | Self::Filled => None,
        }
    }

    /// Returns `true` for [`Self::Outlined`].
    #[must_use]
    pub const fn is_outlined(self) -> bool {
        matches!(self, Self::Outlined)
    }
}

/// How a card clips content that overflows its shape.
///
/// Mirrors Flutter's `Card.clipBehavior` (`card.dart:206-208`): every M3
/// variant defaults to `Clip.none` there (`_CardDefaultsM3.clipBehavior`,
/// `card.dart:304,339,374`), so [`Self::Visible`] is the default here too and
/// overflowing content paints outside the card bounds.
///
/// The clipping variants are explicit opt-ins: the node keeps `bevy_ui`'s
/// rectangular `Overflow::clip()` bound and additionally paints foundation
/// corner-cutout occluders along the shape's rounded corners
/// ([`spawn_shape_clip_occluders`](bevy_ui_foundation::spawn_shape_clip_occluders)),
/// so content bleeding into the corners is cut along the arc rather than at
/// the rectangle.
///
/// [`Self::Clip`] is the historical name of the hard-edge shape clip and
/// behaves exactly like [`Self::HardEdge`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CardClipBehavior {
    /// Clip content to the card shape with a hard edge (Flutter
    /// `Clip.hardEdge`).
    HardEdge,
    /// Clip content to the card shape with anti-aliased edges (Flutter
    /// `Clip.antiAlias`); the foundation occluder shader already blends
    /// its arc edge over one pixel, so this paints the same as
    /// [`Self::HardEdge`] today and is kept distinct for parity.
    AntiAlias,
    /// Legacy alias of [`Self::HardEdge`], retained for source
    /// compatibility with the pre-shape-clip clipped default.
    Clip,
    /// Let content paint outside the card bounds (Flutter `Clip.none`,
    /// the default).
    #[default]
    Visible,
}

impl Md3CardClipBehavior {
    /// Returns `true` when content is clipped to the card shape.
    #[must_use]
    pub const fn clips(self) -> bool {
        matches!(self, Self::HardEdge | Self::AntiAlias | Self::Clip)
    }

    /// `bevy_ui` overflow value for this behaviour.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::HardEdge | Self::AntiAlias | Self::Clip => Overflow::clip(),
            Self::Visible => Overflow::visible(),
        }
    }

    /// Backend-neutral overflow value for this behaviour.
    #[must_use]
    pub const fn layout_overflow(self) -> Md3Overflow {
        match self {
            Self::HardEdge | Self::AntiAlias | Self::Clip => Md3Overflow::Clip,
            Self::Visible => Md3Overflow::Visible,
        }
    }
}

/// Marker carried by the border-on-foreground overlay child of an
/// outlined card (Flutter `borderOnForeground: true`, `card.dart:202`).
///
/// The overlay is the 1 dp outline painted above the card's content as
/// a separate absolutely-positioned child instead of the card node's
/// own border. Hosts/tests find it through this marker; it never
/// intercepts picking.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3CardBorderOverlay;

/// Builder for a Material Design 3 card.
///
/// `A` is an optional caller-defined action `Component` attached to the
/// spawned card. Leaving it at the default `()` spawns a non-interactive card
/// unless [`Self::interactive`] is enabled.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "interactive/disabled/semantic_container/border_on_foreground mirror independent Flutter Card options"
)]
pub struct Md3Card<A: Bundle<Effect: NoBundleEffect> = ()> {
    variant: Md3CardVariant,
    width: Md3SizeMode,
    height: Md3SizeMode,
    // `Option` so the two spawn paths can resolve their own defaults:
    // the string-convenience [`Self::spawn`] keeps the crate's historical
    // 16 dp padding / 12 dp gap, while the generic-child
    // [`Self::spawn_with_content`] (Flutter's `Card(child:)`,
    // `card.dart:90`) defaults to no inner padding and no gap — an
    // explicit [`Self::padding`] / [`Self::gap`] call wins on both paths.
    padding: Option<Md3EdgeInsets>,
    gap_dp: Option<f32>,
    shape: Option<ShapeSpec>,
    shadow_color: Option<Color>,
    theme_data: Option<Md3CardThemeData>,
    interactive: bool,
    disabled: bool,
    title: Option<String>,
    supporting: Option<String>,
    action: Option<A>,
    clip_behavior: Option<Md3CardClipBehavior>,
    clip_backdrop_color: Option<Color>,
    surface_tint_color: Option<Color>,
    border_on_foreground: bool,
    color_token: Option<SemanticToken>,
    color: Option<Color>,
    elevation: Option<ThemeElevation>,
    margin: Option<Md3EdgeInsets>,
    semantic_container: bool,
}

impl<A: Bundle<Effect: NoBundleEffect>> Md3Card<A> {
    /// Creates an elevated card with a 4 dp outer margin and a 12 dp
    /// corner radius.
    ///
    /// Inner padding/gap resolve per spawn path (see the field docs):
    ///
    /// - [`Self::spawn`] (string convenience) defaults to 16 dp padding and a
    ///   12 dp gap, the crate's historical title/supporting layout.
    /// - [`Self::spawn_with_content`] (generic child) defaults to zero padding
    ///   and zero gap, exactly like Flutter's `Card(child:)`, whose `Material`
    ///   surface carries no inner padding (`card.dart:90,253-267`).
    ///
    /// An explicit [`Self::padding`] / [`Self::gap`] call wins on both paths.
    ///
    /// The width is content-sized ([`Md3SizeMode::Fit`]) and content paints
    /// outside the card bounds ([`Md3CardClipBehavior::Visible`]), matching
    /// Flutter's `Card` (`card.dart:253-270` sizes to its child; the M3
    /// `clipBehavior` defaults to `Clip.none`, `card.dart:304`).
    ///
    /// A card that should span its parent opts in with
    /// `.width(Md3SizeMode::Percent(100.0))`; hosts that relied on the
    /// historical clipped default opt in with
    /// `.clip_behavior(Md3CardClipBehavior::Clip)`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            variant: Md3CardVariant::Elevated,
            width: Md3SizeMode::Fit,
            height: Md3SizeMode::Fit,
            padding: None,
            gap_dp: None,
            shape: None,
            shadow_color: None,
            theme_data: None,
            interactive: false,
            disabled: false,
            title: None,
            supporting: None,
            action: None,
            clip_behavior: None,
            clip_backdrop_color: None,
            surface_tint_color: None,
            border_on_foreground: true,
            color_token: None,
            color: None,
            elevation: None,
            margin: None,
            semantic_container: true,
        }
    }

    /// Selects the visual variant.
    #[must_use]
    pub const fn variant(mut self, variant: Md3CardVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the card width request.
    #[must_use]
    pub const fn width(mut self, width: Md3SizeMode) -> Self {
        self.width = width;
        self
    }

    /// Sets the card height request.
    #[must_use]
    pub const fn height(mut self, height: Md3SizeMode) -> Self {
        self.height = height;
        self
    }

    /// Sets the inner padding (wins over both spawn-path defaults).
    #[must_use]
    pub const fn padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the gap between card children in density-independent pixels
    /// (wins over both spawn-path defaults).
    #[must_use]
    pub const fn gap(mut self, gap_dp: f32) -> Self {
        self.gap_dp = Some(gap_dp);
        self
    }

    /// Overrides the card corner geometry.
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Sets the shadow colour painted under the card
    /// (`CardThemeData.shadowColor`, `card_theme.dart:253`).
    ///
    /// Wins over [`Self::theme_data`]'s shadow colour; unset, the
    /// elevation runtime falls back to the scheme shadow role.
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Sets the component-theme overrides (`CardThemeData`,
    /// `card_theme.dart:247-265`) resolved under every explicit builder
    /// parameter (`widget > theme > M3 defaults`, WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3CardThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets how content overflowing the card shape is clipped
    /// (Flutter `clipBehavior`, `card.dart:206-208`; the default is
    /// [`Md3CardClipBehavior::Visible`], Flutter's `Clip.none`). The
    /// theme's `clipBehavior` (`CardThemeData.clipBehavior`,
    /// `card_theme.dart:247`) resolves underneath this call.
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: Md3CardClipBehavior) -> Self {
        self.clip_behavior = Some(clip_behavior);
        self
    }

    /// Sets the colour painted outside the card's rounded corners when
    /// a shape-clip behaviour cuts content bleeding into them (the
    /// foundation corner-occluder backdrop).
    ///
    /// Flutter's renderer clips to the shape against whatever paints
    /// behind the card, so this has no Flutter counterpart: unset, the
    /// occluders assume the colour scheme's `surface` role (the typical
    /// scaffold background a card sits on). Set it when the card rests
    /// on a differently coloured parent so the corner cut blends in.
    #[must_use]
    pub const fn clip_backdrop_color(mut self, color: Color) -> Self {
        self.clip_backdrop_color = Some(color);
        self
    }

    /// Overrides the surface tint colour composited over the card fill
    /// at the elevation-derived opacity (Flutter `surfaceTintColor`,
    /// `card.dart:176,261-262`; M3 defaults to transparent, i.e. no
    /// tint).
    ///
    /// Resolution is widget > `theme_data` >
    /// `Md3Theme.card_theme.surfaceTintColor` > none, and the tint is
    /// applied through [`apply_surface_tint`] at the card's resolved
    /// elevation, exactly like Flutter's `ElevationOverlay`.
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.surface_tint_color = Some(color);
        self
    }

    /// Sets whether the outlined card's border paints in front of its
    /// content (Flutter `borderOnForeground`, default `true`,
    /// `card.dart:87,202`).
    ///
    /// `true` spawns the 1 dp outline as a separate absolutely
    /// positioned overlay child ([`Md3CardBorderOverlay`], spawned
    /// last, `Pickable::IGNORE`) above the content; `false` keeps the
    /// historical `Node.border` on the card surface itself, behind the
    /// children. Only the outlined variant carries a border either way.
    #[must_use]
    pub const fn border_on_foreground(mut self, border_on_foreground: bool) -> Self {
        self.border_on_foreground = border_on_foreground;
        self
    }

    /// Overrides the card fill with a semantic colour token
    /// (Flutter `Card.color` resolved through the theme).
    #[must_use]
    pub const fn color_token(mut self, token: SemanticToken) -> Self {
        self.color_token = Some(token);
        self
    }

    /// Overrides the card fill with an explicit colour (Flutter `Card.color`).
    ///
    /// Takes precedence over [`Self::color_token`]; a disabled card with an
    /// explicit colour keeps it (the disabled tint only applies to the
    /// variant default).
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the card elevation level (Flutter `Card.elevation`,
    /// mapped onto the level-based [`ThemeElevation`] system).
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Overrides the card elevation with a continuous height in
    /// density-independent pixels (Flutter `Card.elevation`,
    /// `card.dart:185` — a free `double`, so in-between heights such as
    /// 2, 4, or 10 dp bind exactly through [`ThemeElevation::at_dp`]
    /// instead of snapping to the nearest M3 rung).
    ///
    /// Wins over [`Self::elevation`] / theme data when called last;
    /// non-finite or negative values collapse to 0 dp.
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Overrides the outer margin in density-independent pixels
    /// (Flutter `Card.margin`, default 4 dp). Non-finite or negative values
    /// collapse to the 4 dp default.
    #[must_use]
    pub const fn margin_dp(mut self, margin_dp: f32) -> Self {
        self.margin = Some(Md3EdgeInsets::all(
            if margin_dp.is_finite() && margin_dp >= 0.0 {
                margin_dp
            } else {
                CARD_MARGIN_DP
            },
        ));
        self
    }

    /// Overrides the outer margin with per-edge insets (Flutter
    /// `Card.margin` as an `EdgeInsetsGeometry`, `card.dart:210-217`).
    ///
    /// The horizontal fields are reading-direction edges: `left` is the
    /// start inset and `right` the end inset, so an RTL theme swaps them
    /// onto the physical right/left margins (the `directional_padding`
    /// pattern the divider uses).
    ///
    /// Negative or non-finite edges collapse to `0.0`. Takes precedence
    /// over [`Self::margin_dp`] when called last.
    #[must_use]
    pub const fn margin(mut self, margin: Md3EdgeInsets) -> Self {
        self.margin = Some(sanitized_margin(margin));
        self
    }

    /// Sets whether the card is a single semantic container (Flutter
    /// `Card.semanticContainer`, default `true`, `card.dart:91`): `true`
    /// merges child semantics into the card node, `false` keeps child
    /// nodes explicit.
    #[must_use]
    pub const fn semantic_container(mut self, semantic_container: bool) -> Self {
        self.semantic_container = semantic_container;
        self
    }

    /// Enables or disables interaction feedback for the card.
    #[must_use]
    pub const fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Marks the card as disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds a headline text child using the title-medium type scale.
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

    /// Attaches a caller-defined action component.
    #[must_use]
    pub fn action(mut self, action: A) -> Self {
        self.action = Some(action);
        self
    }

    /// Spawns the card as a child of `parent` and returns its entity.
    ///
    /// This is the string-convenience path: without an explicit
    /// [`Self::padding`]/[`Self::gap`] the surface carries the crate's
    /// historical 16 dp padding and 12 dp gap around the
    /// title/supporting text children. Hosts modelling Flutter's
    /// `Card(child:)` use [`Self::spawn_with_content`] instead, whose
    /// generic child receives no inner padding by default.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_with_content_inner(parent, theme, false, |_, _| {})
    }

    /// Spawns the card under `parent`, resolving the theme from the
    /// nearest [`ThemeScope`](crate::foundations::theme_scope::ThemeScope)
    /// at or above `parent`.
    ///
    /// This is the WP-26-11/MAT-02 spawn obligation: the
    /// `ChildSpawnerCommands` path cannot read the ancestor scope, so hosts
    /// with `World` access resolve it here. `fallback` is the global theme
    /// used outside every scope.
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> Entity {
        let theme =
            crate::foundations::theme_scope::theme_for_spawn_parent(world, parent, fallback);
        let mut card = Entity::PLACEHOLDER;
        {
            let mut commands = world.commands();
            commands.entity(parent).with_children(|child| {
                card = self.spawn(child, &theme);
            });
        }
        world.flush();
        card
    }

    /// Spawns the card like [`Self::spawn`] and additionally runs
    /// `content` inside the surface, after the title/supporting text
    /// sections.
    ///
    /// This is the generic-child path behind Flutter's `Card(child:)`
    /// (`card.dart:90`): the closure receives the surface's child spawner
    /// plus the card entity itself, mirroring
    /// [`Md3Dialog::spawn_with_content`](super::Md3Dialog::spawn_with_content).
    ///
    /// Like a Flutter `Card` child it receives **no inner padding and no gap
    /// by default** — the `Material` surface in `card.dart` builds its child
    /// bare — so hosts pad their subtree themselves. An explicit
    /// [`Self::padding`]/[`Self::gap`] call applies to the whole surface on
    /// this path too.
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

    /// Shared spawn body for [`Self::spawn`] / [`Self::spawn_with_content`].
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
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
            variant,
            width,
            height,
            padding,
            gap_dp,
            shape,
            shadow_color,
            theme_data,
            interactive,
            disabled,
            title,
            supporting,
            action,
            clip_behavior,
            clip_backdrop_color,
            surface_tint_color,
            border_on_foreground,
            color_token,
            color,
            elevation,
            margin,
            semantic_container,
        } = self;

        let scheme = theme.color_scheme();
        // WP-20-1/F03 + WP-24-5: widget parameter > builder theme >
        // `Md3Theme.card_theme` > M3 default, mirroring Flutter's
        // `Card` resolution against `CardThemeData`
        // (`card_theme.dart:247-265`, `card.dart`).
        // WP-26-11/MAT-01+MAT-02: stamp the builder-layer theme +
        // explicitness for the runtime binding repaint (shape/
        // elevation were spawn snapshots until now).
        let builder_theme_data = theme_data.unwrap_or_default();
        let builder_shape = builder_theme_data.shape;
        let builder_elevation = builder_theme_data.elevation;
        let builder_elevation_dp = builder_theme_data.elevation_dp;
        let shape_from_theme = shape.is_none();
        let elevation_from_theme = elevation.is_none() && !disabled;
        let theme_data = builder_theme_data.filled_from_opt(theme.card_theme.as_ref());
        let spawn_interaction = Md3InteractionState {
            disabled,
            ..Md3InteractionState::new()
        };
        let shape = shape
            .or(theme_data.shape)
            .unwrap_or_else(|| ShapeSpec::symmetrical(CARD_CORNER_RADIUS_DP));
        // F03: the generic-child path (Flutter `Card(child:)`,
        // `card.dart:90`) carries no inner padding/gap; the string
        // convenience path keeps the historical 16 dp / 12 dp layout.
        let (padding, gap_dp) = if has_custom_content {
            (
                padding.unwrap_or(Md3EdgeInsets::ZERO),
                gap_dp.unwrap_or(0.0),
            )
        } else {
            (
                padding.unwrap_or_else(|| Md3EdgeInsets::all(16.0)),
                gap_dp.unwrap_or(12.0),
            )
        };
        // WP-27-2/F30: the continuous theme double wins over its
        // level alias inside the filled theme.
        let elevation = elevation
            .or_else(|| theme_data.elevation_dp.map(ThemeElevation::at_dp))
            .or_else(|| theme_data.elevation.map(ThemeElevation::new));
        // WP-27-1/F04+F05: tint and clip resolve widget > builder theme
        // > `Md3Theme.card_theme` > Flutter defaults (transparent tint,
        // `Clip.none`), mirroring `card.dart:261-266`.
        let surface_tint_color = surface_tint_color.or(theme_data.surface_tint_color);
        let clip_behavior = clip_behavior
            .or(theme_data.clip_behavior)
            .unwrap_or_default();
        let shadow_color = shadow_color.or(theme_data.shadow_color);
        let margin = margin.or_else(|| theme_data.margin.map(sanitized_margin));
        let variant_token = variant.background_token();
        let background_token = color_token
            .or_else(|| {
                resolve_state_property(None, theme_data.color.as_ref(), spawn_interaction).copied()
            })
            .unwrap_or(variant_token);
        let effective_margin = margin.unwrap_or_else(|| Md3EdgeInsets::all(CARD_MARGIN_DP));
        // WP-27-1/F04: `surfaceTintColor` resolves above and composites
        // over the fill below at the resolved elevation's M3 opacity.
        // M3 disabled card: `onSurface` container at 12 %, outlined cards
        // keep a 12 % `onSurface` border, content at 38 %
        // (m3.material.io/components/cards/specs › Disabled; the Flutter
        // `Card` itself has no `enabled` flag, so the tokens come from the
        // M3 card state layer). An explicit colour is the fill the tint
        // composites over.
        let background = match color {
            Some(explicit) => explicit,
            None if disabled => disabled_color(&scheme, DISABLED_CONTAINER_OPACITY),
            // WP-21-1/D1: the card fill is a final M3 component default and
            // paints its exact token (outlined `surface`, `card.dart:383`);
            // `ThemeContext::Card` escalation is for generic subtree
            // bindings only, so spawn and sync agree on the exact role.
            None => scheme.color(background_token),
        };
        // Flutter composites the tint over the resolved fill at the
        // elevation opacity (`card.dart:261-262`, `ElevationOverlay`):
        // a disabled card sits at elevation 0, so its opacity is 0 and
        // the tint is a no-op there, like the transparent default.
        let tint_elevation_dp = elevation.map_or_else(
            || {
                if disabled {
                    ElevationLevel::Level0.dp()
                } else {
                    variant.elevation().dp()
                }
            },
            ThemeElevation::dp,
        );
        let background = apply_surface_tint(background, surface_tint_color, tint_elevation_dp);
        // Disabled content sits on the card fill itself, so it re-solves
        // over `background` (the 12 % disabled container by default)
        // instead of the scheme surface.
        let disabled_content =
            srgb_matched_color(scheme.on_surface, background, DISABLED_CONTENT_OPACITY);
        let border_token = variant.border_token();
        let border = if disabled {
            disabled_color(&scheme, DISABLED_CONTAINER_OPACITY)
        } else {
            scheme.color(border_token.unwrap_or(SemanticToken::OutlineVariant))
        };
        let interactive = interactive || action.is_some();
        // An explicit `width: 100 %` card that also carries a horizontal
        // Material margin is laid out with an intrinsic width and
        // `align_self: stretch`; the layout spec must mirror that so the
        // `bevy_ui` bridge does not write `width: 100 %` back onto the node.
        // The content-sized default (`Fit`) never takes this path: it
        // keeps `align_self: Auto` and sizes to its content like Flutter's
        // `Card` (`card.dart:253-270`).
        let full_bleed_width = matches!(
            width,
            Md3SizeMode::Percent(percent) if (percent - 100.0).abs() < f32::EPSILON
        ) && (effective_margin.left + effective_margin.right) > 0.0;
        let layout_width = if full_bleed_width {
            Md3SizeMode::Fit
        } else {
            width
        };

        let mut a11y = Md3A11yMeta::new(if interactive {
            Md3A11yRole::Button
        } else {
            Md3A11yRole::Generic
        });
        if let Some(headline) = &title {
            a11y = a11y.with_label(headline.clone());
        }
        // Flutter wraps the card in `Semantics(container: semanticContainer)`
        // plus an inner `Semantics(explicitChildNodes: !semanticContainer)`
        // (`card.dart:253-267`); the foundation projection carries the
        // container flag onto `SemanticsProperties::container`.
        a11y.semantic_container = Some(semantic_container);

        let mut node = Node {
            width: if full_bleed_width {
                // Flutter wraps the card surface in `EdgeInsets.all(4)`
                // (`card.dart` › `Card` default margin). Resolving `100 %`
                // against the parent and then adding the margin would overflow
                // the parent by 8 dp, so the full-width case stretches across
                // the cross axis with `align_self` and lets flexbox subtract
                // the margins.
                Val::Auto
            } else {
                size_mode_to_val(width)
            },
            height: size_mode_to_val(height),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            align_self: if full_bleed_width {
                AlignSelf::Stretch
            } else {
                AlignSelf::Auto
            },
            padding: insets_to_rect(padding),
            row_gap: Val::Px(gap_dp),
            border_radius: shape_to_border_radius(shape),
            // The margin's horizontal fields are reading-direction edges
            // (`start`/`end`): in RTL the start margin is the physical
            // right margin, mirroring Flutter's `EdgeInsetsDirectional`
            // resolution for `Card.margin` (`card.dart:210-217`).
            margin: directional_padding(
                theme.direction,
                effective_margin.left,
                effective_margin.top,
                effective_margin.right,
                effective_margin.bottom,
            ),
            overflow: clip_behavior.overflow(),
            ..Node::default()
        };
        // WP-27-1/F04: with `borderOnForeground` (the Flutter default)
        // the outline paints from the overlay child spawned below;
        // only the behind-content form writes `Node.border` here.
        if border_token.is_some() && !border_on_foreground {
            node.border = UiRect::all(Val::Px(1.0));
        }

        let mut entity = parent.spawn((
            ThemeContext::Card,
            ThemeShape(shape),
            elevation.unwrap_or_else(|| {
                ThemeElevation::new(if disabled {
                    ElevationLevel::Level0
                } else {
                    variant.elevation()
                })
            }),
            BackgroundColor(background),
            Md3LayoutSpec {
                width: layout_width,
                height,
                direction: Md3Direction::Column,
                gap_dp,
                padding,
                align: Md3Align::Stretch,
                overflow: clip_behavior.layout_overflow(),
                ..Md3LayoutSpec::default()
            },
            node,
            a11y,
        ));

        // A composited tint is a spawn snapshot: the exact-token binding
        // would repaint the untinted fill on the next theme sync, so it
        // is only stamped when no tint (or the no-op transparent tint)
        // applies — the AppBar precedent.
        if !disabled && color.is_none() && surface_tint_color.is_none_or(|tint| tint == Color::NONE)
        {
            entity.insert(ThemeBackgroundColor::new(background_token).exact());
        }

        if let Some(shadow_color) = shadow_color {
            entity.insert(ThemeShadowColor::new(shadow_color));
        }

        entity.insert(super::shape_sync::Md3CardThemeSource {
            builder_shape,
            builder_elevation,
            builder_elevation_dp,
            shape_from_theme,
            elevation_from_theme,
            default_shape: ShapeSpec::symmetrical(CARD_CORNER_RADIUS_DP),
            default_elevation: if disabled {
                ElevationLevel::Level0
            } else {
                variant.elevation()
            },
            disabled_tint_background: disabled && color.is_none(),
        });

        if border_token.is_some() && !border_on_foreground {
            entity.insert(BorderColor::all(border));
            if !disabled {
                entity.insert(ThemeBorderColor::new(SemanticToken::OutlineVariant));
            }
        }

        if interactive {
            entity.insert((
                Button,
                PickingInteraction::default(),
                Md3InteractionState::new(),
                // An interactive card is an `InkWell` surface: Flutter's
                // `Card` itself paints no hover (`card.dart`), and a host
                // `InkWell` inside it falls back to `ThemeData.hoverColor`
                // at 4 % (`ink_well.dart`, `theme_data.dart:468`) and
                // `ThemeData.focusColor` at 12 % (`theme_data.dart:467`) —
                // not the 8 %/10 % button state layers.
                Md3StateLayerFade::default()
                    .with_hover_alpha(INK_WELL_HOVER_ALPHA)
                    .with_focus_alpha(INK_WELL_FOCUS_ALPHA)
                    .with_plain_ink_well(true),
                // Flutter paints hover/focus/pressed as separate
                // InkHighlights (`ink_well.dart:842-850`); the pressed grey
                // is ThemeData.highlightColor (theme_data.dart:501).
                Md3StackedHighlights::plain(),
                Md3MaxSplashes::DEFAULT,
                Md3RippleState {
                    base_token: if disabled {
                        SemanticToken::OnSurface
                    } else {
                        background_token
                    },
                    // The 12 % disabled tint is painted by `BackgroundColor`;
                    // a transparent material base avoids compositing it twice.
                    base_alpha: if disabled { 0.0 } else { 1.0 },
                    ..Md3RippleState::new(background_token)
                }
                .with_corner_radii_array(shape.radii()),
            ));
            // M3 cards: an interactive card is a single focus target. Flutter's
            // `Card` wraps its `InkWell` in a `Focus` node; Bevy's tab traversal
            // keys off `TabIndex`
            // (`bevy_input_focus-0.20.1/src/tab_navigation.rs:184`).
            if !disabled {
                entity.insert((TabIndex(0), Md3FocusRing::new()));
            }
        }

        if disabled {
            entity.insert((
                Md3Disabled,
                InteractionDisabled,
                Md3InteractionState {
                    disabled: true,
                    ..Md3InteractionState::default()
                },
            ));
        }

        if let Some(action) = action {
            entity.insert(action);
        }

        let card_entity = entity.id();
        if title.is_some() || supporting.is_some() || has_custom_content {
            entity.with_children(move |child| {
                if let Some(title) = title {
                    if disabled {
                        spawn_text_tinted(
                            child,
                            theme,
                            title,
                            disabled_content,
                            TypeScaleToken::TitleMedium,
                        );
                    } else {
                        spawn_text(
                            child,
                            theme,
                            title,
                            SemanticToken::OnSurface,
                            TypeScaleToken::TitleMedium,
                        );
                    }
                }
                if let Some(supporting) = supporting {
                    if disabled {
                        spawn_text_tinted(
                            child,
                            theme,
                            supporting,
                            disabled_content,
                            TypeScaleToken::BodyMedium,
                        );
                    } else {
                        spawn_text(
                            child,
                            theme,
                            supporting,
                            SemanticToken::OnSurfaceVariant,
                            TypeScaleToken::BodyMedium,
                        );
                    }
                }
                if has_custom_content {
                    content(child, card_entity);
                }
            });
        }

        // WP-27-1/F05: a clipping behaviour keeps the rectangular
        // `Overflow::clip()` bound and adds foundation corner-cutout
        // occluders so content bleeding into the corners is cut along
        // the shape arc. The backdrop defaults to the scheme `surface`
        // (the typical scaffold fill behind a card); hosts on another
        // parent fill override it via `clip_backdrop_color`.
        if clip_behavior.clips() {
            let backdrop =
                clip_backdrop_color.unwrap_or_else(|| scheme.color(SemanticToken::Surface));
            bevy_ui_foundation::spawn_shape_clip_occluders(
                entity.commands_mut(),
                card_entity,
                shape.radii(),
                backdrop,
            );
        }

        // WP-27-1/F04: `borderOnForeground` paints the outline above
        // the content as the last child — an inset-0 absolute node
        // carrying the 1 dp border, the shape radius (kept live by the
        // same `ThemeShape` sync as the surface), and the border token
        // binding when not disabled. It never intercepts picking and
        // takes no part in layout.
        if border_token.is_some() && border_on_foreground {
            entity.with_children(|child| {
                let mut overlay = child.spawn((
                    Md3CardBorderOverlay,
                    ThemeShape(shape),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: shape_to_border_radius(shape),
                        ..Node::default()
                    },
                    BorderColor::all(border),
                    Pickable::IGNORE,
                ));
                if !disabled {
                    overlay.insert(ThemeBorderColor::new(SemanticToken::OutlineVariant));
                }
            });
        }

        entity.id()
    }
}

impl<A: Bundle<Effect: NoBundleEffect>> Default for Md3Card<A> {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns an elevated card with the default Material Design 3 configuration.
#[must_use]
pub fn md_card(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3Card::<()>::new().spawn(parent, theme)
}
