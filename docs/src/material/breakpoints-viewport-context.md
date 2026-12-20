# Breakpoints & Viewport Context

`Breakpoint` classifies logical width into five Material window size classes: `Compact` below `600 dp`, `Medium` from `600` to `840 dp`, `Expanded` from `840` to `1200 dp`, `Large` from `1200` to `1600 dp`, and `ExtraLarge` from `1600 dp` upward. `HeightBreakpoint` similarly separates `Compact` below `480 dp`, `Medium` from `480` to `900 dp`, and `Expanded` at `900 dp` and above, while `ViewportOrientation` reports landscape when width strictly exceeds height and treats square viewports as portrait. `Breakpoint::recommended_panes()` returns one pane for compact, two for medium and expanded, and three for large and extra-large; `min_width_dp()` and `min_height_dp()` expose the thresholds.

`Md3ViewportContext` is the runtime resource built from those classes. It stores `width_dp`, `height_dp`, `device_pixel_ratio`, `safe_area`, `view_insets`, `view_padding`, `system_gesture_insets`, and `display_features`. `width_breakpoint()` and `height_breakpoint()` classify raw dimensions, while `effective_width_breakpoint()` and `usable_width_dp()` classify the origin sub-screen after accounting for split-screen display features and horizontal safe-area insets. Helpers such as `padding()`, `safe_width_dp()`, `from_window`, `update_from_size`, and the `with_*` builders keep the value coherent. `Md3ViewportContextComponent` hosts a context on an entity so `nearest_viewport_context` can shadow the resource for a pane subtree; the viewport sync keeps the resource in step with the primary window.

The demo lets you resize the simulated viewport with width presets (`480`, `720`, `1000`, `1300`, and `1700 dp`), height presets (`420`, `600`, and `900 dp`), and `Width ±40 dp` buttons, toggle `24 dp` side safe-area insets or a midpoint vertical hinge, and read the raw and effective width class, height class, orientation, usable width, and recommended pane count. It also renders raw versus effective usable-width bars and lists the five width threshold cards. Breakpoint thresholds are fixed and classify only; hosts consume them through adaptive scaffolds or their own layout systems.

## Interactive demo

<iframe src="../../demo/material/?sample=material-breakpoints-viewport-context" title="Breakpoints & Viewport Context interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-breakpoints-viewport-context)

## Try it

Use the width preset buttons or `Width -40 dp` / `Width +40 dp` to cross the `600`, `840`, `1200`, and `1600 dp` thresholds and watch the class change. Toggle the `24 dp` side insets or vertical hinge to compare the raw width class with the effective class, and choose the `420 dp` height preset to see the compact height class.

## Minimal example

```rust
use bevy_ui_material::foundations::breakpoints::{
    Breakpoint, HeightBreakpoint, Md3ViewportContext, SafeAreaInsets,
};
use bevy_ui_material::ViewportOrientation;

let context = Md3ViewportContext::new(850.0, 420.0)
    .with_safe_area(SafeAreaInsets::new(0.0, 24.0, 0.0, 24.0));
assert_eq!(context.width_breakpoint(), Breakpoint::Expanded);
assert_eq!(context.effective_width_breakpoint(), Breakpoint::Medium);
assert_eq!(context.height_breakpoint(), HeightBreakpoint::Compact);
assert_eq!(context.orientation(), ViewportOrientation::Landscape);
```
