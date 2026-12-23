# Offstage

`Offstage` hides its child without removing the subtree. State and systems keep running while hidden. Use it when hidden content must keep its state, as in Flutter's offstage model.

## Usage

Create it with `Offstage::new()`. Add the content through `.child(...)`. `Styled` applies to the outer root.

## Options

| Method | Effect |
| --- | --- |
| `Offstage::new()` | Creates it hidden. The default is `offstage == true`. |
| `.offstage(bool)` | Sets whether the child is hidden. |
| `.child(...)` | Adds the content. |

## Behaviour

- When offstage, the child sits under an inner wrapper with `Display::None`. This removes the subtree from layout, painting, and hit-testing.
- The outer root still participates as a normal zero-size item. Flex gaps and spacing around the slot are preserved, not collapsed.
- Entities still exist and their systems keep running. Timers, counters, and other stored state continue to update while hidden.
- Reveal it again and the accumulated state is visible immediately.
- Unlike `Visibility` with `maintain_state`, this widget does not wrap the subtree in `TickerMode` or focus-exclusion logic.
- Layout-driven pointer input cannot target hidden content, as there is no laid-out picking region.
- The widget paints nothing of its own. It contributes no styling beyond its node.

## Accessibility

The root is marked hidden for AccessKit. Assistive technology does not announce offstage content.

Flutter's offstage children still receive focus. This implementation has no laid-out picking region. Keep interactive content reachable, or exclude it explicitly when hidden.

## Limitations

- Toggling requires rebuilding or respawning the wrapper. Spawn either creates the `Display::None` inner node, or places children directly under the root.
- There is no runtime sync pass or transform to retune.
- Use `Visibility` when you need finer maintenance flags for size, animation, semantics, interactivity, and focusability.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-offstage" title="Offstage interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-offstage)

## Try it

- Click **Toggle offstage** to rebuild the preview between the visible Onstage child and the hidden Offstage child.
- Note that the host slot keeps its fixed height. The hidden child leaves layout and picking.
- The demo has no counter or timer readout.

## Minimal example

```rust
Offstage::new()
    .offstage(hidden)
    .child(UiText::new("Stateful content"))
    .spawn_into(commands, Some(parent));
```
