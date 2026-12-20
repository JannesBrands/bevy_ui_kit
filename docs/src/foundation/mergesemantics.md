# MergeSemantics

`MergeSemantics` combines a subtree into a single accessibility node so assistive technology reads a row or composite control as one unit. Build it with `MergeSemantics::new()`, set `properties`/`label`, and parent children with `child`; the builder inserts `MergeSemanticsNode` and starts with `Role::Group` properties. `sync_merged_semantics_system`, registered by `UiFoundationPlugin`, merges descendant semantics into the root node and hides descendant nodes. Labels and hints concatenate in hierarchy order, joined with one space behind the root's own label, so a root labelled `Trip` wrapping a child labelled `Level` reads `Trip Level`. Scalar fields such as value, description, tooltip, language, and link are first-wins; flags combine (disabled and read-only are OR-ed, checked prefers mixed, validation prefers invalid); controls and custom actions union; and when the root role is the placeholder `Group`, `Unknown`, or `GenericContainer`, it adopts the first descendant's role. Heading levels keep the target's unless unset.

A descendant label comes from `SemanticsProperties` first, then its `AccessibilityNode` label, then plain `Text` when it has no semantics of its own — skipped under an already-labelled ancestor so a label wrapping its own text merges once. Excluded subtrees are pruned, nested merge roots process deepest-first in the same frame, and removing the marker unhides descendants and rebuilds the root from its own properties. The demo's `Counter group` wraps an annotated `Enable sync` label, plain `Count: N` text, and an `Increment` button; `Toggle MergeSemantics` removes or restores the marker, and `Inspect tree` reports the root label and whether child nodes are hidden.

Accessibility: use `MergeSemantics` for list items, chips, or icon-plus-label controls announced together, but avoid merging children that need their own focus target or action. Limitations: conflicted scalar values keep the first child's value, merged descendants stay hidden until the marker is removed, and the root only takes a meaningful descendant role when its own role is a placeholder.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-mergesemantics" title="MergeSemantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-mergesemantics)

## Try it

Press `Increment` and watch `Count: N` update; the status caption notes that the merged label picks up the new text on the next sync. Press `Toggle MergeSemantics` to remove or restore the marker, then press `Inspect tree` to compare the root node label and the hidden state of the annotation and plain-text child nodes in each mode.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_ui(mut commands: Commands) {
    MergeSemantics::new()
        .label("Battery")
        .child(UiText::new("82%"))
        .spawn_into(&mut commands, None);
}
```
