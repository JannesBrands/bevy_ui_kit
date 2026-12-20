# AnimatedSize

`AnimatedSize` animates a container's own width and height to follow the measured size of its children, mirroring Flutter's widget. Create it with `AnimatedSize::new(duration)` and configure `.curve(...)` (linear by default), `.reverse_duration(...)`, `.alignment(Alignment)` (centred by default), `.clip_behavior(UiClipBehavior)` (`HardEdge` by default), and the per-axis switches `.animate_width(bool)` and `.animate_height(bool)`. The container measures every child through `ComputedNode` and uses the per-axis maximum extent, matching stack semantics.

The first measurement pins the container size without animating. When a child changes size afterwards, growing axes tween over the forward duration, while shrinking axes use the reverse duration when configured. An axis disabled with `.animate_width(false)` or `.animate_height(false)` tracks its measured extent instantly instead of tweening. `AnimatedSizeState` exposes the width and height `TimedCurve`s, the last measured size, and the axis flags; there is no public target setter, because children drive the animation. Timed transitions emit `AnimatedPrimitiveCompleted` once when both axes settle. Size children independently so their measured extent does not simply echo the animated container.

The demo wraps a measured child in `AnimatedSize` and toggles that child between `150×84` and `290×158` over a `0.45 s` forward `EaseInOutCubic` transition, with a `0.30 s` reverse duration used when the child shrinks. The status line reports the child size and completion. Under `UiMotionConfig`, timed size changes follow `ReducedMotionStyle::Scale` or `Snap`. With `HardEdge` clipping, content that does not fit during interpolation is clipped; choose visible overflow with `.clip_behavior(UiClipBehavior::None)` when children may briefly overflow.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedsize" title="AnimatedSize interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedsize)

## Try it

Press **Resize child** to grow the measured child from `150×84` to `290×158`, then press it again to shrink back using the shorter reverse duration. Watch the container follow the measured child size, read the status line for the target dimensions, and note completion when the resize settles.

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
