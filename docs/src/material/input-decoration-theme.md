# Input Decoration Theme

`Md3InputDecorationThemeData` is the Bevy-portable form of Flutter's `InputDecorationThemeData`. It holds the full set of text-field decoration settings. Use it to set label styles, fill, padding, and borders once for a whole form.

## Usage

Set fields on `Md3InputDecorationThemeData`, then assign it to `Md3Theme::input_decoration_theme` or use a standalone `Md3InputDecorationThemeData` resource. The text-field visual sync reads the result on every frame.

## Options

- Text styles: `PartialTypeStyle` patches for label, floating label, hint, helper, error, prefix, suffix, and counter.
- Floating label: `Md3FloatingLabelBehavior::Auto`, `Always`, or `Never`, plus floating-label alignment.
- Density and padding: `is_dense`, `is_collapsed`, `content_padding`, `constraints`, and `visual_density`.
- Fill: `filled` and `fill_color`.
- Focus and hover colours.
- Prefix and suffix icon colours and constraints.

- Border slots: `border`, `enabled_border`, `disabled_border`, `focused_border`, `error_border`, and `focused_error_border`, plus `active_indicator_border` and `outline_border`.
- Each slot is an `Md3InputBorderSpec` with a border kind (`Md3InputBorder::Underline`, `Outline`, or `None`), an optional semantic colour token, a side width in dp, and a corner `ShapeSpec`.

## Behaviour

`border_for(disabled, focused, error)` picks a border slot the way Flutter does. If disabled, it picks the error or disabled slot. If focused, it picks the focused-error or focused slot. Otherwise it picks the error or enabled slot. The generic `border` slot is the fallback.

A standalone `Md3InputDecorationThemeData` resource wins per field. `Md3Theme::input_decoration_theme` sits beneath the resource. It merges over the legacy `input_border_theme` slot through `effective_input_decoration_theme()`. M3 defaults fill anything still unset.

### In the demo

- Six fields: filled email, outlined full name, borderless, autofocus focused, validation, and disabled filled.
- Controls toggle `Md3Theme.input_decoration_theme` and a standalone `Md3InputDecorationThemeData` resource. The standalone resource wins per field.
- Controls cycle floating-label behaviour (`Auto`, `Always`, `Never`). They toggle the validation error decoration and dense metrics.
- A readout reports the theme and resource switches, label behaviour, dense flag, and error flag. A status pill logs field edits.

## Limitations

- The max-lines slots, the hint fade duration, and the generic `icon_color` slot are modelled for merge and lerp fidelity, but they are not painted yet.
- Bevy layout carries only the four optional dp bounds in `Md3InputDecorationConstraints`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-input-decoration-theme" title="Input Decoration Theme interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-input-decoration-theme)

## Try it

- Focus a field or type. Watch the floating label and focus borders.
- Click `Toggle error decoration`. Compare the error border slots.
- Cycle floating-label behaviour and dense metrics.
- Toggle the theme field and the standalone resource. Compare preset fills, padding, and border widths. The standalone resource wins per field.

## Minimal example

```rust
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy_ui_material::{
    Md3FloatingLabelBehavior, Md3InputBorder, Md3InputBorderSpec,
    Md3InputDecorationThemeData, Md3TextField, Md3Theme, SemanticToken,
};

fn spawn_form(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    let mut decoration = Md3InputDecorationThemeData::new();
    decoration.floating_label_behavior = Some(Md3FloatingLabelBehavior::Always);
    decoration.focused_border = Some(
        Md3InputBorderSpec::new()
            .with_kind(Md3InputBorder::Outline)
            .with_color(SemanticToken::Primary)
            .with_width_dp(2.0),
    );
    let mut themed = theme.clone();
    themed.input_decoration_theme = Some(decoration);

    Md3TextField::new("Email")
        .border(Md3InputBorder::Outline)
        .spawn(parent, &themed);
}
```
