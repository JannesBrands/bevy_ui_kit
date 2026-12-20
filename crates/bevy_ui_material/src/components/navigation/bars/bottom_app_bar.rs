//! Dedicated Material Design 3 bottom app bar builder.
//!
//! [`Md3BottomAppBar`] composes on the expressive [`Md3Toolbar`] docked
//! variant (`Md3ToolbarVariant::Docked`) and exposes Flutter's
//! `BottomAppBar` constructor parameters directly on the builder:
//! `height`, `color`, `shape`, `clipBehavior`, `notchMargin`, `padding`,
//! `elevation`, `surfaceTintColor`, `shadowColor`, and the FAB slot.
//! The M3 defaults follow Flutter's `_BottomAppBarDefaultsM3`
//! (`material/bottom_app_bar.dart:79-84, 318-333`): 80 dp height,
//! `surfaceContainer` fill, rectangular shape, `Clip.none`, and a 4 dp
//! notch margin.
//!
//! Like the docked toolbar, the bar wraps its content in the bottom
//! safe area (`BottomAppBar`'s `SafeArea`, `bottom_app_bar.dart:230`).
//! The FAB notch cut-out itself remains a documented `bevy_ui`
//! limitation: Bevy UI cannot cut a notched path from a rectangle, so
//! the FAB is positioned in a trailing slot offset by `notchMargin`
//! and the bar stays rectangular.

use bevy::color::Color;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ui::Overflow;

use super::toolbar::Md3Toolbar;
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_rest::Md3BottomAppBarThemeData;
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::Md3Theme;

/// Default Flutter `BottomAppBar.notchMargin` in density-independent pixels
/// (`material/bottom_app_bar.dart:79`).
pub const BOTTOM_APP_BAR_NOTCH_MARGIN_DP: f32 = 4.0;

/// Clipping behaviour of a Material Design 3 bottom app bar
/// (`BottomAppBar.clipBehavior`, default `Clip.none`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3BottomAppBarClipBehavior {
    /// Clip content to the bar shape with a hard edge (Flutter
    /// `Clip.hardEdge`).
    HardEdge,
    /// Clip content to the bar shape with anti-aliased edges (Flutter
    /// `Clip.antiAlias`); `bevy_ui` clips rectangles, so this paints the
    /// same as [`Self::HardEdge`] today and is kept distinct for parity.
    AntiAlias,
    /// Clip content to the bar shape with a save layer (Flutter
    /// `Clip.antiAliasWithSaveLayer`); same `bevy_ui` rectangle clip as
    /// [`Self::HardEdge`].
    AntiAliasWithSaveLayer,
    /// Let content paint outside the bar bounds (Flutter `Clip.none`,
    /// the default).
    #[default]
    Visible,
}

impl Md3BottomAppBarClipBehavior {
    /// Returns `true` when content is clipped to the bar bounds.
    #[must_use]
    pub const fn clips(self) -> bool {
        !matches!(self, Self::Visible)
    }

    /// `bevy_ui` overflow value for this behaviour.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        if self.clips() {
            Overflow::clip()
        } else {
            Overflow::visible()
        }
    }
}

impl From<Overflow> for Md3BottomAppBarClipBehavior {
    fn from(overflow: Overflow) -> Self {
        if overflow.is_visible() {
            Self::Visible
        } else {
            Self::HardEdge
        }
    }
}

/// Fluent builder for a Material Design 3 bottom app bar.
///
/// Flutter's `BottomAppBar` is the bar that hosts a docked FAB with a
/// notch; this builder is the crate's dedicated composition over the
/// docked [`Md3Toolbar`]. Direct setters (`height_dp`, `color`,
/// `shape`, `shape_radius_dp`, `clip_behavior`, `notch_margin_dp`)
/// override [`Md3BottomAppBarThemeData`]/`Md3Theme::bottom_app_bar_theme`
/// through the same resolution path as the toolbar.
pub struct Md3BottomAppBar<A: Bundle = ()> {
    items: Vec<Entity>,
    fab: Option<Entity>,
    height_dp: Option<f32>,
    color: Option<SemanticToken>,
    shape: Option<ShapeSpec>,
    elevation: Option<ThemeElevation>,
    surface_tint_color: Option<Color>,
    shadow_color: Option<Color>,
    padding: Option<Md3EdgeInsets>,
    theme_data: Option<Md3BottomAppBarThemeData>,
    clip_behavior: Md3BottomAppBarClipBehavior,
    notch_margin_dp: f32,
    maintain_bottom: bool,
    bottom_inset_dp: Option<f32>,
    action: A,
}

impl Md3BottomAppBar<()> {
    /// Creates a bottom app bar with Flutter's M3 defaults: 80 dp high,
    /// `surfaceContainer` fill, rectangular shape, no clipping, and a
    /// 4 dp notch margin.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: Vec::new(),
            fab: None,
            height_dp: None,
            color: None,
            shape: None,
            elevation: None,
            surface_tint_color: None,
            shadow_color: None,
            padding: None,
            theme_data: None,
            clip_behavior: Md3BottomAppBarClipBehavior::Visible,
            notch_margin_dp: BOTTOM_APP_BAR_NOTCH_MARGIN_DP,
            maintain_bottom: true,
            bottom_inset_dp: None,
            action: (),
        }
    }
}

impl Default for Md3BottomAppBar<()> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Bundle> Md3BottomAppBar<A> {
    /// Adds an item entity to the bar.
    #[must_use]
    pub fn item(mut self, entity: Entity) -> Self {
        self.items.push(entity);
        self
    }

    /// Adds several item entities to the bar.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Entity>) -> Self {
        self.items.extend(items);
        self
    }

    /// Adds the bar's child entity (family alias for [`Self::item`],
    /// mirroring Flutter's `BottomAppBar(child:)`).
    #[must_use]
    pub fn child(self, child: Entity) -> Self {
        self.item(child)
    }

    /// Docks a FAB entity into the trailing slot (`BottomAppBar` makes
    /// the notch for the scaffold FAB).
    #[must_use]
    pub const fn fab(mut self, fab: Entity) -> Self {
        self.fab = Some(fab);
        self
    }

    /// Overrides the bar height in density-independent pixels
    /// (`BottomAppBar.height`, M3 default 80 dp). Non-finite or
    /// non-positive values resolve to the 80 dp default at spawn.
    #[must_use]
    pub const fn height_dp(mut self, height_dp: f32) -> Self {
        self.height_dp = Some(height_dp);
        self
    }

    /// Alias for [`Self::height_dp`] using Flutter's `height` name.
    #[must_use]
    pub const fn height(self, height_dp: f32) -> Self {
        self.height_dp(height_dp)
    }

    /// Overrides the bar fill role (`BottomAppBar.color`).
    ///
    /// Wins over [`Self::theme_data`] and `Md3Theme::bottom_app_bar_theme`.
    #[must_use]
    pub const fn color(mut self, color: SemanticToken) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the bar fill role (alias for [`Self::color`], matching the
    /// theme data field name).
    #[must_use]
    pub const fn background(self, background: SemanticToken) -> Self {
        self.color(background)
    }

    /// Overrides the bar corner shape (`BottomAppBar.shape`,
    /// `ShapeSpec` carries all four corners).
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Overrides the bar corner radius in density-independent pixels as
    /// a symmetric four-corner shape (`BottomAppBar.shape` simplified).
    #[must_use]
    pub const fn shape_radius_dp(mut self, radius_dp: f32) -> Self {
        self.shape = Some(ShapeSpec::symmetrical(radius_dp));
        self
    }

    /// Overrides the bar corner shape from `[top_left, top_right,
    /// bottom_right, bottom_left]` radii (`BottomAppBar.shape`).
    #[must_use]
    pub const fn shape_radii(mut self, radii: [f32; 4]) -> Self {
        self.shape = Some(ShapeSpec::corners(radii));
        self
    }

    /// Overrides the bar elevation (`BottomAppBar.elevation`) with a
    /// discrete M3 level
    /// ([`ElevationLevel`](crate::foundations::elevation::ElevationLevel))
    /// or a continuous dp height; M3 default 3 dp.
    #[must_use]
    pub fn elevation(mut self, elevation: impl Into<ThemeElevation>) -> Self {
        self.elevation = Some(elevation.into());
        self
    }

    /// Overrides the bar elevation with a continuous height in
    /// density-independent pixels (`BottomAppBar.elevation` is a free
    /// `double`, M3 default 3 dp).
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Overrides the bar content padding (`BottomAppBar.padding`; M3
    /// default is vertical 12 dp / horizontal 16 dp).
    #[must_use]
    pub const fn padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the bottom-app-bar theme overrides
    /// (`BottomAppBarThemeData`): merged under the direct widget setters
    /// and over `Md3Theme::bottom_app_bar_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3BottomAppBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the clipping behaviour (`BottomAppBar.clipBehavior`, default
    /// `Clip.none` / [`Md3BottomAppBarClipBehavior::Visible`]).
    #[must_use]
    pub fn clip_behavior(mut self, clip_behavior: impl Into<Md3BottomAppBarClipBehavior>) -> Self {
        self.clip_behavior = clip_behavior.into();
        self
    }

    /// Sets the FAB notch margin in density-independent pixels
    /// (`BottomAppBar.notchMargin`, default
    /// [`BOTTOM_APP_BAR_NOTCH_MARGIN_DP`] = 4 dp).
    ///
    /// The FAB notch cut-out is not modelled in `bevy_ui` (a rectangle
    /// cannot be notched); this setter is retained for API parity and
    /// sanitises negative/non-finite input to `0.0` while layout keeps
    /// the docked toolbar's fixed 16 dp trailing FAB margin.
    #[must_use]
    pub fn notch_margin_dp(mut self, margin_dp: f32) -> Self {
        self.notch_margin_dp = if margin_dp.is_finite() && margin_dp > 0.0 {
            margin_dp
        } else {
            0.0
        };
        self
    }

    /// Overrides the surface tint colour (`BottomAppBar.surfaceTintColor`;
    /// composited over the fill at the bar elevation's opacity).
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.surface_tint_color = Some(color);
        self
    }

    /// Overrides the shadow colour (`BottomAppBar.shadowColor`).
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Sets whether the bar avoids the bottom system inset
    /// (`BottomAppBar`'s `SafeArea`, `bottom_app_bar.dart:230`;
    /// default `true`).
    #[must_use]
    pub const fn maintain_bottom(mut self, maintain: bool) -> Self {
        self.maintain_bottom = maintain;
        self
    }

    /// Pins a hard bottom inset in `dp` instead of reading the viewport;
    /// negative or non-finite values sanitise to `0.0`.
    #[must_use]
    pub const fn bottom_inset_dp(mut self, inset_dp: f32) -> Self {
        self.bottom_inset_dp = Some(inset_dp);
        self
    }

    /// Replaces the action bundle attached to the bottom app bar root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3BottomAppBar<B> {
        let Self {
            items,
            fab,
            height_dp,
            color,
            shape,
            elevation,
            surface_tint_color,
            shadow_color,
            padding,
            theme_data,
            clip_behavior,
            notch_margin_dp,
            maintain_bottom,
            bottom_inset_dp,
            ..
        } = self;
        Md3BottomAppBar {
            items,
            fab,
            height_dp,
            color,
            shape,
            elevation,
            surface_tint_color,
            shadow_color,
            padding,
            theme_data,
            clip_behavior,
            notch_margin_dp,
            maintain_bottom,
            bottom_inset_dp,
            action,
        }
    }

    /// Projects the builder onto its docked toolbar composition.
    fn into_toolbar(self) -> Md3Toolbar<A> {
        let Self {
            items,
            fab,
            height_dp,
            color,
            shape,
            elevation,
            surface_tint_color,
            shadow_color,
            padding,
            theme_data,
            clip_behavior,
            notch_margin_dp,
            maintain_bottom,
            bottom_inset_dp,
            action,
        } = self;
        // The notch cut-out is not modelled; `notch_margin_dp` only
        // documents Flutter's notch spacing and never replaces the
        // end-docked FAB's fixed 16 dp margin.
        let _ = notch_margin_dp;
        let mut data = theme_data.unwrap_or_default();
        if let Some(height_dp) = height_dp {
            data.height_dp = Some(height_dp);
        }
        if let Some(color) = color {
            data.color = Some(color);
        }
        if let Some(shape) = shape {
            data.shape = Some(shape);
        }
        if let Some(elevation) = elevation {
            if let Some(elevation_dp) = elevation.override_dp {
                data.elevation_dp = Some(elevation_dp);
                data.elevation = None;
            } else {
                data.elevation = Some(elevation.level);
                data.elevation_dp = None;
            }
        }
        if let Some(surface_tint_color) = surface_tint_color {
            data.surface_tint_color = Some(surface_tint_color);
        }
        if let Some(shadow_color) = shadow_color {
            data.shadow_color = Some(shadow_color);
        }
        if let Some(padding) = padding {
            data.padding = Some(padding);
        }
        let mut toolbar = Md3Toolbar::new()
            .theme_data(data)
            // Flutter's `endDocked` FAB location keeps its own 16 dp
            // trailing margin (`kFloatingActionButtonMargin`), independent
            // of `BottomAppBar.notchMargin` (the notch is not cut in Bevy);
            // the docked toolbar's default fab_margin_dp stays in force.
            .maintain_bottom(maintain_bottom)
            .with_overflow(clip_behavior.overflow());
        for item in items {
            toolbar = toolbar.item(item);
        }
        if let Some(fab) = fab {
            toolbar = toolbar.fab(fab);
        }
        if let Some(inset_dp) = bottom_inset_dp {
            toolbar = toolbar.bottom_inset_dp(inset_dp);
        }
        toolbar.action(action)
    }

    /// Spawns the bottom app bar as a child of `parent` and returns its
    /// entity.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.into_toolbar().spawn(parent, theme)
    }

    /// Spawns the bottom app bar under `parent`, resolving the theme
    /// from the nearest `ThemeScope` at or above `parent`.
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> Entity {
        self.into_toolbar().spawn_scoped(world, parent, fallback)
    }
}

/// Spawns a docked, standard bottom app bar with no items.
pub fn md_bottom_app_bar(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3BottomAppBar::new().spawn(parent, theme)
}
