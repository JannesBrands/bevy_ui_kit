//! WP-29-1 SEM-05: label/attributed merge direction embeddings and
//! `BlockSemantics` paint-order scope.
//!
//! Flutter references: `_concatAttributedString` and the label merge
//! newline + `Unicode.RLE`/`LRE`/`PDF` wrapping (`semantics/semantics.dart:1080-1115,7235-7262`)
//! and `BlockSemantics` blocking everything painted before it in the
//! same semantic container (`widgets/basic.dart:8047-8103`,
//! `rendering/object.dart:5735-5952`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use accesskit::{Role, TextDirection};
use bevy::ecs::entity::Entity;
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::{
    BlockSemantics, BlockSemanticsNode, Container, MergeSemantics, ParentElement, Semantics,
    SemanticsProperties,
};
use common::{children_of, spawn_root, test_app};

fn node_of(app: &bevy::app::App, entity: Entity) -> accesskit::Node {
    app.world()
        .get::<AccessibilityNode>(entity)
        .expect("entity has an AccessibilityNode")
        .0
        .clone()
}

fn is_hidden(app: &bevy::app::App, entity: Entity) -> bool {
    app.world()
        .get::<AccessibilityNode>(entity)
        .is_some_and(|node| node.0.is_hidden())
}

#[test]
fn merged_labels_and_hints_join_with_newline_and_embed_mismatched_direction() {
    // Flutter's `_concatAttributedString`: newline separator; appended
    // RTL content under an LTR accumulated direction is wrapped in
    // RLE (U+202B) ... PDF (U+202C), and appended LTR under RTL in
    // LRE (U+202A) ... PDF.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .properties(
                SemanticsProperties::new(Role::Group)
                    .label("Root")
                    .hint("Root hint")
                    .text_direction(TextDirection::LeftToRight),
            )
            .child(Semantics::new(
                SemanticsProperties::new(Role::Label)
                    .label("RTL")
                    .hint("rtl hint")
                    .text_direction(TextDirection::RightToLeft),
            )),
    );
    app.update();

    let node = node_of(&app, root);
    assert_eq!(node.label(), Some("Root\n\u{202B}RTL\u{202C}"));
    assert_eq!(
        node.state_description(),
        Some("Root hint\n\u{202B}rtl hint\u{202C}")
    );

    let rtl_root = spawn_root(
        &mut app,
        MergeSemantics::new()
            .properties(
                SemanticsProperties::new(Role::Group)
                    .label("RTL")
                    .text_direction(TextDirection::RightToLeft),
            )
            .child(Semantics::new(
                SemanticsProperties::new(Role::Label)
                    .label("LTR")
                    .text_direction(TextDirection::LeftToRight),
            )),
    );
    app.update();
    assert_eq!(
        node_of(&app, rtl_root).label(),
        Some("RTL\n\u{202A}LTR\u{202C}")
    );

    // Adopting the first descendant's direction when the root has none
    // matches Flutter's `textDirection ??= node._textDirection`: no
    // embedding is inserted for that first child.
    let directionless = spawn_root(
        &mut app,
        MergeSemantics::new().label("Plain").child(Semantics::new(
            SemanticsProperties::new(Role::Label)
                .label("Child")
                .text_direction(TextDirection::RightToLeft),
        )),
    );
    app.update();
    let node = node_of(&app, directionless);
    assert_eq!(node.label(), Some("Plain\nChild"));
    assert_eq!(node.text_direction(), Some(TextDirection::RightToLeft));
}

#[test]
fn block_semantics_hides_cousins_in_earlier_subtrees_until_blocker() {
    // Paint order under the root container:
    //   branch_a (cousin) -> branch_b (blocker) -> branch_c (later)
    // The blocker is nested inside branch_b, so it hides every semantic
    // entity painted before it in the container, including the cousin
    // in branch_a's subtree, while its ancestors and later siblings
    // stay exposed.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("screen"))
            .container(true)
            .child(
                Container::new().child(
                    Semantics::new(SemanticsProperties::new(Role::Label).label("cousin"))
                        .container(true),
                ),
            )
            .child(
                Container::new().child(BlockSemantics::new()).child(
                    Semantics::new(SemanticsProperties::new(Role::Label).label("after"))
                        .container(true),
                ),
            ),
    );
    app.update();

    let branches = children_of(&app, root);
    assert_eq!(branches.len(), 2);
    let branch_a = branches[0];
    let branch_b = branches[1];
    let cousin = children_of(&app, branch_a)[0];
    let branch_b_children = children_of(&app, branch_b);
    let blocker = branch_b_children[0];
    let after = branch_b_children[1];

    assert!(
        is_hidden(&app, cousin),
        "a semantic cousin painted before the blocker is hidden"
    );
    assert!(
        !is_hidden(&app, branch_b),
        "the blocker's ancestor stays exposed"
    );
    assert!(
        !is_hidden(&app, after),
        "content painted after the blocker stays exposed"
    );

    app.world_mut()
        .get_mut::<BlockSemanticsNode>(blocker)
        .unwrap()
        .blocking = false;
    app.update();
    assert!(
        !is_hidden(&app, cousin),
        "unblocking restores the earlier cousin"
    );
}

#[test]
fn block_semantics_scope_stops_at_the_nearest_semantic_boundary() {
    // The blocker sits inside an explicit boundary container. Its block
    // only covers entities painted before it within that container:
    // `outside` (an earlier sibling of the boundary itself) stays
    // visible, while `inner` is hidden.
    let mut app = test_app();
    let root = spawn_root(
        &mut app,
        Semantics::new(SemanticsProperties::new(Role::Group).label("screen"))
            .container(true)
            .child(
                Semantics::new(SemanticsProperties::new(Role::Label).label("outside"))
                    .container(true),
            )
            .child(
                Semantics::new(SemanticsProperties::new(Role::Group).label("boundary"))
                    .container(true)
                    .child(
                        Semantics::new(SemanticsProperties::new(Role::Label).label("inner"))
                            .container(true),
                    )
                    .child(BlockSemantics::new()),
            ),
    );
    app.update();

    let children = children_of(&app, root);
    let outside = children[0];
    let boundary = children[1];
    let inner = children_of(&app, boundary)[0];
    assert!(
        !is_hidden(&app, outside),
        "an earlier sibling outside the blocker's semantic container is not blocked"
    );
    assert!(
        is_hidden(&app, inner),
        "earlier content inside the same semantic container is blocked"
    );
}
