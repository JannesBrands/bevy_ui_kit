//! Implicit action-icon theme (`ActionIconThemeData`, WP-31/THEME-01;
//! split out of `theme.rs` for the loc limit).
//!
//! Flutter carries widget-builder closures in
//! `material/action_icons_theme.dart`; the portable Bevy form is
//! one optional `Md3IconId` per action kind, resolved through
//! `Md3Theme::action_icon` by the back/close/drawer/end-drawer
//! button builders (and, through them, the app-bar auto-leading
//! sync).

use bevy::ecs::resource::Resource;

use crate::core::assets::{Md3IconId, material_symbol_glyph};
use crate::foundations::theme::Md3Theme;

/// Which implicit Material action button an icon resolves for
/// (Flutter's `ActionIconThemeData` builders,
/// `material/action_icons_theme.dart:18-155`; WP-31/THEME-01).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ActionIconKind {
    /// Flutter's `BackButton` (`Icons.arrow_back`, directional).
    #[default]
    Back,
    /// Flutter's `CloseButton` (`Icons.close`).
    Close,
    /// Flutter's `DrawerButton` (`Icons.menu`).
    Drawer,
    /// Flutter's `EndDrawerButton` (`Icons.menu`).
    EndDrawer,
}

impl Md3ActionIconKind {
    /// Every action-icon kind in stable declaration order.
    pub const ALL: [Self; 4] = [Self::Back, Self::Close, Self::Drawer, Self::EndDrawer];

    /// The stock Material icon for this kind (before any theme or
    /// direction resolution; see [`Md3Theme::action_icon`]).
    #[must_use]
    pub const fn default_icon(self) -> Md3IconId {
        match self {
            Self::Back => Md3IconId::ArrowBack,
            Self::Close => Md3IconId::Close,
            Self::Drawer | Self::EndDrawer => Md3IconId::Menu,
        }
    }
}

/// Optional implicit-action icon overrides (`ActionIconThemeData`,
/// `material/action_icons_theme.dart`; WP-31/THEME-01).
///
/// Flutter carries widget-builder closures here; the portable Bevy
/// form is one optional [`Md3IconId`] per action kind. `None` (the
/// default) keeps the stock glyphs.
///
/// The back/close/drawer/end-drawer button builders and the app-bar
/// auto-leading sync consult the theme at spawn through
/// [`Md3Theme::action_icon`]; an explicit per-widget `icon(…)` still
/// wins over the theme.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Md3ActionIconThemeData {
    /// Back-button glyph override (`backButtonIconBuilder`).
    pub back_icon: Option<Md3IconId>,
    /// Close-button glyph override (`closeButtonIconBuilder`).
    pub close_icon: Option<Md3IconId>,
    /// Drawer-button glyph override (`drawerButtonIconBuilder`).
    pub drawer_icon: Option<Md3IconId>,
    /// End-drawer-button glyph override (`endDrawerButtonIconBuilder`).
    pub end_drawer_icon: Option<Md3IconId>,
}

impl Md3ActionIconThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.back_icon.is_none() {
                self.back_icon.clone_from(&fallback.back_icon);
            }
            if self.close_icon.is_none() {
                self.close_icon.clone_from(&fallback.close_icon);
            }
            if self.drawer_icon.is_none() {
                self.drawer_icon.clone_from(&fallback.drawer_icon);
            }
            if self.end_drawer_icon.is_none() {
                self.end_drawer_icon.clone_from(&fallback.end_drawer_icon);
            }
        }
        self
    }

    /// Returns the themed icon for `kind`, or `None` for the default.
    #[must_use]
    pub fn icon_for(&self, kind: Md3ActionIconKind) -> Option<Md3IconId> {
        match kind {
            Md3ActionIconKind::Back => self.back_icon.clone(),
            Md3ActionIconKind::Close => self.close_icon.clone(),
            Md3ActionIconKind::Drawer => self.drawer_icon.clone(),
            Md3ActionIconKind::EndDrawer => self.end_drawer_icon.clone(),
        }
    }

    /// Sets the back-button glyph override.
    #[must_use]
    pub fn back_icon(mut self, icon: Md3IconId) -> Self {
        self.back_icon = Some(icon);
        self
    }

    /// Sets the close-button glyph override.
    #[must_use]
    pub fn close_icon(mut self, icon: Md3IconId) -> Self {
        self.close_icon = Some(icon);
        self
    }

    /// Sets the drawer-button glyph override.
    #[must_use]
    pub fn drawer_icon(mut self, icon: Md3IconId) -> Self {
        self.drawer_icon = Some(icon);
        self
    }

    /// Sets the end-drawer-button glyph override.
    #[must_use]
    pub fn end_drawer_icon(mut self, icon: Md3IconId) -> Self {
        self.end_drawer_icon = Some(icon);
        self
    }
}

impl Md3Theme {
    /// Sets the implicit action-icon theme (`ThemeData.actionIconTheme`,
    /// WP-31/THEME-01); `None` restores the stock glyphs.
    pub fn set_action_icon_theme(&mut self, theme: Option<Md3ActionIconThemeData>) {
        self.action_icon_theme = theme;
    }

    /// Returns this theme with the action-icon theme set (fluent
    /// counterpart of [`Self::set_action_icon_theme`]).
    #[must_use]
    pub fn with_action_icon_theme(mut self, theme: Option<Md3ActionIconThemeData>) -> Self {
        self.action_icon_theme = theme;
        self
    }

    /// Resolves the icon for an implicit action button: the
    /// [`Self::action_icon_theme`] override when set, else the stock
    /// glyph — with the directional back arrow mirrored under RTL
    /// layout direction, like Flutter's `BackButtonIcon`
    /// (`matchTextDirection: true`, WP-31/THEME-01).
    #[must_use]
    pub fn action_icon(&self, kind: Md3ActionIconKind) -> Md3IconId {
        let icon = self
            .action_icon_theme
            .as_ref()
            .and_then(|theme| theme.icon_for(kind))
            .unwrap_or_else(|| kind.default_icon());
        if kind == Md3ActionIconKind::Back
            && self.direction.is_rtl()
            && icon == Md3IconId::ArrowBack
        {
            Md3IconId::ArrowForward
        } else {
            icon
        }
    }

    /// Resolves the Material Symbols glyph for an implicit action
    /// button (see [`Self::action_icon`]).
    #[must_use]
    pub fn action_icon_glyph(&self, kind: Md3ActionIconKind) -> &'static str {
        material_symbol_glyph(&self.action_icon(kind))
    }
}
