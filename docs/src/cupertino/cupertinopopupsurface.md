# CupertinoPopupSurface

`CupertinoPopupSurface` is the rounded translucent surface used behind popups, menus, and other overlays. `CupertinoPopupSurface::new()` paints the calibrated dialog surface fill with a 13 dp corner radius and stamps a default 30 dp popup backdrop spec; `unpainted()` clips without the fill, `surface_painted(bool)` toggles the fill, `radius(dp)` changes the corner radius, and `blur_sigma(dp)` overrides the blur sigma (zero removes the blur half while keeping saturation). `spawn` returns the surface root carrying `CupertinoPopupSurfaceRoot`, a `UiBackdropFilter` built by `cupertino_popup_backdrop_filter(theme.brightness, sigma)`, and an elevated `CupertinoInterfaceLevelScope`.

The widget deliberately has no placement API: compose it inside an absolutely positioned wrapper, a flex slot, or an `OverlayPortal` subtree. The surface clips its children to the rounded rectangle with `Overflow::clip()` and carries `CupertinoBgColor` for the fill, so the same subtree works inside a host backdrop pass. Because `bevy_ui` 0.20 cannot paint backdrop filters, stock rendering shows the translucent fill; the stamped filter spec is consumed by a host backdrop pass if one exists. The fill and bindings still follow brightness, contrast, and interface level at runtime.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopopupsurface" title="CupertinoPopupSurface interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopopupsurface)

## Try it

Use the Painted fill / Unpainted clip segmented control, the Blur sigma 0–60 dp slider, the Corner radius 0–30 dp slider, and the Dark appearance switch to update the live surface over the striped stage and its status readout (blur, radius, fill state, and light or dark saturation matrix). Compare the three builder variants below — Default · 13 dp, Unpainted clip, and Blur 0 · radius 24 — noting that stock rendering paints the translucent fill because no backdrop pass runs.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::CupertinoPopupSurface;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_popup(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoPopupSurface::new()
        .blur_sigma(30.0)
        .radius(13.0)
        .surface_painted(true)
        .spawn(commands, parent, theme);
}
```
