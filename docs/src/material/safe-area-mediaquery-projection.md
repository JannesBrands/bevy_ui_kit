# Safe Area & MediaQuery Projection

`MediaQueryData` is the single viewport truth for size and insets. Use `Md3SafeAreaPolicy` to turn those insets into layout for one surface.

## Usage

Attach a policy before the first sync frame. The system `capture_md3_safe_area_bases_system` records the base geometry then. After that, `sync_md3_safe_area_system` re-derives the node from that base.

It does not accumulate padding. Effective insets resolve from the nearest hosted ancestor component first. The viewport resource is the fallback.

Use `MediaQueryDataComponent` to host a pane-local copy on an entity. The system `sync_md3_media_query_projection_system` keeps that copy coherent with the Material mirrors.

## Options

### MediaQueryData

`MediaQueryData` carries:

- Logical size and device pixel ratio.
- View padding and view insets.
- System gesture insets and display features.
- Text scaler and platform brightness.
- Reduced motion and animation flags.
- Accessibility preferences.

### Md3SafeAreaPolicy flags

Flags select which edges to maintain:

- `maintain_top`
- `maintain_bottom`
- `maintain_start`
- `maintain_end`

Other flags control whether the bottom reads the full view-padding basis while a keyboard is open. They control whether start is the left edge. They control whether insets grow a fixed width or height instead of padding.

Presets mirror Flutter wrappers:

- `top_primary` mirrors the app-bar wrapper.
- `bottom_bar` mirrors the navigation-bar wrapper.
- `start_edge` mirrors the rail wrapper.
- `start_offset` mirrors the drawer wrapper.

## Behaviour

- Projection does not duplicate writers.
- Whichever side changed since the last projection wins the geometry group.
- The foundation wins a same-frame geometry tie.
- The theme wins same-frame brightness and text-scale ties.
- `Md3ViewportContext::safe_area` stays derived from the view-padding basis minus view insets.
- Contexts auto-derived on measured panes are marked `Md3AutoPaneViewportContext`.
- Inset consumers skip their zero-inset classification boxes.
- They keep the real window padding instead.
- Hard per-edge overrides win when supplied.

## Limitations

On desktop, hosts supply `view_insets`, `view_padding`, and display features. The flags `disable_animations` and `reduce_motion` are not projected.

## Interactive demo

<iframe src="../../demo/material/?sample=material-safe-area-mediaquery-projection" title="Safe Area & MediaQuery Projection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-safe-area-mediaquery-projection)

## Try it

- See the app bar (`top_primary()`), bottom bar (`bottom_bar()`), and rail (`start_edge()`).
- See the all-edge padded sheet and the pane-local `MediaQueryDataComponent` bar.
- Cycle the top, bottom, and side insets.
- Toggle the `240 dp` keyboard inset. Watch the previews and padding readout update.
- Toggle `maintainBottomViewPadding` on the bottom bar.
- Toggle `extend_height` on the app bar. Compare padding-only and height-extending policies.
- Observe the pane-local bar keeping its `20 dp` top padding.

## Minimal example

```rust
use bevy_ui_material::foundations::breakpoints::SafeAreaInsets;
use bevy_ui_material::{
    Md3SafeAreaPolicy, Md3ViewportContext, Md3ViewportContextComponent,
};

let context = Md3ViewportContext::new(420.0, 900.0)
    .with_view_padding(SafeAreaInsets::new(44.0, 0.0, 34.0, 0.0))
    .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
assert_eq!(context.padding().top, 44.0);
assert_eq!(context.padding().bottom, 0.0);

let _component = Md3ViewportContextComponent::new(context);
let _policy = Md3SafeAreaPolicy::top_primary();
```
