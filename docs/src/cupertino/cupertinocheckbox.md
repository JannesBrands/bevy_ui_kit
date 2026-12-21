# CupertinoCheckbox

`CupertinoCheckbox` is the iOS-style tri-state checkbox. Create one with `CupertinoCheckbox::new(Option<bool>)` or one of the convenience constructors `unchecked()`, `checked()`, and `indeterminate()`, where `None` represents the indeterminate dash state. Chain `tristate(true)` to enable the full `false -> true -> indeterminate -> false` activation cycle, or use `disabled()`, `active_color`, `check_color`, `fill_color`, `shape_radius` (default 4 dp for the 14 dp box), `side_color`, `side_width` (default 1 dp), `tap_target_size`, and `label`. The default tap target is `CHECKBOX_TAP_TARGET_DP`: 44 dp on mobile targets and 14 dp on desktop targets, and it can be overridden explicitly.

Activation comes from pointer clicks, focused `Space`/`Enter`, and semantic activation through Bevy's `Checkbox` widget. A held pointer paints the 15 % pressed overlay, keyboard focus draws the focus halo, and a 200 ms fill curve is tracked in `CupertinoCheckboxState`. Changing the value emits `CupertinoCheckboxChanged { entity, value }` on the checkbox entity, and the binary `Checked` projection is true only for `Some(true)`. Disabled boxes ignore proposals and leave the tab order. The `label` builder writes the accessible name onto the `AccessibilityNode` with role `CheckBox`; without it the node has no label. Colors resolve dynamically from `CupertinoDynamicColor` values for light and dark appearance.

The demo arranges two groups of checkboxes. The first shows checked, unchecked, tri-state, indeterminate, and disabled checked/unchecked examples; the second shows round (maximum-radius) purple-fill and purple-outline variants, orange-check styling, and a compact 24 dp tap target. A live status pill reports `CupertinoCheckboxChanged` outcomes as enabled boxes are activated. Because activation advances the tri-state cycle rather than blindly applying a requested boolean, a `SetChecked` request can move a tristate box by one step; hosts should not also register Bevy's `checkbox_self_update` helper for these widgets.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinocheckbox" title="CupertinoCheckbox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinocheckbox)

## Try it

Click any enabled checkbox to change its value and watch the status pill update. Click `Tri-state` to step through unchecked, checked, and indeterminate, compare the purple-fill, purple-outline, orange-check, and compact 24 dp variants, and confirm the disabled checked and unchecked boxes ignore clicks. Press Tab to focus an enabled box and use `Space` or `Enter` to activate it without a pointer.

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
