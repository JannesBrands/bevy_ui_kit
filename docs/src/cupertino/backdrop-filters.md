# Backdrop Filters

`bevy_ui` 0.20 has no backdrop-filter pass, so Cupertino exposes the exact Flutter filter specifications as `UiBackdropFilter` components stamped on surfaces instead of painting a fake blur. `cupertino_bar_backdrop_filter(blur_enabled, background_alpha)` builds the navigation- and tab-bar spec: sigma `CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP` (10 dp), identity colour matrix, and enabled only when `blur_enabled` is true and the resolved background alpha is below `1.0`. `cupertino_popup_backdrop_filter(brightness, blur_sigma_dp)` builds the popup spec: default sigma `CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP` (30 dp), vibrance enabled, and the light or dark saturation matrix (`CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT` or `CUPERTINO_POPUP_SATURATION_MATRIX_DARK`). A zero sigma still keeps the saturation half.

`CupertinoPopupSurface::new()` and navigation/tab bars stamp these specs at spawn: the popup surface defaults to the 30 dp popup filter, while bars pass their translucent background alpha to the bar helper. Until a host backdrop pass consumes them, the calibrated translucent fill is what stock Bevy renders; that fill is the documented fallback, not a blur substitute. Hosts implementing a backdrop pass should read the stamped `UiBackdropFilter`, honour its `enabled` flag, and compose the colour matrix inside the blur as Flutter does.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-backdrop-filters" title="Backdrop Filters interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-backdrop-filters)

## Try it

Choose **Navigation bar** or **Popup surface** in the segmented preset control; toggle the **Bar blur opt-in** switch, drag **Bar background alpha** (0.4–1.0), and press **Toggle Appearance** to flip light/dark. Watch the spec readout report sigma, enabled state, `paints()`, and matrix[0], and observe the translucent fallback fill on the striped preview; the filters are stamped as `UiBackdropFilter` components because `bevy_ui` 0.20 paints no backdrop pass.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::foundations::backdrop::{
    CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP, cupertino_popup_backdrop_filter,
};
use bevy_ui_cupertino::foundations::colors::CupertinoBrightness;

fn spawn_filter_spec(commands: &mut Commands) {
    let filter = cupertino_popup_backdrop_filter(
        Some(CupertinoBrightness::Dark),
        CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
    );
    commands.spawn((
        filter,
        Node {
            width: Val::Px(220.0),
            height: Val::Px(56.0),
            ..default()
        },
    ));
}
```
