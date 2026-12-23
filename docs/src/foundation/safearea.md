# SafeArea

`SafeArea` adds platform obstructed-region insets as padding around its children, mirroring Flutter's `SafeArea`. Use it to keep content clear of system UI.

## Usage

Build it with `SafeArea::new()`, which enables every edge by default. Opt out per physical edge using `.top(bool)`, `.right(bool)`, `.bottom(bool)`, and `.left(bool)`.

`Styled` padding is captured into `SafeAreaBase` as the author basis. The synced result is additive: author padding plus the safe-area term, rather than a replacement.

## Options

| Method | Effect |
| --- | --- |
| `.top(bool)` / `.right(bool)` / `.bottom(bool)` / `.left(bool)` | Enable or disable one physical edge |
| `.minimum(SafeAreaInsets)` | Floor the added safe-area term on every edge |
| `.maintain_bottom_view_padding(bool)` | Read full view padding on the bottom edge |

`.minimum(SafeAreaInsets)` floors the added term even when a platform inset is smaller. It applies even when an edge is disabled.

`.maintain_bottom_view_padding(bool)` makes the bottom edge read full view padding instead of keyboard-shrunk padding.

## Behaviour

### Insets source

The current insets come from the `SafeAreaInsets` resource. They can also come from the newer `ViewPaddingInsets` and `ViewInsets` resources, or from the nearest `MediaQueryDataComponent`.

`sync_safe_area_system` derives usable padding from the basis and transient insets. A nearer media-query component shadows the resource pair for its subtree.

Ancestor `SafeAreaNode` wrappers consume already-applied insets. Nested safe areas therefore do not subtract the same region twice.

### Additive padding

Each edge's added term is `max(enabled ? inset : 0, minimum)`. A disabled edge still receives its configured minimum.

Percentage or `Auto` author padding stays as it is on the owner node. A positive safe-area term is carried by a synthetic `PaddingDeltaLayer` child, so both values apply.

### Updates

Changes to insets or minimum values are applied by the sync system each frame. Children are not respawned.

Later host edits to `Node.padding` are adopted as a new author basis. `sync_safe_area_system` detects each edge that drifted from the padding it last wrote. It re-captures the drifted edges into `SafeAreaBase`.

Untouched edges keep their stored basis, so unchanged folded edges are never double-added. The safe-area term is then added on top of that updated basis. A host can also write `SafeAreaBase` directly.

`SafeArea` does not automatically swap left and right under RTL, because its edges are physical. Combine it with `Directionality` or `UiDirectionality` for direction-sensitive content. Use `DisplayFeatureSubScreen` for hinge or fold avoidance.

In the demo, **Toggle safe-area insets** switches between expanded and collapsed insets. Expanded means minimum `18 px` top, `26 px` right, `18 px` bottom, and `14 px` left, with all edges enabled. Collapsed means `4 px` minimum on all edges, with edges disabled. Watch the Safe content box resize.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-safearea" title="SafeArea interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-safearea)

## Try it

- Click **Toggle safe-area insets** to switch between expanded and collapsed insets. Watch the Safe content box resize.
- The demo has no inset sliders, per-edge toggles, or wrapper-off control.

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
