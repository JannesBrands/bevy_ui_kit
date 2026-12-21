# SafeArea

`SafeArea` adds platform obstructed-region insets as padding around its children, mirroring Flutter's `SafeArea`. Build it with `SafeArea::new()`, which enables every edge by default, and opt out per physical edge using `.top(bool)`, `.right(bool)`, `.bottom(bool)`, and `.left(bool)`. `.minimum(SafeAreaInsets)` floors the added safe-area term even when a platform inset is smaller or an edge is disabled, and `.maintain_bottom_view_padding(bool)` makes the bottom edge read full view padding instead of keyboard-shrunk padding. `Styled` padding is captured into `SafeAreaBase` as the author basis, so the synced result is additive: author padding plus the safe-area term rather than a replacement.

The current insets come from the `SafeAreaInsets` resource, the newer `ViewPaddingInsets` and `ViewInsets` resources, or the nearest `MediaQueryDataComponent`. `sync_safe_area_system` derives usable padding from the basis and transient insets, then lets a nearer media-query component shadow the resource pair for its subtree. Ancestor `SafeAreaNode` wrappers consume already-applied insets so nested safe areas do not subtract the same region twice. Each edge's added term is `max(enabled ? inset : 0, minimum)`, which means a disabled edge still receives its configured minimum. Percentage or `Auto` author padding collapses to pixel padding when a positive safe-area term is added, because a pixel term cannot be added to a percentage without a parent extent.

Changes to insets or minimum values are applied by the sync system each frame without respawning children. Later host edits to `Node.padding` are adopted as a new author basis: `sync_safe_area_system` detects each edge that drifted from the padding it last wrote, re-captures the drifted edges into `SafeAreaBase` while untouched edges keep their stored basis (so unchanged folded edges are never double-added), and then adds the safe-area term on top of that updated basis; a host can also write `SafeAreaBase` directly. `SafeArea` does not automatically swap left and right under RTL because its edges are physical; combine it with `Directionality` or `UiDirectionality` for direction-sensitive content. Use `DisplayFeatureSubScreen` for hinge or fold avoidance.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-safearea" title="SafeArea interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-safearea)

## Try it

Click **Toggle safe-area insets** to switch the `SafeArea` between expanded insets (minimum 18 px top, 26 px right, 18 px bottom, 14 px left with all edges enabled) and collapsed insets (4 px minimum on all edges with edges disabled) and watch the Safe content box resize. The demo has no inset sliders, per-edge toggles, or wrapper-off control.

## Minimal example

```rust
SafeArea::new()
    .top(true)
    .left(false)
    .minimum(SafeAreaInsets::new(24.0, 0.0, 16.0, 0.0))
    .padding(8.0)
    .child(UiText::new("Safe content"))
    .spawn_into(commands, Some(parent));
```
