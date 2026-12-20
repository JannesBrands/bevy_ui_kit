//! Flutter `material_ui` 1.12.0 parity tests for the containment domain.
//!
//! Every test mirrors a `testWidgets` case from the official Flutter test
//! suite (cited in the item doc comment) and asserts the same design-token,
//! layout, and state-machine behaviour against the Rust builders in
//! [`bevy_ui_material::components::containment`].
//!
//! All ported cases are active: each one asserts the Flutter reference value
//! against the Rust builders without an `#[ignore]` gate.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::expect_used, clippy::panic, clippy::too_many_lines)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;

use bevy::app::App;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::text::{FontSize, TextFont};

use bevy::ui::widget::Text;

/// Returns the entity, text, and pixel font size of every text descendant.
fn text_entries(app: &App, root: Entity) -> Vec<(Entity, String, f32)> {
    let mut entries = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.to_vec());
        }
        let Some(text) = app.world().get::<Text>(entity) else {
            continue;
        };
        let size = app
            .world()
            .get::<TextFont>(entity)
            .map_or(0.0, |font| match font.font_size {
                FontSize::Px(px) => px,
                FontSize::Vw(_)
                | FontSize::Vh(_)
                | FontSize::VMin(_)
                | FontSize::VMax(_)
                | FontSize::Rem(_) => 0.0,
            });
        entries.push((entity, text.0.clone(), size));
    }
    entries
}

#[path = "flutter_parity_containment/cards_and_dividers.rs"]
mod cards_and_dividers;
#[path = "flutter_parity_containment/carousel.rs"]
mod carousel;
#[path = "flutter_parity_containment/dialogs.rs"]
mod dialogs;
#[path = "flutter_parity_containment/lists.rs"]
mod lists;
#[path = "flutter_parity_containment/sheets.rs"]
mod sheets;
