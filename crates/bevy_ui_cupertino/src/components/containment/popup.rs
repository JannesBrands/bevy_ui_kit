//! Rounded popup surface.
//!
//! [`CupertinoPopupSurface`] paints only the translucent rounded fill: it
//! has no placement API of its own. Compose it inside whatever positioning
//! the host needs — an absolutely positioned wrapper anchored to a point,
//! a flex row/column slot, or an `OverlayPortal` subtree:
//!
//! ```ignore
//! // Anchor the popup at a point on screen.
//! let anchor = commands.spawn((Node {
//!     position_type: PositionType::Absolute,
//!     left: Val::Px(120.0),
//!     top: Val::Px(80.0),
//!     ..Node::default()
//! }, ChildOf(root))).id();
//! CupertinoPopupSurface::new().spawn(&mut commands, anchor, &theme);
//! ```
//!
//! The backdrop filter (blur sigma composed with the brightness
//! saturation matrix, `cupertino/dialog.dart:600-710`) is stamped
//! onto the surface root as a `bevy_ui_foundation::UiBackdropFilter`
//! spec at spawn.
//!
//! `bevy_ui` 0.20 has no backdrop pass that could paint it — no
//! scene texture is exposed to `UiMaterial` — so the translucent fill
//! below remains what stock Bevy paints. A host backdrop pass (or a
//! future `bevy_ui` feature) consumes the spec.
//!
//! See `bevy_ui_foundation::display::backdrop` for the verified
//! boundary; no fake blur is painted here.

use super::dialog::DIALOG_SURFACE_COLOR;
use super::shared::TRANSPARENT_FILL;
use crate::foundations::backdrop::{
    CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP, cupertino_popup_backdrop_filter,
};
use crate::foundations::colors::CupertinoInterfaceLevelScope;
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ui::{BackgroundColor, BorderRadius, FlexDirection, Node, Overflow, Val};

// ---------------------------------------------------------------------------
// Popup surface
// ---------------------------------------------------------------------------

/// Corner radius of a popup surface.
pub const POPUP_SURFACE_CORNER_RADIUS_DP: f32 = 13.0;

/// Default backdrop blur strength of a popup surface.
///
/// Flutter `CupertinoPopupSurface.defaultBlurSigma` (30.0,
/// `cupertino/dialog.dart:571`); the canonical value lives in
/// `foundations::backdrop` and is stamped onto the spawned root as
/// a `UiBackdropFilter` spec — see the module docs for what paints
/// it (nothing in stock `bevy_ui` today).
pub const POPUP_SURFACE_DEFAULT_BLUR_SIGMA: f32 = CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP;

/// Runtime style of a spawned popup surface.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoPopupSurfaceRoot {
    /// Backdrop blur strength in logical pixels (0 removes the blur
    /// half; the saturation half still applies, as in Flutter).
    ///
    /// Mirrored at spawn into the root's `UiBackdropFilter` spec;
    /// `bevy_ui` has no backdrop pass to paint it today, so changing
    /// this field after spawn does not re-stamp the spec — see the
    /// module docs.
    pub blur_sigma: f32,
    /// Whether the translucent surface fill is painted.
    pub surface_painted: bool,
}

/// A rounded translucent popup container whose backdrop-filter spec
/// (blur + saturation) is stamped on the spawned root; see the
/// module docs for the `bevy_ui` painting boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoPopupSurface {
    blur_sigma: f32,
    surface_painted: bool,
    radius_dp: f32,
}

impl CupertinoPopupSurface {
    /// Creates a painted popup surface with the default 30 dp backdrop
    /// blur sigma (stamped as a `UiBackdropFilter` spec at spawn).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            blur_sigma: POPUP_SURFACE_DEFAULT_BLUR_SIGMA,
            surface_painted: true,
            radius_dp: POPUP_SURFACE_CORNER_RADIUS_DP,
        }
    }

    /// Creates a popup surface that only clips, without the fill (the
    /// backdrop spec is still stamped; Flutter composes the filter
    /// under the surface independently of its fill).
    #[must_use]
    pub const fn unpainted() -> Self {
        Self {
            surface_painted: false,
            ..Self::new()
        }
    }

    /// Sets the backdrop blur sigma (Flutter `blurSigma`; 0 removes
    /// the blur half, the saturation half still applies).
    #[must_use]
    pub const fn blur_sigma(mut self, sigma_dp: f32) -> Self {
        self.blur_sigma = sigma_dp;
        self
    }

    /// Sets the corner radius.
    #[must_use]
    pub const fn radius(mut self, radius_dp: f32) -> Self {
        self.radius_dp = radius_dp.max(0.0);
        self
    }

    /// Sets whether the translucent fill is painted.
    #[must_use]
    pub const fn surface_painted(mut self, surface_painted: bool) -> Self {
        self.surface_painted = surface_painted;
        self
    }

    /// Returns the corner radius.
    #[must_use]
    pub const fn corner_radius(&self) -> f32 {
        self.radius_dp
    }

    /// Spawns the surface under `parent`.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let fill = if self.surface_painted {
            DIALOG_SURFACE_COLOR
        } else {
            TRANSPARENT_FILL
        };
        // Flutter's modal popup route establishes an elevated
        // `CupertinoUserInterfaceLevel` around the popup page
        // (`cupertino/route.dart:1218-1219`): stamp the surface root so
        // its and its descendants' runtime colour bindings resolve
        // elevated quadrants. Plain spawn-time values authored from
        // the handed-in `theme` that no binding backs stay untouched.
        commands
            .spawn((
                CupertinoInterfaceLevelScope::elevated(),
                CupertinoPopupSurfaceRoot {
                    blur_sigma: self.blur_sigma,
                    surface_painted: self.surface_painted,
                },
                cupertino_popup_backdrop_filter(theme.brightness, self.blur_sigma),
                Node {
                    flex_direction: FlexDirection::Column,
                    border_radius: BorderRadius::all(Val::Px(self.radius_dp)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                CupertinoBgColor(fill),
                BackgroundColor(theme.resolved_color(&fill)),
                ChildOf(parent),
            ))
            .id()
    }
}

impl Default for CupertinoPopupSurface {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::App;

    #[test]
    fn popup_surface_root_carries_elevated_interface_level_scope() {
        // Flutter's modal popup route establishes an elevated
        // `CupertinoUserInterfaceLevel` around the popup page
        // (`cupertino/route.dart:1218-1219`).
        let mut app = App::new();
        let theme = CupertinoThemeData::default();
        let surface = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoPopupSurface::new().spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<CupertinoInterfaceLevelScope>(surface),
            Some(&CupertinoInterfaceLevelScope::elevated())
        );
    }

    #[test]
    fn popup_surface_stamps_the_backdrop_filter_spec() {
        // Flutter `CupertinoPopupSurface` composes saturation inside
        // a 30 dp blur (`cupertino/dialog.dart:600-710`); the spec
        // lands on the surface root for a host backdrop pass.
        use bevy_ui_foundation::UiBackdropFilter;

        use crate::foundations::backdrop::{
            CUPERTINO_POPUP_SATURATION_MATRIX_DARK, CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT,
        };
        use crate::foundations::colors::CupertinoBrightness;

        let mut app = App::new();
        let mut theme = CupertinoThemeData::default();
        let spawn = |app: &mut App, theme: &CupertinoThemeData| {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoPopupSurface::new().spawn(&mut commands, parent, theme)
        };
        let light_surface = spawn(&mut app, &theme);
        theme.brightness = Some(CupertinoBrightness::Dark);
        let dark_surface = spawn(&mut app, &theme);
        app.world_mut().flush();

        let light = app.world().get::<UiBackdropFilter>(light_surface).copied();
        assert_eq!(
            light,
            Some(UiBackdropFilter::new(
                POPUP_SURFACE_DEFAULT_BLUR_SIGMA,
                CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT,
                true,
            ))
        );
        let dark = app.world().get::<UiBackdropFilter>(dark_surface).copied();
        assert_eq!(
            dark,
            Some(UiBackdropFilter::new(
                POPUP_SURFACE_DEFAULT_BLUR_SIGMA,
                CUPERTINO_POPUP_SATURATION_MATRIX_DARK,
                true,
            ))
        );
    }
}
