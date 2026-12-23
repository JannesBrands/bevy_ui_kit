# CupertinoTextMagnifier

`CupertinoTextMagnifier` is the iOS text loupe. It appears while you drag a selection in a text field. It magnifies the text under your finger.

## Usage

There is no standalone builder for the loupe. Each field creates one under its editing stack. The loupe root carries the `CupertinoTextMagnifier` component. Its cloned text carries `CupertinoTextMagnifierContent`.

You control the loupe on the field. Enable or disable it with `magnifier_enabled(bool)`. See Options. Spawn the field as usual with `CupertinoTextField` or `CupertinoSearchTextField`.

## Options

| Method | Effect |
|---|---|
| `magnifier_enabled(bool)` | Enables or disables the loupe for this field. Default `true` on the mobile path. |
| `selection_form_factor(CupertinoTextSelectionFormFactor::Desktop)` | Disables the loupe. Also zeroes selection handles and switches to the desktop toolbar. |
| `CupertinoTextFieldState::magnifier_effectively_enabled` | Reflects the effective gate for the loupe. |

Pure helper functions expose the same geometry for tests and custom previews. They are `cupertino_magnifier_position`, `cupertino_magnifier_lens_center_y`, `cupertino_magnifier_focal_point`, `cupertino_magnifier_in_out_translation_y`, and `cupertino_magnifier_should_hide`.

## Behaviour

### Appearance

- The loupe is `80×47.5` dp. Its corner radius is elliptical, `60×50`.
- It has a `2` dp theme-primary outline.
- The lens uses `Overflow::clip`. It shows a `1:1` clone of the field's display text.
- The clone aligns so the caret or dragged handle sits under the focal point. The focal point is `26` dp below the lens centre.
- On secure fields, the clone paints the masked bullets. Secrets never appear in the loupe.

### Movement and hiding

- The loupe follows the gesture horizontally.
- It clamps within a `10` dp horizontal edge inset.
- Downward movement is resisted by a drag resistance of `10`.
- Once the pointer falls more than `48` dp below the line centre, the loupe hides.
- Positioning and visibility are driven by the field's caret-scroll paint pass.

### Motion

Entering and leaving play a `150` ms ease-out fade and a `26` dp rise. Each new drag position glides over `45` ms with ease-out timing. Reduced motion snaps the curves.

### Demo

The demo pairs a primary mobile magnifier field with opt-out, desktop, secure, and search variants. The primary field has programmatic `Select 4 chars` and `Collapse` buttons. A status pill shows the readout.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextmagnifier" title="CupertinoTextMagnifier interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextmagnifier)

## Try it

- Click into the primary field. Drag horizontally to show the loupe over the caret.
- Drag far below the text line, or release, to fade the loupe out.
- Use `Select 4 chars` and `Collapse` to create or clear a selection. Read the status pill.
- Confirm the `magnifier_enabled(false)` field still selects and shows handles without a loupe.
- Confirm the desktop field gates the loupe off, with no handles or mobile bar.
- Confirm the secure field shows bullets in the lens.
- Confirm the search field magnifies too.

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
