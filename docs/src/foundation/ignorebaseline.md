# IgnoreBaseline

`IgnoreBaseline` excludes a child from baseline alignment inside a baseline-aligned `Row` or `Flex`. Use it for toolbar items, icons, or badges that should not contribute a text baseline in a mixed row.

## Usage

Build it with `IgnoreBaseline::new()` and add a child with `.child(...)`. The widget is a transparent single-child proxy. It shrink-wraps its child, forwards layout unchanged, and inserts `IgnoreBaselineNode` plus `PassThroughNode` on its root.

## Behaviour

Inside a row configured with `CrossAxisAlignment::Baseline`, the flex baseline pass skips this subtree when choosing the shared baseline. It pins the ignored item to `align_self: FlexStart`, so the item sits at the cross-axis start instead of being shifted to match nearby text.

It does not change how the child aligns inside the wrapper. Only the parent's baseline computation is affected.

The baseline pass (`sync_baseline_system` and the flex runtime pass) runs in `PostLayout`. Toggling the wrapper or changing row settings therefore takes effect on the following layout pass.

`TextBaseline::Ideographic` asserts in debug builds when used with baseline alignment. Bevy aligns on the alphabetic baseline only. In release builds, ideographic falls back to alphabetic.

There are no visual or semantic styles of its own to theme, and the proxy adds no accessibility node.

## Limitations

The marker is inert outside a baseline-aligned flex container, so it is safe to leave in place. If you instead need to force one child onto a specific baseline position independent of its siblings, use `Baseline` with an explicit distance.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-ignorebaseline" title="IgnoreBaseline interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-ignorebaseline)

## Try it

Click **Toggle IgnoreBaseline** to add and remove the `IgnoreBaselineNode` marker on the large Ignored 30 label placed between the Base 14 and Base 20 labels in a baseline-aligned row. Watch it pin to the row start or rejoin baseline alignment. The row alignment and text stay fixed, and there is no guide toggle.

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
