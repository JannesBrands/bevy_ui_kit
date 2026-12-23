# Visibility

`Visibility` controls whether a child is visible. Use it when hiding must also decide what to keep: state, size, semantics, interactivity, focusability, or animation. Use `Offstage` for a simpler state-preserving hide.

## Usage

Construct it with `Visibility::new(visible)` or `Visibility::maintain()`. `Visibility::maintain()` sets every flag and starts visible.

Add the child with `.child(...)`. Chain the flags from Options, then spawn the wrapper with `spawn_into(...)`.

These flags are evaluated at spawn. To change them, respawn the wrapper.

## Options

| Method | Effect |
| --- | --- |
| `.visible(bool)` | Set whether the child is visible. |
| `.maintain_state(bool)` | Keep the child alive while hidden. |
| `.maintain_animation(bool)` | Keep animations in the hidden subtree running. |
| `.maintain_size(bool)` | Keep the layout slot while hidden. |
| `.maintain_semantics(bool)` | Keep accessibility semantics while hidden. |
| `.maintain_interactivity(bool)` | Keep pointer input for a hidden but laid-out child. |
| `.maintain_focusability(bool)` | Keep keyboard focusability while hidden. |
| `.replacement(...)` | Set the widget spawned in place of the child when hidden without `maintain_state`. Default is a zero-sized box. |

## Behaviour

- With every flag `false`, hiding swaps in the replacement. The child is not spawned at all.
- With `maintain_state`, the child stays alive. A `Display::None` inner wrapper removes it from layout, matching the `Offstage` path.
- In that `maintain_state` path, without `maintain_animation` or `maintain_size`, the root also gets `TickerModeNode { enabled: visible }`. The foundation motion gates then mute animation when hidden.
- With `maintain_size`, the child keeps its layout slot. The subtree is made transparent with `UiOpacity(0.0)` and `EffectiveOpacity(0.0)`.
- Unless `maintain_interactivity` is set, the root also gets Bevy's `Visibility::Hidden` and `Pickable::IGNORE`. Pointer input then skips the subtree.
- Outside the replacement path, the wrapper's `Styled` root affects only the outer node.

### Flag dependencies

- Debug builds assert the hierarchy at spawn. Animation requires state. Size requires animation. Semantics and interactivity require size. Focusability requires state.
- Release builds coerce upward instead. A lone `maintain_size(true)` behaves like maintaining animation and state too.

## Accessibility

- `maintain_semantics` keeps the accessibility semantics of a hidden but laid-out child.
- Without `maintain_semantics`, AccessKit marks the subtree hidden.
- Without `maintain_focusability`, the root carries `FocusExcluded`. The foundation focus scope then skips the subtree and clears held focus.
- Focus exclusion uses the foundation focus scope. It does not use Bevy's native tab navigation.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-visibility" title="Visibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-visibility)

## Try it

Click **Cycle visibility mode** to step through three fixed presets:

- **Visible**
- **Hidden · maintain size**, with the layout slot preserved
- **Hidden · replaced**, where the Replacement text appears

The demo has no per-flag switches or state readout.

## Minimal example

```rust
Visibility::new(visible)
    .maintain_state(true)
    .maintain_animation(true)
    .child(UiText::new("Kept alive while hidden"))
    .spawn_into(commands, Some(parent));
```
