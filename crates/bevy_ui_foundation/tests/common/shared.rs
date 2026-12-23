//! Helper functions that several test binaries use.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::redundant_pub_crate,
    reason = "shared test code, not every binary uses every helper"
)]

use accesskit::{Action, NodeId, TreeId};
use bevy::a11y::ActionRequest;
use bevy::ecs::entity::Entity;
use bevy_a11y::AccessibilityNode;

pub(crate) const fn action_request(entity: Entity, action: Action) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: None,
    })
}

pub(crate) fn node_of(app: &bevy::app::App, entity: Entity) -> accesskit::Node {
    app.world()
        .get::<AccessibilityNode>(entity)
        .expect("entity has an AccessibilityNode")
        .0
        .clone()
}
