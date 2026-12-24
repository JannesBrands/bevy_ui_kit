# Text Selection Toolbar

`Md3TextSelectionToolbar` renders the compact Material text-selection action pill. Use it for `Cut`, `Copy`, `Paste`, and `SelectAll` actions on selected text.

## Usage

Create it with `Md3TextSelectionToolbar::new()`. It includes every `Md3TextSelectionAction` in Flutter order: `Cut`, `Copy`, `Paste`, and `SelectAll`.

Call `.spawn(parent, theme)` to place the toolbar below a `ChildSpawnerCommands`. It returns the toolbar entity.

Or call `.spawn_anchored(commands, parent, anchor, owner, theme, gap_dp)`. It wraps the toolbar in an `OverlayPortal`. The portal anchors above `anchor` and links to `owner` through `Md3AnchoredSelectionToolbar`.

## Options

| Method | Effect |
|---|---|
| `Md3TextSelectionToolbar::new()` | All actions in Flutter order |
| `.actions([...])` | Replace actions and their order |
| `.retaining_allowed_with(TextSelectionPolicy)` | Drop actions the policy refuses |
| `.spawn(parent, theme)` | Place below `ChildSpawnerCommands`; return the entity |
| `.spawn_anchored(commands, parent, anchor, owner, theme, gap_dp)` | Anchored portal above `anchor` |
| `.selection_toolbar(true)` | Auto-spawn a policy-filtered anchored toolbar |
| `.selection_handles(true)` | Add draggable selection handles |

`Copy` and `Cut` disappear when obscured. Both field options are opt-in and default off.

## Behaviour

### Appearance

- Height: `44 dp`. Corner radius: `22 dp`.
- Fill: surface. Elevation: `1 dp`.
- Button paddings mirror Material `14.5 dp` end spacing and `9.5 dp` inner spacing.
- Labels localize from `Md3Theme::locale`.

### Anchored toolbar

- The anchored form starts closed.
- It opens while the owner `Md3TextFieldState` has an allowed, enabled selection.
- `Md3TextField` can spawn a policy-filtered anchored toolbar automatically.

### Events

Each action is a real `bevy_ui_widgets::Button` with localized text and a focus ring. A standalone toolbar reports `Md3TextSelectionActionRequested { entity: toolbar, action }` on the toolbar entity for pointer clicks and keyboard activation. It never edits a field and never touches the clipboard. Host code must observe the event and perform the action.

An anchored toolbar applies the action to its field and does not report it. The field keeps the focus, so the buttons of an anchored toolbar are not tab stops. As in Flutter, the toolbar closes after an action, but stays open after `SelectAll` on mobile platforms. An app without Bevy's `Clipboard` resource gets the event instead.

## Accessibility

- The toolbar exposes a named region.
- Each action has button semantics.
- The focus ring shows keyboard focus.
- In a standalone toolbar, keyboard activation fires the same request as a pointer click.

## Limitations

- Hosts that embed a toolbar outside the anchored helper own positioning, overflow, and magnifier behaviour.
- Anchored portals need a parent stacking context above neighboring content.

## Interactive demo

<iframe src="../../demo/material/?sample=material-text-selection-toolbar" title="Text Selection Toolbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-text-selection-toolbar)

## Try it

- The demo shows standalone full and restricted rows.
- It also shows anchored toolbars on an editable note and an obscured password.
- Click actions in the standalone Full action set (`Cut`, `Copy`, `Paste`, `Select all`).
- Click actions in the Restricted action set (`Copy`, `Select all`).
- These toolbars have no field owner. The status pill reports "Toolbar requested ..." without editing text.
- In the Note field, drag to select text. Or press `Select first word`.
- The anchored toolbar opens above the selection.
- Choose `Cut`, `Copy`, `Paste`, or `Select all`.
- Watch the sample apply the action to the note and its sample-local clipboard.
- Read outcomes in the status pill, such as an empty clipboard.
- Observe the obscured Password field. Its toolbar keeps only `Paste` and `Select all`.
- Use `Collapse selection` to clear the note selection and close its toolbar.
- Move focus with `Tab`. Activate a button with `Enter` or `Space`.
- Confirm the same request fires from the keyboard.
- Observe the focus ring and button spacing as focus moves across the pill.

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
