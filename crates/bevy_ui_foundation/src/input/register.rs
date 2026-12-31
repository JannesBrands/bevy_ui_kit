//! Registration of the interaction runtime systems.

use super::autofill::{AutofillSystems, sync_form_field_autofill_secrets};
use super::dismiss_runtime::{step_dismissibles_system, sync_dismissible_slots_system};
use super::focus::FocusScopeState;
use super::focus_directional::{
    handle_focus_directional_system, sync_directional_navigation_map_system,
};
use super::focus_dispatch::{
    WindowTabCorrection, apply_window_tab_correction_system, on_focused_key_step,
    on_focused_window_dispatch,
};
use super::focus_keys::{
    EarlyKeyEventHandlers, FocusKeyFrameState, InterleavedKeyDispatchRegistered,
    KeyDispatchSuspended, LateKeyEventHandlers, handle_focus_keys_system,
};
use super::focus_navigation::sync_focus_tab_indices_system;
use super::focus_surface::{
    FocusEntityMap, mirror_input_focus_system, sync_focus_rects_system, sync_focus_surfaces_system,
    sync_scope_on_focus_gained,
};
use super::focus_tree::{
    handle_focus_traversal_system, sync_focus_excluded_system, sync_focus_tree_links_system,
};
use super::form_keyboard::{
    handle_form_field_keyboard_system, validate_form_fields_on_blur_system,
};
use super::form_validation::{
    sync_form_field_validation_announcements_system,
    sync_form_group_validation_announcements_system,
};
use super::gesture_arena::{GestureArenaState, update_gesture_arenas_system};
use super::gesture_core::{GestureConfig, update_gesture_state_system};
use super::layer_link::sync_layer_links_system;
use super::mouse_region::{
    NativeCursorIconActive, refresh_native_cursor_icon_active, sync_mouse_region_cursor_system,
};
use super::native_text::{
    adopt_native_text_inputs_system, project_native_text_edits_system,
    push_native_text_inputs_system,
};
use super::portal::{
    PortalOpenOrder, handle_overlay_escape_system, on_pop_requested,
    position_overlay_portals_system, sync_overlay_host_entries_system, sync_overlay_portals_system,
};
use super::shortcuts::handle_shortcuts_system;
use super::shortcuts_dispatch::{
    FocusedInputModifiers, ShortcutWalkInProgress, handle_key_dispatch_system,
};
use super::text_ime::{TextEditingDeltaApplied, drain_ime_messages_system};
use super::touch_hover::clear_touch_only_hover_system;
use crate::a11y::{
    AnnouncementPlatform, PendingAnnouncements, advance_pending_announcements_system,
};
use bevy::app::{App, Startup, Update};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Res, ResMut};
use bevy::input_focus::directional_navigation::{AutoNavigationConfig, DirectionalNavigationMap};
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::picking::PickingSettings;
use bevy::picking::cursor::DefaultCursor;
use bevy::ui_widgets::ButtonPlugin;

/// Internal marker making [`AppInteractionUiExt::register_interaction_primitives`]
/// idempotent, so `UiFoundationPlugin` and host code can both call it.
#[derive(Resource, Debug, Default)]
struct InteractionPrimitivesRegistered;

/// Mirrors [`GestureConfig::double_tap_timeout_ms`] into Bevy's
/// `PickingSettings::multi_click_interval`, so the pointer backend's
/// multi-click classification uses Flutter's 300 ms double-tap window
/// (`kDoubleTapTimeout`, `gestures/constants.dart:35`).
///
/// Runs every frame and only writes when the interval differs, so a
/// `GestureConfig` change (or a `PickingSettings` resource that appears
/// after registration) takes effect without host wiring. Without a
/// `PickingSettings` resource the system is a no-op.
fn sync_picking_settings_system(
    config: Option<Res<GestureConfig>>,
    mut settings: Option<ResMut<PickingSettings>>,
) {
    let Some(config) = config.as_deref() else {
        return;
    };
    let Some(settings) = settings.as_mut() else {
        return;
    };
    let interval = config.multi_click_interval();
    if settings.multi_click_interval != interval {
        settings.multi_click_interval = interval;
    }
}

/// Registers Bevy's [`ButtonPlugin`] when the host has not already.
///
/// Gesture surfaces no longer spawn Bevy's `Button` (WP-22-2/F-02) and
/// carry their own `Pressed`/`Activate` observers, but hosts' own native
/// `Button` spawns (and the design crates' button surfaces) still get
/// their pointer/keyboard activation from `ButtonPlugin`'s observers: a
/// primary click and a focused Enter/Space press become `Activate`, which
/// is what downstream taps (`onTap`, `GestureActivated`) consume.
///
/// Flutter's `CupertinoButton` fires `onPressed` from its tap handler the
/// same way (`cupertino/button.dart:419-421`, `_handleTap`). The plugin is
/// observer-only and headless-safe (upstream
/// `bevy_ui_widgets::ButtonPlugin::build` only adds observers), so the
/// foundation registers it itself instead of leaving hosts with silently
/// dead activation when they forget it.
///
/// This holds on the standalone
/// [`AppInteractionUiExt::register_interaction_primitives`] path
/// (WP-22-8/F-04) exactly as on the [`crate::UiFoundationPlugin`] path,
/// mirroring the guarded `ListBoxPlugin` registration in the Md3 text
/// inputs. Called from both registrations; the guard keeps the step
/// idempotent. No other widget plugins are registered here: hosts still
/// opt into the rest of `UiWidgetsPlugins` (or `DefaultPlugins`)
/// themselves.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the crate root via the crate-visible re-export in input/mod.rs; the private module alone does not surface it there"
)]
pub(crate) fn register_button_plugin_if_missing(app: &mut App) {
    if !app.is_plugin_added::<ButtonPlugin>() {
        app.add_plugins(ButtonPlugin);
    }
}

/// Registers Bevy's [`PointerFocusPlugin`] when the host has not already
/// (WP-27-1/F-23).
///
/// Foundation is the layer every design crate builds on, and pointer
/// focus is framework machinery (Flutter registers its focus handlers
/// in the binding, `widgets/focus_manager.dart:1668`): a bare foundation
/// host that never adds the design bundles must still get click-to-focus
/// for its `TabIndex` surfaces.
///
/// This matters above all for a `FormFieldState` entity adopted onto
/// Bevy's native text pipeline, whose mirror now carries `TabIndex(-1)`
/// exactly so `PointerFocusPlugin`'s `acquire_focus_tab_index` bridge can
/// focus it on press without making it a sequential tab stop. Before this
/// registration only the Md3/Cupertino bundles brought the plugin
/// (full-stack only), so bare foundation fields stayed unfocusable by
/// pointer.
///
/// The plugin is observer-only and headless-safe (its observers no-op
/// without a primary window); the registrations also initialise
/// `InputFocus`/`InputFocusVisible` (the resources its observers resolve)
/// so a press can never panic on a missing resource in a minimal host.
/// Guarded by `is_plugin_added` and called from both registration paths,
/// mirroring [`register_button_plugin_if_missing`].
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the crate root via the crate-visible re-export in input/mod.rs; the private module alone does not surface it there"
)]
pub(crate) fn register_pointer_focus_plugin_if_missing(app: &mut App) {
    if !app.is_plugin_added::<PointerFocusPlugin>() {
        app.add_plugins(PointerFocusPlugin);
    }
}

/// Internal plugin whose `finish` re-evaluates every native-engine
/// probe against the final plugin set (WP-27-1/F-23).
///
/// [`crate::UiFoundationPlugin::finish`] already does this for plugin
/// hosts, but hosts that build their own stack call
/// [`AppInteractionUiExt::register_interaction_primitives`] directly and
/// have no foundation `finish` at all: their probes froze at whatever the
/// seed-time plugin set showed, even when the host added the native
/// plugins (tab navigation, dispatch, directional navigation, text input,
/// cursor icons) afterwards.
///
/// Registering this plugin from `register_interaction_primitives` gives
/// those hosts the same finish-time refresh — `finish` runs after every
/// plugin's `build`, before the first frame, on the standalone path
/// exactly as on the plugin path. A `Startup` system
/// ([`refresh_native_probes_startup_system`]) additionally upgrades the
/// resource-backed probes for hosts that drive `App::update` without ever
/// calling `finish`.
#[derive(Debug, Default)]
struct NativeProbeRefreshPlugin;

impl bevy::app::Plugin for NativeProbeRefreshPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, _app: &mut App) {}

    fn finish(&self, app: &mut App) {
        super::focus_navigation::refresh_native_tab_navigation_active(app);
        super::focus_navigation::refresh_native_input_dispatch_active(app);
        super::focus_navigation::refresh_native_directional_navigation_active(app);
        super::text_ime::refresh_native_text_input_active(app);
        refresh_native_cursor_icon_active(app);
    }
}

/// `Startup` upgrade pass for the resource-backed native probes
/// (WP-27-1/F-23).
///
/// It re-evaluates the directional-navigation and cursor-icon probes from
/// the resources their plugins initialise (`DirectionalNavigationMap` +
/// `AutoNavigationConfig` for `DirectionalNavigationPlugin`, `DefaultCursor`
/// for `CursorIconPlugin`).
///
/// This is the second chance for hosts that never reach a `finish` (a
/// hand-rolled `App::update` loop on the standalone
/// `register_interaction_primitives` path): by `Startup` every plugin's
/// `build` has run, so a late-registered directional or cursor stack is
/// visible here.
///
/// The pass only ever upgrades a probe to `true`; downgrades stay the
/// finish-time refresh's job ([`NativeProbeRefreshPlugin`],
/// `UiFoundationPlugin::finish`), which reads the plugin registry
/// directly. The tab, dispatch, and text probes have no world-visible
/// marker resource to re-read (the tab/dispatch plugins register only
/// observers/systems, `TextInputPlugin`'s one resource is crate-private),
/// so they are not re-evaluated here; their hosts are covered by the
/// finish refresh, which every real `App::run` performs.
fn refresh_native_probes_startup_system(
    mut directional: Option<ResMut<super::NativeDirectionalNavigationActive>>,
    mut cursor: Option<ResMut<NativeCursorIconActive>>,
    map: Option<Res<DirectionalNavigationMap>>,
    config: Option<Res<AutoNavigationConfig>>,
    default_cursor: Option<Res<DefaultCursor>>,
) {
    if map.is_some()
        && config.is_some()
        && let Some(probe) = directional.as_deref_mut()
    {
        probe.0 = true;
    }
    if default_cursor.is_some()
        && let Some(probe) = cursor.as_deref_mut()
    {
        probe.0 = true;
    }
}

/// Registers the interaction runtime systems (gestures, dismissibles, anchored
/// portals) and the pop-request observer on an [`App`].
///
/// [`crate::UiFoundationPlugin`] calls this; call it directly for headless apps
/// that build their own plugin stack. Registration is idempotent.
pub trait AppInteractionUiExt {
    /// Registers the interaction runtime systems and the pop-request
    /// observer.
    ///
    /// It adds [`GestureConfig`], [`GestureArenaState`], [`FocusScopeState`],
    /// and [`FocusEntityMap`], plus the picking-settings multi-click sync
    /// (mirrors the double-tap window into
    /// `PickingSettings::multi_click_interval` when that resource exists).
    ///
    /// The runtime systems are [`update_gesture_arenas_system`],
    /// [`update_gesture_state_system`], [`sync_mouse_region_cursor_system`],
    /// [`step_dismissibles_system`],
    /// [`sync_overlay_host_entries_system`] (WP-12 entry-list Z-order),
    /// [`sync_layer_links_system`] (WP-12 leader/follower anchors),
    /// [`position_overlay_portals_system`], [`handle_overlay_escape_system`],
    /// and [`sync_overlay_portals_system`].
    ///
    /// Focus systems: [`sync_focus_surfaces_system`] is chained before
    /// [`mirror_input_focus_system`], which mirrors focus bidirectionally
    /// between `InputFocus` and the scope.
    ///
    /// While the [`super::NativeTabNavigationActive`] probe (set by
    /// [`crate::UiFoundationPlugin`], and refreshed here for direct callers)
    /// reports Bevy's native tab engine registered, a primary window exists,
    /// *and* the engine gathers from the current focus
    /// ([`super::TabGroupGatherable::is_gatherable_for`],
    /// WP-22-1/F-01 + WP-25-3/FOK-18), Bevy Tab stays authoritative and the
    /// scope follows as a mirror.
    ///
    /// Root groups this registration spawns on the primary window and on
    /// parentless UI roots at `Startup`/`Update` only count once stops live
    /// under them, and a focus outside every group keeps the fallback
    /// engines.
    ///
    /// The exception is a non-`closedLoop` sequential edge policy (or an
    /// ungrouped `closedLoop` focus), which the dispatch terminal step owns
    /// before the window step (WP-23-3/FOK-02, WP-25-3/FOK-18); in every
    /// other shape the message-routed traversal steps and its steps publish
    /// to `InputFocus` when bound in the same frame.
    ///
    /// It also adds [`sync_focus_rects_system`] and
    /// [`sync_focus_tab_indices_system`] (WP-21-1/FOK-01: publishes the
    /// scope's effective traversal order as distinct `TabIndex` ranks on
    /// bound surfaces while the native tab engine is registered).
    ///
    /// The rank publication is chained after the rect sync so reading-order
    /// ranks use fresh rects; explicit builder indices are exempt, and
    /// non-traversable surfaces get `-1`.
    ///
    /// [`sync_focus_tree_links_system`] (WP-10/FOK-04 `ChildOf`-derived
    /// scope-parent repair) is chained between the surface sync and the
    /// mirror.
    ///
    /// [`handle_key_dispatch_system`] (WP-23-3/FOK-03: handlers and
    /// focused-chain shortcuts interleaved per event, one walk) is followed
    /// by the legacy [`handle_focus_keys_system`] + [`handle_shortcuts_system`]
    /// as drain-only stand-downs.
    ///
    /// [`handle_focus_traversal_system`] is the terminal `Tab` step,
    /// suppressed for handler-stopped/shortcut-consumed keys, and
    /// [`handle_overlay_escape_system`] runs escape last.
    ///
    /// [`sync_directional_navigation_map_system`] (WP-22-9/F-08: feeds
    /// generated edges for `AutoDirectionalNavigation` entities into the
    /// `DirectionalNavigationMap` while the
    /// [`super::NativeDirectionalNavigationActive`] probe is on, manual
    /// edges preserved; first in the focus chain) is registered too.
    ///
    /// [`handle_focus_directional_system`] handles arrow presses: upstream
    /// `AutoDirectionalNavigator` first, then the scope's geometric
    /// `focus_in_direction` for bound surfaces, chained after the
    /// key/shortcut passes.
    ///
    /// It adds the two WP-22-5/F-03 `FocusedInput` observers (inert while
    /// the [`super::NativeInputDispatchActive`] probe is off — the polling
    /// chain above is then the fallback engine).
    ///
    /// While the probe is on and a primary window exists the observers own
    /// the keys in `PreUpdate` dispatch and the polling systems only drain.
    /// It also adds the [`crate::input::PopRequested`] observer to
    /// [`Update`].
    ///
    /// It also registers Bevy's [`ButtonPlugin`] guarded (WP-22-8/F-04, see
    /// `register_button_plugin_if_missing`), so hosts' own native `Button`
    /// spawns activate (pointer click, Enter/Space) on the standalone path
    /// too.
    ///
    /// Bevy's `PointerFocusPlugin` is registered guarded as well
    /// (WP-27-1/F-23, see `register_pointer_focus_plugin_if_missing`), so
    /// `TabIndex` surfaces — natively adopted form fields carry
    /// `TabIndex(-1)` — focus on pointer press without the design bundles.
    ///
    /// It also installs the probe-refresh plugin whose `finish` (plus a
    /// `Startup` upgrade pass for the resource-backed probes) re-evaluates
    /// every native-engine probe, so plugins added after this call are
    /// still seen on the standalone path.
    ///
    /// Ordering contract (enforced with `before` schedule edges, so it
    /// holds wherever these systems are scheduled relative to others):
    /// [`position_overlay_portals_system`] and
    /// [`handle_overlay_escape_system`] both run *before*
    /// [`sync_overlay_portals_system`] in the same frame. Positioning uses
    /// the previous frame's layout the sync pass then materializes nodes
    /// for, and an `Escape`-closed portal collapses in the frame it closes
    /// instead of lingering one extra frame.
    #[must_use]
    fn register_interaction_primitives(&mut self) -> &mut Self;
}

/// Registers the WP-28-1/TXT-09 form-validation announcement policy
/// resources and `Update` systems (supports-announce gate, first-error
/// sync, one-second iOS delay queue) on `app`; extracted so
/// [`register_interaction_primitives`] stays within the line budget.
fn register_form_validation_announcements(app: &mut App) {
    app.init_resource::<AnnouncementPlatform>()
        .init_resource::<PendingAnnouncements>()
        .add_systems(Update, advance_pending_announcements_system)
        .add_systems(
            Update,
            (
                sync_form_field_validation_announcements_system,
                sync_form_group_validation_announcements_system,
            ),
        );
}

/// Seeds every native-engine probe from the plugins registered so far.
///
/// Direct `register_interaction_primitives` callers (headless hosts
/// building their own stack) thus get the same gates the plugin path
/// latches in `build`; `UiFoundationPlugin::finish`, the probe-refresh
/// plugin's `finish`, and the design-crate text plugins re-evaluate them
/// for plugins added afterwards.
///
/// Also seeds the picking multi-click interval immediately when a
/// `PickingSettings` resource already exists (the per-frame sync keeps it
/// current).
fn seed_native_probes(app: &mut App) {
    // Tab-engine probe (WP-6/A-10).
    super::focus_navigation::refresh_native_tab_navigation_active(app);
    // Dispatch probe (WP-22-5/F-03).
    super::focus_navigation::refresh_native_input_dispatch_active(app);
    // Directional-navigation probe (WP-22-9/F-08).
    super::focus_navigation::refresh_native_directional_navigation_active(app);
    // Cursor-icon probe (WP-27-1/F-27): on while `CursorIconPlugin`
    // is registered, so the MouseRegion/Md3 writers stamp
    // `EntityCursor` instead of writing the window.
    refresh_native_cursor_icon_active(app);
    // Native-text probe (WP-20-1/A-01): direct callers in a native
    // app adopt `EditableText` mirrors from the first frame.
    super::text_ime::refresh_native_text_input_active(app);
    let interval = app
        .world()
        .resource::<GestureConfig>()
        .multi_click_interval();
    if let Some(mut settings) = app.world_mut().get_resource_mut::<PickingSettings>()
        && settings.multi_click_interval != interval
    {
        settings.multi_click_interval = interval;
    }
}

impl AppInteractionUiExt for App {
    #[allow(
        clippy::too_many_lines,
        reason = "registration is a flat list of resources and chained systems that preserves the documented schedule edges"
    )]
    fn register_interaction_primitives(&mut self) -> &mut Self {
        if self
            .world()
            .contains_resource::<InteractionPrimitivesRegistered>()
        {
            return self;
        }
        // Headless IME drain (WP-5): the message stores must exist for
        // the drain's readers/writers (Bevy's winit plugin usually
        // registers `Ime` already; `add_message` would replace a live
        // store and drop queued messages, so register guarded).
        if !self
            .world()
            .contains_resource::<bevy::ecs::message::Messages<bevy::window::Ime>>()
        {
            self.add_message::<bevy::window::Ime>();
        }
        if !self
            .world()
            .contains_resource::<bevy::ecs::message::Messages<TextEditingDeltaApplied>>()
        {
            self.add_message::<TextEditingDeltaApplied>();
        }
        // WP-22-8/F-04: Bevy's `ButtonPlugin` (guarded, same pattern as
        // the Md3 text inputs' `ListBoxPlugin`) so hosts' own native
        // `Button` spawns get pointer/keyboard `Activate` on the
        // standalone path too — without it `onTap`/`GestureActivated`
        // and Enter/Space stay silently dead while tap-up still fires.
        register_button_plugin_if_missing(self);
        // WP-27-1/F-23: pointer focus (guarded) so `TabIndex` surfaces
        // — above all natively adopted form fields — focus on press
        // on this path too, plus the `InputFocus`/`InputFocusVisible`
        // resources its observers resolve (initialising is a no-op
        // when `InputFocusPlugin` or the foundation plugin provided
        // them). The probe-refresh plugin's `finish` re-evaluates
        // every native-engine probe for hosts that add those plugins
        // after this call (see `NativeProbeRefreshPlugin`).
        register_pointer_focus_plugin_if_missing(self);
        if !self.is_plugin_added::<NativeProbeRefreshPlugin>() {
            self.add_plugins(NativeProbeRefreshPlugin);
        }
        self.init_resource::<bevy::input_focus::InputFocus>()
            .init_resource::<bevy::input_focus::InputFocusVisible>();
        self.init_resource::<InteractionPrimitivesRegistered>()
            .init_resource::<GestureConfig>()
            .init_resource::<GestureArenaState>()
            .init_resource::<FocusScopeState>()
            .init_resource::<FocusEntityMap>()
            .init_resource::<KeyDispatchSuspended>()
            .init_resource::<EarlyKeyEventHandlers>()
            .init_resource::<LateKeyEventHandlers>()
            .init_resource::<FocusKeyFrameState>()
            // WP-27-2/FOK-02-rest: the window-step terminal Tab
            // stashes its result here for the Update correction
            // (upstream's same-step entity observer runs last).
            .init_resource::<WindowTabCorrection>()
            .init_resource::<PortalOpenOrder>()
            .init_resource::<FocusedInputModifiers>()
            .init_resource::<ShortcutWalkInProgress>()
            // WP-23-3/FOK-03: the merged interleaved polling walk
            // below is the polling engine; the legacy separate
            // handler/shortcut systems remain registered behind
            // this flag as drain-only stand-downs (hosts and
            // design-crate systems ordered `.after(...)` them keep
            // their edges, exactly one engine runs).
            .insert_resource(InterleavedKeyDispatchRegistered(true));
        // #380: cache the competing pointer-event keys while the
        // world is still mutably available; the scroll drag observers
        // read it to tell contested drags from lone-recognizer ones.
        // Absent on hosts that never register the primitives, where
        // drags stay contested (previous behaviour).
        if !self
            .world()
            .contains_resource::<super::gesture_arena::CompetingEventKeys>()
        {
            let keys = super::gesture_arena::register_competing_event_keys(self.world_mut());
            self.insert_resource(keys);
        }
        register_form_validation_announcements(self);
        seed_native_probes(self);
        super::soft_keyboard::register_soft_keyboard(self);
        self.add_observer(on_pop_requested)
            .add_observer(sync_scope_on_focus_gained)
            // WP-22-5/F-03: the dispatch-path keyboard observers.
            // Inert while the dispatch probe is off (polling below
            // is the fallback); the window observer resolves
            // shortcuts then escape sequentially (same-step
            // observer order is not guaranteed).
            .add_observer(on_focused_key_step)
            .add_observer(on_focused_window_dispatch)
            // Root tab groups (WP-22-1/F-01, WP-25-3/F-38):
            // Flutter's root focus scope always exists
            // (`focus_manager.dart:1668`); the non-modal
            // `TabGroup::new(0)` makes window-parented subtrees and
            // parentless UI root containers natively tabbable with
            // no host group wiring. Registered here (not only in the
            // plugin) so standalone `register_interaction_primitives`
            // hosts get the same default; the marker above keeps it
            // single. The parentless-root pass also runs in `Update`
            // (head of the focus chain below) for roots spawned
            // after `Startup`.
            .add_systems(
                Startup,
                (
                    super::focus_navigation::spawn_root_tab_group_on_primary_windows,
                    super::focus_navigation::ensure_root_tab_groups_on_parentless_roots,
                    // WP-27-1/F-23: second-chance probe upgrade for
                    // hosts that never reach a `finish` (see
                    // `refresh_native_probes_startup_system`).
                    refresh_native_probes_startup_system,
                ),
            )
            .add_systems(
                Update,
                (
                    sync_picking_settings_system,
                    update_gesture_arenas_system,
                    update_gesture_state_system,
                    sync_mouse_region_cursor_system,
                    // Slots sync chained after the stepper so background
                    // visibility and wrapper offsets read post-step state
                    // (`owns_offsets` is only set by the stepper).
                    (step_dismissibles_system, sync_dismissible_slots_system).chain(),
                    sync_overlay_host_entries_system,
                    sync_layer_links_system,
                    position_overlay_portals_system.before(sync_overlay_portals_system),
                    sync_overlay_portals_system,
                    // One chained tuple (repeated `before` edges on a
                    // shared system are ambiguous in Bevy 0.20): the
                    // surface Added-sync first (autofocus + late
                    // spawns must land before the mirror reads the
                    // map), then the focus-tree link repair
                    // (WP-10/FOK-04: reparenting repairs scope parents),
                    // then the bidirectional mirror — whose
                    // both-sides-change tie goes to the Bevy-native
                    // `InputFocus` side (FOK-01). The key-routing
                    // chain continues the same tuple after the
                    // mirror, so a scope-side focus change made
                    // between frames is published to `InputFocus`
                    // before dispatch resolves its focused target in
                    // the same frame. WP-23-3/FOK-03: handlers and
                    // shortcuts run as one interleaved walk per event
                    // (`handle_key_dispatch_system`; the legacy
                    // separate systems remain registered behind it as
                    // drain-only stand-downs so `.after(...)` edges
                    // on them keep working), traversal is the
                    // terminal intent step after them (suppressed
                    // for keys a handler stopped or a shortcut
                    // consumed), arrows follow, and overlay escape
                    // dismissal runs last — still ordered before the
                    // overlay sync so a closed portal collapses in
                    // the frame it closes.
                    // Two chained segments (Bevy's system-tuple
                    // `chain()` tops out below the combined length;
                    // the `after` edge joins the segments).
                    (
                        // WP-25-3/F-38: root-tab-group materialization
                        // heads the focus chain, so a root spawned in
                        // an earlier frame gathers natively before
                        // the mirror/traversal gates read this frame.
                        super::focus_navigation::ensure_root_tab_groups_on_parentless_roots,
                        // WP-22-9/F-08: the directional map feed runs
                        // next in the focus chain, so the traversal
                        // and arrow passes (and the design crates'
                        // map-consulting keyboard systems, ordered
                        // after the arrow pass) read this frame's
                        // generated edges; manual edges are preserved
                        // by the feed itself.
                        sync_directional_navigation_map_system,
                        sync_focus_surfaces_system,
                        sync_focus_tree_links_system,
                        mirror_input_focus_system,
                        // WP-21-3/C-06: after the mirror, so a focus
                        // published into a `FocusExcluded` subtree is
                        // cleared in the same frame (traversal skips
                        // marked subtrees via the scope flags).
                        sync_focus_excluded_system,
                    )
                        .chain(),
                    (
                        handle_key_dispatch_system.after(sync_focus_excluded_system),
                        handle_focus_keys_system,
                        handle_shortcuts_system,
                        handle_focus_traversal_system,
                        // WP-22-9/F-08: arrow consumption after the
                        // handler/shortcut passes (their frame marks
                        // are fresh in both dispatch and polling
                        // shapes) and before overlay escape; handled
                        // arrows are recorded in the shared frame
                        // state for the design crates' later passes.
                        handle_focus_directional_system,
                        handle_overlay_escape_system.before(sync_overlay_portals_system),
                    )
                        .chain(),
                    // Rects first, then the rank publication that reads
                    // the scope's effective order (FOK-01): a layout or
                    // policy change lands in the native indices the
                    // same frame the rects do.
                    (sync_focus_rects_system, sync_focus_tab_indices_system).chain(),
                ),
            )
            // Headless IME drain (WP-5/T17), registered separately
            // (tuple arity): its own `Ime` reader cursor applies
            // preedits/commits to the focused `FormFieldState`;
            // gated off (drain-only) while Bevy's native
            // `TextInputPlugin` is live.
            .add_systems(Update, drain_ime_messages_system)
            // Bare-field headless editing + blur validation (WP-26-3/TXT-10).
            // WP-30-1: runs after the focus key/shortcut dispatch (so a
            // handled key already suppresses editing) and before the
            // directional arrow pass (so its frame claim owns the arrows).
            .add_systems(
                Update,
                handle_form_field_keyboard_system
                    .after(handle_shortcuts_system)
                    .before(handle_focus_directional_system),
            )
            .add_systems(Update, validate_form_fields_on_blur_system)
            // Native `EditableText` adoption (WP-20-1/A-01): adopt +
            // push in `Update` (chained, so a fresh mirror exists
            // before the first push reads it), pull in `PostUpdate`
            // right after Bevy's `EditableTextSystems` applies the
            // queued edits. All three stand down while the probe is
            // off, leaving the headless core/drain above as the editor.
            .add_systems(
                Update,
                (adopt_native_text_inputs_system, push_native_text_inputs_system).chain(),
            )
            .add_systems(
                bevy::app::PostUpdate,
                project_native_text_edits_system.after(bevy::text::EditableTextSystems),
            )
            .add_systems(
                bevy::app::PostUpdate,
                sync_form_field_autofill_secrets
                    .in_set(AutofillSystems)
                    .after(project_native_text_edits_system),
            )
            // WP-27-2/FOK-02-rest, `PostUpdate` correction phase:
            // re-assert the window-step terminal Tab result after
            // upstream's `FocusGained` flush (its scope-syncing
            // observer follows Bevy's same-step wrap; the `leave`
            // clear records no gaining change to undo it). The
            // `Update` phase is folded into the mirror (focus
            // chain, before it reads either side) — a separate
            // `Update` system perturbs the executor's
            // deferred-apply grouping (see
            // `super::focus_dispatch::apply_window_tab_correction`).
            .add_systems(
                bevy::app::PostUpdate,
                apply_window_tab_correction_system
                    .after(bevy::input_focus::InputFocusSystems::FocusChangeEvents),
            )
            // Touch-only hover can never clear itself: Bevy despawns
            // the touch pointer on release without a `PointerOut`, and
            // its interaction aggregation only clears entities of
            // still-active pointers. Correct the aggregated picking
            // state (and the foundation hover flags) right after
            // Bevy's picking `Hover` set writes it.
            .add_systems(
                bevy::app::PreUpdate,
                clear_touch_only_hover_system.after(bevy::picking::PickingSystems::Hover),
            )
    }
}
