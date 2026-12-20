# CupertinoTextMagnifier

`CupertinoTextMagnifier` is the iOS text loupe that appears while you drag a selection inside a `CupertinoTextField` or `CupertinoSearchTextField`. It is not spawned through a standalone builder: each field creates a loupe under its editing stack and marks the root with the `CupertinoTextMagnifier` component and its cloned text with `CupertinoTextMagnifierContent`. The loupe is 80×47.5 dp with an elliptical 60×50 corner radius, a 2 dp theme-primary outline, and an `Overflow::clip` lens containing a 1:1 clone of the field's display text aligned so the caret or dragged handle sits under its focal point, 26 dp below the lens centre. On secure fields the clone paints the masked bullets, so secrets never appear in the loupe. The widget follows the gesture horizontally, clamps within a 10 dp horizontal edge inset, and resists downward movement by a drag resistance of 10; once the pointer falls more than 48 dp below the line centre, the loupe hides.

Positioning and visibility are driven by the field's caret-scroll paint pass: entering and leaving play a 150 ms ease-out fade and 26 dp rise, while each new drag position glides over 45 ms ease-out, and reduced motion snaps the curves. You enable or disable the loupe per field with `magnifier_enabled(bool)` (default true on the mobile path), and choosing `selection_form_factor(CupertinoTextSelectionFormFactor::Desktop)` disables it along with zeroing selection handles and switching to the desktop toolbar. `CupertinoTextFieldState::magnifier_effectively_enabled` reflects that gate. Pure helpers including `cupertino_magnifier_position`, `cupertino_magnifier_lens_center_y`, `cupertino_magnifier_focal_point`, `cupertino_magnifier_in_out_translation_y`, and `cupertino_magnifier_should_hide` expose the same geometry for tests and custom previews.

The demo pairs a primary mobile magnifier field, with programmatic Select 4 chars/Collapse buttons, against opt-out, desktop, secure, and search variants with a status pill readout.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextmagnifier" title="CupertinoTextMagnifier interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextmagnifier)

## Try it

Click into the primary field and drag horizontally to show the loupe over the caret; drag far below the text line or release to fade it out. Use Select 4 chars and Collapse to create or clear a selection and read the status pill. Confirm the magnifier_enabled(false) field still selects and shows handles without a loupe, the desktop field gates it off with no handles or mobile bar, the secure field shows bullets in the lens, and the search field magnifies too.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextSelectionFormFactor, CupertinoTextField,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_magnified_field(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let _field = CupertinoTextField::new()
        .placeholder("Drag to magnify")
        .magnifier_enabled(true)
        .selection_form_factor(CupertinoTextSelectionFormFactor::Mobile)
        .spawn(commands, parent, theme);
}
```
