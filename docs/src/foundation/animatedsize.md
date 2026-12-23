# AnimatedSize

`AnimatedSize` animates a container's width and height. It follows the measured size of its children. Use it when content resizes and the box must follow.

## Usage

Create it with `AnimatedSize::new(duration)`.

There is no public target setter. Children drive the animation. Change a child's size and the container follows.

Size children independently. Their measured extent must not simply echo the animated container.

## Options

| Method | Effect |
| --- | --- |
| `.curve(...)` | Set the curve. The default is linear. |
| `.reverse_duration(...)` | Set the duration for shrinking axes. |
| `.alignment(Alignment)` | Set alignment. The default is centred. |
| `.clip_behavior(UiClipBehavior)` | Set clipping. The default is `HardEdge`. |
| `.animate_width(bool)` | Tween width, or track it at once when `false`. |
| `.animate_height(bool)` | Tween height, or track it at once when `false`. |

## Behaviour

### Layout and measurement

The container measures every child through `ComputedNode`. It uses the per-axis maximum extent, matching stack semantics.

The first measurement pins the container size. It does not animate.

`AnimatedSizeState` exposes the width and height `TimedCurve`s, the last measured size, and the axis flags.

### Motion and events

When a child changes size, growing axes tween over the forward duration. Shrinking axes use the reverse duration when set.

A disabled axis tracks its measured extent at once. It does not tween.

Timed transitions emit `AnimatedPrimitiveCompleted` once when both axes settle.

Under `UiMotionConfig`, timed size changes follow `ReducedMotionStyle::Scale` or `Snap`.

## Limitations

- With `HardEdge` clipping, content that does not fit during interpolation is clipped. Use `.clip_behavior(UiClipBehavior::None)` for visible overflow when children may briefly overflow.

The demo status line reports the child size and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedsize" title="AnimatedSize interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedsize)

## Try it

- Press **Resize child**. The measured child grows from `150×84` to `290×158` over `0.45 s` with `EaseInOutCubic`. The container follows.
- Press again. The child shrinks back with the shorter `0.30 s` reverse duration.
- Read the status line for the target dimensions and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_size_box(mut commands: Commands) {
    AnimatedSize::new(0.3)
        .curve(EasingCurve::EaseOut)
        .reverse_duration(0.2)
        .alignment(Alignment::Center)
        .clip_behavior(UiClipBehavior::HardEdge)
        .child(UiText::new("Short"))
        .spawn_into(&mut commands, None);
}
```
