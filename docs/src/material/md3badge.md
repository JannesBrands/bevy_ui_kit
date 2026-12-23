# Md3Badge

`Md3Badge` is a small status and notification overlay. Anchor it to another widget to show a dot, count, or short label.

## Usage

Call `.spawn(commands, anchor, theme)` on the widget that should host the badge. Pick a constructor: `Md3Badge::small()` for a dot, `Md3Badge::count(12)` for a number, or `Md3Badge::large("New")` for a label.

## Options

| Method | Effect |
|---|---|
| `.max_count(u32)` | Change the overflow cap. Default `999` (`DEFAULT_BADGE_MAX_COUNT`). |
| `.alignment(...)` | Anchor at `TopEnd` (default), `TopStart`, `BottomEnd`, or `BottomStart`. |
| `.with_offset(Vec2)` | Move the pill relative to the top-end corner. |
| `.with_small_size` | Resize the dot. |
| `.with_large_size` | Resize the labelled pill. |
| `.padding_dp` | Adjust horizontal label padding. |
| `.text_token`, `.with_background_color`, `.with_text_color` | Override the default `Error`/`OnError` roles. |
| `.visible(false)` | Spawn nothing. Return the parent entity unchanged. |

## Behaviour

`Md3Badge::small()` is a textless dot: a `6 dp` error-coloured circle. `Md3Badge::count(12)` renders `12`. Above the cap it renders `999+`. Counts truncate to the four-character badge limit. `Md3Badge::large("New")` shows the label verbatim. Large labels are never truncated.

`Md3BadgeAlignment::resolve(LayoutDirection)` resolves start and end into an `Md3BadgePhysicalCorner`. In RTL, start and end flip.

`.build()` yields `Md3BadgeState::Small` or `Md3BadgeState::Large(String)`.

### In the demo

- Dot, count, overflow, label, and custom-colour badges.
- A row of corner alignments.
- A live counter with `Add message` and `Toggle dot` controls.

## Accessibility

The badge carries no accessibility role of its own. The label text speaks for itself.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3badge" title="Md3Badge interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3badge)

## Try it

- Click `Add message` repeatedly. The live unread badge increments and grows toward overflow.
- Press `Toggle dot`. The dot badge shows and hides.
- Compare the static corner-alignment row. See how start/end placement anchors around the host icon.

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
