# Visibility

`Visibility` controls whether a child is visible with Flutter's hierarchy of maintenance flags. Construct it with `Visibility::new(visible)` or `Visibility::maintain()`, which sets every flag and starts visible. Chain `.visible(bool)` with `.maintain_state(bool)`, `.maintain_animation(bool)`, `.maintain_size(bool)`, `.maintain_semantics(bool)`, `.maintain_interactivity(bool)`, and `.maintain_focusability(bool)`. `.replacement(...)` sets the widget spawned in place of the child when hidden without `maintain_state`; the default is a zero-sized box. These flags are evaluated at spawn, and changing them means respawning the wrapper.

With every flag false, hiding swaps in the replacement and does not spawn the child at all. `maintain_state` keeps the child alive but removes it from layout via a `Display::None` inner wrapper, matching the `Offstage` path; without `maintain_animation`, the root also gets `TickerModeNode { enabled: visible }` so foundation motion gates mute animation. `maintain_size` keeps the layout slot and makes the subtree transparent through `UiOpacity(0.0)` and `EffectiveOpacity(0.0)`; unless `maintain_interactivity` is set, the root also receives Bevy's `Visibility::Hidden` and `Pickable::IGNORE` so pointer input skips the subtree. `maintain_semantics` keeps hidden-but-laid-out accessibility semantics, while without it AccessKit marks the subtree hidden. Without `maintain_focusability`, the root carries `FocusExcluded` so the foundation focus scope skips it and clears held focus.

Flag dependencies are enforced with debug assertions at spawn: animation requires state, size requires animation, semantics and interactivity require size, and focusability requires state. Release builds coerce upward instead, so a lone `maintain_size(true)` behaves like maintaining animation and state too. The wrapper's `Styled` root affects only the outer node, and focus exclusion integrates with the foundation focus scope rather than Bevy's native tab navigation. Use `Offstage` for a simpler state-preserving hide.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-visibility" title="Visibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-visibility)

## Try it

Click **Cycle visibility mode** to step through three presets: Visible, Hidden · maintain size (layout slot preserved), and Hidden · replaced (the Replacement text appears). The demo has no per-flag switches or state readout; the three modes are fixed presets.

## Minimal example

```rust
Visibility::new(visible)
    .maintain_state(true)
    .maintain_animation(true)
    .child(UiText::new("Kept alive while hidden"))
    .spawn_into(commands, Some(parent));
```
