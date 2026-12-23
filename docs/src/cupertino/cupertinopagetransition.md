# CupertinoPageTransition

`CupertinoPageTransition` is the page-transition driver component attached to the incoming page.

Use it to animate a page push. Use it also for an interactive back-swipe.

## Usage

Construct it for a `500 ms` iOS slide:

- `CupertinoPageTransition::new(Some(outgoing))`
- `CupertinoPageTransition::with_outgoing(outgoing)`

Construct it for a fullscreen dialog:

- `CupertinoPageTransition::fullscreen_dialog(outgoing)`

This is a bottom-up rise. It leaves the outgoing page still.

Construct it for an already presented page:

- `CupertinoPageTransition::settled(outgoing, CupertinoPageTransitionMode::Slide)` (the default)

For interactive back-swipe, call `observe_cupertino_page_transition(commands, page)`.

The host or `CupertinoNavigator` owns spawning and despawning. The driver never removes pages itself.

## Options

| Method | Effect |
| --- | --- |
| `.with_direction(CupertinoTextDirection)` | Refine direction. |
| `.pop_gesture_enabled(bool)` | Gate the pop gesture. |
| `.edge_inset_dp(dp)` | Set the start-edge safe-area inset. |

## Behaviour

### Motion

- The driver shapes incoming offsets with `FastEaseInToSlowEaseOut`. For dialogs, it uses `LinearToEaseOut`.
- It parallaxes the outgoing page to one third.
- `step_cupertino_page_transitions_system` paints `UiTransform` translations.
- It also paints the optional `CupertinoPageEdgeShadow`.
- Reverse legs share the same raw linear progress and stateless shaping as push legs.
- Reduced Motion snaps legs to their endpoint.

### Back-swipe

- Drags starting inside the `20 dp` effective edge drive `drag_progress`.
- The edge is `PAGE_BACK_GESTURE_EDGE_DP`, floored at `max(edge_inset_dp, 20)`.
- On release, the page either pops or stays.
- The fling threshold is `1.0` page-width. The stay threshold is `0.5`.
- Settling takes `350 ms`.
- A pop emits `CupertinoBackSwipe`.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopagetransition" title="CupertinoPageTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopagetransition)

## Try it

- Press `Push page` to play the `500 ms` slide and outgoing parallax. Watch the progress readout.
- Press `Pop page` or the incoming navigation bar's `Back` button to dismiss it.
- Toggle `Fullscreen dialog` mode. Compare the bottom-up `Compose` rise. The outgoing page stays still. There is no edge shadow. The back-swipe is disabled.
- In slide mode, drag right from the preview's left edge.
- Release early to snap back. Or pass halfway, or fling past `1.0` page-width/s, to commit the pop and log `CupertinoBackSwipe`.
- In the demo, push and pop a page, toggle `Fullscreen dialog` mode, and drag rightward from the preview's left edge. This is an `80 dp` start-edge zone. Use it to scrub the interactive back-swipe.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::navigation::{
    CupertinoBackSwipe, CupertinoPageTransition, observe_cupertino_page_transition,
};

fn spawn_page(mut commands: Commands) {
    let page = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            CupertinoPageTransition::new(None),
        ))
        .id();
    observe_cupertino_page_transition(&mut commands, page);
    commands.entity(page).observe(|_swipe: On<CupertinoBackSwipe>| {
        info!("back-swipe committed; pop the page here");
    });
}
```
