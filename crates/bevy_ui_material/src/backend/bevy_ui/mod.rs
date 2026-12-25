//! Default `bevy_ui` layout and interaction backend.
//!
//! [`Md3BevyUiPlugin`] is the drop-in adapter for applications that
//! use Bevy's built-in UI.
//!
//! It translates [`Md3LayoutSpec`](crate::core::layout::Md3LayoutSpec)
//! into [`Node`](bevy::ui::Node) properties, mirrors
//! [`ComputedNode`](bevy::ui::ComputedNode) sizes into
//! [`Md3MeasuredSize`](crate::core::layout::Md3MeasuredSize), and
//! bridges [`PickingInteraction`](bevy::picking::hover::PickingInteraction)
//! into [`Md3InteractionState`](crate::core::interaction::Md3InteractionState).
//!
//! The plugin is headless-safe: it only registers ECS systems and never requires a renderer,
//! window, or asset server.
//!
//! # `Node` field ownership (WP-13/A-18, WP-29-1/F-12)
//!
//! The layout apply below runs in `PostUpdate` *before*
//! `UiSystems::Layout` and owns only the spec fields listed on
//! `apply_bevy_ui_layout_system` (flex structure, gaps, padding
//! basis, overflow, explicit extents).
//!
//! `Node::display` is never written by the apply: the
//! visibility/runtime layer owns it, so a hidden dialog or sheet
//! keeps `Display::None`.
//!
//! `padding` and `overflow` are spec-owned only while the node
//! still holds the spec-applied value (or the spec field changed
//! explicitly); runtime mutations of those fields survive
//! unrelated spec updates.
//!
//! The foundation's runtime sizing systems run *after* layout in
//! `UiSystems::PostLayout` and own the runtime fields on entities
//! carrying their markers (`FlexContainerNode`, `StackNode`,
//! `GridNode`, `OverflowBarNode`, the sizing-box markers — see the
//! ownership table in `bevy_ui_foundation::layout`).
//!
//! The apply preserves those runtime-owned fields on marker
//! entities instead of resetting them.
//! Explicit `Px`/`Percent` spec values still win, and the runtime
//! systems in turn never rewrite an explicit extent, so spec and
//! runtime writes cannot overwrite each other within one layout
//! pass.

use bevy::app::{App, Plugin, PostUpdate, PreUpdate, Update};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::picking::PickingSystems;
use bevy::ui::UiSystems;

use crate::backend::Md3LayoutBackend;

mod apply;
mod sync;

pub use apply::apply_bevy_ui_layout_system;
pub use sync::{
    apply_bevy_ui_scroll_offset_system, sync_bevy_ui_interaction_system,
    sync_bevy_ui_measured_size_system,
};

/// Marker resource making [`Md3BevyUiPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3BevyUiRegistered;

/// Registers the default `bevy_ui` layout, measurement, scrolling, and interaction bridge.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3BevyUiPlugin;

impl Plugin for Md3BevyUiPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3BevyUiRegistered>() {
            return;
        }
        // The scroll-offset apply runs in `Update`, before the primitives
        // scroll sync: it pushes host viewport writes into `ScrollPosition`
        // for the primitives' native-input adoption in the same frame.
        // Since WP-2 there is no mirror write-back into
        // `Md3ScrollViewport` (it is a pure host-desired input), so no
        // stale offset can be written over a foundation animation or
        // ballistic coast — the foundation drives own `ScrollPosition`/
        // `ScrollViewState` directly and readers read them at the use
        // site.
        app.add_systems(
            Update,
            apply_bevy_ui_scroll_offset_system
                .before(bevy_ui_foundation::scroll::sync_scroll_views_system)
                // Md3 systems that write `Md3ScrollViewport::offset` this
                // frame (tab-strip centring) must land before the apply
                // pushes the viewport into `ScrollPosition`, or the stale
                // pre-animation offset is written back over the settled one.
                .after(
                    crate::components::navigation::destinations::advance_tab_indicator_animations_system,
                ),
        )
        .add_systems(
            PostUpdate,
            (
                apply_bevy_ui_layout_system.before(UiSystems::Layout),
                // The layout apply rewrites changed `Md3LayoutSpec`
                // paddings from the spec, which would undo the
                // `Update`-schedule safe-area fold for that frame
                // (sheet surfaces carry both). Re-folding here —
                // after the apply, before layout — keeps the
                // derived padding authoritative in the same frame;
                // the fold is idempotent, so the double registration
                // (core `Update` chain + this schedule) is harmless
                // for hosts on other backends that never see this.
                crate::foundations::safe_area_sync::sync_md3_safe_area_system
                    .after(apply_bevy_ui_layout_system)
                    .before(UiSystems::Layout),
                sync_bevy_ui_measured_size_system.after(UiSystems::Layout),
                // WP-27-1/MAT-12: density/tap-target geometry for
                // direct-`Node` builders (button extents, bound
                // entities) follows the effective theme after layout;
                // the writes land in the next layout pass.
                crate::foundations::theme_geometry_sync::sync_theme_geometry_system
                    .after(UiSystems::Layout),
            ),
        )
        .add_systems(
            PreUpdate,
            sync_bevy_ui_interaction_system
                .after(UiSystems::Focus)
                .after(PickingSystems::Hover)
                // Foundation clears touch-only hover from the aggregated
                // picking state; mirror only what survives that pass.
                .after(bevy_ui_foundation::clear_touch_only_hover_system),
        );
        app.init_resource::<Md3BevyUiRegistered>();
    }
}

impl Md3LayoutBackend for Md3BevyUiPlugin {
    const NAME: &'static str = "bevy_ui";

    fn register(&self, app: &mut App) {
        app.add_plugins(*self);
    }
}
