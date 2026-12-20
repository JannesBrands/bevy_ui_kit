# Opacity

`Opacity` wraps a subtree and fades it as a unit, mirroring Flutter's `Opacity` compositing layer. Build it with `Opacity::new(opacity)`, which clamps the value into `0.0..=1.0`, and add children through `.child(...)`. The builder spawns `UiOpacity` plus `EffectiveOpacity` on its node, and a trailing `Styled::opacity` value multiplies with the constructor value before clamping. The `propagate_opacity_system` pass registered by `UiFoundationPlugin` resolves each descendant's effective opacity as the product of its own `UiOpacity` and every ancestor's value, then dims background, border, text, image tint, outline, and box-shadow colors from captured `Base*` components so repeated frames never compound the fade.

Because authored colors are captured and restored, you can animate `UiOpacity` back to `1.0` or remove the component and the subtree returns to its original colors. External repaints update the captured base instead of freezing. Nested opacity containers multiply—for example `0.5` inside `0.4` yields `0.2`. In the demo, adjusting the outer and inner opacity controls fades the nested subtree together, showing that the effect is hierarchical rather than applied only to the root background. Material-backed paints are not touched by this system: custom `UiMaterial` shaders must read `effective_opacity_of` once per frame and apply the factor to their own alpha uniforms. The opacity node stays focusable and pickable unless you hide it separately; use `Visibility` or `Offstage` when content should be removed from interaction and assistive technology. Very low opacity is a visual effect, not a substitute for disabled semantics.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-opacity" title="Opacity interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-opacity)

## Try it

Click Outer opacity to cycle 1.00, 0.75, 0.50, and 0.25, and Inner opacity to cycle 1.00, 0.60, and 0.35; the nested subtree fades as a unit and the status line shows outer × inner = effective opacity. Click Reset to restore both layers to 1.00 and confirm the authored colors return.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{IntoUiElement, Opacity, ParentElement, Styled, UiOpacity, UiText};

fn spawn_faded(commands: &mut Commands, parent: Entity) -> Entity {
    Opacity::new(0.5)
        .padding(16.0)
        .bg(Color::srgb(0.2, 0.25, 0.35))
        .child(UiText::new("Faded content"))
        .spawn_into(commands, Some(parent))
}

// Later frames can animate the stored local opacity directly:
fn set_opacity(opacity: &mut UiOpacity, value: f32) {
    opacity.0 = value.clamp(0.0, 1.0);
}
```
