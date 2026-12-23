# AnimatedDefaultTextStyle + AnimatedTextStyle

`AnimatedDefaultTextStyle` animates the text style of its descendants. Use `AnimatedTextStyle` to describe the target style.

## Usage

Create the host with `AnimatedDefaultTextStyle::new(target, duration)`. Add descendants as children.

Create the target with `AnimatedTextStyle::new(font_size, color, weight)`. Retarget the spawned `AnimatedDefaultTextStyleState` with `set_target_style(style)` or `set_timed_style(style, duration, curve)`.

The initial target applies to descendants on the first stepped frame.

## Options

| Method | Effect |
| --- | --- |
| `.duration(...)` | Set the transition duration. |
| `.curve(...)` | Set the curve. The default is linear. |
| `.on_end(bool)` | Set to `false` to suppress `AnimatedPrimitiveCompleted`. |
| `.letter_spacing(px)` | Animate letter spacing. Inactive when `None`. |
| `.line_height(factor)` | Animate line height. Inactive when `None`. |
| `.background_color(...)` | Animate background colour. Inactive when `None`. |
| `.underline_color(...)` | Animate underline colour. Inactive when `None`. |
| `.font_style(...)` | Set slant. Inactive when `None`. |
| `.font_width(...)` | Set width. Inactive when `None`. |

## Behaviour

### How styles apply

Bevy has no inherited text style. The host overrides `TextFont` and `TextColor` on descendants while it animates, and once on the settling frame.

A nested `AnimatedDefaultTextStyle` shadows the outer host in its subtree. `IgnoreAnimatedTextStyle`, or `UiText::ignore_animated_text_style(true)`, opts a label out.

After settling, the walk stops. Later descendants keep their authored styles.

### Motion and events

Font size, colours, letter spacing, and line height tween continuously. Weight, slant, and width flip once eased progress passes the midpoint.

Timed completion emits `AnimatedPrimitiveCompleted` once, unless `.on_end(false)` suppresses it.

Under `UiMotionConfig`, timed transitions follow `ReducedMotionStyle::Scale` or `Snap`.

## Limitations

- Text alignment, wrapping, overflow, and line limits do not animate.
- Non-pixel font sizes on descendants are overwritten with pixel sizes while the host drives them.

The demo status line summarizes the target style and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animateddefaulttextstyle-animatedtextstyle" title="AnimatedDefaultTextStyle + AnimatedTextStyle interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animateddefaulttextstyle-animatedtextstyle)

## Try it

- Press **Restyle text**. The label switches between `20 px` normal blue text (zero letter spacing, line height `1.2`) and `34 px` bold orange text (`2.5 px` letter spacing, line height `1.4`) over `0.5 s` with `EaseInOut`.
- Watch the tween. Size, colour, letter spacing, and line height move continuously. Weight flips at the midpoint.
- Press it again mid-transition. The style retargets from the current style. The status line shows the target and completion.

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
