# Offstage

`Offstage` hides its child without removing the subtree's state or stopping its systems. Create it with `Offstage::new()`, which defaults to hidden (`offstage == true`), and control visibility with `.offstage(bool)`. Add the content through `.child(...)`; `Styled` applies to the outer root. When offstage, the child is placed under an inner wrapper set to `Display::None`, which removes the subtree from layout, painting, and hit-testing. The outer root still participates as a normal zero-size item, so flex gaps and spacing around the slot are preserved rather than collapsing, and the root is marked hidden for AccessKit so assistive technology does not announce offstage content.

Because Bevy entities still exist and their systems keep running, timers, counters, and other stored state inside an `Offstage` subtree continue to update while hidden, matching Flutter's state-preserving offstage model. Reveal it again and the accumulated state is visible immediately. Unlike `Visibility` with `maintain_state`, the subtree itself is not wrapped in `TickerMode` or focus-exclusion logic by this widget; Bevy systems remain active, although layout-driven pointer input cannot target hidden content. Flutter's offstage children still receive focus while this implementation has no laid-out picking region, so keep interactive content reachable or exclude it explicitly when hidden.

Toggling requires rebuilding or respawning the wrapper because spawn either creates the `Display::None` inner node or places children directly under the root. There is no runtime sync pass or transform to retune. The widget paints nothing of its own and contributes no styling beyond its node; use `Visibility` when you need the finer-grained maintenance flags for size, animation, semantics, interactivity, and focusability.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-offstage" title="Offstage interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-offstage)

## Try it

Click **Toggle offstage** to rebuild the preview between the visible Onstage child and the hidden Offstage child; note that the host slot keeps its fixed height while the hidden child leaves layout and picking. The demo has no counter or timer readout.

## Minimal example

```rust
Offstage::new()
    .offstage(hidden)
    .child(UiText::new("Stateful content"))
    .spawn_into(commands, Some(parent));
```
