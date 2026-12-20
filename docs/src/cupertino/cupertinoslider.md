# CupertinoSlider

`CupertinoSlider` is the iOS slider with a 28 dp white thumb on a 2 dp track, 8 dp horizontal padding, and a filled active track that follows the theme primary color unless overridden. Construct it with `CupertinoSlider::new(value)` for a continuous `0.0..=1.0` slider, then configure `.range(min, max)`, `.divisions(n)`, `.disabled()`, `.width(dp)`, `.active_color`, `.thumb_color`, and `.label`. Without an explicit width the control fills its parent. Drag the thumb or click along the track to change the value; with `divisions`, dragging still accumulates the unquantized pointer motion while the reported value snaps to discrete steps, and programmatic moves animate over 500 ms with `fastOutSlowIn`. During a drag, `CupertinoSliderChangeStarted` and `CupertinoSliderChangeEnded` bracket the interaction, and `CupertinoSliderChanged { entity, value }` reports each new value.

Keyboard focus lands on the inner track entity and supports `ArrowLeft`/`ArrowRight` in logical value order (mirrored under RTL), `Home`/`End`, `ArrowUp`/`ArrowDown`, and `PageUp`/`PageDown` for ten-step jumps. A continuous slider adjusts by a tenth of its range per arrow press, and the control exposes a slider role with a percent value label plus the optional accessible `label`. Disabled sliders reject input. One layout limitation applies when Bevy owns pointer interaction: the 8 dp padding strips on the outer root are inert to presses, so drags must begin on the inner track area.

The demo pairs a continuous `0.0 - 1.0` slider, initialized to 0.4 with a `40%` readout, with a discrete `0.0 - 5.0` slider using `divisions(5)` and a `3 / 5` readout. Below them sit a `-10` to `40` temperature slider with `divisions(10)`, orange active and thumb colors, and a `20 C` readout, plus a disabled slider at 0.35. The status pill reports values and brackets continuous drags with start and end events.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoslider" title="CupertinoSlider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoslider)

## Try it

Drag the continuous or discrete slider, or click along its track, and watch the percentage or step readout update. Drag the temperature slider to see its orange styling and integer `C` readout, then confirm the disabled slider rejects pointer and keyboard input. Focus a slider with Tab and use the arrow keys, `Home`/`End`, and `PageUp`/`PageDown`; on the continuous slider, watch the status pill report drag-started, value-changed, and drag-ended events.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::{CupertinoSlider, CupertinoSliderChanged};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_slider(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let slider = CupertinoSlider::new(3.0)
        .range(0.0, 5.0)
        .divisions(5)
        .label("Rating")
        .spawn(commands, parent, theme);
    commands.entity(slider).observe(
        |changed: On<CupertinoSliderChanged>| info!("value: {}", changed.value),
    );
}
```
