# Md3Badge

`Md3Badge` is the small status and notification overlay anchored to another widget. Create a textless dot with `Md3Badge::small()` (a 6 dp error-coloured circle), a numeric count with `Md3Badge::count(12)` (rendered as `12`, or `999+` above the default cap), or a verbatim label with `Md3Badge::large("New")`. Counts use `DEFAULT_BADGE_MAX_COUNT` (999) and truncate to the four-character badge limit; `.max_count(u32)` changes the overflow cap, while `.large` labels are never truncated.

`.alignment(Md3BadgeAlignment::TopEnd)` is the default; `TopStart`, `BottomEnd`, and `BottomStart` are also offered and resolve directionally through `Md3BadgeAlignment::resolve(LayoutDirection)` into an `Md3BadgePhysicalCorner`, flipping start/end in RTL. `.with_offset(Vec2)` moves the pill relative to the top-end corner, `.with_small_size` and `.with_large_size` resize it, `.padding_dp` adjusts horizontal label padding, and `.text_token`, `.with_background_color`, and `.with_text_color` override the default `Error`/`OnError` roles. `.visible(false)` spawns nothing and returns the parent entity unchanged. `.build()` yields `Md3BadgeState::{Small, Large(String)}`.

Call `.spawn(commands, anchor, theme)` on the widget that should host the badge. The badge carries no accessibility role of its own, so the label text speaks for itself. The demo shows dot, count, overflow, label, and custom-colour badges, a row of corner alignments, and a live counter with Add message and Toggle dot controls.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3badge" title="Md3Badge interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3badge)

## Try it

Click Add message repeatedly to increment the live unread badge and watch it grow toward overflow, then press Toggle dot to show and hide the dot badge. Compare the static corner-alignment row to see how start/end placement anchors around the host icon.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::{Md3Badge, Md3BadgeAlignment};

fn attach_badge(commands: &mut Commands, anchor: Entity, theme: &Md3Theme) {
    Md3Badge::count(12)
        .alignment(Md3BadgeAlignment::TopEnd)
        .spawn(commands, anchor, theme);
}
```
