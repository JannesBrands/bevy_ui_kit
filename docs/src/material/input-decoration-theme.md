# Input Decoration Theme

`Md3InputDecorationThemeData` is the Bevy-portable form of Flutter's `InputDecorationThemeData`. It models the full set of decoration fields: text-style patches (`PartialTypeStyle`) for label, floating label, hint, helper, error, prefix, suffix, and counter; floating-label behaviour and alignment (`Md3FloatingLabelBehavior::Auto`, `Always`, `Never`); density and padding controls (`is_dense`, `is_collapsed`, `content_padding`, `constraints`, `visual_density`); fill settings (`filled`, `fill_color`); focus and hover colours; prefix/suffix icon colours and constraints; and per-state border slots. Each border slot is an `Md3InputBorderSpec` carrying a border kind (`Md3InputBorder::Underline`, `Outline`, or `None`), optional semantic colour token, side width in dp, and corner `ShapeSpec`.

The border slots are `border`, `enabled_border`, `disabled_border`, `focused_border`, `error_border`, and `focused_error_border`, plus `active_indicator_border` and `outline_border`. `border_for(disabled, focused, error)` follows Flutter's selection: disabled picks the error or disabled slot, focused picks focused-error or focused, otherwise error or enabled, with the generic `border` as fallback. A standalone `Md3InputDecorationThemeData` resource is read per frame by the text-field visual sync and wins per field; `Md3Theme::input_decoration_theme` sits beneath it, merged over the legacy `input_border_theme` slot through `effective_input_decoration_theme()`, and M3 defaults fill anything still unset.

The demo renders six fields — filled email, outlined full name, borderless, autofocus focused, validation, and disabled filled — and lets you toggle `Md3Theme.input_decoration_theme`, toggle a standalone `Md3InputDecorationThemeData` resource that wins per field, cycle floating-label behavior (`Auto`, `Always`, `Never`), toggle the validation error decoration, and toggle dense metrics. A readout reports the active theme/resource switches, label behavior, dense flag, and error flag, while a status pill logs field edits. Several fields — the max-lines slots, hint fade duration, and generic `icon_color` — are modelled for merge and lerp fidelity but not yet painted, and Bevy layout carries only the four optional dp bounds in `Md3InputDecorationConstraints`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-input-decoration-theme" title="Input Decoration Theme interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-input-decoration-theme)

## Try it

Focus a field or type to see the floating-label and focus borders, then click `Toggle error decoration` to compare error slots. Cycle floating-label behaviour and dense metrics, and toggle the theme field and standalone resource to compare their preset fills, padding, and border widths, with the standalone resource winning per field.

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
