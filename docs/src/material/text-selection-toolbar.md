# Text Selection Toolbar

`Md3TextSelectionToolbar` renders the compact Material text-selection action pill with a 44 dp height, 22 dp corner radius, surface fill, and 1 dp elevation. Create it with `Md3TextSelectionToolbar::new()`, which includes every `Md3TextSelectionAction` in Flutter order — `Cut`, `Copy`, `Paste`, and `SelectAll`. Replace it with `.actions([...])` to set your own order, or filter it for a field's capabilities with `.retaining_allowed_with(TextSelectionPolicy)`, which drops actions the policy refuses (Copy and Cut disappear when obscured). `.spawn(parent, theme)` places the toolbar below a `ChildSpawnerCommands` and returns the toolbar entity; `.spawn_anchored(commands, parent, anchor, owner, theme, gap_dp)` wraps it in an `OverlayPortal` anchored above `anchor` and linked to `owner` through `Md3AnchoredSelectionToolbar`.

The anchored form starts closed and opens while the owner's `Md3TextFieldState` has an allowed, enabled selection. Each action is a real `bevy_ui_widgets::Button` with localized text and a focus ring, so pointer clicks and keyboard activation both report `Md3TextSelectionActionRequested { entity: toolbar, action }` on the toolbar entity. The toolbar is backend-neutral: it never edits the field, touches the clipboard, or applies the action itself, so host code must observe that event and perform the action. `Md3TextField` can spawn a policy-filtered anchored toolbar automatically with `.selection_toolbar(true)`, and `.selection_handles(true)` adds draggable selection handles on top of that; both remain opt-in and default off. The demo shows standalone full and restricted rows plus anchored toolbars on an editable note and an obscured password, with host-applied actions on a sample-local clipboard, status readouts, and Select first word and Collapse selection controls.

Button paddings mirror Material's 14.5 dp end and 9.5 dp inner spacing, labels localize from `Md3Theme::locale`, and the toolbar exposes a named region with button semantics for each action. Hosts embedding a toolbar outside the anchored helper own positioning, overflow, and magnifier behavior, and anchored portals need a parent stacking context above neighboring content.

## Interactive demo

<iframe src="../../demo/material/?sample=material-text-selection-toolbar" title="Text Selection Toolbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-text-selection-toolbar)

## Try it

Click the action buttons in the standalone Full action set (Cut, Copy, Paste, Select all) and Restricted action set (Copy, Select all); because these toolbars have no field owner, the status pill reports "Toolbar requested ..." without editing any text. In the Note field, select text by dragging or press Select first word to open the anchored toolbar above the selection, then choose Cut, Copy, Paste, or Select all and watch the sample apply the action to the note and its sample-local clipboard; the status pill reports outcomes such as an empty clipboard. Observe the obscured Password field's filtered toolbar, which keeps only Paste and Select all, and use Collapse selection to clear the note selection and close its anchored toolbar. Move focus with Tab and activate a button with Enter or Space to confirm the same request fires from the keyboard, and observe the focus ring and button spacing as focus moves across the pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::text_inputs::{
    Md3TextSelectionAction, Md3TextSelectionToolbar,
};
use bevy_ui_material::Md3Theme;

fn spawn_selection_toolbar(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    commands.entity(parent).with_children(|parent| {
        Md3TextSelectionToolbar::new()
            .actions([
                Md3TextSelectionAction::Cut,
                Md3TextSelectionAction::Copy,
                Md3TextSelectionAction::Paste,
                Md3TextSelectionAction::SelectAll,
            ])
            .spawn(parent, &theme);
    });
}
```
