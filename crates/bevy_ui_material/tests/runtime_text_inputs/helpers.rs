//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use super::common::{current_theme, keyboard_input};
use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusedInput;
use bevy::math::{Rect, Vec2};
use bevy::picking::pointer::{Location, PointerId};
use bevy::text::TextFont;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_material::components::text_inputs::{
    Md3Autocomplete, Md3TextFieldNotchSegment, Md3TextFieldState,
};

/// Returns the laid-out rect of `entity` in logical pixels.
pub(crate) fn rect_of(app: &App, entity: Entity) -> Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    Rect::from_center_size(centre, computed.size() * inverse)
}

/// Installs the bundled font synchronously so text shapes during layout.
pub(crate) fn install_bundled_font(app: &mut App) {
    use bevy::asset::AssetId;
    use bevy::text::Font;
    let bytes = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec();
    let _ = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .insert(AssetId::default(), Font::from_bytes(bytes.clone()));
    let inter = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(bytes));
    app.world_mut()
        .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
}

pub(crate) fn attach_font(app: &mut App, entity: Entity) {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let mut text_font = app
        .world()
        .get::<TextFont>(entity)
        .expect("font component")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(entity).insert(text_font);
}

/// Returns the notch segment entities and rects sorted by laid-out x.
pub(crate) fn notch_segments(app: &App, field: Entity) -> Vec<(Entity, Rect)> {
    let mut segments: Vec<(Entity, Rect)> = super::descendants(app, field)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3TextFieldNotchSegment>()
                .is_some()
        })
        .map(|entity| (entity, rect_of(app, entity)))
        .collect();
    segments.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x));
    segments
}

/// Types into the inner field and fires the text-changed event.
pub(crate) fn type_text(app: &mut App, field: Entity, text: &str) {
    let changed = {
        let mut field_state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        field_state.set_value(field, text.to_owned())
    };
    if let Some(changed) = changed {
        app.world_mut().trigger(changed);
    }
    app.update();
}

pub(crate) fn pointer_of(id: PointerId, position: Vec2) -> bevy::picking::events::Pointer {
    bevy::picking::events::Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

pub(crate) fn spawn_autocomplete(app: &mut App) -> Entity {
    let parent = app.world_mut().spawn_empty().id();
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3Autocomplete::new("Fruit")
        .options(["Apple", "Apricot", "Banana"])
        .spawn(&mut commands, parent, &theme)
}

/// Presses `key_code` through the field's `FocusedInput` observer
/// path (the headless equivalent of the dispatched key).
pub(crate) fn press_key(app: &mut App, field: Entity, key_code: KeyCode, logical: Key) {
    app.world_mut().trigger(FocusedInput::new(
        field,
        keyboard_input(key_code, logical),
        Entity::PLACEHOLDER,
    ));
    app.update();
}
