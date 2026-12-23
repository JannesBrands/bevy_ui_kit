# CollapseLink

`CollapseLink` couples a header entity to a scroll root. It provides `SliverAppBar`-style collapse and stretch. Use it to drive a header from a scroll position.

## Usage

Create it with `CollapseLink::new(scroll, expanded_dp, collapsed_dp)`.

Name the entity whose `ScrollPosition` drives the header.

Refine it with `.pinned`, `.floating`, `.snap`, `.stretch`, `.stretch_range_dp`, `.toolbar_height_dp`, and `.bottom_height_dp`.

The collapse range is `expanded_dp - collapsed_dp`.

The default stretch range is `DEFAULT_COLLAPSE_STRETCH_RANGE_DP` (`100 dp`).

Snap tweening uses `COLLAPSE_SNAP_DURATION_SECS` (`0.3 s`).

## Behaviour

- `sync_collapse_links_system` reads the scroll offset and ballistic velocity.
- It advances `CollapseLink::step`.
- It writes a `CollapseFraction(f32)` component back onto the header.
- The fraction is `0.0` expanded.
- The fraction is `1.0` collapsed.
- The fraction is negative when bouncing overscroll stretches past `expanded_dp`.
- The fraction is greater than `1.0` when an unpinned header scrolls off.
- Pinned headers stop at the collapsed height.
- Helpers expose derived state: `fraction`, `shrink_offset_dp`, `max_fraction`, `range_dp`, `height_dp`, `toolbar_opacity`, `bottom_opacity`, and `is_pinned_with_opacity_fade`.
- Reduced motion snaps transitions.
- This module deliberately writes only the generic fraction and never mutates `Node` geometry.
- Design-system layers map the fraction onto their own header layout and opacity.
- The demo places a `112 px` header above a bouncing, stretch-enabled `18`-row list.
- It attaches `CollapseLink::new(view, 112.0, 56.0).pinned(true).stretch(true)` with a `CollapseFraction` component.
- A readout system resizes the header from the fraction (`112 - fraction * 56`, clamped between `24` and `168 px`).
- It prints the fraction and height.
- **Jump list to 240 px** scrolls down.
- **Back to top** returns to zero.
- Header semantics stay with the child content.

## Limitations

- This is a fraction model, not the full sliver-protocol render object.
- Multi-sliver semantics and painted geometry are the host or design layer's responsibility.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-collapselink" title="CollapseLink interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-collapselink)

## Try it

- Scroll down or press **Jump list to 240 px** to collapse the header toward `56 px`.
- Watch the fraction readout approach `1.00`.
- Pull past the top under bouncing physics to stretch the header.
- See a negative fraction and taller header.
- Press **Back to top** to reset it.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_collapsing_header(mut commands: Commands) {
    let scroll = ScrollView::vertical()
        .physics(ScrollPhysics::Bouncing)
        .child(SizedBox::from_size(320.0, 1200.0))
        .spawn_into(&mut commands, None);

    commands.spawn((
        CollapseFraction::default(),
        Node::default(),
        CollapseLink::new(scroll, 160.0, 64.0)
            .pinned(true)
            .stretch(true)
            .stretch_range_dp(100.0)
            .toolbar_height_dp(64.0),
    ));
}
```
