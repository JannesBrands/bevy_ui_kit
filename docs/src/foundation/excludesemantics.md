# ExcludeSemantics

`ExcludeSemantics` removes a subtree from the accessibility tree while leaving layout, painting, and hit testing untouched. Build it with `ExcludeSemantics::new()` and use `.excluding(bool)` to choose the initial state; the default is `true`, matching Flutter. The builder spawns a root carrying `ExcludeSemanticsNode` and, when excluding, marks its `AccessibilityNode` hidden, which makes AccessKit drop the whole subtree. This is designed for decorative graphics, repeated visual flourishes, or redundant labels that would only add noise for screen-reader users. Unlike `Offstage` or `Display::None`, the excluded content still occupies its full layout slot and remains visible on screen.

Because the root carries `ExcludeSemanticsNode`, exclusion is a live runtime toggle: `sync_excluded_semantics_system` reads the component each frame and hides or exposes the subtree without despawning or respawning it, so flipping `excluding` from `false` to `true` and back restores visibility in the semantics tree immediately. The merge sync prunes excluded subtrees rather than pulling their properties into an ancestor, and `sync_semantics_properties_system` preserves the hidden marker when descendant properties are rewritten. The demo starts with `excluding` set to `false` on a subtree holding a labelled caption, an `Inner action` button, and an activation counter; `Toggle exclusion` flips the marker, `Inner action` still increments when excluded, and `Inspect tree` prints the `excluding` flag, root hidden state, and inner label properties.

Accessibility: remember that `ExcludeSemantics` changes only the semantics tree. The subtree stays focusable by keyboard and clickable by pointer, so do not use it to hide actionable controls from assistive technology unless that is intentional; if you want a node removed from layout too, use a layout-hiding mechanism instead. Known limitations: it does not affect focus trapping or pointer ergonomics, and the documentation warns against combining `ExcludeSemanticsNode` with `Offstage` or `Visibility` hidden roots on the same entity because both own the hidden flag.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-excludesemantics" title="ExcludeSemantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-excludesemantics)

## Try it

Press `Inner action` and watch `Inner activations` increment while the caption notes exclusion affects semantics, not picking. Press `Toggle exclusion` and then `Inspect tree` to see `ExcludeSemanticsNode.excluding` and the root `AccessibilityNode` hidden state switch while the visual subtree stays in place.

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
