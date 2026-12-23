# CupertinoCheckbox

`CupertinoCheckbox` is an iOS-style tri-state checkbox. Use it when a setting can be on, off, or indeterminate, such as a partial selection.

## Usage

Create a checkbox with `CupertinoCheckbox::new(Option<bool>)`. Or use `unchecked()`, `checked()`, or `indeterminate()`. `None` represents the indeterminate dash state. Chain options, then spawn the checkbox into its parent.

## Options

| Method | Effect |
| --- | --- |
| `tristate(true)` | Enable the full `false -> true -> indeterminate -> false` activation cycle |
| `disabled()` | Disable the checkbox |
| `active_color` | Set the active colour |
| `check_color` | Set the check colour |
| `fill_color` | Set the fill colour |
| `shape_radius` | Set the shape radius; default 4 dp for the 14 dp box |
| `side_color` | Set the side colour |
| `side_width` | Set the side width; default 1 dp |
| `tap_target_size` | Set the tap target; default `CHECKBOX_TAP_TARGET_DP` is 44 dp on mobile targets and 14 dp on desktop targets |
| `label` | Set the accessible name |

## Behaviour

- Activation comes from pointer clicks, focused `Space`/`Enter`, and semantic activation through Bevy's `Checkbox` widget.
- A held pointer paints the 15 % pressed overlay. Keyboard focus draws the focus halo. A 200 ms fill curve is tracked in `CupertinoCheckboxState`.
- Changing the value emits `CupertinoCheckboxChanged { entity, value }` on the checkbox entity. The binary `Checked` projection is true only for `Some(true)`.
- Disabled boxes ignore proposals.
- Colours resolve dynamically from `CupertinoDynamicColor` values for light and dark appearance. The tap target can be overridden explicitly.

## Accessibility

- `label` writes the accessible name onto the `AccessibilityNode` with role `CheckBox`. Without `label`, the node has no label.
- Disabled boxes leave the tab order.

## Limitations

- Activation advances the tri-state cycle. It does not blindly apply a requested boolean. A `SetChecked` request can move a tristate box by one step.
- Do not also register Bevy's `checkbox_self_update` helper for these widgets.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinocheckbox" title="CupertinoCheckbox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinocheckbox)

## Try it

- Click any enabled checkbox to change its value. Watch the status pill update with the `CupertinoCheckboxChanged` outcome.
- Click `Tri-state` to step through unchecked, checked, and indeterminate.
- Compare the round (maximum-radius) purple-fill and purple-outline variants, the orange-check styling, and the compact 24 dp tap target.
- Confirm the disabled checked and unchecked boxes ignore clicks.
- Press Tab to focus an enabled box. Use `Space` or `Enter` to activate it without a pointer.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::{CupertinoCheckbox, CupertinoCheckboxChanged};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_checkbox(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let checkbox = CupertinoCheckbox::checked()
        .tristate(true)
        .label("Enable notifications")
        .spawn(commands, parent, theme);
    commands.entity(checkbox).observe(
        |changed: On<CupertinoCheckboxChanged>| info!("checkbox value: {:?}", changed.value),
    );
}
```
