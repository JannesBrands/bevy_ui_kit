//! The anchored FAB menu (extracted from `fab.rs` for the 1,000-line
//! file limit, WP-20-1 loc-check split).

use super::buttons::{
    Md3ButtonSize, Md3IconButton, Md3IconButtonVariant, apply_fab_menu_open_state,
    sync_fab_menu_tab_stops,
};
use super::fab::{Md3Fab, Md3FabColor, Md3FabSize};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, sync_tab_stop};
use crate::core::assets::Md3IconId;
use crate::core::events::{Activate, Md3Toggled};
use crate::core::states::Md3Disabled;
use crate::foundations::theme::Md3Theme;
use bevy::app::Last;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query};
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::prelude::{
    AlignItems, BackgroundColor, FlexDirection, FontSize, JustifyContent, Node, Text, TextColor,
    TextFont, UiRect, Val,
};

/// Marker on a visible FAB-menu action label pill (its fill and ink
/// are spawn snapshots the theme-change sync below re-solves).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Md3FabMenuActionLabel;

/// Open/closed state of a [`FabMenu`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3FabMenuState {
    /// Whether the action menu is expanded.
    pub open: bool,
}

/// One entry of a [`FabMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3FabMenuEntry {
    /// Icon shown by the action FAB.
    pub icon: Md3IconId,
    /// Accessible and visible label.
    pub label: String,
}

/// An expandable action menu anchored to a FAB trigger.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct FabMenu {
    /// Trigger FAB entity.
    pub trigger: Entity,
    /// Dedicated close-button entity.
    pub close: Option<Entity>,
    /// Action FAB entities in declaration order.
    pub actions: Vec<Entity>,
    /// Whether the whole menu ignores activation.
    pub disabled: bool,
}

/// Marker for the trigger FAB of a [`FabMenu`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3FabMenuTrigger;

/// Marker for the dedicated close button of a [`FabMenu`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3FabMenuClose;

/// Marker for one action FAB of a [`FabMenu`].
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3FabMenuAction {
    /// Zero-based index of the action.
    pub index: usize,
    /// Visible label of the action.
    pub label: String,
}

/// Fluent builder for [`FabMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3FabMenu {
    /// The component produced by the builder.
    pub spec: FabMenu,
    state: Md3FabMenuState,
    trigger_icon: Md3IconId,
    size: Md3FabSize,
    color: Md3FabColor,
    entries: Vec<Md3FabMenuEntry>,
}

impl Md3FabMenu {
    /// Starts a closed FAB menu with an add trigger.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spec: FabMenu {
                trigger: Entity::PLACEHOLDER,
                close: None,
                actions: Vec::new(),
                disabled: false,
            },
            state: Md3FabMenuState { open: false },
            trigger_icon: Md3IconId::Add,
            size: Md3FabSize::Standard,
            color: Md3FabColor::Primary,
            entries: Vec::new(),
        }
    }

    /// Sets the trigger icon.
    #[must_use]
    pub fn trigger_icon(mut self, icon: Md3IconId) -> Self {
        self.trigger_icon = icon;
        self
    }

    /// Sets the FAB size shared by the trigger and the actions.
    #[must_use]
    pub const fn size(mut self, size: Md3FabSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the container colour role shared by all FABs.
    #[must_use]
    pub const fn color(mut self, color: Md3FabColor) -> Self {
        self.color = color;
        self
    }

    /// Sets the initial open state.
    #[must_use]
    pub const fn open(mut self, open: bool) -> Self {
        self.state.open = open;
        self
    }

    /// Sets the disabled state.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.spec.disabled = disabled;
        self
    }

    /// Adds an action with an icon and a label.
    #[must_use]
    pub fn action(mut self, icon: Md3IconId, label: impl Into<String>) -> Self {
        self.entries.push(Md3FabMenuEntry {
            icon,
            label: label.into(),
        });
        self
    }

    /// Spawns the FAB menu under `parent` and returns the container entity.
    #[must_use]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        ensure_fab_menu_tab_stop_sync(commands);
        let open = self.state.open;
        let disabled = self.spec.disabled;
        let size = self.size;
        let color = self.color;

        let root = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    row_gap: Val::Px(12.0),
                    ..Node::default()
                },
                Md3A11yMeta::new(Md3A11yRole::Generic),
                self.state,
                ChildOf(parent),
            ))
            .id();

        let mut actions = Vec::with_capacity(self.entries.len());
        for (index, entry) in self.entries.into_iter().enumerate() {
            let action = Md3Fab::new(entry.icon)
                .size(size)
                .color(color)
                .label(entry.label.clone())
                .disabled(disabled)
                .spawn(commands, root, theme);
            spawn_visible_action_label(commands, action, theme, &entry.label, disabled);
            commands.entity(action).insert(Md3FabMenuAction {
                index,
                label: entry.label,
            });
            commands.entity(action).observe(close_fab_menu);
            set_displayed(commands, action, open);
            actions.push(action);
        }

        let close = Md3IconButton::new(Md3IconId::Close)
            .variant(Md3IconButtonVariant::Standard)
            // Flutter's `_FabMenu` close button is the default medium icon
            // button (48x56 dp), so the closed column is 260 dp tall
            // (`lib/sections/actions.dart` `_fabSlot`).
            .size(Md3ButtonSize::Medium)
            .label(crate::components::text_inputs::labels::md3_builtin_label(&theme.locale, crate::components::text_inputs::labels::Md3BuiltInLabel::CloseMenu))
            .disabled(disabled)
            .spawn(commands, root, theme);
        commands.entity(close).insert(Md3FabMenuClose);
        commands.entity(close).observe(close_fab_menu);
        set_displayed(commands, close, open);

        let trigger = Md3Fab::new(self.trigger_icon)
            .size(size)
            .color(color)
            .label(crate::components::text_inputs::labels::md3_builtin_label(
                &theme.locale,
                crate::components::text_inputs::labels::Md3BuiltInLabel::OpenMenu,
            ))
            .disabled(disabled)
            .spawn(commands, root, theme);
        commands.entity(trigger).insert(Md3FabMenuTrigger);
        commands
            .entity(trigger)
            .observe(on_fab_menu_trigger_activate);
        set_displayed(commands, trigger, !open);

        commands.entity(root).insert(FabMenu {
            trigger,
            close: Some(close),
            actions: actions.clone(),
            ..self.spec
        });
        // Hidden children are not tab stops (and a disabled menu blocks every
        // child), matching the open/close transitions in `buttons::systems`.
        sync_fab_menu_tab_stops(trigger, Some(close), &actions, open, disabled, commands);
        if disabled {
            commands.entity(root).insert(Md3Disabled);
        }
        root
    }
}

impl Default for Md3FabMenu {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns the visible text label of one menu action beside its FAB.
///
/// The label pill hangs off the action root in an absolutely positioned,
/// full-height holder anchored to the root's right edge (the same holder
/// pattern as the action tooltip bubble).
///
/// Because it lives *inside* the action root, the open/close display toggling
/// on the root shows and hides it together with the FAB. The menu column
/// layout, observers (which resolve the menu through the action's parent), and
/// tab stops keep their historical shape.
///
/// Without this node the entry label reached only the FAB's accessibility name
/// and an open menu showed bare icons (audit A05-2).
fn spawn_visible_action_label(
    commands: &mut Commands<'_, '_>,
    action: Entity,
    theme: &Md3Theme,
    label: &str,
    disabled: bool,
) {
    use crate::foundations::color::SemanticToken;
    let scheme = theme.color_scheme();
    let holder = commands
        .spawn((
            Node {
                position_type: bevy::ui::PositionType::Absolute,
                left: Val::Px(-160.0),
                // Anchor the holder's right edge to the FAB's left edge so
                // the pill sits beside the FAB (with an 8px gap) instead of
                // covering its icon.
                right: Val::Percent(100.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                padding: UiRect::right(Val::Px(8.0)),
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(action),
        ))
        .id();
    let label_size = theme.scaled_sp(
        crate::foundations::typography::TypeScaleToken::LabelLarge
            .style()
            .size_sp,
    );
    // Disabled label ink re-solved over its pill backdrop
    // (`surfaceContainerHigh` below): the nominal 38 % would paint
    // paler in Bevy's linear blend than Flutter's sRGB blend.
    let content = if disabled {
        crate::foundations::state_layer::srgb_matched_color(
            scheme.on_surface,
            scheme.color(SemanticToken::SurfaceContainerHigh),
            0.38,
        )
    } else {
        scheme.on_surface
    };
    commands.spawn((
        Md3FabMenuActionLabel,
        Text::new(label.to_owned()),
        TextFont {
            font_size: FontSize::Px(label_size),
            ..TextFont::default()
        },
        TextColor(content),
        BackgroundColor(scheme.color(SemanticToken::SurfaceContainerHigh)),
        Node {
            padding: UiRect {
                left: Val::Px(8.0),
                top: Val::Px(4.0),
                right: Val::Px(8.0),
                bottom: Val::Px(4.0),
            },
            border_radius: bevy::prelude::BorderRadius::all(Val::Px(4.0)),
            ..Node::default()
        },
        Pickable::IGNORE,
        ChildOf(holder),
    ));
}

/// Marker resource that makes the FAB-menu tab-stop reconciliation
/// registration idempotent.
#[derive(Resource, Debug, Default)]
pub(crate) struct Md3FabMenuTabStopSyncRegistered;

/// Queues the one-time registration of [`reconcile_fab_menu_tab_stops_system`].
///
/// The closed menu's close button is an icon button: its surface spawn inserts
/// a `TabIndex(0)`, the spawn-time sync in [`Md3FabMenu::spawn`] removes it,
/// but the icon-button `Changed` sync (registered by the same spawn, in
/// `PostUpdate`) re-adds it on the first frame. Whether the
/// `Changed<Md3FabMenuState>` menu sync runs before or after it is not
/// ordered, so the stale stop survives.
///
/// The reconciliation system runs in `Last`, after every `PostUpdate` sync, and
/// removes tab stops the menu state does not want, so the spawn state is
/// correct from the first frame on. Queued from [`Md3FabMenu::spawn`], the same
/// pattern as `ensure_action_sync_runtime`.
fn ensure_fab_menu_tab_stop_sync(commands: &mut Commands<'_, '_>) {
    commands.queue(|world: &mut World| {
        if world.contains_resource::<Md3FabMenuTabStopSyncRegistered>() {
            return;
        }
        // Only mark the runtime as registered once `Last` accepted the
        // system; a failed scope leaves the marker unset so the next spawn
        // retries instead of losing the reconciliation for the app's life.
        match world.try_schedule_scope(Last, |_world, schedule| {
            schedule.add_systems(reconcile_fab_menu_tab_stops_system);
        }) {
            Ok(()) => world.insert_resource(Md3FabMenuTabStopSyncRegistered),
            Err(error) => bevy::log::warn!(
                "bevy_ui_material: failed to register FAB-menu tab-stop sync in Last: {error}"
            ),
        }
    });
}

/// Removes tab stops the current menu state does not want.
///
/// Removal-only backstop for the spawn-time and toggle-time syncs: the trigger
/// is a tab stop only while the menu is closed, the close button and actions
/// only while it is open, and nothing while the menu is disabled.
///
/// Desired stops are never inserted here (the spawn/toggle syncs own
/// insertion), so this system only ever prunes stops a sync re-added out of
/// turn, notably the closed close button's.
pub(crate) fn reconcile_fab_menu_tab_stops_system(
    menus: Query<(&FabMenu, &Md3FabMenuState)>,
    tabs: Query<(), bevy::ecs::query::With<TabIndex>>,
    mut commands: Commands,
) {
    for (menu, state) in &menus {
        let enabled = !menu.disabled;
        // Shared removal-only backstop (see `sync_tab_stop` in
        // `buttons/systems.rs`): prune stops the menu state does not want.
        let prune = |commands: &mut Commands, entity: Entity, tabbable: bool| {
            if !tabbable && tabs.contains(entity) {
                sync_tab_stop(commands, entity, false, true);
            }
        };
        prune(&mut commands, menu.trigger, enabled && !state.open);
        if let Some(close) = menu.close {
            prune(&mut commands, close, enabled && state.open);
        }
        for action in &menu.actions {
            prune(&mut commands, *action, enabled && state.open);
        }
    }
}

/// Sets the layout `Display` that matches a menu visibility flag:
/// hidden menu members leave the column entirely (re-audit B03), so a
/// closed menu collapses onto its trigger instead of reserving 260 dp
/// around invisible actions.
fn set_displayed(commands: &mut Commands<'_, '_>, entity: Entity, visible: bool) {
    commands.queue(move |world: &mut World| {
        if let Some(mut node) = world.get_mut::<Node>(entity) {
            node.display = if visible {
                bevy::ui::Display::Flex
            } else {
                bevy::ui::Display::None
            };
        }
    });
}

/// Entity-scoped observer that toggles the FAB menu.
fn on_fab_menu_trigger_activate(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    menus: Query<&FabMenu>,
    mut states: Query<&mut Md3FabMenuState>,
    mut nodes: Query<&mut Node>,
    tabs: Query<(), bevy::ecs::query::With<TabIndex>>,
    mut commands: Commands,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    let root = parent.parent();
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    let Ok(menu) = menus.get(root) else {
        return;
    };
    if menu.disabled {
        return;
    }
    state.open.toggle();
    let open = state.open;
    apply_fab_menu_open_state(menu, open, &mut nodes, &tabs, &mut commands);
    commands.trigger(Md3Toggled {
        entity: root,
        selected: open,
    });
}

/// Entity-scoped observer that closes the FAB menu (from its close button
/// or after an action runs).
fn close_fab_menu(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    menus: Query<&FabMenu>,
    mut states: Query<&mut Md3FabMenuState>,
    mut nodes: Query<&mut Node>,
    tabs: Query<(), bevy::ecs::query::With<TabIndex>>,
    mut commands: Commands,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    let root = parent.parent();
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    if !state.open {
        return;
    }
    state.open = false;
    if let Ok(menu) = menus.get(root) {
        apply_fab_menu_open_state(menu, false, &mut nodes, &tabs, &mut commands);
    }
    commands.trigger(Md3Toggled {
        entity: root,
        selected: false,
    });
}
/// Re-solves FAB-menu action label pills on a theme change: the
/// pill fill is a concrete `surfaceContainerHigh` snapshot and a
/// disabled menu's label ink is the solved 38 % tint over it, both
/// scheme-dependent. Gated on the theme change; writes only on
/// difference.
pub(super) fn sync_fab_menu_labels_system(
    theme: Option<bevy::ecs::system::Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    disabled_roots: Query<(), bevy::ecs::query::With<Md3Disabled>>,
    mut labels: Query<
        (Entity, &mut TextColor, &mut BackgroundColor),
        bevy::ecs::query::With<Md3FabMenuActionLabel>,
    >,
) {
    use crate::foundations::color::SemanticToken;
    use bevy::ecs::change_detection::DetectChanges as _;
    let Some(theme) = theme else {
        return;
    };
    if !theme.is_changed() {
        return;
    }
    let scheme = theme.color_scheme();
    let pill = scheme.color(SemanticToken::SurfaceContainerHigh);
    let disabled_ink =
        crate::foundations::state_layer::srgb_matched_color(scheme.on_surface, pill, 0.38);
    for (entity, mut text, mut background) in &mut labels {
        if background.0 != pill {
            background.0 = pill;
        }
        let mut cursor = entity;
        let mut under_disabled = false;
        for _ in 0..6 {
            if disabled_roots.contains(cursor) {
                under_disabled = true;
                break;
            }
            let Ok(parent) = parents.get(cursor) else {
                break;
            };
            cursor = parent.parent();
        }
        let expected = if under_disabled {
            disabled_ink
        } else {
            scheme.on_surface
        };
        if text.0 != expected {
            text.0 = expected;
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "inline tests assert on the fixture entities they spawned"
)]
mod tests {
    use super::*;
    use bevy::app::App;
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::prelude::MinimalPlugins;

    #[test]
    fn fab_menu_spawned_closed_close_button_is_not_a_tab_stop() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::Md3Plugin);
        let theme = Md3Theme::default();
        let parent = app.world_mut().spawn(Node::default()).id();
        let menu = {
            let mut commands = app.world_mut().commands();
            Md3FabMenu::new()
                .action(Md3IconId::Edit, "Edit")
                .action(Md3IconId::Delete, "Delete")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();

        let spec = app
            .world()
            .entity(menu)
            .get::<FabMenu>()
            .expect("fab menu")
            .clone();
        let close = spec.close.expect("close button");
        let has_tab_stop =
            |app: &App, entity: Entity| app.world().get::<TabIndex>(entity).is_some();

        // Right after the spawn flush, and again after frames run the
        // action `Changed` syncs: the closed menu's only tab stop is the
        // trigger. The close button must never (re)gain a stop at spawn.
        for round in 0..3 {
            assert!(
                has_tab_stop(&app, spec.trigger),
                "round {round}: trigger is the closed menu's tab stop"
            );
            assert!(
                !has_tab_stop(&app, close),
                "round {round}: closed close button is not a tab stop"
            );
            for action in &spec.actions {
                assert!(
                    !has_tab_stop(&app, *action),
                    "round {round}: closed actions are not tab stops"
                );
            }
            app.update();
        }
    }
}
