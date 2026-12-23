# Backdrop Filters

Backdrop filters describe how a surface blurs and saturates what is behind it. Use them on navigation bars, tab bars, and popup surfaces that sit over other content.

## Usage

Call `cupertino_bar_backdrop_filter(blur_enabled, background_alpha)` for a navigation bar or tab bar. Call `cupertino_popup_backdrop_filter(brightness, blur_sigma_dp)` for a popup. `CupertinoPopupSurface::new()` stamps the popup filter at spawn. Navigation and tab bars stamp the bar filter at spawn and pass their translucent background alpha to the bar helper.

## Options

- Bar filter: sigma `CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP` is 10 dp. The colour matrix is the identity matrix. The filter is enabled only when `blur_enabled` is true and the resolved background alpha is below `1.0`.
- Popup filter: default sigma `CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP` is 30 dp. Vibrance is enabled. The matrix is `CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT` in light appearance or `CUPERTINO_POPUP_SATURATION_MATRIX_DARK` in dark appearance. Sigma zero still keeps the saturation half of the filter.

## Behaviour

Cupertino stamps the exact Flutter filter specifications as `UiBackdropFilter` components on surfaces. It does not paint a fake blur. Until a host backdrop pass consumes the specifications, stock Bevy renders only the calibrated translucent fill. That fill is the documented fallback, not a blur substitute.

A host backdrop pass should read the stamped `UiBackdropFilter`, honour its `enabled` flag, and compose the colour matrix inside the blur, as Flutter does.

## Limitations

`bevy_ui` 0.20 has no backdrop-filter pass. Stock Bevy therefore cannot apply the stamped specifications.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-backdrop-filters" title="Backdrop Filters interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-backdrop-filters)

## Try it

- Choose **Navigation bar** or **Popup surface** in the segmented preset control.
- Toggle the **Bar blur opt-in** switch.
- Drag **Bar background alpha**, from 0.4 to 1.0.
- Press **Toggle Appearance** to flip between light and dark.
- Watch the spec readout for sigma, enabled state, `paints()`, and `matrix[0]`.
- Observe the translucent fallback fill on the striped preview. The filters are stamped as `UiBackdropFilter` components because `bevy_ui` 0.20 paints no backdrop pass.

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
