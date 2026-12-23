# BlockSemantics

`BlockSemantics` is the modal-barrier primitive for the accessibility tree. While it is blocking, it hides earlier-painted siblings under the same parent. Use it so assistive technology cannot reach content behind a dialog, drawer, or overlay.

## Usage

Construct it with `BlockSemantics::new()` and optionally `.blocking(bool)`.

The default is `true`.

The builder spawns a root carrying `BlockSemanticsNode`.

Place the blocker in the same parent as the content it covers.

Place it after the background content and before or around the foreground overlay.

## Behaviour

- `sync_blocked_semantics_system` computes which earlier siblings to hide using `Children` order as this workspace's paint-order proxy.
- While blocking, Accessibility hides the root nodes of earlier-painted siblings under the same parent.
- The blocker itself and later siblings stay exposed.
- Layout, painting, and picking are all untouched.
- Blocking is a runtime toggle, not a destructive operation.
- The sync remembers the entities it hid in `BlockSemanticsNode::blocked`.
- Setting `blocking` to `false` restores exactly those nodes without guessing.
- Removing the component or despawning its entity triggers a lifecycle hook that unhides them as well — unless an entity is excluded on its own behalf.
- The demo places a `Background page content` card and a `Dialog barrier` sibling under one stage, with blocking active by default.
- `Toggle blocking` flips `BlockSemanticsNode.blocking`.
- `Inspect tree` reports the flag, recorded blocked count, the background node's hidden state, and its properties.

## Accessibility

- `BlockSemantics` hides background semantics only.
- It does not trap keyboard focus.
- It does not block pointer events.
- It does not add dialog role or labels.
- It does not handle Escape.
- Pair it with a real modal focus scope for a complete modal experience.
- Pair it with `SemanticsProperties` for the dialog.
- Pair it with an explicit close action.

## Limitations

- Earlier-sibling painting order is the blocking rule.
- Later siblings are never hidden.
- The component does not prevent interactions behind the blocker by itself.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-blocksemantics" title="BlockSemantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-blocksemantics)

## Try it

- Press `Inspect tree` while the barrier is active.
- Read `BlockSemanticsNode.blocking`, the recorded blocked count, and the hidden background node.
- Press `Toggle blocking` to disable the barrier and inspect again.
- The background node returns without a respawn while the dialog barrier itself stays exposed.
- Toggle back on to hide it again.

## Minimal example

```rust
use accesskit::Role;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_screen(mut commands: Commands) {
    Column::new()
        .child(
            Semantics::new(SemanticsProperties::new(Role::Group).label("Editor"))
                .container(true)
                .child(UiText::new("Background content")),
        )
        .child(BlockSemantics::new().blocking(true))
        .spawn_into(&mut commands, None);
}
```
