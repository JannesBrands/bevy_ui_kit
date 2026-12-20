# Material Accessibility

Material widgets carry declarative accessibility metadata in `Md3A11yMeta`. `Md3A11yRole` covers buttons, links, checkboxes, radio buttons and groups, switches, sliders, text inputs, search boxes, tabs and tab panels, menus, lists, dialogs, headings, images, progress bars, loading spinners, tooltips, navigation landmarks, status regions, and generic containers, and converts onto AccessKit roles. Fluent builders set labels, descriptions, disabled and selected flags, mutually-exclusive group membership, expanded state, `Md3A11yToggled` values, numeric ranges, value text, live-region urgency (`Md3LiveRegion::Polite` or `Assertive`), read-only state, text selection, character lengths, and semantic-container behaviour.

`Md3CorePlugin` registers `Md3A11yPlugin`, which projects `Md3A11yMeta` onto foundation `SemanticsProperties`; the foundation sync remains the single AccessKit node writer. Projection-owned properties carry `Md3A11yProjected`, while host-supplied `SemanticsProperties` are skipped and stay host-owned. The plugin also runs touch-target enforcement against the density-adjusted minimum (`MIN_TOUCH_TARGET_DP`, `48 dp`), keyboard traversal for Tab, arrows, Enter, Space, and Escape (`resolve_keyboard_action`, `Md3KeyboardAction`, `Md3KeyboardActivated`, `Md3KeyboardDismissed`, `Md3FocusTraversal::with_order`), and the keyboard-only focus ring. `Md3FocusRing` uses a `3 dp` stroke with a `2 dp` offset; `Md3FocusRingPolicy` hides it after pointer focus until keyboard traversal resumes.

The demo renders three focusable controls in a fixed traversal order (`Save`, `Wi-Fi`, and a `Privacy` link) plus a non-focusable disabled button, and shows a live readout for each with role, label, description, toggled/live/disabled/selected/focused/ring state, size, and touch-target deficit. Tab moves focus, Enter or Space activates (toggling Wi-Fi metadata and updating the status/live region), Escape dismisses the dialog overlay from a focused control, and pointer focus hides the ring until Tab resumes keyboard traversal; action buttons trigger a polite live-region announcement, toggle urgency to assertive, and open or close the overlay. Real screen-reader output depends on the platform's AccessKit integration, and host-owned semantics nodes are left untouched by the projection system.

## Interactive demo

<iframe src="../../demo/material/?sample=material-material-accessibility" title="Material Accessibility interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-material-accessibility)

## Try it

Tab through `Save`, `Wi-Fi`, and `Privacy` and press Enter or Space to activate them, watching each metadata readout update; the disabled button is skipped and the privacy link shows a touch-target deficit. Click a control to hide its focus ring until Tab restores it, open the overlay and press Escape from a focused control to dismiss it, then trigger the live region and toggle its urgency.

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
