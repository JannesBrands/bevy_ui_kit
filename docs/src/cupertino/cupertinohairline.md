# CupertinoHairline

`CupertinoHairline` is the component behind Cupertino list dividers, section borders, and dialog or action-sheet separators. Use it for a thin rule that stays crisp at any display density.

## Usage

Sections, forms, dialogs, action sheets, and sheets spawn hairlines automatically. Hosts can also spawn the component directly for custom layouts by adding `CupertinoHairline` to an entity with a node and a background colour.

## Options

| Field | Effect |
| --- | --- |
| `inset_start_dp` | Leading inset in logical pixels; mirrored to the trailing edge under RTL |
| `full_width` | Marks borders that span the container |
| `thickness_dp` | Authored thickness |
| `physical_pixel` | Selects whether the thickness is rescaled at runtime |

## Behaviour

- List and form dividers are authored at 1 dp with `physical_pixel: true`. `hairline_thickness_dp(thickness, physical_pixel, inverse_scale_factor)` multiplies by the node's inverse scale factor so the rule stays one physical pixel. At DPR 3 that is about 0.333 dp, with no minimum floor.
- Fixed-dp hairlines keep their authored thickness. The 0.3 dp action-sheet dividers are one example.
- `sync_cupertino_hairline_thickness_system` rewrites `Node.height` when layout scale changes.
- The colour binds through `CupertinoBgColor`. Separators therefore follow brightness, contrast, and theme updates.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinohairline" title="CupertinoHairline interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinohairline)

## Try it

- Use the **Physical pixel / Fixed dp** segmented control and the **Leading inset** slider (0–80 dp) to compare the two custom hairlines over the fixed light and dark panels.
- Read the mode, thickness at DPR 1, inset, and global appearance in the status panel.
- Toggle **Dark appearance (global)** to change the global theme brightness. The status appearance updates. Watch the automatic section hairlines re-resolve, while the light and dark panels stay pinned to their snapshots.
- Scroll down to review the automatic hairlines and borders generated inside the inset-grouped list section.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::CupertinoHairline;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::CupertinoBgColor;

fn spawn_hairline(commands: &mut Commands, parent: Entity) {
    commands.spawn((
        CupertinoHairline {
            inset_start_dp: 20.0,
            full_width: false,
            thickness_dp: 1.0,
            physical_pixel: true,
        },
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(1.0),
            margin: UiRect::left(Val::Px(20.0)),
            ..default()
        },
        CupertinoBgColor(CupertinoColors::SEPARATOR),
        ChildOf(parent),
    ));
}
```
