# MergeSemantics

`MergeSemantics` joins a subtree into one accessibility node. Assistive technology then reads it as a single unit. Use it for a row, or a composite control, that should be announced together.

## Usage

Build it with `MergeSemantics::new()`. Set `properties` and `label`, then add children with `child`.

The builder inserts a `MergeSemanticsNode`. It starts with `Role::Group` properties.

The `sync_merged_semantics_system`, registered by `UiFoundationPlugin`, does the merge. It copies descendant semantics into the root node. It then hides the descendant nodes.

## Behaviour

- Labels and hints are joined in hierarchy order, with one space. The root's own label comes first. A root labelled `Trip` around a child labelled `Level` reads `Trip Level`.
- Scalar fields take the first value. These are value, description, tooltip, language, and link.
- Flags are combined. Disabled and read-only use OR. Checked prefers mixed. Validation prefers invalid.
- Controls and custom actions are unioned.
- If the root role is `Group`, `Unknown`, or `GenericContainer`, the root adopts the first descendant's role.
- Heading levels keep the target's level, unless it is unset.
- Excluded subtrees are pruned.
- Nested merge roots are processed deepest first, in the same frame.
- If you remove the marker, descendants are unhidden. The root is rebuilt from its own properties.

A descendant label is found in this order:

1. `SemanticsProperties`
2. The `AccessibilityNode` label
3. Plain `Text`, if the node has no semantics of its own

Plain text is skipped under an already-labelled ancestor. This stops a label that wraps its own text from merging twice.

## Accessibility

Use `MergeSemantics` for list items, chips, and icon-plus-label controls. These should be announced together.

Do not merge children that need their own focus target or action.

## Limitations

- Conflicted scalar values keep the first child's value.
- Merged descendants stay hidden until the marker is removed.
- The root only takes a descendant role when its own role is a placeholder.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-mergesemantics" title="MergeSemantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-mergesemantics)

## Try it

- The demo's `Counter group` wraps an annotated `Enable sync` label, plain `Count: N` text, and an `Increment` button.
- Press `Increment` and watch `Count: N` update. The status caption notes that the merged label picks up the new text on the next sync.
- Press `Toggle MergeSemantics` to remove or restore the marker.
- Press `Inspect tree` to compare the root node label and the hidden state of the annotation and plain-text child nodes in each mode.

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
