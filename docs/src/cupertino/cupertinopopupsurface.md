# CupertinoPopupSurface

`CupertinoPopupSurface` is the rounded translucent surface used behind popups, menus, and other overlays.

Use it as the surface for a popup. Compose it inside your own positioned wrapper.

## Usage

`CupertinoPopupSurface::new()` paints the calibrated dialog surface fill.

- Corner radius is `13 dp`.
- It stamps a default `30 dp` popup backdrop spec.

Call `.spawn(commands, parent, theme)`. It returns the surface root.

The root carries:

- `CupertinoPopupSurfaceRoot`
- a `UiBackdropFilter` built by `cupertino_popup_backdrop_filter(theme.brightness, sigma)`
- an elevated `CupertinoInterfaceLevelScope`

`unpainted()` clips without the fill.

## Options

| Method | Effect |
| --- | --- |
| `.surface_painted(bool)` | Toggle the fill. |
| `.radius(dp)` | Change the corner radius. |
| `.blur_sigma(dp)` | Override the blur sigma. Zero removes the blur half. It keeps saturation. |

## Behaviour

### Placement

- There is deliberately no placement API.
- Compose it inside an absolutely positioned wrapper.
- Or compose it in a flex slot.
- Or compose it in an `OverlayPortal` subtree.

### Clipping and fill

- The surface clips its children to the rounded rectangle with `Overflow::clip()`.
- It carries `CupertinoBgColor` for the fill.
- The same subtree works inside a host backdrop pass.
- The fill and bindings follow brightness, contrast, and interface level at runtime.

## Limitations

- `bevy_ui` `0.20` cannot paint backdrop filters.
- Stock rendering shows the translucent fill only.
- A host backdrop pass consumes the stamped filter spec, if one exists.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopopupsurface" title="CupertinoPopupSurface interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopopupsurface)

## Try it

- Use the `Painted fill / Unpainted clip` segmented control.
- Use the `Blur sigma 0–60 dp` slider and the `Corner radius 0–30 dp` slider.
- Use the `Dark appearance` switch.
- These update the live surface over the striped stage. The status readout shows blur, radius, fill state, and the light or dark saturation matrix.
- Compare the three builder variants below: `Default · 13 dp`, `Unpainted clip`, and `Blur 0 · radius 24`.
- Note that stock rendering paints the translucent fill. No backdrop pass runs.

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
