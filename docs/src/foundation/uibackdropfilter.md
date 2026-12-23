# UiBackdropFilter

`UiBackdropFilter` records a Flutter-style backdrop filter for a surface. Use it on translucent bars, popups, dialogs, and action sheets.

It does not paint anything on its own. A host render pass must read it and do the work.

## Usage

Build one with `UiBackdropFilter::new(sigma_dp, color_matrix, enabled)`.

Or use `UiBackdropFilter::blur_only(sigma_dp)`. It uses `IDENTITY_COLOR_MATRIX`.

Stamp the component at spawn on the surface.

Keep the translucent fill as the stock fallback.

Hosts with a custom render-graph node can read `UiBackdropFilter`.

That node captures the frame behind the UI.

It composites the filtered backdrop clipped to the node rect and `BorderRadius`.

## Options

| Method | Effect |
| --- | --- |
| `UiBackdropFilter::new(sigma_dp, color_matrix, enabled)` | Sets blur, matrix, and `enabled`. |
| `UiBackdropFilter::blur_only(sigma_dp)` | Sets blur with `IDENTITY_COLOR_MATRIX`. |
| `paints()` | Reports whether a real pass would do work. |

`sigma_dp` is the Gaussian blur sigma.

`color_matrix` is a `4x5` row-major color matrix.

Negative or non-finite sigmas are sanitized to `0.0`.

## Behaviour

`bevy_ui` `0.20` has no scene-texture or backdrop pass that a `UiMaterial` can sample.

So stock rendering ignores the spec.

In the demo, the Blur, Enabled, and Color matrix controls inspect the pending values.

You see the fallback surface. Nothing is CPU-blurred or faked.

The painted region is the host node bounds.

The color matrix composes with the blur as documented by the host implementation.

`paints()` requires `enabled` plus either a positive sigma or a non-identity matrix.

## Accessibility

The filter is purely visual.

Keep sufficient contrast on the surface fill and text.

Stock rendering ignores the spec, so contrast must work without the filter.

## Limitations

Only a host pass can apply the filter.

When a host does implement the pass, honor `enabled` and `paints()`.

Disabled or identity configurations must leave the backdrop untouched.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uibackdropfilter" title="UiBackdropFilter interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uibackdropfilter)

## Try it

- Click `Blur` to cycle sigma `0.0`, `6.0`, `12.0`, and `24.0` dp.
- Click `Enabled` to toggle the flag.
- Click `Color matrix` to switch between identity and grayscale.

Watch the status line report sigma, `enabled`, matrix, and `paints()`.

The surface remains a translucent fill because stock `bevy_ui` does not execute the backdrop pass.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::UiBackdropFilter;

fn spawn_filtered_surface(commands: &mut Commands, parent: Entity) {
    commands.spawn((
        Node {
            width: Val::Px(240.0),
            height: Val::Px(120.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.12, 0.13, 0.16, 0.82)),
        UiBackdropFilter::blur_only(12.0),
        ChildOf(parent),
    ));
}
```
