//! FND-A02 MergeSemantics, FND-A03 ExcludeSemantics, and FND-A04 BlockSemantics samples.

use bevy::a11y::AccessibilityNode;
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::AlignItems;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    BlockSemanticsNode, ExcludeSemanticsNode, GestureActivated, MergeSemanticsNode,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Shared activation counter for the semantics wrapper samples.
#[derive(Resource, Default)]
struct WrapperCounter(i32);

/// Builds the `MergeSemantics` sample: a merged counter group with annotated, plain, and
/// interactive children, plus controls to toggle the marker and inspect the tree.
pub(super) fn sample_mergesemantics(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "MergeSemantics",
        "MergeSemantics merges descendant labels and plain text into one root semantics node and hides the child nodes.",
    );
    enable_semantics_sync(cx.commands);
    cx.commands.insert_resource(WrapperCounter::default());
    let holder = panel(cx, page, 460.0, 350.0);
    let status_label = caption(
        cx,
        holder,
        "Merge root contains an annotated label, a plain text count, and an interactive button.",
    );
    let root = MergeSemantics::new()
        .label("Counter group")
        .fluid_w(400.0)
        .padding(10.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let row = Row::new()
        .spacing(10.0)
        .align_items(AlignItems::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(root));
    let annotated = Semantics::new(
        SemanticsProperties::default()
            .label("Enable sync")
            .description("Upward annotation"),
    )
    .child(UiText::new("Enable sync").size(13.0).color(TEXT))
    .spawn_into(cx.commands, Some(row));
    let count_label = UiText::new("Count: 0")
        .size(13.0)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(row));
    let increment = button(cx, row, "Increment");
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let toggle_btn = button(cx, controls, "Toggle MergeSemantics");
    let inspect_btn = button(cx, controls, "Inspect tree");
    let readout = UiText::new("Press Inspect tree to read the merge root and child node states.")
        .size(11.5)
        .color(MUTED)
        .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(increment).observe(
        move |_: On<GestureActivated>,
              mut counter: ResMut<WrapperCounter>,
              mut texts: Query<&mut Text>| {
            counter.0 += 1;
            let count = counter.0;
            set_text(&mut texts, count_label, format!("Count: {count}"));
            set_text(
                &mut texts,
                status_label,
                "Count changed; the merged label picks up the new text on the next sync."
                    .to_owned(),
            );
        },
    );
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut commands: Commands,
              markers: Query<(), With<MergeSemanticsNode>>,
              mut texts: Query<&mut Text>| {
            let attached = markers.get(root).is_ok();
            if attached {
                commands.entity(root).remove::<MergeSemanticsNode>();
            } else {
                commands.entity(root).insert(MergeSemanticsNode);
            }
            let message = if attached {
                "MergeSemanticsNode removed: children become individual nodes."
            } else {
                "MergeSemanticsNode restored: descendants merge into the root again."
            };
            set_text(&mut texts, status_label, message.to_owned());
        },
    );
    cx.commands.entity(inspect_btn).observe(
        move |_: On<GestureActivated>,
              props: Query<&SemanticsProperties>,
              nodes: Query<&AccessibilityNode>,
              markers: Query<(), With<MergeSemanticsNode>>,
              mut texts: Query<&mut Text>| {
            let mut lines = Vec::new();
            let marker = if markers.get(root).is_ok() {
                "attached"
            } else {
                "removed"
            };
            lines.push(format!("MergeSemanticsNode: {marker}"));
            if let Ok(properties) = props.get(root) {
                lines.push(format!(
                    "root props: role={:?} label={:?}",
                    properties.effective_role(),
                    properties.label
                ));
            }
            if let Ok(node) = nodes.get(root) {
                lines.push(format!(
                    "root node: label={:?} hidden={}",
                    node.0.label(),
                    node.0.is_hidden()
                ));
            }
            if let Ok(properties) = props.get(annotated) {
                let hidden = nodes.get(annotated).is_ok_and(|node| node.0.is_hidden());
                lines.push(format!(
                    "annotation child: label={:?} hidden={hidden}",
                    properties.label
                ));
            }
            if let Ok(node) = nodes.get(count_label) {
                lines.push(format!(
                    "plain text child node: label={:?} hidden={}",
                    node.0.label(),
                    node.0.is_hidden()
                ));
            }
            set_text(&mut texts, readout, lines.join("\n"));
        },
    );
}

/// Builds the `ExcludeSemantics` sample: a subtree that can be hidden from assistive technology
/// while its inner button stays clickable, with controls to toggle and inspect it.
pub(super) fn sample_excludesemantics(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ExcludeSemantics",
        "ExcludeSemantics hides its subtree from assistive technology only; layout, painting, and picking stay active.",
    );
    enable_semantics_sync(cx.commands);
    cx.commands.insert_resource(WrapperCounter::default());
    let holder = panel(cx, page, 460.0, 350.0);
    let status_label = caption(
        cx,
        holder,
        "The inner action remains clickable whether or not the subtree is excluded from semantics.",
    );
    let root = ExcludeSemantics::new()
        .excluding(false)
        .fluid_w(400.0)
        .padding(10.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let inner = Column::new()
        .w_full()
        .gap(6.0)
        .main_axis_size(MainAxisSize::Min)
        .spawn_into(cx.commands, Some(root));
    let inner_label = UiText::new("Subtree · visible content")
        .size(13.0)
        .color(TEXT)
        .semantics_label("Subtree label")
        .spawn_into(cx.commands, Some(inner));
    let inner_button = button(cx, inner, "Inner action");
    let inner_count = UiText::new("Inner activations: 0")
        .size(12.0)
        .color(MUTED)
        .spawn_into(cx.commands, Some(inner));
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let toggle_btn = button(cx, controls, "Toggle exclusion");
    let inspect_btn = button(cx, controls, "Inspect tree");
    let readout =
        UiText::new("Press Inspect tree to read ExcludeSemanticsNode and node hidden state.")
            .size(11.5)
            .color(MUTED)
            .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(inner_button).observe(
        move |_: On<GestureActivated>,
              mut counter: ResMut<WrapperCounter>,
              mut texts: Query<&mut Text>| {
            counter.0 += 1;
            let count = counter.0;
            set_text(
                &mut texts,
                inner_count,
                format!("Inner activations: {count}"),
            );
            set_text(
                &mut texts,
                status_label,
                "Inner action fired: exclusion affects semantics, not picking.".to_owned(),
            );
        },
    );
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut markers: Query<&mut ExcludeSemanticsNode>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut marker) = markers.get_mut(root) {
                marker.excluding = !marker.excluding;
                let excluding = marker.excluding;
                let message = if excluding {
                    "Excluding: subtree hidden from the accessibility tree on sync; still interactive."
                } else {
                    "Included: subtree exposed to assistive technology again."
                };
                set_text(&mut texts, status_label, message.to_owned());
            }
        },
    );
    cx.commands.entity(inspect_btn).observe(
        move |_: On<GestureActivated>,
              markers: Query<&ExcludeSemanticsNode>,
              props: Query<&SemanticsProperties>,
              nodes: Query<&AccessibilityNode>,
              mut texts: Query<&mut Text>| {
            let excluding = markers.get(root).map_or(false, |marker| marker.excluding);
            let root_hidden = nodes.get(root).is_ok_and(|node| node.0.is_hidden());
            let mut lines = vec![
                format!("ExcludeSemanticsNode.excluding: {excluding}"),
                format!("root AccessibilityNode hidden: {root_hidden}"),
            ];
            if let Ok(properties) = props.get(inner_label) {
                lines.push(format!(
                    "inner label props: role={:?} label={:?} (hidden with excluded root)",
                    properties.effective_role(),
                    properties.label
                ));
            }
            set_text(&mut texts, readout, lines.join("\n"));
        },
    );
}

/// Builds the `BlockSemantics` sample: a dialog-like sibling that hides earlier-painted siblings
/// from assistive technology, with controls to toggle blocking and inspect the tree.
pub(super) fn sample_blocksemantics(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "BlockSemantics",
        "A blocking sibling hides earlier-painted siblings under the same parent from assistive technology, like a modal barrier.",
    );
    enable_semantics_sync(cx.commands);
    let holder = panel(cx, page, 460.0, 350.0);
    let status_label = caption(
        cx,
        holder,
        "The dialog-like second sibling blocks the page content sibling painted before it.",
    );
    let stage = Column::new()
        .fluid_w(400.0)
        .gap(8.0)
        .main_axis_size(MainAxisSize::Min)
        .spawn_into(cx.commands, Some(holder));
    let behind = Semantics::new(
        SemanticsProperties::default()
            .label("Background content")
            .description("Earlier-painted sibling under the stage"),
    )
    .container(true)
    .w_full()
    .padding_xy(10.0, 8.0)
    .rounded(10.0)
    .bg(PANEL_LIGHT)
    .spawn_into(cx.commands, Some(stage));
    UiText::new("Background page content · painted earlier")
        .size(13.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(behind));
    let blocker = BlockSemantics::new()
        .blocking(true)
        .w_full()
        .padding_xy(10.0, 8.0)
        .rounded(10.0)
        .bg(Color::srgb(0.28, 0.21, 0.17))
        .spawn_into(cx.commands, Some(stage));
    UiText::new("Dialog barrier · blocks earlier siblings")
        .size(13.0)
        .color(Color::srgb(1.0, 0.88, 0.78))
        .spawn_into(cx.commands, Some(blocker));
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let toggle_btn = button(cx, controls, "Toggle blocking");
    let inspect_btn = button(cx, controls, "Inspect tree");
    let readout =
        UiText::new("Press Inspect tree to read BlockSemanticsNode and the blocked sibling.")
            .size(11.5)
            .color(MUTED)
            .spawn_into(cx.commands, Some(holder));

    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut blocker_nodes: Query<&mut BlockSemanticsNode>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut marker) = blocker_nodes.get_mut(blocker) {
                marker.blocking = !marker.blocking;
                let message = if marker.blocking {
                    "Blocking enabled: earlier sibling semantics are hidden on the next sync."
                } else {
                    "Blocking disabled: earlier sibling semantics are restored."
                };
                set_text(&mut texts, status_label, message.to_owned());
            }
        },
    );
    cx.commands.entity(inspect_btn).observe(
        move |_: On<GestureActivated>,
              blockers: Query<&BlockSemanticsNode>,
              nodes: Query<&AccessibilityNode>,
              props: Query<&SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            let mut lines = Vec::new();
            if let Ok(blocker_node) = blockers.get(blocker) {
                lines.push(format!(
                    "BlockSemanticsNode.blocking: {} · recorded blocked: {}",
                    blocker_node.blocking,
                    blocker_node.blocked.len()
                ));
            }
            lines.push(format!(
                "behind node hidden: {}",
                nodes.get(behind).is_ok_and(|node| node.0.is_hidden())
            ));
            if let Ok(properties) = props.get(behind) {
                lines.push(format!(
                    "behind props: role={:?} label={:?}",
                    properties.effective_role(),
                    properties.label
                ));
            }
            set_text(&mut texts, readout, lines.join("\n"));
        },
    );
}
