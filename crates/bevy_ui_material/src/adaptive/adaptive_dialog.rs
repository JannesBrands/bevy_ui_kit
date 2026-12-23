//! Portable adaptive-dialog dispatch (ADAPT-01).
//!
//! Flutter's `showAdaptiveDialog` (`material/dialog.dart:1706-1753`)
//! shows a Material dialog on Android/Fuchsia/Linux/Windows and a
//! Cupertino dialog on iOS/macOS. `bevy_ui_material` must not depend
//! on `bevy_ui_cupertino`, so this module exposes the *dispatch decision*
//! rather than the Cupertino surface:
//!
//! * [`Md3AdaptiveDialogPlatform`] is the portable platform kind.
//! * [`Md3AdaptiveDialogConfig`] is the resolved choice (platform,
//!   barrier-dismissible default and whether a host must spawn the
//!   Cupertino surface itself). It is also stamped as a component on
//!   dialogs spawned through [`Md3AdaptiveDialog::spawn`].
//! * [`Md3AdaptiveDialog`] wraps the existing [`Md3Dialog`] builder.
//!   Its `spawn` always produces a working Material dialog — the
//!   fallback a Material-only host wants.
//! * A host that also depends on `bevy_ui_cupertino` should call
//!   [`Md3AdaptiveDialog::resolve`] (or [`show_adaptive_dialog`])
//!   first and, when the config reports
//!   [`Md3AdaptiveDialogConfig::host_must_spawn_cupertino`], spawn
//!   its own `CupertinoAlertDialog` instead of calling `spawn`.
//!
//! The barrier default mirrors Flutter exactly: an unset
//! `barrierDismissible` resolves to `true` for Material and `false`
//! for Cupertino (`dialog.dart:1729,1745`); an explicit host value
//! always wins.

use crate::components::containment::surfaces::{Md3Dialog, Md3DialogAction, Md3DialogAlignment};
use crate::core::assets::Md3IconId;
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography_aggregate::Md3TargetPlatform;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::Commands;

/// Portable dialog platform kind selected by adaptive dispatch.
///
/// Mirrors the `TargetPlatform` split in Flutter's
/// `showAdaptiveDialog` (`dialog.dart:1721-1752`): iOS and macOS use
/// Cupertino, every other platform uses Material.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3AdaptiveDialogPlatform {
    /// Material dialog (`Md3Dialog` in this crate).
    #[default]
    Material,
    /// Cupertino alert dialog. This crate does not spawn it; the
    /// host (which may depend on `bevy_ui_cupertino`) does.
    Cupertino,
}

impl Md3AdaptiveDialogPlatform {
    /// Every platform kind in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Material, Self::Cupertino];

    /// Resolves the dialog kind for a Flutter target platform.
    #[must_use]
    pub const fn from_target_platform(platform: Md3TargetPlatform) -> Self {
        match platform {
            Md3TargetPlatform::Ios | Md3TargetPlatform::MacOs => Self::Cupertino,
            Md3TargetPlatform::Android
            | Md3TargetPlatform::Fuchsia
            | Md3TargetPlatform::Linux
            | Md3TargetPlatform::Windows => Self::Material,
        }
    }

    /// Resolves the dialog kind for `theme`'s effective platform
    /// ([`Md3Theme::effective_target_platform`], Flutter's
    /// `ThemeData.platform`).
    #[must_use]
    pub const fn from_theme(theme: &Md3Theme) -> Self {
        Self::from_target_platform(theme.effective_target_platform())
    }

    /// Returns `true` for [`Self::Cupertino`].
    #[must_use]
    pub const fn is_cupertino(self) -> bool {
        matches!(self, Self::Cupertino)
    }

    /// Returns `true` for [`Self::Material`].
    #[must_use]
    pub const fn is_material(self) -> bool {
        matches!(self, Self::Material)
    }

    /// Returns the Flutter `barrierDismissible` default for this kind
    /// (`dialog.dart:1729,1745`): Material `true`, Cupertino `false`.
    #[must_use]
    pub const fn default_barrier_dismissible(self) -> bool {
        match self {
            Self::Material => true,
            Self::Cupertino => false,
        }
    }
}

/// Resolved adaptive-dialog dispatch for one theme.
///
/// Stamped on dialogs spawned through [`Md3AdaptiveDialog::spawn`]
/// so hosts (and tests) can read the decision back from the ECS.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AdaptiveDialogConfig {
    /// Resolved dialog platform kind.
    pub platform: Md3AdaptiveDialogPlatform,
    /// Effective barrier-dismissible gate after applying the Flutter
    /// platform default (explicit host values win).
    pub barrier_dismissible: bool,
    /// Whether this crate spawns a Material dialog for the route.
    /// Always `true` for [`Md3AdaptiveDialog::spawn`] fallbacks, even
    /// on Cupertino platforms.
    pub spawns_material_dialog: bool,
    /// Whether a host with a Cupertino dependency should spawn its
    /// own `CupertinoAlertDialog` instead of the Material fallback.
    pub host_must_spawn_cupertino: bool,
}

impl Md3AdaptiveDialogConfig {
    /// Resolves `platform` with the Flutter barrier default.
    #[must_use]
    pub const fn for_platform(platform: Md3AdaptiveDialogPlatform) -> Self {
        Self {
            platform,
            barrier_dismissible: platform.default_barrier_dismissible(),
            spawns_material_dialog: true,
            host_must_spawn_cupertino: platform.is_cupertino(),
        }
    }

    /// Returns `true` when a Cupertino-capable host should take over
    /// spawning (see the module docs).
    #[must_use]
    pub const fn wants_cupertino(self) -> bool {
        self.host_must_spawn_cupertino
    }
}

impl Default for Md3AdaptiveDialogConfig {
    fn default() -> Self {
        Self::for_platform(Md3AdaptiveDialogPlatform::Material)
    }
}

/// Builder for an adaptive dialog: an [`Md3Dialog`] plus an optional
/// platform preference.
///
/// ```ignore
/// let (surface, config) = show_adaptive_dialog(
///     commands, parent, &theme,
///     Md3AdaptiveDialog::new().title("Confirm").actions([Md3DialogAction::new("OK")]),
/// );
/// if config.host_must_spawn_cupertino {
///     // Host wiring (bevy_ui_cupertino): spawn CupertinoAlertDialog here
///     // instead of relying on the Material fallback `surface`.
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Md3AdaptiveDialog {
    dialog: Md3Dialog,
    platform: Option<Md3AdaptiveDialogPlatform>,
    barrier_dismissible: Option<bool>,
}

impl Md3AdaptiveDialog {
    /// Creates an adaptive dialog with Flutter's Material defaults
    /// (platform resolved from the theme at spawn).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            dialog: Md3Dialog::new(),
            platform: None,
            barrier_dismissible: None,
        }
    }

    /// Pins the dialog platform kind, overriding the theme-derived
    /// resolution (Flutter reads `ThemeData.platform`; hosts may pin
    /// a kind for previews/tests).
    #[must_use]
    pub const fn platform(mut self, platform: Md3AdaptiveDialogPlatform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Pins the platform from a Flutter target platform.
    #[must_use]
    pub const fn target_platform(self, platform: Md3TargetPlatform) -> Self {
        self.platform(Md3AdaptiveDialogPlatform::from_target_platform(platform))
    }

    /// Returns the pinned platform preference, if any.
    #[must_use]
    pub const fn platform_preference(&self) -> Option<Md3AdaptiveDialogPlatform> {
        self.platform
    }

    /// Sets whether tapping the barrier dismisses the dialog
    /// (Flutter's nullable `barrierDismissible`; unset resolves to
    /// the platform default in [`Self::resolve`]).
    #[must_use]
    pub const fn barrier_dismissible(mut self, dismissible: bool) -> Self {
        self.barrier_dismissible = Some(dismissible);
        self
    }

    /// Sets both dismissal gates (dialog passthrough). Also pins
    /// the barrier gate so the platform default applied in
    /// [`Self::into_dialog`] cannot re-open it.
    #[must_use]
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.barrier_dismissible = Some(dismissible);
        self.map_dialog(|dialog| dialog.dismissible(dismissible))
    }

    /// Sets the headline title (dialog passthrough).
    #[must_use]
    pub fn title(self, title: impl Into<String>) -> Self {
        self.map_dialog(|dialog| dialog.title(title))
    }

    /// Sets the supporting text (dialog passthrough).
    #[must_use]
    pub fn supporting_text(self, supporting: impl Into<String>) -> Self {
        self.map_dialog(|dialog| dialog.supporting_text(supporting))
    }

    /// Sets the header icon (dialog passthrough).
    #[must_use]
    pub fn icon(self, icon: Md3IconId) -> Self {
        self.map_dialog(|dialog| dialog.icon(icon))
    }

    /// Sets the action buttons (dialog passthrough).
    #[must_use]
    pub fn actions(self, actions: impl IntoIterator<Item = Md3DialogAction>) -> Self {
        self.map_dialog(|dialog| dialog.actions(actions))
    }

    /// Sets whether content scrolls when it overflows (passthrough).
    #[must_use]
    pub fn scrollable(self, scrollable: bool) -> Self {
        self.map_dialog(|dialog| dialog.scrollable(scrollable))
    }

    /// Sets where the surface aligns inside the scrim (passthrough).
    #[must_use]
    pub fn alignment(self, alignment: Md3DialogAlignment) -> Self {
        self.map_dialog(|dialog| dialog.alignment(alignment))
    }

    /// Sets whether the dialog keeps clear of the safe area.
    ///
    /// Flutter's adaptive route ignores `useSafeArea` on Cupertino
    /// (`dialog.dart:1704-1705`); the Material fallback honours it.
    #[must_use]
    pub fn use_safe_area(self, use_safe_area: bool) -> Self {
        self.map_dialog(|dialog| dialog.use_safe_area(use_safe_area))
    }

    /// Overrides the barrier colour (Material fallback passthrough;
    /// ignored for a host-spawned Cupertino dialog).
    #[must_use]
    pub fn barrier_color(self, color: Color) -> Self {
        self.map_dialog(|dialog| dialog.barrier_color(color))
    }

    /// Sets the explicit semantic label (dialog passthrough).
    #[must_use]
    pub fn semantic_label(self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.map_dialog(|dialog| dialog.semantic_label(label))
    }

    /// Sets the scrim inset padding (dialog passthrough).
    #[must_use]
    pub fn inset_padding(self, inset_padding: Md3EdgeInsets) -> Self {
        self.map_dialog(|dialog| dialog.inset_padding(inset_padding))
    }

    /// Resolves the portable dispatch for `theme`: the pinned
    /// preference wins, else the theme platform; an explicit
    /// barrier gate wins, else the Flutter platform default.
    #[must_use]
    pub const fn resolve(&self, theme: &Md3Theme) -> Md3AdaptiveDialogConfig {
        let platform = match self.platform {
            Some(platform) => platform,
            None => Md3AdaptiveDialogPlatform::from_theme(theme),
        };
        let mut config = Md3AdaptiveDialogConfig::for_platform(platform);
        if let Some(barrier) = self.barrier_dismissible {
            config.barrier_dismissible = barrier;
        }
        config
    }

    /// Consumes the builder into the inner [`Md3Dialog`] and its
    /// resolved config, for hosts that prefer the existing
    /// `show_dialog` / `show_dialog_with_outcome_channel` route
    /// helpers over [`Self::spawn`].
    #[must_use]
    pub fn into_dialog(self, theme: &Md3Theme) -> (Md3Dialog, Md3AdaptiveDialogConfig) {
        let config = self.resolve(theme);
        let Self {
            dialog,
            barrier_dismissible,
            ..
        } = self;
        let dialog = match barrier_dismissible {
            Some(barrier) => dialog.barrier_dismissible(barrier),
            None => dialog.barrier_dismissible(config.barrier_dismissible),
        };
        (dialog, config)
    }

    /// Spawns the Material dialog fallback and stamps the resolved
    /// [`Md3AdaptiveDialogConfig`] on the surface.
    ///
    /// On Cupertino platforms this still spawns [`Md3Dialog`]; hosts
    /// that want the Cupertino surface check [`Self::resolve`]
    /// before spawning (see the module docs).
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let config = self.resolve(theme);
        let (dialog, _) = self.into_dialog(theme);
        let surface = dialog.spawn(parent, theme);
        parent.commands().entity(surface).insert(config);
        surface
    }

    /// Like [`Self::spawn`], running `content` inside the surface
    /// after its text sections and before the actions row.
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
        let config = self.resolve(theme);
        let (dialog, _) = self.into_dialog(theme);
        let surface = dialog.spawn_with_content(parent, theme, content);
        parent.commands().entity(surface).insert(config);
        surface
    }

    /// Applies `f` to the inner `Md3Dialog` and returns the
    /// updated builder.
    fn map_dialog<F>(mut self, f: F) -> Self
    where
        F: FnOnce(Md3Dialog) -> Md3Dialog,
    {
        self.dialog = f(std::mem::take(&mut self.dialog));
        self
    }
}

impl Default for Md3AdaptiveDialog {
    fn default() -> Self {
        Self::new()
    }
}

/// Shows an adaptive dialog route (Flutter's `showAdaptiveDialog`,
/// `dialog.dart:1706-1753`).
///
/// Spawns the Material fallback under `parent` through the
/// [`Md3Dialog`] machinery and returns the surface plus the resolved
/// [`Md3AdaptiveDialogConfig`].
///
/// When [`Md3AdaptiveDialogConfig::host_must_spawn_cupertino`] is
/// set, a host that depends on `bevy_ui_cupertino` should spawn its
/// own `CupertinoAlertDialog` instead of (or in addition to, per its
/// routing) this fallback; the config is also stamped on the
/// surface for ECS readers.
#[must_use]
pub fn show_adaptive_dialog(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    dialog: Md3AdaptiveDialog,
) -> (Entity, Md3AdaptiveDialogConfig) {
    let config = dialog.resolve(theme);
    let mut surface = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        surface = dialog.spawn(child, theme);
    });
    (surface, config)
}
