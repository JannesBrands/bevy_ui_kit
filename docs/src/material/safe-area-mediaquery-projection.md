# Safe Area & MediaQuery Projection

The foundation crate's `MediaQueryData` resource is the single viewport truth. It carries logical size, device pixel ratio, view padding, view insets, system gesture insets, display features, text scaler, platform brightness, reduced motion, animation flags, and accessibility preferences; `MediaQueryDataComponent` hosts a pane-local copy on an entity. `sync_md3_media_query_projection_system` keeps that truth coherent with Material's mirrors without duplicating writers: whichever side changed since the last projection wins the geometry group, the foundation wins a same-frame geometry tie, the theme wins same-frame brightness and text-scale ties, and `Md3ViewportContext::safe_area` stays derived from the view-padding basis minus view insets. Contexts auto-derived on measured panes are marked `Md3AutoPaneViewportContext`, so inset consumers skip their zero-inset classification boxes and keep the real window padding.

`Md3SafeAreaPolicy` turns those insets into layout for individual surfaces. Flags select which edges to maintain (`maintain_top`, `maintain_bottom`, `maintain_start`, `maintain_end`), whether the bottom reads the full view-padding basis while a keyboard is open, whether start is the left edge, and whether maintained insets grow a fixed width or height instead of padding. Presets such as `top_primary`, `bottom_bar`, `start_edge`, and `start_offset` mirror Flutter's app-bar, navigation-bar, rail, and drawer wrappers, and hard per-edge overrides win when supplied. Attach a policy before the first sync frame because `capture_md3_safe_area_bases_system` records the base geometry; `sync_md3_safe_area_system` then re-derives the node from that base instead of accumulating padding. Effective insets resolve from the nearest hosted ancestor component before the viewport resource.

The demo renders an app bar (`top_primary()`), bottom bar (`bottom_bar()`), rail (`start_edge()`), all-edge padded sheet, and a pane-local `MediaQueryDataComponent` bar with `20 dp` top padding. Controls cycle top, bottom, and side insets, toggle a `240 dp` keyboard inset, the bottom bar's `maintainBottomViewPadding`, and the app bar's `extend_height`, with a padding readout. On desktop, hosts supply `view_insets`, `view_padding`, and display features; `disable_animations` and `reduce_motion` are not projected.

## Interactive demo

<iframe src="../../demo/material/?sample=material-safe-area-mediaquery-projection" title="Safe Area & MediaQuery Projection interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-safe-area-mediaquery-projection)

## Try it

Cycle the top, bottom, and side insets and toggle the keyboard inset to watch the policy previews and padding readout update. Toggle `maintainBottomViewPadding` on the bottom bar and `extend_height` on the app bar to compare padding-only and height-extending policies, and observe the pane-local `MediaQueryDataComponent` bar keeping its `20 dp` top padding.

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
