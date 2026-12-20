# UiBackdropFilter

`UiBackdropFilter` is the foundation's specification component for Flutter-style backdrop filters. It does not paint anything on its own: `bevy_ui` 0.20 has no scene-texture or backdrop pass that a `UiMaterial` can sample, so the component records exactly what a host render pass should do—a Gaussian blur sigma (`sigma_dp`), a 4x5 row-major color matrix (`color_matrix`), and an `enabled` flag. Build one with `UiBackdropFilter::new(sigma_dp, color_matrix, enabled)` or `UiBackdropFilter::blur_only(sigma_dp)`, which uses `IDENTITY_COLOR_MATRIX`. Negative or non-finite sigmas are sanitized to `0.0`. The `paints()` helper reports whether a real pass would do any work, requiring `enabled` plus either a positive sigma or a non-identity matrix.

Design-system surfaces such as translucent bars, popups, dialogs, and action sheets stamp this component at spawn and keep their translucent fill as the stock fallback. In the demo, use the Blur, Enabled, and Color matrix controls to inspect the pending specification values and see the fallback surface; nothing is CPU-blurred or faked. Hosts with a custom render-graph node that captures the frame behind the UI can read `UiBackdropFilter` and composite the filtered backdrop clipped to the node's rect and `BorderRadius`. The painted region is the host node's own bounds, and the color matrix composes with the blur as documented by the host implementation. Accessibility-wise, the filter is purely visual; keep sufficient contrast on the surface fill and text because stock rendering ignores the spec. When a host does implement the pass, honor `enabled` and `paints()` so disabled or identity configurations leave the backdrop untouched.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uibackdropfilter" title="UiBackdropFilter interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uibackdropfilter)

## Try it

Click Blur to cycle sigma 0.0, 6.0, 12.0, and 24.0 dp, Enabled to toggle the flag, and Color matrix to switch between identity and grayscale; watch the status line report sigma, enabled, matrix, and `paints()`. The surface itself remains a translucent fill because stock `bevy_ui` does not execute the backdrop pass.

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
