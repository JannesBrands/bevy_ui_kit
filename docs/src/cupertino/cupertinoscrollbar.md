# CupertinoScrollbar

`CupertinoScrollbar` adds an iOS-style overlay scrollbar to a foundation `ScrollView`.

Use it when you wrap scrollable content. The overlay is the only scrollbar.

## Usage

Create it with one of:

- `CupertinoScrollbar::new(axis)`
- `CupertinoScrollbar::vertical()`
- `CupertinoScrollbar::horizontal()`

Queue content with `.child(...)`.

Optionally pin extents with `.extents(viewport, content)`.

Call `.spawn(commands, parent)`. It takes `&mut self`. Child elements are moved into the wrapped scroll view.

Alternatively, attach it to an existing scroll view:

- Use `.scroll_entity(view)`. Track and thumb attach to the existing scroll view root.
- Queued children must be empty in this mode.

The wrapped view spawns with `show_scrollbar(false)`.

- Its root carries `CupertinoScrollbarVisibility`.
- The track carries `CupertinoScrollbarTrack`.
- The thumb carries `CupertinoScrollbarThumb`.

## Options

| Method | Effect |
| --- | --- |
| `.child(...)` | Queue content. |
| `.extents(viewport, content)` | Pin the extents. |
| `.thumb_visibility(bool)` | Show or hide the thumb. |
| `.track_visibility(bool)` | Show or hide the track. |
| `.thickness(dp)` | Set the resting thickness. |
| `.thickness_while_dragging(dp)` | Set the thickness while dragging. |
| `.radius(dp)` | Set the resting radius. |
| `.radius_while_dragging(dp)` | Set the radius while dragging. |
| `.min_overscroll(dp)` | Set the minimum overscroll. |

## Behaviour

### Default `Auto` mode

- The bar is hidden at rest.
- The resting thumb is `3 dp`. Its radius is `1.5 dp`.
- While dragged, it grows to `8 dp` with a `4 dp` radius. This takes `100 ms`.
- It fades over `250 ms`.
- It waits `1200 ms` of idle time before fading.
- Minimum thumb length is `36 dp`. Margins are `3 dp`.

### Interaction

- Thumb dragging goes through foundation physics.
- Mobile configs use rubber-band overscroll and release fling.
- Desktop uses a clamped drag.
- The track is `Pickable::IGNORE`. Track presses never page.

### Theming and motion

- Colours resolve through the theme's dynamic `SCROLLBAR_COLOR`.
- Reduced Motion snaps fades and resizing.
- `cupertino_scroll_config()` and `cupertino_scroll_behavior()` provide the iOS bouncing preset. This widget does not apply them implicitly.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoscrollbar" title="CupertinoScrollbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoscrollbar)

## Try it

- Scroll the `Vertical list · 28 rows` with the wheel, or drag its content.
- Hover the viewport. Drag the thumb to see it thicken.
- Switch the `Auto fade / Thumb only / Track + thumb` control. This changes the vertical bar and updates the `Mode` status panel.
- In `Auto fade`, stop interacting. Watch the thumb fade after its `1200 ms` idle hold.
- Below, scroll the `Horizontal carousel · 10 cards` sideways. Its scrollbar stays pinned, with both thumb and track visible.
- In the demo, scroll the vertical list. Use the visibility-mode control to compare auto-fade, thumb-only, and track-plus-thumb states. Then scroll the pinned horizontal carousel below.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{ScrollAxis, UiText};
use bevy_ui_cupertino::components::feedback::CupertinoScrollbar;

fn spawn_list(commands: &mut Commands, parent: Entity) {
    let mut bar = CupertinoScrollbar::new(ScrollAxis::Vertical);
    for index in 0..20 {
        bar = bar.child(UiText::new(format!("Row {index}")));
    }
    let _view = bar
        .thumb_visibility(false)
        .radius(1.5)
        .radius_while_dragging(4.0)
        .spawn(commands, parent);
}
```
