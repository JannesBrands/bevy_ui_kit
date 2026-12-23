# CupertinoSlider

`CupertinoSlider` is the iOS slider. It has a `28` dp white thumb on a `2` dp track. Use it when the user picks a value from a range.

## Usage

Create a continuous slider with `CupertinoSlider::new(value)`. The default range is `0.0..=1.0`.

Call `spawn(commands, parent, theme)` to add the slider to the UI. Without an explicit width, the control fills its parent.

Drag the thumb or click along the track to change the value. Observe `CupertinoSliderChanged { entity, value }` to react to each new value.

## Options

| Method | Effect |
|---|---|
| `range(min, max)` | Sets the minimum and maximum values. |
| `divisions(n)` | Snaps the reported value to `n` discrete steps. |
| `disabled()` | Disables the slider. Disabled sliders reject input. |
| `width(dp)` | Sets the width. Without a width, the slider fills its parent. |
| `active_color` | Sets the filled active track colour. |
| `thumb_color` | Sets the thumb colour. |
| `label` | Sets the optional accessible label. |

## Behaviour

### Appearance

The slider has `8` dp horizontal padding. The filled active track follows the theme primary colour unless you override it with `active_color`.

### Value changes

- With `divisions`, dragging still accumulates the unquantized pointer motion. The reported value snaps to discrete steps.
- Programmatic moves animate over `500` ms with `fastOutSlowIn`.
- During a drag, `CupertinoSliderChangeStarted` and `CupertinoSliderChangeEnded` bracket the interaction.
- `CupertinoSliderChanged { entity, value }` reports each new value.

### Demo

The demo pairs a continuous `0.0 - 1.0` slider with a discrete `0.0 - 5.0` slider. The continuous slider starts at `0.4` and shows a `40%` readout. The discrete slider uses `divisions(5)` and shows a `3 / 5` readout.

Below them is a `-10` to `40` temperature slider with `divisions(10)`. It has orange active and thumb colours and a `20 C` readout. A disabled slider sits at `0.35`. The status pill reports values. It also brackets continuous drags with start and end events.

## Accessibility

Keyboard focus lands on the inner track entity. The control exposes a slider role with a percent value label. It also uses the optional accessible `label` you set.

- `ArrowLeft` and `ArrowRight` move in logical value order. RTL mirrors this order.
- `ArrowUp` and `ArrowDown` also move the value.
- `Home` and `End` jump to the ends.
- `PageUp` and `PageDown` make ten-step jumps.
- On a continuous slider, each arrow press adjusts by a tenth of the range.

## Limitations

When Bevy owns pointer interaction, the `8` dp padding strips on the outer root do not respond to presses. A drag must begin on the inner track area.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoslider" title="CupertinoSlider interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoslider)

## Try it

- Drag the continuous or discrete slider, or click along its track. Watch the percentage or step readout update.
- Drag the temperature slider to see its orange styling and integer `C` readout.
- Confirm the disabled slider rejects pointer and keyboard input.
- Focus a slider with `Tab`. Use the arrow keys, `Home`/`End`, and `PageUp`/`PageDown`.
- On the continuous slider, watch the status pill report drag-started, value-changed, and drag-ended events.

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
