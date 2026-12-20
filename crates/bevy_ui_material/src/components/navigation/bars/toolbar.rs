//! Expressive toolbar styles, specification, builder, and spawn.

use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, ComputedNode, FlexDirection, JustifyContent, Node,
    Overflow, PositionType, UiRect, Val,
};

use super::foreground::queue_foreground_role;
use crate::components::actions::Md3ActionPaintedSurface;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_rest::Md3BottomAppBarThemeData;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::safe_area_sync::{Md3SafeAreaPolicy, sanitize_safe_area_inset};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};

/// Height of a docked toolbar in density-independent pixels.
///
/// Matches Flutter's M3 `BottomAppBar`, which is 80 dp high.
pub const TOOLBAR_DOCKED_HEIGHT_DP: f32 = 80.0;
/// Diameter of the standard FAB docked into a toolbar, in density-independent
/// pixels.
pub const TOOLBAR_DOCKED_FAB_SIZE_DP: f32 = 56.0;
/// Minimum margin between a docked FAB and the trailing edge, in
/// density-independent pixels.
pub const TOOLBAR_DOCKED_FAB_MARGIN_DP: f32 = 16.0;
/// Width of a vertically oriented floating toolbar in density-independent pixels.
pub const TOOLBAR_FLOATING_VERTICAL_WIDTH_DP: f32 = 56.0;
/// Corner radius of a floating toolbar in density-independent pixels.
pub const TOOLBAR_FLOATING_RADIUS_DP: f32 = 16.0;
/// Padding of a floating toolbar in density-independent pixels.
///
/// A floating strip is 56 dp thick around 40 dp items, so the padding is
/// 8 dp on every side (the Flutter gallery's `_floatingToolbar` builds the
/// same strip with `EdgeInsets.all(8)`). Docked toolbars keep the wider
/// 16 dp horizontal / 12 dp vertical padding that centres their 56 dp items
/// in the 80 dp bar. Applying the docked padding to a floating vertical
/// toolbar instead made it 8 dp taller than the reference strip
/// (2 x (12 - 8) dp of vertical padding).
pub const TOOLBAR_FLOATING_PADDING_DP: f32 = 8.0;

/// The colour treatment of an expressive toolbar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ToolbarStyle {
    /// Neutral surface container with `OnSurface` content.
    #[default]
    Standard,
    /// High-emphasis primary container with `OnPrimaryContainer` content.
    Vibrant,
}

impl Md3ToolbarStyle {
    /// Every toolbar style in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Vibrant];

    /// Returns the container role for this style.
    #[must_use]
    pub const fn background_token(self) -> SemanticToken {
        match self {
            Self::Standard => SemanticToken::SurfaceContainer,
            Self::Vibrant => SemanticToken::PrimaryContainer,
        }
    }

    /// Returns the content role for icons and labels.
    #[must_use]
    pub const fn foreground_token(self) -> SemanticToken {
        match self {
            Self::Standard => SemanticToken::OnSurface,
            Self::Vibrant => SemanticToken::OnPrimaryContainer,
        }
    }
}

/// Placement of a Material Design 3 expressive toolbar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ToolbarVariant {
    /// Attached to the bottom edge of the content.
    #[default]
    Docked,
    /// Detached and raised above the content.
    Floating,
}

impl Md3ToolbarVariant {
    /// Every toolbar placement in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Docked, Self::Floating];

    /// Returns `true` for [`Self::Floating`].
    #[must_use]
    pub const fn is_floating(self) -> bool {
        matches!(self, Self::Floating)
    }

    /// Returns the elevation applied to the toolbar.
    ///
    /// WP-3 (N-08): a docked `BottomAppBar` is tonal only — Flutter sets
    /// `shadowColor: Colors.transparent` (`bottom_app_bar.dart:330-333`),
    /// so the docked default is [`ElevationLevel::Level0`] with the tonal
    /// container token. The floating placement keeps a real shadow at
    /// [`ElevationLevel::Level2`]; explicit elevation stays opt-in via
    /// `Md3Toolbar::elevation`.
    #[must_use]
    pub const fn elevation(self) -> ElevationLevel {
        match self {
            Self::Docked => ElevationLevel::Level0,
            Self::Floating => ElevationLevel::Level2,
        }
    }
}

/// Orientation of a floating toolbar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ToolbarOrientation {
    /// Items flow from left to right.
    #[default]
    Horizontal,
    /// Items flow from top to bottom.
    Vertical,
}

impl Md3ToolbarOrientation {
    /// Every orientation in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Horizontal, Self::Vertical];

    /// Returns `true` for [`Self::Vertical`].
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Vertical)
    }
}

/// Resolved configuration of a Material Design 3 toolbar.
///
/// The component is attached to every spawned toolbar so applications and
/// adaptive scaffolds can inspect the active placement, style, and orientation
/// without duplicating builder state.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ToolbarSpec {
    /// Docked or floating placement.
    pub variant: Md3ToolbarVariant,
    /// Standard or vibrant colour treatment.
    pub style: Md3ToolbarStyle,
    /// Horizontal or vertical item flow.
    pub orientation: Md3ToolbarOrientation,
}

impl Md3ToolbarSpec {
    /// Creates a toolbar configuration.
    #[must_use]
    pub const fn new(
        variant: Md3ToolbarVariant,
        style: Md3ToolbarStyle,
        orientation: Md3ToolbarOrientation,
    ) -> Self {
        Self {
            variant,
            style,
            orientation,
        }
    }

    /// Returns the container role for the configured style.
    #[must_use]
    pub const fn background_token(self) -> SemanticToken {
        self.style.background_token()
    }

    /// Returns the content role for the configured style.
    #[must_use]
    pub const fn foreground_token(self) -> SemanticToken {
        self.style.foreground_token()
    }

    /// Returns the elevation for the configured placement.
    #[must_use]
    pub const fn elevation(self) -> ElevationLevel {
        self.variant.elevation()
    }

    /// Returns `true` when the toolbar floats above the content.
    #[must_use]
    pub const fn is_floating(self) -> bool {
        self.variant.is_floating()
    }

    /// Returns the toolbar height in density-independent pixels.
    ///
    /// Vertical toolbars are sized along the width axis instead; callers can
    /// use [`Self::width_dp`] for that case.
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        match self.variant {
            Md3ToolbarVariant::Docked => TOOLBAR_DOCKED_HEIGHT_DP,
            Md3ToolbarVariant::Floating => TOOLBAR_FLOATING_VERTICAL_WIDTH_DP,
        }
    }

    /// Returns the toolbar width in density-independent pixels for vertical
    /// placements.
    #[must_use]
    pub const fn width_dp(self) -> f32 {
        match self.variant {
            Md3ToolbarVariant::Docked => TOOLBAR_DOCKED_HEIGHT_DP,
            Md3ToolbarVariant::Floating => TOOLBAR_FLOATING_VERTICAL_WIDTH_DP,
        }
    }
}

/// Fluent builder for a Material Design 3 expressive toolbar.
///
/// The toolbar supersedes the deprecated bottom app bar. Docked toolbars are
/// full-width and unrounded, floating toolbars are raised, rounded, and can be
/// laid out horizontally or vertically.
///
/// A docked, horizontal toolbar can host a FAB through [`Self::fab`], which
/// places it on the trailing edge so it straddles the top edge of the bar — the
/// Material "bottom app bar with FAB" pattern. Because Bevy UI cannot cut a
/// circular notch out of a rectangle, no notch is rendered behind the FAB.
pub struct Md3Toolbar<A: Bundle = ()> {
    spec: Md3ToolbarSpec,
    items: Vec<Entity>,
    fab: Option<Entity>,
    elevation: Option<ElevationLevel>,
    fab_margin_dp: f32,
    maintain_bottom: bool,
    bottom_inset_dp: Option<f32>,
    start_inset_dp: Option<f32>,
    theme_data: Option<Md3BottomAppBarThemeData>,
    overflow: Option<Overflow>,
    action: A,
}

impl Md3Toolbar<()> {
    /// Creates a docked, standard, horizontal toolbar.
    #[must_use]
    pub fn new() -> Self {
        Self {
            spec: Md3ToolbarSpec::default(),
            items: Vec::new(),
            fab: None,
            elevation: None,
            fab_margin_dp: TOOLBAR_DOCKED_FAB_MARGIN_DP,
            maintain_bottom: true,
            bottom_inset_dp: None,
            start_inset_dp: None,
            theme_data: None,
            overflow: None,
            action: (),
        }
    }
}

impl Default for Md3Toolbar<()> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Bundle> Md3Toolbar<A> {
    /// Selects the toolbar placement.
    #[must_use]
    pub const fn variant(mut self, variant: Md3ToolbarVariant) -> Self {
        self.spec.variant = variant;
        self
    }

    /// Selects the standard or vibrant colour treatment.
    #[must_use]
    pub const fn style(mut self, style: Md3ToolbarStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Selects the horizontal or vertical item flow.
    #[must_use]
    pub const fn orientation(mut self, orientation: Md3ToolbarOrientation) -> Self {
        self.spec.orientation = orientation;
        self
    }

    /// Adds an item entity to the toolbar.
    #[must_use]
    pub fn item(mut self, entity: Entity) -> Self {
        self.items.push(entity);
        self
    }

    /// Docks a FAB entity into the toolbar.
    ///
    /// Docked, horizontal toolbars render the FAB in a trailing slot that
    /// straddles the top edge; the slot is tuned for the standard 56 dp FAB.
    /// Floating and vertical toolbars place it as a regular item so the layout
    /// stays intact.
    #[must_use]
    pub const fn fab(mut self, fab: Entity) -> Self {
        self.fab = Some(fab);
        self
    }

    /// Overrides the toolbar elevation (WP-3, N-08).
    ///
    /// The docked default is tonal [`ElevationLevel::Level0`]; passing
    /// e.g. `Level1` opts back into a real shadow.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Sets the bottom-app-bar theme overrides
    /// (`BottomAppBarThemeData`, WP-26-11/MAT-01) resolved under
    /// `Md3Theme::bottom_app_bar_theme` and the explicit
    /// [`Self::elevation`] setter.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3BottomAppBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the docked FAB's margin from the trailing edge in dp
    /// (Flutter's `notchMargin` analogue for the slot position).
    ///
    /// Default 16 dp ([`TOOLBAR_DOCKED_FAB_MARGIN_DP`]); negative or
    /// non-finite values sanitise to `0.0`.
    #[must_use]
    pub fn fab_margin_dp(mut self, margin_dp: f32) -> Self {
        self.fab_margin_dp = if margin_dp.is_finite() && margin_dp > 0.0 {
            margin_dp
        } else {
            0.0
        };
        self
    }

    /// Sets whether a docked horizontal toolbar avoids the bottom
    /// system inset (`BottomAppBar`'s `SafeArea`,
    /// `material/bottom_app_bar.dart:230`; default `true` here).
    ///
    /// The maintained inset grows the 80 dp bar height and becomes
    /// bottom padding. Floating toolbars float above the content
    /// and never maintain an edge unless an inset is pinned with
    /// [`Self::bottom_inset_dp`] or [`Self::start_inset_dp`];
    /// docked vertical toolbars maintain the start edge instead
    /// (see [`Self::start_inset_dp`]).
    #[must_use]
    pub const fn maintain_bottom(mut self, maintain: bool) -> Self {
        self.maintain_bottom = maintain;
        self
    }

    /// Pins a hard bottom inset in `dp` instead of reading the
    /// viewport (docked horizontal toolbars; also the explicit
    /// opt-in for floating ones).
    ///
    /// The value wins over `Md3ViewportContext.safe_area.bottom`
    /// and also applies when no viewport context exists; negative
    /// or non-finite values sanitise to `0.0`.
    #[must_use]
    pub const fn bottom_inset_dp(mut self, inset_dp: f32) -> Self {
        self.bottom_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Pins a hard start-edge inset in `dp` instead of reading the
    /// viewport, and maintains the start edge.
    ///
    /// For a vertical toolbar the inset grows the fixed width
    /// (the rail-side analogue of Flutter's `SafeArea` in
    /// `BottomAppBar`, `material/bottom_app_bar.dart:230`):
    /// docked vertical toolbars always maintain the start edge,
    /// floating vertical ones only when this setter is used.
    /// Horizontal toolbars ignore it.
    /// Negative or non-finite values sanitise to `0.0`.
    #[must_use]
    pub const fn start_inset_dp(mut self, inset_dp: f32) -> Self {
        self.start_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Sets the root node overflow (`clipBehavior` routing for
    /// [`super::Md3BottomAppBar`], which composes on a docked toolbar).
    #[must_use]
    pub(crate) const fn with_overflow(mut self, overflow: Overflow) -> Self {
        self.overflow = Some(overflow);
        self
    }

    /// Replaces the action bundle attached to the toolbar root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3Toolbar<B> {
        let Self {
            spec,
            items,
            fab,
            elevation,
            fab_margin_dp,
            maintain_bottom,
            bottom_inset_dp,
            start_inset_dp,
            theme_data,
            overflow,
            ..
        } = self;
        Md3Toolbar {
            spec,
            items,
            fab,
            elevation,
            fab_margin_dp,
            maintain_bottom,
            bottom_inset_dp,
            start_inset_dp,
            theme_data,
            overflow,
            action,
        }
    }

    /// Spawns the toolbar as a child of `parent` and returns its entity.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            spec,
            items,
            fab,
            elevation,
            fab_margin_dp,
            maintain_bottom,
            bottom_inset_dp,
            start_inset_dp,
            theme_data,
            overflow,
            action,
        } = self;
        let scheme = theme.color_scheme();
        // WP-26-11/MAT-01: builder `BottomAppBarThemeData` over
        // `Md3Theme.bottom_app_bar_theme`, under the explicit
        // elevation setter.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.bottom_app_bar_theme.as_ref());
        let background = theme_data.color.unwrap_or_else(|| spec.background_token());
        let fallback_radius = if spec.is_floating() {
            TOOLBAR_FLOATING_RADIUS_DP
        } else {
            0.0
        };
        let border_radius = theme_data.shape.map_or_else(
            || BorderRadius::all(Val::Px(fallback_radius)),
            |shape| {
                let [top_left, top_right, bottom_right, bottom_left] = shape.radii();
                let corner = |radius: f32| {
                    if radius.is_finite() && radius >= 0.0 {
                        radius
                    } else {
                        fallback_radius
                    }
                };
                BorderRadius::px(
                    corner(top_left),
                    corner(top_right),
                    corner(bottom_right),
                    corner(bottom_left),
                )
            },
        );
        let docked_height_dp = theme_data
            .height_dp
            .filter(|height| height.is_finite() && *height > 0.0)
            .unwrap_or(TOOLBAR_DOCKED_HEIGHT_DP);
        let (width, height) = match (spec.variant, spec.orientation) {
            (Md3ToolbarVariant::Docked, Md3ToolbarOrientation::Horizontal) => {
                (Val::Percent(100.0), Val::Px(docked_height_dp))
            }
            (Md3ToolbarVariant::Docked, Md3ToolbarOrientation::Vertical) => {
                (Val::Px(docked_height_dp), Val::Percent(100.0))
            }
            (Md3ToolbarVariant::Floating, Md3ToolbarOrientation::Horizontal) => {
                (Val::Auto, Val::Px(spec.height_dp()))
            }
            (Md3ToolbarVariant::Floating, Md3ToolbarOrientation::Vertical) => {
                (Val::Px(spec.width_dp()), Val::Auto)
            }
        };

        // Floating strips pad their 40 dp items by 8 dp on every side;
        // docked bars centre 56 dp items in 80 dp with 16/12 dp padding.
        // A themed `BottomAppBarThemeData.padding` replaces both.
        let padding = theme_data.padding.map_or_else(
            || {
                if spec.is_floating() {
                    UiRect::axes(
                        Val::Px(TOOLBAR_FLOATING_PADDING_DP),
                        Val::Px(TOOLBAR_FLOATING_PADDING_DP),
                    )
                } else {
                    UiRect::axes(Val::Px(16.0), Val::Px(12.0))
                }
            },
            |insets| UiRect {
                left: Val::Px(insets.left),
                right: Val::Px(insets.right),
                top: Val::Px(insets.top),
                bottom: Val::Px(insets.bottom),
            },
        );
        let elevation_binding = elevation.map_or_else(
            || {
                theme_data.elevation_dp.map_or_else(
                    || {
                        ThemeElevation::new(
                            theme_data.elevation.unwrap_or_else(|| spec.elevation()),
                        )
                    },
                    ThemeElevation::at_dp,
                )
            },
            ThemeElevation::new,
        );

        let mut root = parent.spawn((
            Md3ToolbarMarker,
            spec,
            Md3A11yMeta::new(Md3A11yRole::Generic)
                .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Toolbar)),
            Node {
                width,
                height,
                min_height: Val::Px(TOOLBAR_FLOATING_VERTICAL_WIDTH_DP),
                padding,
                flex_direction: if spec.orientation.is_vertical() {
                    FlexDirection::Column
                } else {
                    FlexDirection::Row
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                border_radius,
                overflow: overflow.unwrap_or_default(),
                ..Default::default()
            },
            BackgroundColor(apply_surface_tint(
                scheme.color(background),
                theme_data.surface_tint_color,
                elevation_binding.dp(),
            )),
            ThemeBackgroundColor::new(background),
            elevation_binding,
            action,
        ));
        if theme_data.surface_tint_color.is_some() {
            root.remove::<ThemeBackgroundColor>();
        }
        if let Some(shadow_color) = theme_data.shadow_color {
            root.insert(ThemeShadowColor::new(shadow_color));
        }
        let owner = root.id();

        // Safe area by placement: docked horizontal bars maintain
        // the bottom (`BottomAppBar`'s `SafeArea`,
        // `material/bottom_app_bar.dart:230`), vertical bars the
        // start edge by width. Floating bars float above the
        // content and only maintain an edge a setter pinned.
        let vertical = spec.orientation.is_vertical();
        let safe_area_policy = if vertical {
            if !spec.is_floating() || start_inset_dp.is_some() {
                let mut policy =
                    Md3SafeAreaPolicy::start_offset().start_on_left(!theme.direction.is_rtl());
                if let Some(inset) = start_inset_dp {
                    policy = policy.start_inset_dp(inset);
                }
                Some(policy)
            } else {
                None
            }
        } else if bottom_inset_dp.is_some() || (maintain_bottom && !spec.is_floating()) {
            let mut policy = Md3SafeAreaPolicy::bottom_bar().maintain_bottom(maintain_bottom);
            if let Some(inset) = bottom_inset_dp {
                policy = policy.bottom_inset_dp(inset);
            }
            Some(policy)
        } else {
            None
        };
        if let Some(policy) = safe_area_policy {
            root.insert(policy);
        }

        for entity in &items {
            root.add_child(*entity);
        }

        // The expressive toolbar owns its content role: standard toolbars use
        // `onSurface`, vibrant toolbars `onPrimaryContainer`
        // (`Md3ToolbarStyle::foreground_token`). Items are spawned by the
        // caller, so the role is applied to every icon/label descendant after
        // the hierarchy is attached.
        {
            let token = spec.foreground_token();
            let color = scheme.color(token);
            queue_foreground_role(&mut root.commands(), &items, token, color);
        }

        let docked_fab = fab.filter(|_| {
            spec.variant == Md3ToolbarVariant::Docked
                && spec.orientation == Md3ToolbarOrientation::Horizontal
        });
        if let Some(fab) = fab.filter(|_| docked_fab.is_none()) {
            root.add_child(fab);
        }
        if let Some(fab) = docked_fab {
            root.with_children(|bar| {
                // Offset the slot by the FAB radius so its centre sits exactly on
                // the top edge of the bar, like Flutter's
                // `FloatingActionButtonLocation.endDocked`.
                let slot = bar
                    .spawn((
                        Md3ToolbarFabSlot,
                        Node {
                            position_type: PositionType::Absolute,
                            // `endDocked` is the trailing edge: right in
                            // LTR, left in RTL.
                            left: if theme.direction.is_rtl() {
                                Val::Px(fab_margin_dp)
                            } else {
                                Val::Auto
                            },
                            right: if theme.direction.is_rtl() {
                                Val::Auto
                            } else {
                                Val::Px(fab_margin_dp)
                            },
                            bottom: Val::Px(docked_height_dp - TOOLBAR_DOCKED_FAB_SIZE_DP / 2.0),
                            ..Default::default()
                        },
                    ))
                    .id();
                bar.commands().entity(fab).insert(ChildOf(slot));
                // WP-3 (N-36): centre the slot on the bar's top edge using
                // the FAB's real height (its painted `Node` px height,
                // else its measured size), falling back to the standard
                // 56 dp. Since md-buttons WP-2 the FAB root is only the
                // tap-target footprint (`Auto` height, floored at
                // 48 dp); the painted diameter lives on its inner
                // surface named by `Md3ActionPaintedSurface`, and the
                // footprint's computed height would overstate a small
                // FAB by the padding inset. The notch itself cannot be
                // cut from a Bevy rectangle and remains a documented
                // non-goal.
                bar.commands()
                    .queue(move |world: &mut bevy::ecs::world::World| {
                        let painted = world
                            .get::<Md3ActionPaintedSurface>(fab)
                            .map_or(fab, |marker| marker.painted);
                        let fab_height = world
                            .get::<Node>(painted)
                            .and_then(|node| match node.height {
                                Val::Px(height) if height > 0.0 => Some(height),
                                _ => None,
                            })
                            .or_else(|| {
                                world.get::<ComputedNode>(painted).map(|computed| {
                                    (computed.size() * computed.inverse_scale_factor).y
                                })
                            })
                            .filter(|height| *height > 0.0)
                            .unwrap_or(TOOLBAR_DOCKED_FAB_SIZE_DP);
                        if let Some(mut node) = world.get_mut::<Node>(slot) {
                            node.bottom = Val::Px(docked_height_dp - fab_height / 2.0);
                        }
                    });
            });
        }

        owner
    }

    /// Spawns the toolbar under `parent`, resolving the theme from
    /// the nearest `ThemeScope` at or above `parent`
    /// (WP-26-11/MAT-02; `fallback` outside every scope).
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> Entity {
        let theme =
            crate::foundations::theme_scope::theme_for_spawn_parent(world, parent, fallback);
        let mut toolbar = Entity::PLACEHOLDER;
        {
            let mut commands = world.commands();
            commands.entity(parent).with_children(|child| {
                toolbar = self.spawn(child, &theme);
            });
        }
        world.flush();
        toolbar
    }
}

/// Marker component for a toolbar root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ToolbarMarker;

/// Marker for the trailing slot that docks a FAB into a horizontal toolbar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ToolbarFabSlot;

/// Spawns a docked, standard, horizontal toolbar with no items.
pub fn md_toolbar(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3Toolbar::new().spawn(parent, theme)
}
