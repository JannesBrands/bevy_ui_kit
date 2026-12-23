# LeaderLink / FollowerLink

`LeaderLink` and `FollowerLink` implement Flutter's `LayerLink` and `CompositedTransformFollower` pair for attaching one layer to another. Use them for tooltips, badges, or connectors that must follow an anchor.

## Usage

In ECS there is no shared mutable link object, so identity is a plain `u64`. Insert `LeaderLink::new(id)` on the anchor entity and `FollowerLink::new(id)` on the follower.

`sync_layer_links_system` rebuilds the anchor rects each frame from `ComputedNode` and `UiGlobalTransform`. It writes absolute `Node.left` and `Node.top` offsets on followers, relative to the follower's parent.

Anchors are fractions of each node's size. `(0, 0)` is top-left, `(0.5, 0.5)` is center, and `(1, 1)` is bottom-right, matching `FollowerLink::TOP_LEFT`, `CENTER`, and `BOTTOM_RIGHT`.

## Options

| Method | Effect |
| --- | --- |
| `.target_anchor(vec)` | Set the anchor point on the leader. |
| `.follower_anchor(vec)` | Set the anchor point on the follower. |
| `.offset(vec)` | Offset the follower, applied after anchors line up. |
| `.show_when_unlinked(bool)` | Show the follower when unlinked. Defaults to `true`. |
| `.unlinked_offset(vec)` | Place the follower here when unlinked. |
| `.flip(bool)` | Mirror anchor fractions when the follower would overhang the root viewport. |
| `.margin(f32)` | Set the viewport margin kept when flipping is on. It does nothing on its own. |

Unlinked followers are hidden with `Display::None` when `show_when_unlinked(false)`, or placed at `unlinked_offset` otherwise.

## Behaviour

Followers track layout, transforms, and resizes on the next frame. This is the same previous-frame contract as foundation portal positioning.

In the demo, drag the purple leader inside the 340×200 stage to move it within the clamped area. The orange follower tracks its center anchor with the configured follower anchor and offset. The status line reports the leader position, and Reset leader position returns it to (24, 24).

## Accessibility

The system does not style or focus followers. Position tooltips, badges, or connectors deliberately and keep them out of tab order unless they are interactive.

## Limitations

Exactly one leader should carry a given link ID. If several do, the last visited in the frame wins.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-leaderlink-followerlink" title="LeaderLink / FollowerLink interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-leaderlink-followerlink)

## Try it

1. Drag the purple leader around the stage and watch the orange follower stay aligned beneath its center anchor with the fixed `(0.5, 0.5)` target anchor, `(0.5, 0.0)` follower anchor, and `(0, 18)` offset.
2. Click Reset leader position to return the leader to `(24, 24)` and re-anchor the follower.

The status line reports the clamped leader coordinates.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, FollowerLink, IntoUiElement, LeaderLink, Styled,
};

fn spawn_linked_layers(commands: &mut Commands, parent: Entity) {
    let leader = Container::new()
        .size_px(80.0, 40.0)
        .bg(Color::srgb(0.3, 0.5, 0.8))
        .spawn_into(commands, Some(parent));
    commands.entity(leader).insert(LeaderLink::new(7));

    let follower = Container::new()
        .size_px(120.0, 32.0)
        .bg(Color::srgb(0.16, 0.17, 0.21))
        .spawn_into(commands, Some(parent));
    commands.entity(follower).insert(
        FollowerLink::new(7)
            .target_anchor(FollowerLink::BOTTOM_RIGHT)
            .follower_anchor(FollowerLink::TOP_LEFT)
            .offset(Vec2::new(0.0, 8.0)),
    );
}
```
