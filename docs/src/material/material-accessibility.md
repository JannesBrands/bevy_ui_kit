# Material Accessibility

`Md3A11yMeta` carries declarative accessibility metadata for Material widgets. Add it to set a role, label, or state. Projection turns the metadata into AccessKit nodes.

## Usage

`Md3CorePlugin` registers `Md3A11yPlugin`. The plugin projects `Md3A11yMeta` onto foundation `SemanticsProperties`. The foundation sync stays the single AccessKit node writer.

## Options

- Roles: buttons, links, checkboxes, radio buttons and groups, switches, sliders, text inputs, and search boxes.
- More roles: tabs and tab panels, menus, lists, dialogs, headings, images, progress bars, loading spinners, tooltips, navigation landmarks, status regions, and generic containers. `Md3A11yRole` converts onto AccessKit roles.
- Fluent builders set labels, descriptions, disabled and selected flags, mutually-exclusive group membership, and expanded state.
- Builders also set `Md3A11yToggled` values, numeric ranges, value text, and live-region urgency (`Md3LiveRegion::Polite` or `Assertive`).
- Builders also set read-only state, text selection, character lengths, and semantic-container behaviour.

## Behaviour

Projection-owned properties carry `Md3A11yProjected`. Host-supplied `SemanticsProperties` are skipped. They stay host-owned.

### In the demo

- Three focusable controls in fixed order: `Save`, `Wi-Fi`, and a `Privacy` link. Plus a non-focusable disabled button.
- Each control has a live readout: role, label, description, toggled, live, disabled, selected, focused, and ring state, plus size and touch-target deficit.
- `Tab` moves focus. `Enter` or `Space` activates. For `Wi-Fi`, activation toggles its metadata and updates the status and live region.
- `Escape` dismisses the dialog overlay from a focused control. Pointer focus hides the ring until `Tab` resumes keyboard traversal.
- Action buttons trigger a polite live-region announcement. They toggle urgency to assertive. They open or close the overlay.

## Accessibility

The plugin enforces touch targets against the density-adjusted minimum (`MIN_TOUCH_TARGET_DP`, `48 dp`).

Keyboard traversal covers `Tab`, arrows, `Enter`, `Space`, and `Escape` through `resolve_keyboard_action` and `Md3KeyboardAction`. It emits `Md3KeyboardActivated` and `Md3KeyboardDismissed`. Order comes from `Md3FocusTraversal::with_order`.

The focus ring is keyboard-only. `Md3FocusRing` uses a `3 dp` stroke with a `2 dp` offset. `Md3FocusRingPolicy` hides the ring after pointer focus until keyboard traversal resumes.

## Limitations

Real screen-reader output depends on the platform's AccessKit integration. Host-owned semantics nodes stay untouched by the projection system.

## Interactive demo

<iframe src="../../demo/material/?sample=material-material-accessibility" title="Material Accessibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-material-accessibility)

## Try it

- Tab through `Save`, `Wi-Fi`, and `Privacy`. Press `Enter` or `Space` to activate each one. Watch each metadata readout update.
- Note the disabled button is skipped. The `Privacy` link shows a touch-target deficit.
- Click a control. Its focus ring hides until `Tab` restores it.
- Open the overlay. Press `Escape` from a focused control to dismiss it.
- Trigger the live region. Toggle its urgency.

## Minimal example

```rust
use bevy_ui_material::core::a11y::{
    Md3A11yMeta, Md3A11yPlugin, Md3A11yRole, Md3A11yToggled, Md3FocusRing, Md3LiveRegion,
};

let switch_meta = Md3A11yMeta::new(Md3A11yRole::Switch)
    .with_label("Wi-Fi")
    .with_toggled(Md3A11yToggled::True);
let status = Md3A11yMeta::new(Md3A11yRole::Status)
    .with_label("Settings saved")
    .with_live(Md3LiveRegion::Polite);
let _ring = Md3FocusRing::new();
let _plugin = Md3A11yPlugin;
let _ = (switch_meta, status);
```
