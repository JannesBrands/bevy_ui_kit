# IgnoreBaseline

`IgnoreBaseline` excludes a child from baseline alignment inside a baseline-aligned `Row` or `Flex`. Build it with `IgnoreBaseline::new()` and add a child with `.child(...)`. The widget is a transparent single-child proxy that shrink-wraps its child and forwards layout unchanged; it inserts `IgnoreBaselineNode` plus `PassThroughNode` on its root. Inside a row configured with `CrossAxisAlignment::Baseline`, the flex baseline pass skips this subtree when choosing the shared baseline and pins the ignored item to `align_self: FlexStart`, so it sits at the cross-axis start instead of being shifted to match nearby text.

The marker is inert outside a baseline-aligned flex container. That makes it safe to leave on toolbar items, icons, or badges that should not contribute a text baseline when placed in a mixed row. It also does not change how the child itself aligns inside the wrapper; only the parent's baseline computation is affected. If you instead need to force one child onto a specific baseline position independent of its siblings, use `Baseline` with an explicit distance.

The baseline pass (`sync_baseline_system` and the flex runtime pass) runs in `PostLayout`, so toggling the wrapper or changing row settings takes effect on the following layout pass. Row implementation note: `TextBaseline::Ideographic` maps to the same alphabetic extraction in Bevy, so both baseline kinds share the same behavior. There are no visual or semantic styles of its own to theme, and the proxy adds no accessibility node.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-ignorebaseline" title="IgnoreBaseline interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-ignorebaseline)

## Try it

Click **Toggle IgnoreBaseline** to add and remove the `IgnoreBaselineNode` marker on the large Ignored 30 label placed between the Base 14 and Base 20 labels in a baseline-aligned row; watch it pin to the row start or rejoin baseline alignment. The row alignment and text stay fixed, and there is no guide toggle.

## Minimal example

```rust
Row::new()
    .cross_axis_alignment(CrossAxisAlignment::Baseline)
    .text_baseline(TextBaseline::Alphabetic)
    .child(
        IgnoreBaseline::new()
            .child(Container::new().size_px(24.0, 24.0).rounded(12.0)),
    )
    .child(UiText::new("Label").size(16.0))
    .spawn_into(commands, Some(parent));
```
