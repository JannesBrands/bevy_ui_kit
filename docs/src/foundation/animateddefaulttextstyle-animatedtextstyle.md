# AnimatedDefaultTextStyle + AnimatedTextStyle

`AnimatedDefaultTextStyle` animates the text style applied to its descendants, using `AnimatedTextStyle` as the target description. Create the host with `AnimatedDefaultTextStyle::new(target, duration)` and adjust `.duration(...)`, `.curve(...)` (linear by default), and `.on_end(bool)`. `AnimatedTextStyle::new(font_size, color, weight)` drives size, colour, and weight; optional builder methods `.letter_spacing(px)`, `.line_height(factor)`, `.background_color(...)`, `.underline_color(...)`, `.font_style(...)`, and `.font_width(...)` add drives that stay inactive when left `None`. Font size, colours, letter spacing, and line height tween continuously; weight, slant, and width flip discretely once eased progress reaches the midpoint.

Retarget the spawned `AnimatedDefaultTextStyleState` with `set_target_style(style)` or `set_timed_style(style, duration, curve)`. The initial target is applied to descendants on the first stepped frame. Because Bevy has no inherited text style, the host overrides `TextFont` and `TextColor` on descendants while animating and once on the settling frame. A nested `AnimatedDefaultTextStyle` shadows the outer host in its own subtree, and `IgnoreAnimatedTextStyle` (or `UiText::ignore_animated_text_style(true)`) opts a label out. After settling, the walk stops and later descendants keep their authored styles. Timed completion emits `AnimatedPrimitiveCompleted` once unless suppressed with `.on_end(false)`.

The demo restyles one label between `20 px` normal-weight blue text with zero letter spacing and line height `1.2`, and `34 px` bold orange text with `2.5 px` letter spacing and line height `1.4`, over `0.5 s` with `EaseInOut`. The status line summarizes the target style and completion. Under `UiMotionConfig`, timed text transitions follow `ReducedMotionStyle::Scale` or `Snap`. Text alignment, wrapping, overflow, and line limits are not animated, and non-pixel font sizes on descendants are overwritten with pixel sizes while the host is driving them.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animateddefaulttextstyle-animatedtextstyle" title="AnimatedDefaultTextStyle + AnimatedTextStyle interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animateddefaulttextstyle-animatedtextstyle)

## Try it

Press **Restyle text** to switch between the `20 px` normal blue style and the `34 px` bold orange style, watching size, colour, letter spacing, and line height tween while weight flips at the midpoint. Press it again mid-transition to retarget from the current style, and watch the status line summarize the target and report completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedDefaultTextStyleState;

#[derive(Component)]
struct TextStyleDemo;

fn spawn_text(mut commands: Commands) {
    let entity = AnimatedDefaultTextStyle::new(
        AnimatedTextStyle::new(20.0, Color::WHITE, FontWeight::BOLD).letter_spacing(1.0),
        0.35,
    )
    .curve(EasingCurve::EaseInOut)
    .child(UiText::new("Animated"))
    .spawn_into(&mut commands, None);
    commands.entity(entity).insert(TextStyleDemo);
}

fn emphasize(mut hosts: Query<&mut AnimatedDefaultTextStyleState, With<TextStyleDemo>>) {
    for mut state in &mut hosts {
        state.set_target_style(
            AnimatedTextStyle::new(28.0, Color::srgb(1.0, 0.8, 0.2), FontWeight::NORMAL)
                .letter_spacing(2.0)
                .line_height(1.4),
        );
    }
}
```
