//! Material About dialog and list tile (ADAPT-01).
//!
//! Mirrors Flutter's `AboutDialog` / `showAboutDialog` /
//! `showAdaptiveAboutDialog` and `AboutListTile`
//! (`material/about.dart:60-273,339-476`).
//!
//! The dialog shows the application icon, name (headline-small),
//! version (body-medium), legalese (body-small) and host-supplied
//! children, with custom actions plus the default Close action.
//!
//! Built on the existing [`Md3Dialog`] scrim/surface/actions
//! machinery — no separate surface implementation.
//!
//! Unlike Flutter there is no ambient `Title` widget or license
//! registry in Bevy.
//!
//! An unset application name falls back to `"About"`, and hosts
//! compose any extra content themselves (string children here, or
//! arbitrary widgets through [`Md3AboutDialog::spawn_with_content`]).
//!
//! Platform adaptation is the portable
//! [`Md3AdaptiveDialogPlatform`] dispatch from
//! [`super::adaptive_dialog`]; a Cupertino-capable host spawns its
//! own Cupertino surface when the resolved config says so.

use super::adaptive_dialog::{Md3AdaptiveDialogConfig, Md3AdaptiveDialogPlatform};
use crate::components::actions::buttons::md3_icon_glyph;
use crate::components::containment::lists::Md3ListItem;
use crate::components::containment::spawn_text;
use crate::components::containment::surfaces::{Md3Dialog, Md3DialogAction};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::events::Activate;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::relationship::Relationship;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use bevy::prelude::EntityEvent;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{AlignItems, FlexDirection, Node, UiRect, Val};

/// Vertical separation between the about header blocks and the
/// legalese/children (Flutter's `_textVerticalSeparation = 18.0`,
/// `about.dart:321`).
pub const ABOUT_TEXT_VERTICAL_SEPARATION_DP: f32 = 18.0;

/// Stable id of the default Close action on an [`Md3AboutDialog`],
/// carried by `Md3DialogActionActivated::action_id`.
pub const ABOUT_CLOSE_ACTION_ID: &str = "close";

/// Runtime state stamped on an about-dialog surface at spawn.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3AboutDialogState {
    /// Configured application name, if any (the painted heading may
    /// be the `"About"` fallback when this is `None`).
    pub application_name: Option<String>,
    /// Configured application version, if any.
    pub application_version: Option<String>,
    /// Configured application legalese, if any.
    pub application_legalese: Option<String>,
    /// Resolved adaptive dispatch for the surface.
    pub adaptive: Md3AdaptiveDialogConfig,
}

/// Content payload rendered inside the about dialog's surface.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AboutContent {
    /// Displayed application name, with the `"About"` fallback applied.
    name: String,
    /// Configured application version, or an empty string when unset.
    version: String,
    /// Configured application legalese, or an empty string when unset.
    legalese: String,
    /// Configured application icon, when set.
    icon: Option<Md3IconId>,
    /// Text children shown below the legalese, in order.
    children: Vec<String>,
}

/// Builder for a Material about dialog (Flutter's `AboutDialog`).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3AboutDialog {
    application_name: Option<String>,
    application_version: Option<String>,
    application_icon: Option<Md3IconId>,
    application_legalese: Option<String>,
    children: Vec<String>,
    actions: Vec<Md3DialogAction>,
    include_close_action: bool,
    platform: Option<Md3AdaptiveDialogPlatform>,
    barrier_dismissible: Option<bool>,
}

impl Md3AboutDialog {
    /// Creates an about dialog with no metadata and the default
    /// Close action.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            application_name: None,
            application_version: None,
            application_icon: None,
            application_legalese: None,
            children: Vec::new(),
            actions: Vec::new(),
            include_close_action: true,
            platform: None,
            barrier_dismissible: None,
        }
    }

    /// Sets the application name shown as the headline
    /// (Flutter's `applicationName`).
    #[must_use]
    pub fn application_name(mut self, name: impl Into<String>) -> Self {
        self.application_name = Some(name.into());
        self
    }

    /// Sets the application version shown under the name.
    #[must_use]
    pub fn application_version(mut self, version: impl Into<String>) -> Self {
        self.application_version = Some(version.into());
        self
    }

    /// Sets the application icon shown beside the name.
    #[must_use]
    pub fn application_icon(mut self, icon: Md3IconId) -> Self {
        self.application_icon = Some(icon);
        self
    }

    /// Sets the small-print legalese (copyright notice) shown
    /// below the version.
    #[must_use]
    pub fn application_legalese(mut self, legalese: impl Into<String>) -> Self {
        self.application_legalese = Some(legalese.into());
        self
    }

    /// Adds one text child below the legalese (Flutter's
    /// `children` entries reduced to text; arbitrary widgets go
    /// through [`Self::spawn_with_content`]).
    #[must_use]
    pub fn child(mut self, child: impl Into<String>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Replaces the text children.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.children = children.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the custom actions shown before the default Close
    /// action (Flutter's `AlertDialog.actions`).
    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = Md3DialogAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Appends one custom action.
    #[must_use]
    pub fn action(mut self, action: Md3DialogAction) -> Self {
        self.actions.push(action);
        self
    }

    /// Sets whether the default Close action is appended after the
    /// custom actions. Defaults to `true`; a custom action already
    /// carrying [`ABOUT_CLOSE_ACTION_ID`] suppresses the duplicate.
    #[must_use]
    pub const fn include_close_action(mut self, include: bool) -> Self {
        self.include_close_action = include;
        self
    }

    /// Pins the adaptive platform preference (see
    /// [`super::adaptive_dialog`]); unset resolves from the theme.
    #[must_use]
    pub const fn platform(mut self, platform: Md3AdaptiveDialogPlatform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Pins the platform preference from a Flutter target platform.
    #[must_use]
    pub const fn target_platform(
        self,
        platform: crate::foundations::typography_aggregate::Md3TargetPlatform,
    ) -> Self {
        self.platform(Md3AdaptiveDialogPlatform::from_target_platform(platform))
    }

    /// Sets the barrier-dismiss gate; unset resolves to the
    /// adaptive platform default (Material `true`, Cupertino
    /// `false`).
    #[must_use]
    pub const fn barrier_dismissible(mut self, dismissible: bool) -> Self {
        self.barrier_dismissible = Some(dismissible);
        self
    }

    /// Returns the configured application name, if any.
    #[must_use]
    pub fn application_name_value(&self) -> Option<&str> {
        self.application_name.as_deref()
    }

    /// Returns the configured application version, if any.
    #[must_use]
    pub fn application_version_value(&self) -> Option<&str> {
        self.application_version.as_deref()
    }

    /// Returns the configured legalese, if any.
    #[must_use]
    pub fn application_legalese_value(&self) -> Option<&str> {
        self.application_legalese.as_deref()
    }

    /// Returns the number of text children.
    #[must_use]
    pub const fn children_len(&self) -> usize {
        self.children.len()
    }

    /// Resolves the adaptive dispatch for `theme`.
    #[must_use]
    pub const fn resolved_config(&self, theme: &Md3Theme) -> Md3AdaptiveDialogConfig {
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

    /// Displayed heading: the configured name, or `"About"` when
    /// unset/blank (Bevy has no `Title` ancestor to inherit from).
    #[must_use]
    pub fn display_name(&self) -> String {
        self.application_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map_or_else(|| "About".to_owned(), ToOwned::to_owned)
    }

    /// Splits this builder into the inner `Md3Dialog`, the
    /// `AboutContent` payload and the resolved
    /// `Md3AdaptiveDialogConfig`.
    fn into_parts(self, theme: &Md3Theme) -> (Md3Dialog, AboutContent, Md3AdaptiveDialogConfig) {
        let config = self.resolved_config(theme);
        let content = AboutContent {
            name: self.display_name(),
            version: self.application_version.unwrap_or_default(),
            legalese: self.application_legalese.unwrap_or_default(),
            icon: self.application_icon,
            children: self.children.clone(),
        };
        let mut actions = self.actions.clone();
        let has_close = actions
            .iter()
            .any(|action| action.id.as_deref() == Some(ABOUT_CLOSE_ACTION_ID));
        if self.include_close_action && !has_close {
            actions.push(Md3DialogAction::new("Close").id(ABOUT_CLOSE_ACTION_ID));
        }
        let dialog = Md3Dialog::new()
            .scrollable(true)
            .barrier_dismissible(config.barrier_dismissible)
            .actions(actions);
        (dialog, content, config)
    }

    /// Builds the `Md3AboutDialogState` stamped on the spawned
    /// surface from this builder and `config`.
    fn state(&self, config: Md3AdaptiveDialogConfig) -> Md3AboutDialogState {
        Md3AboutDialogState {
            application_name: self.application_name.clone(),
            application_version: self.application_version.clone(),
            application_legalese: self.application_legalese.clone(),
            adaptive: config,
        }
    }

    /// Spawns the about dialog under `parent` and returns the
    /// dialog surface entity. The surface carries
    /// [`Md3AboutDialogState`] plus the resolved
    /// [`Md3AdaptiveDialogConfig`].
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_with_content(parent, theme, |_, _| {})
    }

    /// Like [`Self::spawn`], additionally running `content` inside
    /// the surface after the about header and before the actions
    /// row — the Bevy equivalent of Flutter's arbitrary `children`
    /// widgets.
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
        let config = self.resolved_config(theme);
        let state = self.state(config);
        let (dialog, about, _) = self.into_parts(theme);
        dialog.spawn_with_content(parent, theme, |inner, dialog_entity| {
            inner
                .commands()
                .entity(dialog_entity)
                .insert((state, config));
            spawn_about_content(inner, theme, &about);
            content(inner, dialog_entity);
        })
    }
}

impl Default for Md3AboutDialog {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns the about header column: icon + name/version row, then
/// legalese and the text children (Flutter's `ListBody` content,
/// `about.dart:421-444`).
fn spawn_about_content(
    content: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    about: &AboutContent,
) {
    let scheme = theme.color_scheme();
    let on_surface_variant = scheme.color(SemanticToken::OnSurfaceVariant);
    let mut column = content.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(ABOUT_TEXT_VERTICAL_SEPARATION_DP),
        padding: UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(24.0), Val::Px(0.0)),
        ..Node::default()
    });
    column.with_children(|inner| {
        let mut header = inner.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::FlexStart,
            column_gap: Val::Px(24.0),
            ..Node::default()
        });
        header.with_children(|row| {
            if let Some(icon) = &about.icon {
                row.spawn((
                    Md3ButtonIcon { icon: icon.clone() },
                    Text::new(md3_icon_glyph(icon)),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(24.0)),
                        ..TextFont::default()
                    },
                    TextColor(on_surface_variant),
                    Pickable::IGNORE,
                ));
            }
            let mut texts = row.spawn(Node {
                flex_direction: FlexDirection::Column,
                ..Node::default()
            });
            texts.with_children(|col| {
                spawn_text(
                    col,
                    theme,
                    about.name.clone(),
                    SemanticToken::OnSurface,
                    TypeScaleToken::HeadlineSmall,
                );
                if !about.version.trim().is_empty() {
                    spawn_text(
                        col,
                        theme,
                        about.version.clone(),
                        SemanticToken::OnSurfaceVariant,
                        TypeScaleToken::BodyMedium,
                    );
                }
            });
        });
        if !about.legalese.trim().is_empty() {
            spawn_text(
                inner,
                theme,
                about.legalese.clone(),
                SemanticToken::OnSurfaceVariant,
                TypeScaleToken::BodySmall,
            );
        }
        for child in &about.children {
            if !child.trim().is_empty() {
                spawn_text(
                    inner,
                    theme,
                    child.clone(),
                    SemanticToken::OnSurface,
                    TypeScaleToken::BodyMedium,
                );
            }
        }
    });
}

/// Shows an about dialog under `parent` (Flutter's `showAboutDialog`,
/// `about.dart:185-217`) and returns the dialog surface entity.
#[must_use]
pub fn show_about_dialog(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    about: Md3AboutDialog,
) -> Entity {
    let mut surface = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        surface = about.spawn(child, theme);
    });
    surface
}

/// Shows an adaptive about dialog (Flutter's
/// `showAdaptiveAboutDialog` / `AboutDialog.adaptive`,
/// `about.dart:241-273,367-374`).
///
/// Returns the Material-fallback surface plus the resolved
/// [`Md3AdaptiveDialogConfig`]; a Cupertino-capable host checks
/// [`Md3AdaptiveDialogConfig::host_must_spawn_cupertino`] and
/// spawns its own `CupertinoAlertDialog` instead (see
/// [`super::adaptive_dialog`]).
#[must_use]
pub fn show_adaptive_about_dialog(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    about: Md3AboutDialog,
) -> (Entity, Md3AdaptiveDialogConfig) {
    let config = about.resolved_config(theme);
    let surface = show_about_dialog(commands, parent, theme, about);
    (surface, config)
}

/// Marker/state stamped on a spawned [`Md3AboutListTile`] root.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3AboutListTileState {
    /// Configured application name, if any.
    pub application_name: Option<String>,
    /// Configured application version, if any.
    pub application_version: Option<String>,
    /// Whether the tile was spawned dense.
    pub dense: bool,
    /// Whether the tile is enabled (tappable).
    pub enabled: bool,
}

/// Emitted on an about-list-tile root when it is activated.
///
/// Fires before the (optional) dialog spawn, so hosts that set
/// `open_on_tap(false)` — or that route activation through their
/// own navigator — can read the tile identity here. Hosts using
/// the default wiring observe the spawned [`Md3AboutDialog`]
/// surface under the dialog parent instead.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3AboutListTileActivated {
    /// The tile root entity that was activated.
    pub entity: Entity,
    /// The configured application name, if any.
    pub application_name: Option<String>,
}

/// Builder for an about list tile (Flutter's `AboutListTile`,
/// `about.dart:60-166`): a list row whose activation opens an
/// [`Md3AboutDialog`].
///
/// Built on [`Md3ListItem`]: the headline is the tile's
/// `title` or `"About <application name>"`, the subtitle is the
/// application version, and the leading slot carries the tile
/// `icon` (distinct from the dialog's application icon).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3AboutListTile {
    icon: Option<Md3IconId>,
    title: Option<String>,
    application_name: Option<String>,
    application_version: Option<String>,
    application_icon: Option<Md3IconId>,
    application_legalese: Option<String>,
    children: Vec<String>,
    actions: Vec<Md3DialogAction>,
    dense: bool,
    enabled: bool,
    open_on_tap: bool,
    dialog_parent: Option<Entity>,
    platform: Option<Md3AdaptiveDialogPlatform>,
}

impl Md3AboutListTile {
    /// Creates an enabled, non-dense about tile that opens the
    /// about dialog on activation.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            icon: None,
            title: None,
            application_name: None,
            application_version: None,
            application_icon: None,
            application_legalese: None,
            children: Vec::new(),
            actions: Vec::new(),
            dense: false,
            enabled: true,
            open_on_tap: true,
            dialog_parent: None,
            platform: None,
        }
    }

    /// Sets the leading drawer icon (Flutter's `icon`; distinct
    /// from [`Self::application_icon`]).
    #[must_use]
    pub fn icon(mut self, icon: Md3IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the tile headline explicitly (Flutter's `child`);
    /// unset it is `"About <application name>"`.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the application name used in the default headline and
    /// passed to the dialog caption.
    #[must_use]
    pub fn application_name(mut self, name: impl Into<String>) -> Self {
        self.application_name = Some(name.into());
        self
    }

    /// Sets the application version shown as the tile subtitle and
    /// in the dialog.
    #[must_use]
    pub fn application_version(mut self, version: impl Into<String>) -> Self {
        self.application_version = Some(version.into());
        self
    }

    /// Sets the application icon shown in the dialog (not the
    /// tile's leading icon).
    #[must_use]
    pub fn application_icon(mut self, icon: Md3IconId) -> Self {
        self.application_icon = Some(icon);
        self
    }

    /// Sets the dialog legalese.
    #[must_use]
    pub fn application_legalese(mut self, legalese: impl Into<String>) -> Self {
        self.application_legalese = Some(legalese.into());
        self
    }

    /// Adds one text child to the opened dialog.
    #[must_use]
    pub fn child(mut self, child: impl Into<String>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Sets custom actions for the opened dialog (the default
    /// Close action is still appended by [`Md3AboutDialog`]).
    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = Md3DialogAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Sets the dense height tier (Flutter's `dense`).
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Sets whether the tile is enabled; a disabled tile paints
    /// disabled and never opens the dialog.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets whether activation spawns the about dialog. When
    /// `false`, activation only emits [`Md3AboutListTileActivated`]
    /// for host routing. Defaults to `true`.
    #[must_use]
    pub const fn open_on_tap(mut self, open: bool) -> Self {
        self.open_on_tap = open;
        self
    }

    /// Pins the entity the dialog is spawned under on activation
    /// (typically the app root). Unset, activation spawns under
    /// the tile's rootmost ancestor — or the tile itself when it
    /// has no parent.
    #[must_use]
    pub const fn dialog_parent(mut self, parent: Entity) -> Self {
        self.dialog_parent = Some(parent);
        self
    }

    /// Pins the adaptive platform preference passed to the dialog.
    #[must_use]
    pub const fn platform(mut self, platform: Md3AdaptiveDialogPlatform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Returns the resolved tile headline.
    #[must_use]
    pub fn display_title(&self) -> String {
        if let Some(title) = self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            return title.to_owned();
        }
        self.application_name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map_or_else(|| "About".to_owned(), |name| format!("About {name}"))
    }

    /// Builds the dialog this tile opens.
    #[must_use]
    pub fn about_dialog(&self) -> Md3AboutDialog {
        let mut dialog = Md3AboutDialog::new()
            .children(self.children.clone())
            .actions(self.actions.clone());
        if let Some(name) = &self.application_name {
            dialog = dialog.application_name(name.clone());
        }
        if let Some(version) = &self.application_version {
            dialog = dialog.application_version(version.clone());
        }
        if let Some(icon) = &self.application_icon {
            dialog = dialog.application_icon(icon.clone());
        }
        if let Some(legalese) = &self.application_legalese {
            dialog = dialog.application_legalese(legalese.clone());
        }
        if let Some(platform) = self.platform {
            dialog = dialog.platform(platform);
        }
        dialog
    }

    /// Spawns the tile under `parent` and returns its root entity.
    ///
    /// Headless-safe: activation spawning is observer-driven and
    /// resolves the theme from the `Md3Theme` resource when one is
    /// registered (falling back to [`Md3Theme::default`]).
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let headline = self.display_title();
        let mut item = Md3ListItem::<()>::new()
            .headline(headline)
            .dense(self.dense)
            .disabled(!self.enabled);
        if let Some(version) = self
            .application_version
            .as_deref()
            .filter(|v| !v.trim().is_empty())
        {
            item = item.supporting_text(version.to_owned());
        }
        if let Some(icon) = &self.icon {
            item = item.leading_icon(icon.clone());
        }
        let tile = item.spawn(parent, theme);
        let state = Md3AboutListTileState {
            application_name: self.application_name.clone(),
            application_version: self.application_version.clone(),
            dense: self.dense,
            enabled: self.enabled,
        };
        let mut commands = parent.commands();
        commands.entity(tile).insert(state);
        if self.enabled {
            let dialog = self.about_dialog();
            let application_name = self.application_name.clone();
            let dialog_parent = self.dialog_parent;
            let open_on_tap = self.open_on_tap;
            commands.entity(tile).observe(
                move |activated: On<Activate>,
                      mut commands: Commands,
                      theme: Option<Res<Md3Theme>>,
                      parents: Query<&ChildOf>| {
                    commands.trigger(Md3AboutListTileActivated {
                        entity: activated.entity,
                        application_name: application_name.clone(),
                    });
                    if !open_on_tap {
                        return;
                    }
                    let theme = theme.as_deref().cloned().unwrap_or_default();
                    let parent =
                        dialog_parent.unwrap_or_else(|| root_of(activated.entity, &parents));
                    let dialog = dialog.clone();
                    commands.entity(parent).with_children(|child| {
                        let _ = dialog.spawn(child, &theme);
                    });
                },
            );
        }
        tile
    }
}

impl Default for Md3AboutListTile {
    fn default() -> Self {
        Self::new()
    }
}

/// Rootmost ancestor of `entity` through `ChildOf` links (the tile
/// itself when parentless), with a bounded walk.
fn root_of(entity: Entity, parents: &Query<&ChildOf>) -> Entity {
    let mut current = entity;
    for _ in 0..64 {
        match parents.get(current) {
            Ok(parent) => current = parent.get(),
            Err(_) => break,
        }
    }
    current
}
