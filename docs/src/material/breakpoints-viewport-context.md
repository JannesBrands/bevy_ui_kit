# Breakpoints & Viewport Context

`Breakpoint` and `HeightBreakpoint` classify a viewport by width and height. `Md3ViewportContext` holds the runtime values. Use them to pick panes and layout for the current window size.

## Usage

`Md3ViewportContext` is the runtime resource built from those classes. It stores `width_dp`, `height_dp`, `device_pixel_ratio`, and `safe_area`. It also stores `view_insets`, `view_padding`, `system_gesture_insets`, and `display_features`.

Helpers keep the value coherent. Use `padding()`, `safe_width_dp()`, `from_window`, and `update_from_size`. Use the `with_*` builders to set fields.

`Md3ViewportContextComponent` hosts a context on an entity. Then `nearest_viewport_context` can shadow the resource for a pane subtree. The viewport sync keeps the resource in step with the primary window.

## Options

| Width class | Logical width |
| --- | --- |
| `Compact` | Below `600 dp` |
| `Medium` | `600` to `840 dp` |
| `Expanded` | `840` to `1200 dp` |
| `Large` | `1200` to `1600 dp` |
| `ExtraLarge` | `1600 dp` and up |

`HeightBreakpoint` separates `Compact` below `480 dp`, `Medium` from `480` to `900 dp`, and `Expanded` at `900 dp` and above.

| Method | Effect |
| --- | --- |
| `width_breakpoint()` | Classifies the raw width |
| `height_breakpoint()` | Classifies the raw height |
| `effective_width_breakpoint()` | Classifies the effective width |
| `usable_width_dp()` | Gives the effective usable width |
| `Breakpoint::recommended_panes()` | Gives one, two, or three panes |
| `min_width_dp()` | Exposes the width threshold |
| `min_height_dp()` | Exposes the height threshold |

`Breakpoint::recommended_panes()` returns one pane for compact. It returns two for medium and expanded. It returns three for large and extra-large.

## Behaviour

`width_breakpoint()` and `height_breakpoint()` classify raw dimensions. `effective_width_breakpoint()` and `usable_width_dp()` classify the origin sub-screen. They account for split-screen display features. They also account for horizontal safe-area insets.

`ViewportOrientation` reports landscape when width strictly exceeds height. It treats square viewports as portrait.

The demo resizes the simulated viewport with width presets at `480`, `720`, `1000`, `1300`, and `1700 dp`. Height presets use `420`, `600`, and `900 dp`. `Width ±40 dp` buttons nudge the width. You can toggle `24 dp` side safe-area insets or a midpoint vertical hinge.

The demo reads the raw and effective width class, height class, orientation, usable width, and recommended pane count. It renders raw versus effective usable-width bars. It lists the five width threshold cards.

## Limitations

Breakpoint thresholds are fixed. They classify only. Hosts consume them through adaptive scaffolds or their own layout systems.

## Interactive demo

<iframe src="../../demo/material/?sample=material-breakpoints-viewport-context" title="Breakpoints & Viewport Context interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-breakpoints-viewport-context)

## Try it

1. Use the width preset buttons or `Width -40 dp` / `Width +40 dp` to cross the `600`, `840`, `1200`, and `1600 dp` thresholds. Watch the class change.
2. Toggle the `24 dp` side insets or vertical hinge. Compare the raw width class with the effective class.
3. Choose the `420 dp` height preset to see the compact height class.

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
