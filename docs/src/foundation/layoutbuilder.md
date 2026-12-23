# LayoutBuilder

`LayoutBuilder` builds its children from the incoming constraints, mirroring Flutter's adaptive builder. Use it when the subtree must change shape with the available size.

## Usage

`LayoutBuilder::new(builder)` takes a legacy closure receiving `(constraints, root, commands)`. It despawns the previous generation on every accepted rebuild.

Prefer `LayoutBuilder::reusing(context, commands)` for stateful subtrees. `LayoutBuilderContext` exposes `constraints`, `root`, `previous_children`, and `direction`. Previous children stay alive unless the closure keeps, edits, or despawns them, preserving focus, scroll offset, and text state.

## Options

Tune when the builder re-runs with `.rebuild_filter(RebuildFilter)`. The values are `EveryChange` (the default, bit-exact constraints), `OrientationOnly`, `Quantized(step)`, and `Custom(predicate)`.

## Behaviour

Bevy and Taffy expose no synchronous layout hook. The builder therefore runs in `PostLayout` via `update_layout_builders_system`.

Constraints are reconstructed from the ancestor interval and tightened by the builder root's own `Node` style. A definite pixel or percentage extent, or equal resolved min/max bounds, is tight. An auto or flex-grow root stays loose. Padding and border deflate the content box.

An empty build fills `constraints.biggest` on bounded axes. That fill itself is withdrawn when children appear.

Changing the callback instance or calling `LayoutBuilderNode::force_rebuild()` re-runs the closure even at unchanged constraints, bypassing the filter.

Ambient direction is resolved per pass from the nearest `UiDirectionality` ancestor, falling back to the spawn-captured direction. A direction change triggers a rebuild and is pushed around the closure.

The default auto root sizes to its children like Flutter. Styling via `Styled` affects the root and its derived constraints. The builder adds no semantics of its own.

## Limitations

Rebuilt children lay out one layout pass after a resize. Reconstructed minima are real where the ancestor chain determines them, but zero where it breaks.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-layoutbuilder" title="LayoutBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-layoutbuilder)

## Try it

Click **Toggle builder width** to switch the builder between 300 px and 170 px. The rebuilt label reports the measured max width, and the background changes color when the constraint falls below the 220 px compact threshold. The demo has no width slider, rebuild filter, stateful field, or force-rebuild control.

## Minimal example

```rust
LayoutBuilder::new(|constraints, root, commands| {
    let label = if constraints.max_width < 320.0 {
        "Compact"
    } else {
        "Wide"
    };
    UiText::new(label).spawn_into(commands, Some(root));
})
.rebuild_filter(RebuildFilter::Quantized(16.0))
.spawn_into(commands, Some(parent));
```
