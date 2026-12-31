//! AccessKit node sync, touch-target enforcement system, and the a11y plugin.

use super::focus::{
    Md3FocusRingPolicy, Md3FocusTraversal, Md3NativeKeyboardActivation,
    handle_md3_keyboard_traversal_system, on_md3_pointer_press_clears_focus_ring,
    sync_focus_interaction_state_system, sync_focus_ring_system, sync_focus_ring_visual_system,
};
use super::keyboard_press::{on_md3_keyboard_activated_press, tick_md3_keyboard_press_system};
use super::meta::{Md3A11yMeta, Md3A11yProjected, enforce_min_touch_target_with_density};
use super::touch::Md3TouchThresholds;
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::Md3LayoutSpec;
use crate::foundations::theme::{Md3SchemeCache, Md3Theme};
use crate::foundations::theme_scope::{ThemeScope, nearest_theme_scope_ref};
use crate::foundations::theme_transition::Md3TransitionalTheme;
use bevy::app::{App, Plugin, Update};
use bevy::ecs::change_detection::Ref;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Changed, Has, Or, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy_a11y::AccessibilityPlugin;
use bevy_ui_foundation::SemanticsProperties;

/// Applies the minimum touch target to every interactive layout entity.
///
/// An entity counts as interactive when its [`Md3A11yMeta`] role is
/// interactive (see `Md3A11yRole::is_interactive`) or when it carries an
/// [`Md3InteractionState`]. Pure containers are never resized, so decorative
/// spacing stays intact.
pub fn enforce_min_touch_target_system(
    theme: Option<Res<Md3Theme>>,
    transitional_theme: Option<Res<Md3TransitionalTheme>>,
    scopes: Query<&ThemeScope>,
    parents: Query<&ChildOf>,
    mut specs: Query<(
        Entity,
        &mut Md3LayoutSpec,
        Option<&Md3A11yMeta>,
        Option<&Md3InteractionState>,
    )>,
) {
    // Flutter resolves the minimum from the theme: the free visual density
    // adjusts the padded 48 dp target per axis, and a shrink-wrap
    // `materialTapTargetSize` disables the minimum entirely
    // (`theme_data.dart:403-412,3307-3314`). Without a theme resource the
    // historical standard/padded enforcement applies. The driving
    // theme resolves per entity (WP-24-4): nearest `ThemeScope`, then
    // the published transitional theme, then the global resource — so
    // density blends with the AnimatedTheme instead of snapping.
    let transitional_theme = transitional_theme
        .as_deref()
        .and_then(Md3TransitionalTheme::theme);
    for (entity, mut spec, meta, interaction) in &mut specs {
        let interactive =
            meta.is_some_and(|meta| meta.role.is_interactive()) || interaction.is_some();
        if interactive {
            let scoped_theme =
                nearest_theme_scope_ref(entity, &scopes, &parents).map(|(_, theme)| theme);
            let effective: Option<&Md3Theme> = scoped_theme
                .or(transitional_theme.as_ref())
                .or(theme.as_deref());
            let (density, tap_target_size) = effective.map_or(
                (
                    crate::foundations::visual_density::Md3VisualDensity::STANDARD,
                    crate::foundations::visual_density::Md3MaterialTapTargetSize::Padded,
                ),
                |theme| (theme.visual_density, theme.material_tap_target_size),
            );
            // Taking `&mut spec` would DerefMut (marking the spec
            // changed) even when the minimum is already met, so the
            // layout apply would rerun on every idle frame
            // (issue #50). Enforce on a copy and only take the
            // mutable deref when the spec actually grows, so a real
            // growth still triggers layout exactly once.
            let mut candidate = *spec;
            if enforce_min_touch_target_with_density(&mut candidate, density, tap_target_size) {
                *spec = candidate;
            }
        }
    }
}

/// Builds the `AccessKit` node that represents one MD3 widget.
///
/// WP-15/SEM-01 consolidation: the node is produced by the foundation preset adapter
/// ([`Md3A11yMeta::to_semantics_properties`]) through the foundation's single
/// `to_accesskit_node` implementation. The former MD3 hand-built node is gone.
///
/// Remaining differences are the intended SEM-03 corrections: `ScrollIntoView` everywhere,
/// ranged/text actions on the roles that honour them, and exclusive expand/collapse. See the
/// adapter's docs.
#[cfg(test)]
pub(super) fn accesskit_node_for(
    meta: &Md3A11yMeta,
    interaction: Option<&Md3InteractionState>,
) -> accesskit::Node {
    meta.to_semantics_properties(interaction)
        .to_accesskit_node()
}

/// Projects [`Md3A11yMeta`] (plus the interaction state's disabled/selected/error flags) onto
/// foundation [`SemanticsProperties`] (WP-5/A-07).
///
/// This replaces the former direct `AccessibilityNode` writer: the foundation sync is now the
/// single node writer for MD3 entities.
///
/// Entities carrying host-supplied `SemanticsProperties` without the projection marker are
/// skipped (host-owned; the foundation sync alone writes their node). Projection-owned
/// properties (marked `Md3A11yProjected`) are kept in sync from the meta and only rewritten when
/// the derived properties actually differ, so idle frames stay write-free.
///
/// The system is registered by [`Md3A11yPlugin`] and is safe to run on its own when the
/// foundation sync is present (`Md3CorePlugin` bundles `UiFoundationPlugin` for core hosts).
pub fn project_md3_a11y_meta_system(
    mut commands: Commands,
    mut projected: Query<
        (
            Entity,
            Ref<Md3A11yMeta>,
            Option<&Md3InteractionState>,
            Option<&mut SemanticsProperties>,
            Has<Md3A11yProjected>,
        ),
        Or<(
            Changed<Md3A11yMeta>,
            Changed<Md3InteractionState>,
            Without<SemanticsProperties>,
        )>,
    >,
) {
    for (entity, meta, interaction, properties, is_projected) in &mut projected {
        if properties.is_some() && !is_projected {
            continue;
        }
        let desired = meta.to_semantics_properties(interaction);
        match properties {
            Some(mut existing) => {
                if *existing != desired {
                    *existing = desired;
                }
            }
            None => {
                commands.entity(entity).insert((desired, Md3A11yProjected));
            }
        }
    }
}

/// Former name of [`project_md3_a11y_meta_system`] (WP-5/A-07).
///
/// It no longer writes `AccessibilityNode`s directly — it projects
/// the meta onto `SemanticsProperties` and the foundation sync
/// publishes the node after `PostLayout`. Kept as a deprecated alias
/// for one cycle.
#[deprecated(
    note = "renamed to project_md3_a11y_meta_system; the foundation SemanticsProperties sync now writes the node (register UiFoundationPlugin or use Md3A11yPlugin)"
)]
#[allow(deprecated, reason = "alias delegates to its replacement")]
pub fn sync_md3_a11y_nodes_system(
    commands: Commands,
    projected: Query<
        (
            Entity,
            Ref<Md3A11yMeta>,
            Option<&Md3InteractionState>,
            Option<&mut SemanticsProperties>,
            Has<Md3A11yProjected>,
        ),
        Or<(
            Changed<Md3A11yMeta>,
            Changed<Md3InteractionState>,
            Without<SemanticsProperties>,
        )>,
    >,
) {
    project_md3_a11y_meta_system(commands, projected);
}

/// Marker resource making [`Md3A11yPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3A11yRegistered;

/// Registers the headless-safe accessibility, focus, touch, and IME systems.
///
/// The plugin
/// * ensures `bevy_a11y`'s [`AccessibilityPlugin`] is present exactly once,
/// * initialises [`Md3Theme`], [`InputFocus`], [`InputFocusVisible`],
///   [`Md3FocusTraversal`], [`Md3FocusRingPolicy`], and [`Md3TouchThresholds`]
///   when the host has not provided them, and
/// * chains the keyboard traversal, focus-state, focus-ring, `Outline` painting,
///   touch-target, and meta-projection systems in `Update` (the
///   projected `SemanticsProperties` are published by the foundation
///   sync in `PostUpdate`, after `UiSystems::PostLayout`).
///
/// No renderer, window, asset server, or GPU is required, so the plugin can be
/// added to a `MinimalPlugins` test app.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3A11yPlugin;

impl Plugin for Md3A11yPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3A11yRegistered>() {
            return;
        }
        if !app.is_plugin_added::<AccessibilityPlugin>() {
            app.add_plugins(AccessibilityPlugin);
        }

        app.init_resource::<Md3Theme>()
            .init_resource::<Md3SchemeCache>()
            .init_resource::<Md3NativeKeyboardActivation>()
            .init_resource::<InputFocus>()
            .init_resource::<InputFocusVisible>()
            .init_resource::<Md3FocusTraversal>()
            .init_resource::<Md3FocusRingPolicy>()
            .init_resource::<Md3TouchThresholds>()
            // The stock `ScrollArea` wheel path (host-built roots only —
            // Md3's own scrollables use the foundation wheel system,
            // WP-2) reads this resource. `InputPlugin`
            // provides it in windowed apps; headless hosts get the Material
            // default so a `PointerScroll` on a host-built scroll root is safe. The
            // stock default (`100.0`) is aligned to `53.0` below — Flutter's Linux
            // `kScrollOffsetMultiplier` — whenever the host left it at the default.
            .init_resource::<bevy::input::mouse::MouseScrollPixelsPerLine>()
            .add_observer(on_md3_pointer_press_clears_focus_ring)
            // The shared keyboard pressed highlight (`activateOnIntent`,
            // `ink_well.dart:882-899`): one observer/timer for every ink
            // surface, registered here beside the traversal that raises
            // `Md3KeyboardActivated`.
            .add_observer(on_md3_keyboard_activated_press)
            .add_systems(
                Update,
                (
                    // WP-22-5/F-03: after the foundation handler/
                    // shortcut passes so their frame-state marks are
                    // fresh on the polling path too (on the dispatch
                    // path they land in `PreUpdate` regardless).
                    handle_md3_keyboard_traversal_system
                        .after(bevy_ui_foundation::handle_focus_keys_system)
                        .after(bevy_ui_foundation::handle_shortcuts_system)
                        // WP-22-9/F-08: before the foundation arrow
                        // pass, whose frame-state guard then stands
                        // it down for arrows this system handled (or
                        // blocked via group navigation) — one step
                        // per press, Md3 tiers (fed map, then the
                        // explicit order) deciding first.
                        .before(bevy_ui_foundation::handle_focus_directional_system),
                    sync_focus_interaction_state_system,
                    // Keyboard pressed-highlight timers: only entities
                    // with a live timer are visited.
                    tick_md3_keyboard_press_system,
                    sync_focus_ring_system,
                    sync_focus_ring_visual_system,
                    enforce_min_touch_target_system,
                    project_md3_a11y_meta_system,
                    // Disabled controls leave the tab order; their tab stop
                    // and focus ring are restored on re-enable (issue #30).
                    (
                        super::park_disabled_tab_stops_system,
                        super::restore_enabled_tab_stops_system,
                    )
                        .chain(),
                )
                    .chain(),
            );

        // Align the stock wheel conversion with Flutter's Linux embedder
        // (`kScrollOffsetMultiplier = 53` px per notch, the same step
        // `bevy_ui_foundation` applies to `MouseScrollUnit::Line`), so stock
        // `ScrollArea` roots (host-built only, WP-2) move the same distance
        // per notch as foundation roots instead of Bevy's `100.0` default. Only
        // the untouched stock default is rewritten; a host-provided custom
        // ratio survives. The resource's field is private to `bevy_input`, so
        // the value is assigned through its `DerefMut<f32>`.
        if let Some(mut pixels_per_line) =
            app.world_mut()
                .get_resource_mut::<bevy::input::mouse::MouseScrollPixelsPerLine>()
            && (**pixels_per_line).to_bits() == 100.0f32.to_bits()
        {
            **pixels_per_line = 53.0;
        }
        app.init_resource::<Md3A11yRegistered>();
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Live, Role, Toggled};
    use bevy::app::App;
    use bevy::color::Color;
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::{Outline, Val};

    use super::accesskit_node_for;
    use crate::core::a11y::{
        FOCUS_RING_OFFSET_DP, FOCUS_RING_WIDTH_DP, Md3A11yMeta, Md3A11yPlugin, Md3A11yRole,
        Md3A11yToggled, Md3FocusRing, Md3LiveRegion,
    };
    use crate::core::states::Md3Focused;

    #[test]
    fn accesskit_nodes_cover_new_roles_and_rich_values() {
        for (md3, expected) in [
            (Md3A11yRole::Navigation, Role::Navigation),
            (Md3A11yRole::TabList, Role::TabList),
            (Md3A11yRole::TabPanel, Role::TabPanel),
            (Md3A11yRole::Menu, Role::Menu),
            (Md3A11yRole::RadioGroup, Role::RadioGroup),
            (Md3A11yRole::List, Role::List),
            (Md3A11yRole::Region, Role::Region),
            (Md3A11yRole::Status, Role::Status),
        ] {
            let node = accesskit_node_for(&Md3A11yMeta::new(md3), None);
            assert_eq!(
                node.role(),
                expected,
                "{md3:?} maps onto its AccessKit role"
            );
        }

        let checkbox = accesskit_node_for(
            &Md3A11yMeta::new(Md3A11yRole::Checkbox).with_toggled(Md3A11yToggled::Mixed),
            None,
        );
        assert_eq!(checkbox.toggled(), Some(Toggled::Mixed));

        let slider = accesskit_node_for(
            &Md3A11yMeta::new(Md3A11yRole::Slider)
                .with_numeric_range(2.5, 0.0, 10.0)
                .with_value_text("2.5 m"),
            None,
        );
        assert_eq!(slider.numeric_value(), Some(2.5));
        assert_eq!(slider.min_numeric_value(), Some(0.0));
        assert_eq!(slider.max_numeric_value(), Some(10.0));
        assert_eq!(slider.value(), Some("2.5 m"));
        assert_eq!(slider.toggled(), None);
        // WP-15 consolidation: the foundation node builder advertises
        // the ranged actions on sliders (the old MD3 builder did not).
        assert!(slider.supports_action(accesskit::Action::Increment));
        assert!(slider.supports_action(accesskit::Action::SetValue));

        // SEM-03: a progress bar is not adjustable even with a value.
        let progress = accesskit_node_for(
            &Md3A11yMeta::new(Md3A11yRole::ProgressBar).with_numeric_range(0.5, 0.0, 1.0),
            None,
        );
        assert_eq!(progress.numeric_value(), Some(0.5));
        assert!(!progress.supports_action(accesskit::Action::Increment));
        assert!(!progress.supports_action(accesskit::Action::SetValue));

        let status = accesskit_node_for(
            &Md3A11yMeta::new(Md3A11yRole::Status).with_live(Md3LiveRegion::Assertive),
            None,
        );
        assert_eq!(status.live(), Some(Live::Assertive));
    }

    #[test]
    fn preset_adapter_preserves_exclusive_selection_and_interaction_flags() {
        use crate::core::interaction::Md3InteractionState;
        use accesskit::{Action, Invalid};

        // Mutually-exclusive members always expose an explicit value.
        let meta = Md3A11yMeta::new(Md3A11yRole::RadioButton).with_mutually_exclusive();
        let node = accesskit_node_for(&meta, None);
        assert_eq!(node.is_selected(), Some(false));

        let mut interaction = Md3InteractionState::new();
        interaction.selected = true;
        let node = accesskit_node_for(&meta, Some(&interaction));
        assert_eq!(node.is_selected(), Some(true));

        // Interaction disabled/error flow through the adapter; a
        // disabled node keeps ScrollIntoView but loses Click (SEM-03).
        interaction.disabled = true;
        interaction.error = true;
        let node = accesskit_node_for(&meta, Some(&interaction));
        assert!(node.is_disabled());
        assert_eq!(node.invalid(), Some(Invalid::True));
        assert!(!node.supports_action(Action::Click));
        assert!(node.supports_action(Action::ScrollIntoView));
    }

    #[test]
    fn preset_adapter_never_publishes_selected_for_checkbox_or_switch() {
        // md-inputs WP-3/T13: Flutter checkbox/switch semantics carry
        // only checked/toggled (`checkbox.dart:615-618`,
        // `switch.dart:1075-1076`); the visual `interaction.selected`
        // mirror (and even a host-set mutually-exclusive flag) must not
        // leak a `selected` property onto those nodes.
        use crate::core::interaction::Md3InteractionState;

        let mut interaction = Md3InteractionState::new();
        interaction.selected = true;
        for role in [Md3A11yRole::Checkbox, Md3A11yRole::Switch] {
            let meta = Md3A11yMeta::new(role)
                .with_toggled(Md3A11yToggled::True)
                .with_mutually_exclusive();
            let node = accesskit_node_for(&meta, Some(&interaction));
            assert_eq!(
                node.is_selected(),
                None,
                "{role:?} publishes no selected flag"
            );
            assert_eq!(node.toggled(), Some(Toggled::True));
        }
        // Genuine selected roles keep the explicit value (radio group
        // members are mutually exclusive, `raw_radio.dart:225-227`).
        let radio = Md3A11yMeta::new(Md3A11yRole::RadioButton).with_mutually_exclusive();
        assert_eq!(
            accesskit_node_for(&radio, Some(&interaction)).is_selected(),
            Some(true)
        );
        assert_eq!(
            accesskit_node_for(&radio, None).is_selected(),
            Some(false),
            "mutually-exclusive members always expose an explicit value"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture query must succeed; failure is a test failure"
    )]
    fn semantics_properties_entities_are_owned_by_the_foundation_sync() {
        // WP-15 single-writer rule: an entity carrying both
        // `Md3A11yMeta` and foundation `SemanticsProperties` gets its
        // node from the properties (foundation sync), not the meta.
        use bevy_ui_foundation::SemanticsProperties;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        app.add_plugins(Md3A11yPlugin);

        let entity = app
            .world_mut()
            .spawn((
                Md3A11yMeta::new(Md3A11yRole::Button).with_label("Meta label"),
                SemanticsProperties::new(Role::Button).label("Properties label"),
            ))
            .id();
        app.update();
        app.update();

        let node = app
            .world()
            .get::<bevy_a11y::AccessibilityNode>(entity)
            .expect("foundation sync writes the node");
        assert_eq!(node.label(), Some("Properties label"));
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture query must succeed; failure is a test failure"
    )]
    fn meta_only_entities_project_onto_properties_and_follow_meta_changes() {
        // WP-5/A-07: a meta-only entity gets projected
        // `SemanticsProperties`; the foundation sync (registered by
        // `UiFoundationPlugin`, which `Md3CorePlugin` bundles for
        // core hosts) publishes the node, and later meta changes
        // flow through the projection to the node.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        app.add_plugins(Md3A11yPlugin);

        let entity = app
            .world_mut()
            .spawn(
                Md3A11yMeta::new(Md3A11yRole::Switch)
                    .with_label("Light")
                    .with_toggled(Md3A11yToggled::False),
            )
            .id();
        app.update();
        app.update();

        let node = app
            .world()
            .get::<bevy_a11y::AccessibilityNode>(entity)
            .expect("foundation sync publishes the projected node");
        assert_eq!(node.role(), Role::Switch);
        assert_eq!(node.label(), Some("Light"));
        assert_eq!(node.toggled(), Some(Toggled::False));
        assert!(
            app.world()
                .get::<bevy_ui_foundation::SemanticsProperties>(entity)
                .is_some(),
            "projection inserted the properties"
        );

        app.world_mut()
            .get_mut::<Md3A11yMeta>(entity)
            .expect("meta fixture")
            .toggled = Some(Md3A11yToggled::True);
        app.update();
        let node = app
            .world()
            .get::<bevy_a11y::AccessibilityNode>(entity)
            .expect("node fixture");
        assert_eq!(
            node.toggled(),
            Some(Toggled::True),
            "meta changes republish through the projection"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture query must succeed; failure is a test failure"
    )]
    fn focus_ring_outline_follows_ring_visibility() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3A11yPlugin);

        let entity = app
            .world_mut()
            .spawn((Md3FocusRing::new(), Md3Focused))
            .id();
        // One frame shows the ring and inserts the outline, the next one is
        // needed because the insert is deferred to the command queue.
        app.update();
        app.update();

        let outline = *app.world().get::<Outline>(entity).expect("visible outline");
        assert_eq!(outline.width, Val::Px(FOCUS_RING_WIDTH_DP));
        assert_eq!(outline.offset, Val::Px(FOCUS_RING_OFFSET_DP));
        assert_ne!(outline.color, Color::NONE);

        app.world_mut().entity_mut(entity).remove::<Md3Focused>();
        app.update();

        let hidden = *app.world().get::<Outline>(entity).expect("hidden outline");
        assert_eq!(hidden.width, Val::Px(0.0));
        assert_eq!(hidden.offset, Val::Px(0.0));
        assert_eq!(hidden.color, Color::NONE);
    }

    #[test]
    fn stock_mouse_scroll_pixels_per_line_aligns_to_flutter_53() {
        // Stock `ScrollArea` roots read `MouseScrollPixelsPerLine`; the plugin
        // aligns Bevy's `100.0` default to Flutter's `kScrollOffsetMultiplier`
        // (`53.0`), so a line notch moves the same distance everywhere.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3A11yPlugin);

        let ratio = **app
            .world()
            .resource::<bevy::input::mouse::MouseScrollPixelsPerLine>();
        assert_eq!(ratio, 53.0);
    }
}
