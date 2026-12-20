# IndexedStack

`IndexedStack` displays exactly one child from a list while keeping all of them alive, equivalent to Flutter's `IndexedStack`. Seed the selected child with `IndexedStack::new(index)`, change it with `.index(index)`, clear it with `.clear_index()` or `IndexedStack::hidden()`, and configure sizing and placement with `.fit(StackFit)`, `.clip(bool)`, `.alignment(Alignment)`, `.alignment_directional(AlignmentDirectional)`, and `.text_direction(TextDirection)`. Clipping defaults to `true`, matching Flutter's hard-edge behavior.

Every child stays laid out in the entity tree, preserving component and UI state such as counters, focus history, and scroll state, but non-selected roots are hidden from painting, picking, and assistive technology: they receive `Visibility::Hidden`, zero local and effective opacity, `Pickable::IGNORE`, a hidden accessibility node, and a `FocusExcluded` marker. The display index is live through `StackNode::index`; changing that component flips child selection in the next `PostLayout` pass. Because all children remain measured, an auto-sized stack reflects the largest child whether selected or not, and an explicit size always wins.

All children are laid out eagerly, so avoid using `IndexedStack` for large hidden pages; keep only lightweight panels here. In the demo, click **Next page** to cycle the visible child through Page 0, Page 1, and Page 2.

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
