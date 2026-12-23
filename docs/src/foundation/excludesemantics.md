# ExcludeSemantics

`ExcludeSemantics` removes a subtree from the accessibility tree. Layout, painting, and hit testing stay unchanged. Use it for content that screen-reader users do not need.

## Usage

Build it with `ExcludeSemantics::new()`. Use `.excluding(bool)` to choose the initial state. The default is `true`, matching Flutter.

The builder spawns a root carrying `ExcludeSemanticsNode`. When excluding, it marks the root `AccessibilityNode` hidden. AccessKit then drops the whole subtree.

Use it for decorative graphics. Use it for repeated visual flourishes. Use it for redundant labels that only add noise.

## Behaviour

- Excluded content still occupies its full layout slot.
- It remains visible on screen. This differs from `Offstage` and `Display::None`.
- Exclusion is a live runtime toggle. `sync_excluded_semantics_system` reads the component each frame.
- It hides or exposes the subtree without despawning or respawning it. Flipping `excluding` from `false` to `true` and back restores semantics visibility at once.
- The merge sync prunes excluded subtrees. It does not pull their properties into an ancestor.
- `sync_semantics_properties_system` preserves the hidden marker when descendant properties are rewritten.

In the demo, `excluding` starts as `false`. The subtree holds a labelled caption, an `Inner action` button, and an activation counter. `Toggle exclusion` flips the marker. `Inner action` still increments when excluded. `Inspect tree` prints the `excluding` flag, the root hidden state, and inner label properties.

## Accessibility

`ExcludeSemantics` changes only the semantics tree. The subtree stays focusable by keyboard. It stays clickable by pointer. Do not use it to hide actionable controls from assistive technology, unless that is intentional. If a node must leave layout too, use a layout-hiding mechanism instead.

## Limitations

- It does not affect focus trapping or pointer ergonomics.
- Do not combine `ExcludeSemanticsNode` with `Offstage` or `Visibility` hidden roots on the same entity. Both own the hidden flag.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-excludesemantics" title="ExcludeSemantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-excludesemantics)

## Try it

1. Press `Inner action`. Watch `Inner activations` increment. The caption notes that exclusion affects semantics, not picking.
2. Press `Toggle exclusion`.
3. Press `Inspect tree`. See `ExcludeSemanticsNode.excluding` and the root `AccessibilityNode` hidden state switch. The visual subtree stays in place.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_ui(mut commands: Commands) {
    ExcludeSemantics::new()
        .excluding(true)
        .child(UiText::new("★"))
        .spawn_into(&mut commands, None);
}
```
