# Opacity

`Opacity` wraps a subtree and fades it as one unit. It mirrors Flutter's `Opacity` compositing layer. Use it for a visual fade that should affect the whole subtree together.

## Usage

Build it with `Opacity::new(opacity)`. Add children through `.child(...)`.

The builder spawns `UiOpacity` plus `EffectiveOpacity` on its node.

## Options

| Method | Effect |
| --- | --- |
| `Opacity::new(opacity)` | Sets the opacity. It clamps into `0.0..=1.0`. |
| `.child(...)` | Adds content to the faded subtree. |
| `Styled::opacity` | A trailing value multiplies with the constructor value, before clamping. |
| `UiOpacity` | Set it back to `1.0`, or remove it, to restore the original colors. |

## Behaviour

- The `propagate_opacity_system` pass, registered by `UiFoundationPlugin`, resolves each descendant's effective opacity.
- The effective value is the product of its own `UiOpacity` and every ancestor's value.
- It dims background, border, text, image tint, outline, and box-shadow colors.
- Colors are dimmed from captured `Base*` components. Repeated frames therefore never compound the fade.
- Because authored colors are captured and restored, the subtree returns to its original colors when you animate back to `1.0` or remove the component.
- External repaints update the captured base instead of freezing it.
- Nested containers multiply. For example, `0.5` inside `0.4` yields `0.2`.

## Accessibility

The opacity node stays focusable and pickable unless you hide it separately. Use `Visibility` or `Offstage` when content should leave interaction and assistive technology.

Very low opacity is only a visual effect. It is not a substitute for disabled semantics.

## Limitations

- Material-backed paints are not touched. Custom `UiMaterial` shaders must read `effective_opacity_of` once per frame. They must apply the factor to their own alpha uniforms.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-opacity" title="Opacity interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-opacity)

## Try it

- Click Outer opacity to cycle `1.00`, `0.75`, `0.50`, and `0.25`.
- Click Inner opacity to cycle `1.00`, `0.60`, and `0.35`.
- The nested subtree fades as a unit. The status line shows outer × inner = effective opacity.
- Click Reset to restore both layers to `1.00`. Confirm the authored colors return.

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
