# CupertinoScrollbar

`CupertinoScrollbar` adds an iOS-style overlay scrollbar to a foundation `ScrollView`. Create it with `CupertinoScrollbar::new(axis)`, `CupertinoScrollbar::vertical()`, or `CupertinoScrollbar::horizontal()`, queue content with `.child(...)`, and optionally pin extents with `.extents(viewport, content)`. Style builders cover `.thumb_visibility(bool)`, `.track_visibility(bool)`, `.thickness(dp)`, `.thickness_while_dragging(dp)`, `.radius(dp)`, `.radius_while_dragging(dp)`, and `.min_overscroll(dp)`. `spawn` takes `&mut self` because child elements are moved into the wrapped scroll view; alternatively `.scroll_entity(view)` attaches the track and thumb to an existing scroll view root, in which case queued children must be empty.

The default `Auto` mode hides the bar at rest, uses a 3 dp resting thumb (1.5 dp radius) that grows to 8 dp (4 dp radius) over 100 ms while dragged, fades over 250 ms, waits 1200 ms of idle time before fading, and keeps a 36 dp minimum thumb length with 3 dp margins. The wrapped view spawns with `show_scrollbar(false)` so this overlay is the only bar; its root carries `CupertinoScrollbarVisibility`, the track carries `CupertinoScrollbarTrack`, and the thumb carries `CupertinoScrollbarThumb`. Thumb dragging is routed through foundation physics — rubber-band overscroll and release fling on mobile configs, clamped drag on desktop — while the track is `Pickable::IGNORE` so track presses never page. Colors resolve through the theme's dynamic `SCROLLBAR_COLOR`, and Reduced Motion snaps fades and resizing. `cupertino_scroll_config()` and `cupertino_scroll_behavior()` provide the iOS bouncing preset but are not applied implicitly by this widget. In the demo, scroll the vertical list and use the visibility-mode control to compare auto-fade, thumb-only, and track-plus-thumb states, then scroll the pinned horizontal carousel below.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoscrollbar" title="CupertinoScrollbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoscrollbar)

## Try it

Scroll the Vertical list · 28 rows with the wheel or drag its content, hover the viewport, and drag the thumb to see it thicken; switch the Auto fade / Thumb only / Track + thumb control to change the vertical bar and update the Mode status panel. In Auto fade, stop interacting to watch the thumb fade after its 1200 ms idle hold. Below, scroll the Horizontal carousel · 10 cards sideways; its scrollbar stays pinned with both thumb and track visible.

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
