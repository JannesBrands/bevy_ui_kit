# CupertinoPageTransition

`CupertinoPageTransition` is the page-transition driver component attached to the incoming page. Construct it with `CupertinoPageTransition::new(Some(outgoing))` or `::with_outgoing(outgoing)` for a 500 ms iOS slide, `::fullscreen_dialog(outgoing)` for a bottom-up rise that leaves the outgoing page still, or `::settled(outgoing, CupertinoPageTransitionMode::Slide)` for an already presented page (the default). Builders `.with_direction(CupertinoTextDirection)`, `.pop_gesture_enabled(bool)`, and `.edge_inset_dp(dp)` refine direction, gesture gating, and the start-edge safe-area inset. The driver shapes incoming offsets with `FastEaseInToSlowEaseOut` (or `LinearToEaseOut` for dialogs) and parallaxes the outgoing page to one third; `step_cupertino_page_transitions_system` paints `UiTransform` translations and the optional `CupertinoPageEdgeShadow`.

For interactive back-swipe, call `observe_cupertino_page_transition(commands, page)`: drags starting inside the 20 dp effective edge (`PAGE_BACK_GESTURE_EDGE_DP`, floored at `max(edge_inset_dp, 20)`) drive `drag_progress`, and release either pops or stays using the 1.0 page-width fling threshold and the 0.5 stay threshold, settling over 350 ms and emitting `CupertinoBackSwipe` on a pop. The host or `CupertinoNavigator` owns spawning and despawning; the driver never removes pages itself. Reverse legs share the same raw linear progress and stateless shaping as push legs, and Reduced Motion snaps legs to their endpoint. In the demo, push and pop a page, toggle Fullscreen dialog mode, and drag rightward from the preview's left edge (an 80 dp start-edge zone) to scrub the interactive back-swipe.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopagetransition" title="CupertinoPageTransition interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopagetransition)

## Try it

Press Push page to play the 500 ms slide and outgoing parallax, watch the progress readout, then press Pop page or the incoming navigation bar's Back button to dismiss it. Toggle Fullscreen dialog mode to compare the bottom-up Compose rise with the outgoing page still, no edge shadow, and the back-swipe disabled. In slide mode, drag right from the preview's left edge: release early to snap back or pass halfway (or fling past 1.0 page-width/s) to commit the pop and log CupertinoBackSwipe.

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
