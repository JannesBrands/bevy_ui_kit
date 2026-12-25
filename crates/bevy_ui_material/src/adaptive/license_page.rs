//! Material license page (ADAPT-01).
//!
//! Mirrors Flutter's `LicensePage` / `showLicensePage`
//! (`material/about.dart:294-318,599-695`): a page headed by the
//! application name/version/legalese, followed by the software
//! licenses in use.
//!
//! Flutter feeds the list from its global `LicenseRegistry`; this
//! crate deliberately has **no license registry coupling** — the
//! host supplies the entries as [`Md3LicenseEntry`] values (name +
//! text, kept in host order; Flutter's registry sorts packages
//! alphabetically).
//!
//! The entries render inside a foundation scroll viewport on a
//! Material surface (max width 600 dp, like Flutter's centered
//! `ConstrainedBox`), so long license texts scroll instead of
//! overflowing.
//!
//! [`Md3LicensePage::spawn_dialog`] hosts the page in an
//! [`Md3Dialog`] (the Bevy equivalent of Flutter pushing a page
//! route); its back action then also dismisses that dialog. A
//! standalone spawn only emits [`Md3LicenseBackRequested`] so the
//! host's own navigation decides.

use crate::components::actions::buttons::{Md3ButtonVariant, Md3CommonButton, md3_icon_glyph};
use crate::components::containment::spawn_text;
use crate::components::containment::surfaces::Md3Dialog;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::core::layout::Md3ScrollViewport;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::Pickable;
use bevy::prelude::EntityEvent;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, FlexDirection, Node, Overflow, RelativeCursorPosition,
    ScrollPosition, UiRect, Val,
};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

/// Maximum content width of the license page surface in dp
/// (Flutter's packages/detail `maxWidth: 600.0`, `about.dart:791,1109`).
pub const LICENSE_PAGE_MAX_WIDTH_DP: f32 = 600.0;

/// Default height of the licenses scroll viewport in dp.
pub const LICENSE_PAGE_DEFAULT_VIEWPORT_HEIGHT_DP: f32 = 360.0;

/// One host-supplied license (Flutter's registry entry reduced to
/// the two fields this surface paints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3LicenseEntry {
    /// Package/license name shown as the entry heading.
    pub name: String,
    /// License text shown under the heading.
    pub text: String,
}

impl Md3LicenseEntry {
    /// Creates an entry with `name` and license `text`.
    #[must_use]
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            text: text.into(),
        }
    }
}

/// Marker stamped on each rendered license entry container.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3LicenseEntryView {
    /// The entry name this container renders.
    pub name: String,
    /// Position of the entry in the host-supplied list.
    pub index: usize,
}

/// Runtime state stamped on a license-page root at spawn.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3LicensePageState {
    /// Configured application name, if any.
    pub application_name: Option<String>,
    /// Configured application version, if any.
    pub application_version: Option<String>,
    /// Number of license entries rendered.
    pub entry_count: usize,
    /// Whether the back action was activated at least once.
    pub back_requested: bool,
}

/// Emitted on a license-page root when its back action is
/// activated.
///
/// When the page is hosted in a dialog via
/// [`Md3LicensePage::spawn_dialog`], the dialog is also dismissed
/// (the Bevy equivalent of Flutter's `Navigator.pop`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3LicenseBackRequested {
    /// The license-page root entity.
    pub entity: Entity,
}

/// Builder for a Material license page (Flutter's `LicensePage`).
#[derive(Debug, Clone, PartialEq)]
pub struct Md3LicensePage {
    application_name: Option<String>,
    application_version: Option<String>,
    application_icon: Option<Md3IconId>,
    application_legalese: Option<String>,
    entries: Vec<Md3LicenseEntry>,
    title: String,
    back_label: String,
    show_back_action: bool,
    empty_text: String,
    viewport_height_dp: f32,
    /// Dialog entity to dismiss from the back action; set only by
    /// [`Self::spawn_dialog`].
    dismiss_on_back: Option<Entity>,
}

impl Md3LicensePage {
    /// Creates a license page with Flutter's `"Licenses"` title
    /// (the `licensesPageTitle` localization) and a back action.
    #[must_use]
    pub fn new() -> Self {
        Self {
            application_name: None,
            application_version: None,
            application_icon: None,
            application_legalese: None,
            entries: Vec::new(),
            title: "Licenses".to_owned(),
            back_label: "Back".to_owned(),
            show_back_action: true,
            empty_text: "No licenses available".to_owned(),
            viewport_height_dp: LICENSE_PAGE_DEFAULT_VIEWPORT_HEIGHT_DP,
            dismiss_on_back: None,
        }
    }

    /// Sets the application name shown in the page header.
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

    /// Sets the application icon shown in the header.
    #[must_use]
    pub fn application_icon(mut self, icon: Md3IconId) -> Self {
        self.application_icon = Some(icon);
        self
    }

    /// Sets the small-print legalese shown in the header.
    #[must_use]
    pub fn application_legalese(mut self, legalese: impl Into<String>) -> Self {
        self.application_legalese = Some(legalese.into());
        self
    }

    /// Replaces the host-supplied license entries (rendered in
    /// the given order).
    #[must_use]
    pub fn entries(mut self, entries: impl IntoIterator<Item = Md3LicenseEntry>) -> Self {
        self.entries = entries.into_iter().collect();
        self
    }

    /// Appends one license entry.
    #[must_use]
    pub fn entry(mut self, entry: Md3LicenseEntry) -> Self {
        self.entries.push(entry);
        self
    }

    /// Sets the page title (Flutter's `licensesPageTitle`).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the back action label.
    #[must_use]
    pub fn back_label(mut self, label: impl Into<String>) -> Self {
        self.back_label = label.into();
        self
    }

    /// Sets whether the back action is rendered. Defaults to
    /// `true` (Flutter's `AppBar` leading back button).
    #[must_use]
    pub const fn show_back_action(mut self, show: bool) -> Self {
        self.show_back_action = show;
        self
    }

    /// Sets the text rendered when there are no entries.
    #[must_use]
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = text.into();
        self
    }

    /// Sets the scroll viewport height in dp; non-finite or
    /// negative values fall back to
    /// [`LICENSE_PAGE_DEFAULT_VIEWPORT_HEIGHT_DP`].
    #[must_use]
    pub const fn viewport_height_dp(mut self, height_dp: f32) -> Self {
        self.viewport_height_dp = height_dp;
        self
    }

    /// Returns the number of configured entries.
    #[must_use]
    pub const fn entries_len(&self) -> usize {
        self.entries.len()
    }

    /// Returns the page title.
    #[must_use]
    pub fn title_value(&self) -> &str {
        &self.title
    }

    /// Resolved viewport height (sanitised).
    #[must_use]
    pub const fn resolved_viewport_height_dp(&self) -> f32 {
        positive_or(
            self.viewport_height_dp,
            LICENSE_PAGE_DEFAULT_VIEWPORT_HEIGHT_DP,
        )
    }

    /// Spawns the page under `parent` and returns its root entity.
    ///
    /// The root carries [`Md3LicensePageState`]; the back action
    /// (when shown) emits [`Md3LicenseBackRequested`] on it and
    /// flips `back_requested` — host navigation decides what pops.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the header, about section, viewport and back-action wiring"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let scheme = theme.color_scheme();
        let surface = scheme.color(SemanticToken::Surface);
        let state = Md3LicensePageState {
            application_name: self.application_name.clone(),
            application_version: self.application_version.clone(),
            entry_count: self.entries.len(),
            back_requested: false,
        };
        let a11y = Md3A11yMeta::new(Md3A11yRole::Region).with_label(self.title.clone());
        let root = parent
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    width: Val::Auto,
                    max_width: Val::Px(LICENSE_PAGE_MAX_WIDTH_DP),
                    padding: UiRect::new(
                        Val::Px(16.0),
                        Val::Px(16.0),
                        Val::Px(16.0),
                        Val::Px(16.0),
                    ),
                    row_gap: Val::Px(12.0),
                    ..Node::default()
                },
                BackgroundColor(surface),
                state,
                a11y,
            ))
            .id();
        let mut commands = parent.commands();

        // Header row: back action + title, mirroring the AppBar
        // leading/title pair of Flutter's nested LicensePage.
        let header = commands
            .spawn((
                ChildOf(root),
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    ..Node::default()
                },
                Pickable::IGNORE,
            ))
            .id();
        if self.show_back_action {
            let back = Md3CommonButton::new(self.back_label.clone())
                .variant(Md3ButtonVariant::Text)
                .icon(Md3IconId::ArrowBack)
                .spawn(&mut commands, header, theme);
            let dismiss_on_back = self.dismiss_on_back;
            commands.entity(back).observe(
                move |_: On<Activate>,
                      mut commands: Commands,
                      mut states: Query<&mut Md3LicensePageState>| {
                    if let Ok(mut state) = states.get_mut(root) {
                        state.back_requested = true;
                    }
                    commands.trigger(Md3LicenseBackRequested { entity: root });
                    if let Some(dialog) = dismiss_on_back {
                        commands.trigger(Md3Dismissed {
                            entity: dialog,
                            reason: DismissReason::Programmatic,
                        });
                    }
                },
            );
        }
        commands.entity(header).with_children(|child| {
            spawn_text(
                child,
                theme,
                self.title.clone(),
                SemanticToken::OnSurface,
                TypeScaleToken::TitleLarge,
            );
        });

        // About header: name / icon / version / legalese.
        let about = commands
            .spawn((
                ChildOf(root),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::new(Val::Px(0.0), Val::Px(0.0), Val::Px(12.0), Val::Px(0.0)),
                    ..Node::default()
                },
                Pickable::IGNORE,
            ))
            .id();
        let entries = self.entries.clone();
        let application_name = self.application_name.clone();
        let application_version = self.application_version.clone();
        let application_legalese = self.application_legalese.clone();
        let application_icon = self.application_icon.clone();
        let empty_text = self.empty_text.clone();
        let viewport_height = self.resolved_viewport_height_dp();
        commands.entity(about).with_children(|child| {
            if let Some(name) = application_name.as_deref().filter(|n| !n.trim().is_empty()) {
                spawn_text(
                    child,
                    theme,
                    name.to_owned(),
                    SemanticToken::OnSurface,
                    TypeScaleToken::HeadlineSmall,
                );
            }
            if let Some(icon) = application_icon {
                let on_surface_variant =
                    theme.color_scheme().color(SemanticToken::OnSurfaceVariant);
                child.spawn((
                    Text::new(md3_icon_glyph(&icon)),
                    Md3ButtonIcon { icon },
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(24.0)),
                        ..TextFont::default()
                    },
                    TextColor(on_surface_variant),
                    Pickable::IGNORE,
                ));
            }
            if let Some(version) = application_version
                .as_deref()
                .filter(|v| !v.trim().is_empty())
            {
                spawn_text(
                    child,
                    theme,
                    version.to_owned(),
                    SemanticToken::OnSurfaceVariant,
                    TypeScaleToken::BodyMedium,
                );
            }
            if let Some(legalese) = application_legalese
                .as_deref()
                .filter(|l| !l.trim().is_empty())
            {
                spawn_text(
                    child,
                    theme,
                    legalese.to_owned(),
                    SemanticToken::OnSurfaceVariant,
                    TypeScaleToken::BodySmall,
                );
            }
        });

        spawn_license_viewport(
            &mut commands,
            root,
            theme,
            &entries,
            &empty_text,
            viewport_height,
        );
        root
    }

    /// Spawns the page hosted in a basic [`Md3Dialog`] (Flutter's
    /// pushed `LicensePage` route reduced to the dialog route this
    /// crate has) and returns `(dialog surface, page root)`.
    ///
    /// The dialog carries the page title; the page's back action
    /// dismisses it.
    #[must_use]
    pub fn spawn_dialog(
        self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
    ) -> (Entity, Entity) {
        let mut page_root = Entity::PLACEHOLDER;
        let dialog_title = self.title.clone();
        let dialog = Md3Dialog::new()
            .title(dialog_title)
            .scrollable(false)
            .spawn_with_content(parent, theme, |content, dialog_entity| {
                let mut page = self.clone();
                page.dismiss_on_back = Some(dialog_entity);
                page_root = page.spawn(content, theme);
            });
        (dialog, page_root)
    }
}

impl Default for Md3LicensePage {
    fn default() -> Self {
        Self::new()
    }
}

/// Shows a license page hosted in a dialog under `parent`
/// (Flutter's `showLicensePage`, `about.dart:294-318`) and returns
/// `(dialog surface, page root)`. The page's back action dismisses
/// the dialog.
#[must_use]
pub fn show_license_page(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    page: Md3LicensePage,
) -> (Entity, Entity) {
    let mut result = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    commands.entity(parent).with_children(|child| {
        result = page.spawn_dialog(child, theme);
    });
    result
}

/// Spawns the licenses scroll viewport under `page_root`: a
/// foundation scroll bundle (the `Md3SimpleDialog` options pattern)
/// carrying one [`Md3LicenseEntryView`] container per entry.
fn spawn_license_viewport(
    commands: &mut Commands<'_, '_>,
    page_root: Entity,
    theme: &Md3Theme,
    entries: &[Md3LicenseEntry],
    empty_text: &str,
    viewport_height_dp: f32,
) {
    let scroll_config = crate::md3_scroll_config(false);
    let mut scroll_view = ScrollViewState::default();
    scroll_view.axis = ScrollAxis::Vertical;
    scroll_view.auto_measure = false;
    scroll_view.apply_effective_physics(&scroll_config.effective_physics());
    let viewport = commands
        .spawn((
            ChildOf(page_root),
            Md3ScrollViewport::default(),
            ScrollPosition(bevy::math::Vec2::ZERO),
            scroll_view,
            scroll_config,
            RelativeCursorPosition::default(),
            Node {
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                height: Val::Px(viewport_height_dp),
                min_height: Val::Px(0.0),
                flex_shrink: 1.0,
                align_self: AlignSelf::Stretch,
                ..Node::default()
            },
        ))
        .id();
    bevy_ui_foundation::register_scroll_drag_observers(commands, viewport);
    let column = commands
        .spawn((
            ChildOf(viewport),
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(16.0),
                padding: UiRect::new(Val::Px(16.0), Val::Px(16.0), Val::Px(16.0), Val::Px(16.0)),
                flex_shrink: 0.0,
                ..Node::default()
            },
        ))
        .id();
    if entries.is_empty() {
        commands.entity(column).with_children(|col| {
            spawn_text(
                col,
                theme,
                empty_text.to_owned(),
                SemanticToken::OnSurfaceVariant,
                TypeScaleToken::BodyMedium,
            );
        });
    }
    for (index, entry) in entries.iter().enumerate() {
        spawn_license_entry(commands, column, theme, entry, index);
    }
    bevy_ui_foundation::scroll::spawn_overscroll_indicator(
        commands,
        viewport,
        ScrollAxis::Vertical,
        crate::material_overscroll_indicator(theme),
    );
}

/// Spawns one license entry container (name heading + body text)
/// under the viewport `column`.
fn spawn_license_entry(
    commands: &mut Commands<'_, '_>,
    column: Entity,
    theme: &Md3Theme,
    entry: &Md3LicenseEntry,
    index: usize,
) {
    let container = commands
        .spawn((
            ChildOf(column),
            Md3LicenseEntryView {
                name: entry.name.clone(),
                index,
            },
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..Node::default()
            },
            Pickable::IGNORE,
        ))
        .id();
    commands.entity(container).with_children(|child| {
        spawn_text(
            child,
            theme,
            entry.name.clone(),
            SemanticToken::OnSurface,
            TypeScaleToken::TitleMedium,
        );
        if !entry.text.trim().is_empty() {
            spawn_text(
                child,
                theme,
                entry.text.clone(),
                SemanticToken::OnSurfaceVariant,
                TypeScaleToken::BodySmall,
            );
        }
    });
}
