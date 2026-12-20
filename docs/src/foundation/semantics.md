# Semantics

`Semantics` is the foundation widget for adding accessibility metadata to a UI subtree. Wrap children with `Semantics::new(SemanticsProperties::new(role))` and chain fluent setters such as `label`, `description`, `value`, `numeric_range`, `disabled`, `checked`, `selected`, `expanded`, `live`, `heading_level`, `link_url`, `read_only`, `tooltip`, `required`, `invalid`, `language`, `controls`, `hint`, and `custom_action`; presets `SemanticsProperties::slider(label, value, min, max)` and `SemanticsProperties::text_field(label)` set their role flags and ranged or text defaults. The builder attaches the properties to the entity and inserts a generated AccessKit `AccessibilityNode` from `to_accesskit_node()`. Mirroring Flutter's annotation widget, `Semantics::new` defaults to `container: false` (properties merge upward into the nearest boundary) unless you call `.container(true)` for a standalone node; `SemanticsProperties::new` keeps `container: true` for direct component use.

`UiFoundationPlugin` registers the sync systems and action handler. `sync_semantics_properties_system` publishes role, label, value, flags, bounds, and text direction while preserving hidden markers from exclusion or merging, and removing the properties removes the synced node. Advertised actions depend on role and state: interactive roles get `Click` and `Focus` while enabled, ranged controls add `Increment`, `Decrement`, and `SetValue` (progress indicators do not), text fields add selection and replace/SetValue actions with edits withheld when read-only, `expanded` advertises exactly one of `Expand` or `Collapse`, custom actions add `CustomAction`, and `ScrollIntoView` is always present; disabled or `block_user_actions` nodes withhold user actions except focus and scrolling. The form bridge mirrors `FormFieldState` changes into semantics. The demo shows an annotated `Storage card`, a `Volume` slider, a `Display name` field, and a native button; `Inspect semantics tree` reads each target's properties and node entries, and action buttons mutate the slider and field.

Accessibility sync is gated in windowed apps until assistive technology requests it; headless hosts keep syncing. AccessKit exposes only a subset of Flutter properties — `current_length`, `max_length`, `error_hint`, and `counter_text` are data-only, and `hint` maps to the state description — and `Semantics` implements no widget behavior or focus feedback.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-semantics" title="Semantics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-semantics)

## Try it

Press `Increment action` or `Decrement action` to step `Volume` by 10 within 0–100 and watch the slider visual and its property value update, or press `Set value action` to change `Display name` to `Grace Hopper`. Click the native button to trigger its `Activate` observer, then press `Inspect semantics tree` to read the role, label, value, description, hint, disabled flag, and `AccessibilityNode` state for the annotation, slider, text field, and button (whose missing properties are reported as `properties=(none, Bevy widget role)`).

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
