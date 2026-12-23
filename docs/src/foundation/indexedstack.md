# IndexedStack

`IndexedStack` displays exactly one child from a list while keeping all of them alive, equivalent to Flutter's `IndexedStack`. Use it when you need to switch between children without losing their state.

## Usage

Seed the selected child with `IndexedStack::new(index)`. Add every child to the stack so each one stays in the entity tree.

## Options

| Method | Effect |
| --- | --- |
| `.index(index)` | Change the selected child. |
| `.clear_index()` | Clear the selection. |
| `IndexedStack::hidden()` | Create a stack with no selected child. |
| `.fit(StackFit)` | Configure how children fit the stack. |
| `.clip(bool)` | Enable or disable clipping. Defaults to `true`, matching Flutter's hard-edge behavior. |
| `.alignment(Alignment)` | Align children inside the stack. |
| `.alignment_directional(AlignmentDirectional)` | Align children with a directional alignment. |
| `.text_direction(TextDirection)` | Set the text direction. |

## Behaviour

Every child stays laid out in the entity tree. This preserves component and UI state such as counters, focus history, and scroll state.

Non-selected roots are hidden from painting, picking, and assistive technology. They receive `Visibility::Hidden`, zero local and effective opacity, `Pickable::IGNORE`, a hidden accessibility node, and a `FocusExcluded` marker.

The display index is live through `StackNode::index`. Changing that component flips child selection in the next `PostLayout` pass.

Because all children remain measured, an auto-sized stack reflects the largest child whether selected or not. An explicit size always wins.

In the demo, click **Next page** to cycle the visible child through Page 0, Page 1, and Page 2.

## Limitations

All children are laid out eagerly, so avoid using `IndexedStack` for large hidden pages. Keep only lightweight panels here.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-indexedstack" title="IndexedStack interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-indexedstack)

## Try it

Click **Next page** to cycle `IndexedStack` through Page 0, Page 1, and Page 2 and watch its displayed child label and index change. The three children are static tiles, so the demo has no per-child counters or state controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::StackNode;

fn spawn_tabs(mut commands: Commands) {
    IndexedStack::new(0)
        .w_px(220.0)
        .h_px(120.0)
        .fit(StackFit::Expand)
        .child(
            Container::new()
                .size_full()
                .bg(Color::srgb(0.20, 0.36, 0.60))
                .child(UiText::new("First")),
        )
        .child(
            Container::new()
                .size_full()
                .bg(Color::srgb(0.20, 0.52, 0.42))
                .child(UiText::new("Second")),
        )
        .spawn_into(&mut commands, None);
}

fn select_second(mut stacks: Query<&mut StackNode>) {
    for mut stack in &mut stacks {
        stack.index = Some(1);
    }
}
```

## Related samples

- [Stack](stack.md)
- [Visibility](visibility.md)
