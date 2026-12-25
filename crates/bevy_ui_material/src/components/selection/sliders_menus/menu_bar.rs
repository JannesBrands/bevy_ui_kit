//! `MenuBar` and the standalone `SubmenuButton` composite (md-surfaces
//! WP-12).
//!
//! Split out of `menu.rs` for the LOC limit: this module owns the
//! horizontal bar row of section triggers, the controller state that
//! tracks which section is open, and the sibling hover gate Flutter
//! gives `MenuBar` children (`menu_anchor.dart:843-904,1750-1790`).
//!
//! Each section is a text-variant button toggling an entity-anchored
//! `Md3Menu` panel (the same spawn path dropdowns use), so nested
//! submenus, portal placement, focus lifecycle, and dismissal events
//! come from the existing menu machinery unchanged.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu_state::{Md3MenuItem, Md3MenuState};
use crate::components::actions::buttons::{Md3ButtonVariant, Md3CommonButton};
use crate::core::events::{Activate, DismissReason, Md3Dismissed, Md3MenuCancelled};
use crate::foundations::button_style::Md3ButtonStyle;
use crate::foundations::component_themes_rest::{
    Md3MenuAnchorThemeData, Md3MenuBarThemeData, Md3MenuButtonThemeData,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::events::PointerOver;
use bevy::ui::{BackgroundColor, FlexDirection, Node};

/// Controller state of a spawned [`Md3MenuBar`]: which section's panel
/// is currently open, if any.
///
/// Mirrors Flutter's `MenuController` role for a bar
/// (`menu_anchor.dart:368-376`): the bar's trigger observers are the
/// only writers during pointer interaction.
///
/// Activating a section toggles it, and hovering a sibling while one
/// section is open switches to the hovered section (the sibling hover
/// gate). Panel closes that bypass the triggers (item selection,
/// Escape) leave the recorded section in place until the next trigger
/// interaction, where the hover gate re-validates it against the
/// panels and clears it when none is open. The state is an interaction
/// hint, not a second source of truth for [`Md3MenuState::open`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3MenuBarState {
    /// Index (in spawn order) of the section whose panel is open.
    pub open_section: Option<usize>,
}

impl Md3MenuBarState {
    /// Returns `true` when any section panel is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open_section.is_some()
    }
}

/// One section of a [`Md3MenuBar`]: a label, its panel entries, and an
/// optional disabled flag (Flutter `SubmenuButton` in a `MenuBar`,
/// `menu_anchor.dart:1750-1790`).
///
/// A section with no entries spawns a disabled trigger, matching
/// Flutter (an empty `menuChildren` list disables the button,
/// `menu_anchor.dart:1887`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Md3MenuBarSection {
    /// Visible trigger label.
    pub label: String,
    /// Panel entries opened by the trigger.
    pub items: Vec<Md3MenuItem>,
    /// Whether the trigger ignores activation.
    pub disabled: bool,
}

impl Md3MenuBarSection {
    /// Creates an enabled section with no entries.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            disabled: false,
        }
    }

    /// Sets the panel entries.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Appends one panel entry.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Marks the section trigger disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Effective disabled state: explicit flag or no entries to show.
    #[must_use]
    pub const fn is_effectively_disabled(&self) -> bool {
        self.disabled || self.items.is_empty()
    }
}

/// Closes every section menu except `except`, reporting each close as
/// a programmatic dismissal plus [`Md3MenuCancelled`] (a sibling
/// switch is a cancel for the panel being replaced, never a
/// selection). Already-closed panels are left untouched so events
/// fire exactly once per close.
fn close_other_sections(
    menus: &mut Query<&mut Md3MenuState>,
    commands: &mut Commands,
    section_menus: &[Entity],
    except: usize,
) {
    for (index, menu) in section_menus.iter().enumerate() {
        if index == except {
            continue;
        }
        if let Ok(mut state) = menus.get_mut(*menu)
            && state.is_open()
        {
            state.close();
            commands.trigger(Md3Dismissed {
                entity: *menu,
                reason: DismissReason::Programmatic,
            });
            commands.trigger(Md3MenuCancelled { entity: *menu });
        }
    }
}

/// Opens section `index` of a bar (closing any open sibling first) and
/// records it on the bar state. No-op for a disabled/empty section or
/// when the section is already the open one.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring for the bar's section menus"
)]
fn open_bar_section(
    index: usize,
    enabled: bool,
    bar: Entity,
    section_menus: &[Entity],
    bas: &mut Query<&mut Md3MenuBarState>,
    menus: &mut Query<&mut Md3MenuState>,
    commands: &mut Commands,
) {
    if !enabled {
        return;
    }
    let Some(menu) = section_menus.get(index).copied() else {
        return;
    };
    if menus.get(menu).is_ok_and(Md3MenuState::is_open) {
        return;
    }
    close_other_sections(menus, commands, section_menus, index);
    if let Ok(mut state) = menus.get_mut(menu) {
        state.open();
    }
    if let Ok(mut bar_state) = bas.get_mut(bar) {
        bar_state.open_section = Some(index);
    }
}

/// Spawns one bar section trigger + anchored panel and returns
/// `(trigger, menu)`. Shared by [`Md3MenuBar::spawn`] and
/// [`Md3SubmenuButton::spawn`]; observers are attached by the caller
/// because the bar and standalone toggle rules differ.
#[allow(
    clippy::large_types_passed_by_value,
    reason = "matches the by-value Md3ButtonStyle convention in component_theme_lerp (the style value the lerp consumes)"
)]
fn spawn_section_trigger(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    label: &str,
    items: Vec<Md3MenuItem>,
    disabled: bool,
    tooltip: Option<String>,
    button_style: Option<Md3ButtonStyle>,
    menu_anchor_theme: Option<Md3MenuAnchorThemeData>,
) -> (Entity, Entity) {
    let mut trigger_builder = Md3CommonButton::new(label.to_owned())
        .variant(Md3ButtonVariant::Text)
        .disabled(disabled);
    if let Some(tooltip) = tooltip {
        trigger_builder = trigger_builder.tooltip(tooltip);
    }
    // WP-26-11/MAT-01: the effective `MenuButtonThemeData.style`
    // (builder theme > `Md3Theme.menu_button_theme`, resolved by the
    // caller) rides the trigger button under any widget style.
    if let Some(style) = button_style {
        trigger_builder = trigger_builder.style(style);
    }
    let trigger = trigger_builder.spawn(commands, parent, theme);
    let mut menu_builder = super::menu::Md3Menu::new().items(items).dropdown(trigger);
    if let Some(anchor_theme) = menu_anchor_theme {
        menu_builder = menu_builder.menu_anchor_theme_data(anchor_theme);
    }
    let menu = menu_builder.spawn(commands, trigger, theme);
    (trigger, menu)
}

/// Horizontal menu bar builder (Flutter `MenuBar`,
/// `menu_anchor.dart:843-904`): a row of section triggers, each
/// toggling its own anchored panel.
///
/// Spawning returns `(bar, sections)`: the bar row entity (carrying
/// [`Md3MenuBarState`]) and one `(trigger, menu)` pair per section in
/// spawn order.
///
/// Activating a trigger toggles its section (closing any open sibling);
/// hovering a sibling trigger while a section is open switches to it
/// (Flutter's sibling hover gate — hover alone never opens the first
/// section).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Md3MenuBar {
    sections: Vec<Md3MenuBarSection>,
    theme_data: Option<Md3MenuBarThemeData>,
    menu_button_theme: Option<Md3MenuButtonThemeData>,
}

impl Md3MenuBar {
    /// Creates an empty menu bar.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            sections: Vec::new(),
            theme_data: None,
            menu_button_theme: None,
        }
    }

    /// Sets the component-theme overrides (`MenuBarThemeData`,
    /// WP-26-11/MAT-01) resolved under `Md3Theme::menu_bar_theme`:
    /// the style's background paints the bar row.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3MenuBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the trigger-button theme overrides
    /// (`MenuButtonThemeData`, WP-26-11/MAT-01) resolved under
    /// `Md3Theme::menu_button_theme`.
    #[must_use]
    pub const fn menu_button_theme_data(mut self, theme_data: Md3MenuButtonThemeData) -> Self {
        self.menu_button_theme = Some(theme_data);
        self
    }

    /// Appends one section from a [`Md3MenuBarSection`].
    #[must_use]
    pub fn section(mut self, section: Md3MenuBarSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Appends one section from a label and its panel entries.
    #[must_use]
    pub fn labeled_section(
        self,
        label: impl Into<String>,
        items: impl IntoIterator<Item = Md3MenuItem>,
    ) -> Self {
        self.section(Md3MenuBarSection::new(label).items(items))
    }

    /// Appends several sections.
    #[must_use]
    pub fn sections(mut self, sections: impl IntoIterator<Item = Md3MenuBarSection>) -> Self {
        self.sections.extend(sections);
        self
    }

    /// Spawns the bar under `parent`, resolving the theme from the
    /// nearest `ThemeScope` at or above `parent`
    /// (WP-26-11/MAT-02; `fallback` outside every scope).
    #[must_use]
    pub fn spawn_scoped(
        self,
        world: &mut bevy::ecs::world::World,
        parent: Entity,
        fallback: &Md3Theme,
    ) -> (Entity, Vec<(Entity, Entity)>) {
        let theme =
            crate::foundations::theme_scope::theme_for_spawn_parent(world, parent, fallback);
        let spawned = {
            let mut commands = world.commands();
            self.spawn(&mut commands, parent, &theme)
        };
        world.flush();
        spawned
    }

    /// Spawns the bar row under `parent`.
    ///
    /// Returns `(bar_entity, section_pairs)` with one
    /// `(trigger, menu)` pair per section, in builder order.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the bar row, section triggers, and their toggle/hover observers (WP-26-11 theme wiring)"
    )]
    pub fn spawn(
        self,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
    ) -> (Entity, Vec<(Entity, Entity)>) {
        // WP-26-11/MAT-01: builder bar theme > `Md3Theme.menu_bar_theme`;
        // the style background paints the bar row through the theme
        // binding (runtime repaint follows the scheme), and the
        // menu-button style rides every section trigger.
        let bar_theme = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.menu_bar_theme.as_ref());
        let trigger_style = self
            .menu_button_theme
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.menu_button_theme.as_ref())
            .style;
        let bar = commands
            .spawn((
                Md3MenuBarState::default(),
                ChildOf(parent),
                Node {
                    flex_direction: FlexDirection::Row,
                    ..Node::default()
                },
            ))
            .id();
        if let Some(token) = bar_theme
            .style
            .as_ref()
            .and_then(|style| style.background_color)
        {
            commands.entity(bar).insert((
                ThemeBackgroundColor::new(token),
                BackgroundColor(theme.color_scheme().color(token)),
            ));
        }

        let mut pairs: Vec<(Entity, Entity)> = Vec::with_capacity(self.sections.len());
        let mut enabled: Vec<bool> = Vec::with_capacity(self.sections.len());
        for section in &self.sections {
            let section_disabled = section.is_effectively_disabled();
            enabled.push(!section_disabled);
            pairs.push(spawn_section_trigger(
                commands,
                bar,
                theme,
                &section.label,
                section.items.clone(),
                section_disabled,
                None,
                trigger_style,
                None,
            ));
        }
        let section_menus: Vec<Entity> = pairs.iter().map(|(_, menu)| *menu).collect();

        for (index, (trigger, _menu)) in pairs.iter().enumerate() {
            let trigger = *trigger;
            let bar_entity = bar;
            let menus_for_click = section_menus.clone();
            let enabled_for_click = enabled[index];
            commands.entity(trigger).observe(
                move |_event: On<Activate>,
                      mut bas: Query<&mut Md3MenuBarState>,
                      mut menus: Query<&mut Md3MenuState>,
                      mut commands: Commands| {
                    let this_menu = menus_for_click[index];
                    let is_open = menus.get(this_menu).is_ok_and(Md3MenuState::is_open);
                    if is_open {
                        if let Ok(mut state) = menus.get_mut(this_menu) {
                            state.close();
                        }
                        commands.trigger(Md3Dismissed {
                            entity: this_menu,
                            reason: DismissReason::Programmatic,
                        });
                        commands.trigger(Md3MenuCancelled { entity: this_menu });
                        if let Ok(mut bar_state) = bas.get_mut(bar_entity)
                            && bar_state.open_section == Some(index)
                        {
                            bar_state.open_section = None;
                        }
                    } else {
                        open_bar_section(
                            index,
                            enabled_for_click,
                            bar_entity,
                            &menus_for_click,
                            &mut bas,
                            &mut menus,
                            &mut commands,
                        );
                    }
                },
            );

            // Sibling hover gate: hovering another section's trigger
            // while a section is open switches to it (Flutter
            // `MenuBar` hover behaviour, `menu_anchor.dart:1275-1280`);
            // with nothing open, hover alone opens nothing.
            let menus_for_hover = section_menus.clone();
            let enabled_for_hover = enabled[index];
            commands.entity(trigger).observe(
                move |event: On<PointerOver>,
                      mut bas: Query<&mut Md3MenuBarState>,
                      mut menus: Query<&mut Md3MenuState>,
                      mut commands: Commands| {
                    // Hover-switching is mouse behaviour; a finger
                    // dragging over a trigger switches nothing.
                    if event.pointer.id.is_touch() {
                        return;
                    }
                    // Validate against the panels themselves, not the
                    // recorded section: a close bypassing the triggers
                    // (item selection, Escape, outside click,
                    // programmatic `Md3MenuState::close`) leaves
                    // `open_section` stale, and hover must not open a
                    // sibling when nothing is actually open.
                    let any_open = menus_for_hover
                        .iter()
                        .any(|menu| menus.get(*menu).is_ok_and(Md3MenuState::is_open));
                    if any_open {
                        open_bar_section(
                            index,
                            enabled_for_hover,
                            bar_entity,
                            &menus_for_hover,
                            &mut bas,
                            &mut menus,
                            &mut commands,
                        );
                    } else if let Ok(mut bar_state) = bas.get_mut(bar_entity) {
                        bar_state.open_section = None;
                    }
                },
            );
        }

        (bar, pairs)
    }
}

/// Standalone submenu button (Flutter `SubmenuButton`,
/// `menu_anchor.dart:1750-1790`): a text trigger that toggles its own
/// anchored panel, usable on its own or as a menu-bar section.
///
/// Spawning returns `(trigger, menu)`. An empty panel or
/// [`Self::disabled`] spawns a disabled trigger (Flutter disables a
/// `SubmenuButton` whose `menuChildren` is empty).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Md3SubmenuButton {
    label: String,
    items: Vec<Md3MenuItem>,
    disabled: bool,
    tooltip: Option<String>,
    menu_button_theme: Option<Md3MenuButtonThemeData>,
    menu_anchor_theme: Option<Md3MenuAnchorThemeData>,
}

impl Md3SubmenuButton {
    /// Creates a submenu button with the given trigger label and no
    /// panel entries.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            disabled: false,
            tooltip: None,
            menu_button_theme: None,
            menu_anchor_theme: None,
        }
    }

    /// Sets the trigger-button theme overrides
    /// (`MenuButtonThemeData`, WP-26-11/MAT-01) resolved under
    /// `Md3Theme::menu_button_theme`.
    #[must_use]
    pub const fn menu_button_theme_data(mut self, theme_data: Md3MenuButtonThemeData) -> Self {
        self.menu_button_theme = Some(theme_data);
        self
    }

    /// Sets the opened-panel theme overrides (`MenuThemeData`,
    /// WP-26-11/MAT-01) resolved under `Md3Theme::menu_anchor_theme`
    /// by the panel spawn.
    #[must_use]
    pub fn menu_anchor_theme_data(mut self, theme_data: Md3MenuAnchorThemeData) -> Self {
        self.menu_anchor_theme = Some(theme_data);
        self
    }

    /// Sets the panel entries.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = Md3MenuItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Appends one panel entry.
    #[must_use]
    pub fn item(mut self, item: Md3MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Marks the button disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the trigger tooltip.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Spawns the trigger + menu under `parent`.
    ///
    /// Returns `(trigger_entity, menu_entity)`. Activating the trigger
    /// toggles the panel; a close without selection reports
    /// `Md3MenuCancelled`, exactly like the popup-menu composite.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands,
        parent: Entity,
        theme: &Md3Theme,
    ) -> (Entity, Entity) {
        let disabled = self.disabled || self.items.is_empty();
        let trigger_style = self
            .menu_button_theme
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.menu_button_theme.as_ref())
            .style;
        let (trigger, menu) = spawn_section_trigger(
            commands,
            parent,
            theme,
            &self.label,
            self.items.clone(),
            disabled,
            self.tooltip.clone(),
            trigger_style,
            self.menu_anchor_theme.clone(),
        );
        if !disabled {
            commands.entity(trigger).observe(
                move |_event: On<Activate>,
                      mut menus: Query<&mut Md3MenuState>,
                      mut commands: Commands| {
                    let Ok(mut state) = menus.get_mut(menu) else {
                        return;
                    };
                    if state.is_open() {
                        state.close();
                        commands.trigger(Md3Dismissed {
                            entity: menu,
                            reason: DismissReason::Programmatic,
                        });
                        commands.trigger(Md3MenuCancelled { entity: menu });
                    } else {
                        state.open();
                    }
                },
            );
        }
        (trigger, menu)
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test fixtures assert on spawned entities"
    )]

    use super::super::menu_state::{Md3MenuItem, Md3MenuState};
    use super::{Md3MenuBar, Md3MenuBarState};
    use crate::Md3Plugin;
    use crate::core::events::Activate;
    use crate::foundations::theme::Md3Theme;
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::entity::Entity;
    use bevy::math::Vec2;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerOver};
    use bevy::picking::pointer::{Location, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::Node;

    fn pointer_over(entity: Entity) -> PointerOver {
        PointerOver {
            entity,
            pointer: Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1280,
                        height: 720,
                    },
                    position: Vec2::new(8.0, 8.0),
                },
            ),
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        }
    }

    fn is_open(app: &App, menu: Entity) -> bool {
        app.world()
            .get::<Md3MenuState>(menu)
            .is_some_and(Md3MenuState::is_open)
    }

    fn open_section(app: &App, bar: Entity) -> Option<usize> {
        app.world()
            .get::<Md3MenuBarState>(bar)
            .expect("bar state")
            .open_section
    }

    #[test]
    fn sibling_hover_does_not_open_after_panel_closed_bypassing_trigger() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3Plugin);
        let parent = app.world_mut().spawn(Node::default()).id();
        let theme = Md3Theme::default();
        let (bar, pairs) = {
            let mut commands = app.world_mut().commands();
            Md3MenuBar::new()
                .labeled_section("File", [Md3MenuItem::new("new", "New")])
                .labeled_section("Edit", [Md3MenuItem::new("undo", "Undo")])
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let (file_trigger, file_menu) = *pairs.first().expect("file section");
        let (edit_trigger, edit_menu) = *pairs.get(1).expect("edit section");

        // Open File through its trigger, as a click would.
        app.world_mut().trigger(Activate {
            entity: file_trigger,
        });
        app.update();
        assert!(is_open(&app, file_menu), "File opens on activation");
        assert_eq!(open_section(&app, bar), Some(0));

        // Simulate a close that bypasses the triggers (item
        // selection, Escape, outside click, or a programmatic
        // `Md3MenuState::close`): the panel closes but the bar's
        // recorded section stays stale.
        app.world_mut()
            .get_mut::<Md3MenuState>(file_menu)
            .expect("file menu state")
            .close();
        assert!(!is_open(&app, file_menu));
        assert_eq!(
            open_section(&app, bar),
            Some(0),
            "precondition: the bypassing close leaves a stale section"
        );

        // Hovering the sibling must not open it, and must clear the
        // stale recorded section.
        app.world_mut().trigger(pointer_over(edit_trigger));
        app.update();
        assert!(!is_open(&app, file_menu), "File stays closed");
        assert!(
            !is_open(&app, edit_menu),
            "hover alone opens nothing when no panel is open"
        );
        assert_eq!(
            open_section(&app, bar),
            None,
            "the stale recorded section is cleared"
        );

        // While a panel genuinely is open, hovering a sibling still
        // switches to it.
        app.world_mut().trigger(Activate {
            entity: file_trigger,
        });
        app.update();
        assert!(is_open(&app, file_menu), "File reopens on activation");
        app.world_mut().trigger(pointer_over(edit_trigger));
        app.update();
        assert!(!is_open(&app, file_menu), "the sibling panel closes");
        assert!(is_open(&app, edit_menu), "the hovered sibling opens");
        assert_eq!(open_section(&app, bar), Some(1));
    }
}
