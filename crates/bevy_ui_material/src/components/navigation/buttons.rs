//! Material Design 3 back and close buttons.
//!
//! Flutter exports `BackButton`, `BackButtonIcon`, `CloseButton`, and
//! `CloseButtonIcon` from `material/buttons.dart` (re-exported by
//! `material/back_button.dart`).
//!
//! They are plain [`IconButton`](crate::components::actions::IconButton)s with
//! a fixed icon and a localized tooltip, so the crate expresses them as thin
//! wrappers around [`Md3IconButton`] instead of duplicating the action-surface
//! wiring.
//!
//! ```ignore
//! let back = Md3BackButton::new().spawn(commands, app_bar, theme);
//! let close = Md3CloseButton::new().spawn(commands, dialog, theme);
//! ```
//!
//! WP-31/THEME-01: each builder's untouched default glyph resolves
//! through `Md3Theme::action_icon` at spawn (Flutter's
//! `ActionIconThemeData`), which also covers the app-bar auto-leading
//! sync — it spawns these builders with their defaults. An explicit
//! `icon(…)` call still wins over the theme.

use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;

use bevy_ui_foundation::date::Locale;

use crate::components::actions::{Md3ButtonSize, Md3IconButton};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::assets::Md3IconId;
use crate::foundations::theme::{Md3ActionIconKind, Md3Theme};

/// Default accessible name of a back button in `locale`, matching
/// `MaterialLocalizations.backButtonTooltip` in English.
///
/// The builders below resolve this at spawn time from
/// [`Md3Theme::locale`] (unless the caller set an explicit label), so
/// there is no locale-free constant to bake in at construction.
#[must_use]
pub fn back_button_tooltip(locale: &Locale) -> &'static str {
    md3_builtin_label(locale, Md3BuiltInLabel::Back)
}

/// Default accessible name of a close button in `locale`, matching
/// `MaterialLocalizations.closeButtonTooltip` in English.
#[must_use]
pub fn close_button_tooltip(locale: &Locale) -> &'static str {
    md3_builtin_label(locale, Md3BuiltInLabel::Close)
}

/// Default accessible name of a drawer button in `locale`, matching
/// `MaterialLocalizations.openAppDrawerTooltip` in English.
#[must_use]
pub fn drawer_button_tooltip(locale: &Locale) -> &'static str {
    md3_builtin_label(locale, Md3BuiltInLabel::OpenNavigationMenu)
}

/// Fluent builder for Flutter's `BackButton`.
///
/// The button is a standard [`Md3IconButton`] with the `arrow_back` icon and
/// the "Back" tooltip. Flutter's `BackButton` calls
/// `Navigator.maybePop(context)` when activated; the crate has no navigator, so
/// the returned entity carries the widget contract and the host attaches its
/// own activation observer (or routes it through
/// [`crate::core::events::Md3SelectionChanged`] / its navigation stack).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3BackButton {
    spec: Md3IconButton,
}

impl Md3BackButton {
    /// Creates a back button with the default `arrow_back` icon.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            // Flutter's M3 `IconButton` has a 40 dp visual surface inside a
            // 48 dp tap target (`icon_button_defaults_m3.g.dart` ›
            // `minimumSize = Size(40, 40)`). `Baseline` is the crate's tier
            // with the same 40 dp surface and 48 dp hit target; `Medium`
            // would render a 56 dp surface.
            // No label here: the default tooltip is locale-dependent and
            // resolves in `spawn` from the theme locale.
            spec: Md3IconButton::new(Md3IconId::ArrowBack).size(Md3ButtonSize::Baseline),
        }
    }

    /// Replaces the glyph, mirroring `BackButtonIcon`.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.spec.spec.icon = icon;
        self
    }

    /// Replaces the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.spec = self.spec.label(label);
        self
    }

    /// Enables or disables the button.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.spec = self.spec.disabled(disabled);
        self
    }

    /// Spawns the button under `parent` and returns its entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let mut this = self;
        // WP-31/THEME-01: an untouched default glyph resolves through
        // `ThemeData.actionIconTheme` (an explicit `icon(…)` wins);
        // `action_icon` also mirrors the directional arrow in RTL
        // (WP-3 (N-10), `matchTextDirection: true`).
        if this.spec.spec.icon == Md3IconId::ArrowBack {
            this.spec.spec.icon = theme.action_icon(Md3ActionIconKind::Back);
        }
        if this.spec.spec.label.is_none() {
            this.spec = this.spec.label(back_button_tooltip(&theme.locale));
        }
        this.spec.spawn(commands, parent, theme)
    }
}

impl Default for Md3BackButton {
    fn default() -> Self {
        Self::new()
    }
}

/// Fluent builder for Flutter's `CloseButton`.
///
/// The button is a standard [`Md3IconButton`] with the `close` icon and the
/// "Close" tooltip.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3CloseButton {
    spec: Md3IconButton,
}

impl Md3CloseButton {
    /// Creates a close button with the default `close` icon.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            // Matches Flutter's 40 dp `IconButton` surface / 48 dp tap target;
            // see [`Md3BackButton::new`].
            spec: Md3IconButton::new(Md3IconId::Close).size(Md3ButtonSize::Baseline),
        }
    }

    /// Replaces the glyph, mirroring `CloseButtonIcon`.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.spec.spec.icon = icon;
        self
    }

    /// Replaces the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.spec = self.spec.label(label);
        self
    }

    /// Enables or disables the button.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.spec = self.spec.disabled(disabled);
        self
    }

    /// Spawns the button under `parent` and returns its entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let mut this = self;
        // WP-31/THEME-01: theme glyph for an untouched default.
        if this.spec.spec.icon == Md3IconId::Close {
            this.spec.spec.icon = theme.action_icon(Md3ActionIconKind::Close);
        }
        if this.spec.spec.label.is_none() {
            this.spec = this.spec.label(close_button_tooltip(&theme.locale));
        }
        this.spec.spawn(commands, parent, theme)
    }
}

impl Default for Md3CloseButton {
    fn default() -> Self {
        Self::new()
    }
}

/// Fluent builder for Flutter's `DrawerButton`.
///
/// The button is a standard [`Md3IconButton`] with the `menu` icon and the
/// "Open navigation menu" tooltip. Flutter's `DrawerButton` calls
/// `ScaffoldState.openDrawer`; the crate has no scaffold, so the host attaches
/// its own activation observer (or opens a [`super::Md3NavigationDrawer`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3DrawerButton {
    spec: Md3IconButton,
}

impl Md3DrawerButton {
    /// Creates a drawer button with the default `menu` icon.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spec: Md3IconButton::new(Md3IconId::Menu).size(Md3ButtonSize::Baseline),
        }
    }

    /// Replaces the glyph, mirroring `DrawerButtonIcon`.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.spec.spec.icon = icon;
        self
    }

    /// Replaces the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.spec = self.spec.label(label);
        self
    }

    /// Enables or disables the button.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.spec = self.spec.disabled(disabled);
        self
    }

    /// Spawns the button under `parent` and returns its entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let mut this = self;
        // WP-31/THEME-01: theme glyph for an untouched default.
        if this.spec.spec.icon == Md3IconId::Menu {
            this.spec.spec.icon = theme.action_icon(Md3ActionIconKind::Drawer);
        }
        if this.spec.spec.label.is_none() {
            this.spec = this.spec.label(drawer_button_tooltip(&theme.locale));
        }
        this.spec.spawn(commands, parent, theme)
    }
}

impl Default for Md3DrawerButton {
    fn default() -> Self {
        Self::new()
    }
}

/// Fluent builder for Flutter's `EndDrawerButton`.
///
/// Flutter's end-drawer button paints the same `menu` glyph and tooltip as
/// [`Md3DrawerButton`] but opens `Scaffold.endDrawer`; the host wires that
/// distinction through its own activation observer.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3EndDrawerButton {
    spec: Md3IconButton,
}

impl Md3EndDrawerButton {
    /// Creates an end-drawer button with the default `menu` icon.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spec: Md3IconButton::new(Md3IconId::Menu).size(Md3ButtonSize::Baseline),
        }
    }

    /// Replaces the glyph, mirroring `EndDrawerButtonIcon`.
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.spec.spec.icon = icon;
        self
    }

    /// Replaces the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.spec = self.spec.label(label);
        self
    }

    /// Enables or disables the button.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.spec = self.spec.disabled(disabled);
        self
    }

    /// Spawns the button under `parent` and returns its entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let mut this = self;
        // WP-31/THEME-01: theme glyph for an untouched default.
        if this.spec.spec.icon == Md3IconId::Menu {
            this.spec.spec.icon = theme.action_icon(Md3ActionIconKind::EndDrawer);
        }
        if this.spec.spec.label.is_none() {
            this.spec = this.spec.label(drawer_button_tooltip(&theme.locale));
        }
        this.spec.spawn(commands, parent, theme)
    }
}

impl Default for Md3EndDrawerButton {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns Flutter's `BackButton` under `parent`.
pub fn md_back_button(commands: &mut Commands<'_, '_>, parent: Entity, theme: &Md3Theme) -> Entity {
    Md3BackButton::new().spawn(commands, parent, theme)
}

/// Spawns Flutter's `CloseButton` under `parent`.
pub fn md_close_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
) -> Entity {
    Md3CloseButton::new().spawn(commands, parent, theme)
}

/// Spawns Flutter's `DrawerButton` under `parent`.
pub fn md_drawer_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
) -> Entity {
    Md3DrawerButton::new().spawn(commands, parent, theme)
}

/// Spawns Flutter's `EndDrawerButton` under `parent`.
pub fn md_end_drawer_button(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
) -> Entity {
    Md3EndDrawerButton::new().spawn(commands, parent, theme)
}
