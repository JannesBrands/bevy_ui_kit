# Center

`Center` positions its children in the middle of both axes. It mirrors Flutter's `Center`. Use it to center children in a bounded parent.

## Usage

`Center::new()` starts with center alignment on both axes and full-size `100%` extents.

It expands to fill a bounded parent.

Put it inside `SizedBox` or a sized `Container` to center within a specific area.

It accepts the usual `Styled` surface and `ParentElement` children.

## Options

| Method | Effect |
|---|---|
| `.width_factor(factor)` | Width multiple of child extent |
| `.height_factor(factor)` | Height multiple of child extent |

## Behaviour

- A factor shrink-wraps an axis to that multiple of the child's extent at runtime.
- This implements Flutter's `Center(widthFactor: ..., heightFactor: ...)` behavior.
- Factors must be finite and non-negative and are debug-asserted.
- Negative or non-finite values clamp to zero in release.
- An explicitly sized axis on the center wins and drops the factor for that axis.
- The runtime `AlignNode` marker lets `sync_sizing_boxes_system` expand unfactored full-size axes to a definite parent's pixels.
- It releases them back to `auto` on an unbounded axis such as a scroll view.
- It resolves factored sizes one frame later.
- That pass runs in `PostLayout`.
- A factor or parent-size change settles in the next layout pass.
- `Center` is the convenient preset over `Align::new(Alignment::Center)`.
- Centering is visual only; keep focus and reading order consistent.
- In the demo, click **Cycle factors** to cycle the centered child's width and height factors from `1.2` to `1.6` to `2.4` and back inside a fixed `280×112` frame.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-center" title="Center interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-center)

## Try it

Click **Cycle factors** to cycle both width and height factors of the centered `64×36` child through `1.2`, `1.6`, `2.4`, and back to `1.2`.

The surrounding `280×112` frame and the child's fixed size stay unchanged, so only the `Center` box's wrap factor changes.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_centered(mut commands: Commands) {
    Container::new()
        .size_px(280.0, 160.0)
        .rounded(12.0)
        .bg(Color::srgb(0.16, 0.19, 0.26))
        .child(
            Center::new().child(
                Container::new()
                    .size_px(96.0, 48.0)
                    .rounded(8.0)
                    .bg(Color::srgb(0.26, 0.45, 0.86))
                    .child(UiText::new("Centered")),
            ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Align](align.md)
- [SizedBox](sizedbox.md)
