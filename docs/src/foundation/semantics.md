# Semantics

`Semantics` adds accessibility metadata to a UI subtree. Wrap children with it when a control needs a name, a value, or extra state for assistive technology. It attaches the properties to the entity and inserts a generated AccessKit node.

## Usage

Wrap children with `Semantics::new(SemanticsProperties::new(role))`. Chain fluent setters on the properties, then spawn the widget. The builder inserts a generated AccessKit `AccessibilityNode` from `to_accesskit_node()`.

Presets set common cases for you. `SemanticsProperties::slider(label, value, min, max)` sets the slider role flags and a ranged value. `SemanticsProperties::text_field(label)` sets the text field role flags and defaults.

By default, `Semantics::new` sets `container: false`. The properties then merge upward into the nearest boundary. Call `.container(true)` for a standalone node. `SemanticsProperties::new` keeps `container: true` for direct component use.

## Options

Set these on `SemanticsProperties`:

- Name, text, and state: `label`, `description`, `value`, `numeric_range`, `hint`, `tooltip`, `language`.
- Boolean state: `disabled`, `checked`, `selected`, `expanded`, `live`, `read_only`, `required`, `invalid`.
- Structure and links: `heading_level`, `link_url`, `controls`, `custom_action`.
- Boundary: `container(true)` on the `Semantics` builder makes a standalone node.

## Behaviour

`UiFoundationPlugin` registers the sync systems and the action handler. The `sync_semantics_properties_system` publishes the role, label, value, flags, bounds, and text direction. It preserves hidden markers from exclusion or merging. Removing the properties removes the synced node.

The form bridge mirrors `FormFieldState` changes into semantics. The demo shows an annotated `Storage card`, a `Volume` slider, a `Display name` field, and a native button. **Inspect semantics tree** reads each target's properties and node entries.

### Advertised actions

Advertised actions depend on the role and state:

- Interactive roles get `Click` and `Focus` while enabled.
- Ranged controls add `Increment`, `Decrement`, and `SetValue`. Progress indicators do not add them.
- Text fields add selection and replace/`SetValue` actions. Edits are withheld when read-only.
- `expanded` advertises exactly one of `Expand` or `Collapse`.

Custom actions add `CustomAction`. `ScrollIntoView` is always present. Disabled nodes advertise only `ScrollIntoView`. Nodes with `block_user_actions` keep `Focus` for interactive roles, plus `ScrollIntoView`.

## Accessibility

Sync is gated in windowed apps until assistive technology requests it. Headless hosts keep syncing. This widget implements no behaviour and no focus feedback of its own.

AccessKit carries only a subset of the Flutter properties. `current_length`, `max_length`, `error_hint`, and `counter_text` are data-only. The `hint` maps to the state description.

## Limitations

- `Semantics` adds metadata only. It implements no widget behaviour and no focus feedback.
- Four properties above stay data-only, because AccessKit has no carrier for them.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-semantics" title="Semantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-semantics)

## Try it

- Press `Increment action` or `Decrement action` to step `Volume` by `10` within `0–100`. Watch the slider visual and its property value update.
- Press `Set value action` to change `Display name` to `Grace Hopper`.
- Click the native button to trigger its `Activate` observer.
- Press `Inspect semantics tree` to read the role, label, value, description, hint, disabled flag, and `AccessibilityNode` state for the annotation, slider, and text field. The button has no properties; it is reported as `properties=(none, Bevy widget role)`.

## Minimal example

```rust
use accesskit::Role;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_ui(mut commands: Commands) {
    Semantics::new(
        SemanticsProperties::new(Role::Button)
            .label("Save changes")
            .description("Writes the current draft")
            .disabled(false),
    )
    .container(true)
    .child(UiText::new("Save"))
    .spawn_into(&mut commands, None);

    commands.spawn((
        Node::default(),
        SemanticsProperties::slider("Volume", 0.75, 0.0, 1.0),
    ));
}
```
