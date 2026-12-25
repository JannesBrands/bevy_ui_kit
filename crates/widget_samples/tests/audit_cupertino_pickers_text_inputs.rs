//! Sample-level audit regression test for batch 31, CUP-P03-3:
//! every timer picker spawned by the `cupertino-cupertinotimerpicker`
//! sample must display the duration it reports. The Ms picker used
//! to start at 125 s with 5-minute steps, so its minute wheel showed
//! "00" while the readout and state claimed 2:05 (125 s).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(feature = "runtime-cupertino")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::time::{Time, TimeUpdateStrategy};
use bevy_ui_cupertino::{
    CupertinoFoundationsPlugin, CupertinoIconFontOverride, CupertinoPickersPlugin,
    CupertinoTextInputsPlugin, CupertinoThemeData, CupertinoTimerColumn, CupertinoTimerPickerMode,
    CupertinoTimerPickerState,
};
use widget_samples::runtime::{SampleContext, SampleEnv};

fn sample_app(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::input_focus::InputFocusPlugin,
        bevy::input_focus::InputDispatchPlugin,
        bevy::text::TextPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        CupertinoFoundationsPlugin,
        CupertinoPickersPlugin,
        CupertinoTextInputsPlugin,
    ));
    app.add_message::<bevy::input::mouse::MouseWheel>();
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    // The samples' ensure_icon_font path loads through the asset
    // server; register a dummy override handle as the real runtime
    // does so no asset IO happens headlessly.
    let font_handle = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(vec![0_u8; 4]));
    app.insert_resource(CupertinoIconFontOverride(font_handle));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(std::time::Duration::from_secs(60));

    let env = SampleEnv {
        sample: Some(route.to_owned()),
        theme: None,
        reduced_motion: false,
    };
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let parent = app.world_mut().spawn(Node::default()).id();
    #[cfg(feature = "runtime-material")]
    let md3_theme = bevy_ui_material::Md3Theme::default();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            cupertino_theme: &theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "route {route} spawns"
        );
    }
    app.world_mut().flush();
    app.update();
    app.update();
    app
}

/// Duration reconstructed from the *displayed* (selected) row of
/// each visible column, parsed from the column labels the wheels
/// actually paint.
fn displayed_duration(state: &CupertinoTimerPickerState) -> u32 {
    let columns: &[CupertinoTimerColumn] = match state.mode() {
        CupertinoTimerPickerMode::Hms => &[
            CupertinoTimerColumn::Hour,
            CupertinoTimerColumn::Minute,
            CupertinoTimerColumn::Second,
        ],
        CupertinoTimerPickerMode::Hm => &[CupertinoTimerColumn::Hour, CupertinoTimerColumn::Minute],
        CupertinoTimerPickerMode::Ms => {
            &[CupertinoTimerColumn::Minute, CupertinoTimerColumn::Second]
        }
        _ => panic!("unknown timer mode"),
    };
    let mut total = 0_u32;
    for column in columns {
        let index = state.selected_index(*column).expect("selected row");
        let label = &state.column_labels(*column)[index];
        let value: u32 = label.parse().expect("numeric column label");
        total += match column {
            CupertinoTimerColumn::Hour => value * 3_600,
            CupertinoTimerColumn::Minute => value * 60,
            CupertinoTimerColumn::Second => value,
            _ => panic!("unknown timer column"),
        };
    }
    total
}

#[test]
fn audit_p03_sample_timer_pickers_display_their_duration() {
    let mut app = sample_app("cupertino-cupertinotimerpicker");
    let world = app.world_mut();
    let mut query = world.query::<&CupertinoTimerPickerState>();
    let states: Vec<CupertinoTimerPickerState> = query.iter(world).cloned().collect();
    assert_eq!(states.len(), 3, "sample spawns Hms, Hm, and Ms pickers");

    let mut saw_ms = false;
    for state in &states {
        if state.mode() == CupertinoTimerPickerMode::Ms {
            saw_ms = true;
        }
        assert_eq!(
            displayed_duration(state),
            state.duration_secs(),
            "{:?} picker displays a different duration than it reports \
             (minute={} second={} minute_interval={} second_interval={}) — audit P03-3",
            state.mode(),
            state.minute(),
            state.second(),
            state.minute_interval(),
            state.second_interval(),
        );
    }
    assert!(saw_ms);

    // The hardcoded readout text under the Ms picker must agree with
    // the Ms state duration as well.
    let ms_duration = states
        .iter()
        .find(|state| state.mode() == CupertinoTimerPickerMode::Ms)
        .map(CupertinoTimerPickerState::duration_secs)
        .expect("Ms state");
    let mut texts = world.query::<&Text>();
    let readout_matches = texts.iter(world).any(|text| {
        text.0
            == format!(
                "Timer: {}:{:02} ({} s)",
                ms_duration / 60,
                ms_duration % 60,
                ms_duration
            )
    });
    assert!(
        readout_matches,
        "sample readout must show the Ms duration {ms_duration} s in `Timer: M:SS (N s)` form"
    );
    let _: Entity = Entity::PLACEHOLDER;
}

/// The login of the text field page is one autofill group. Sign In removes
/// it, and Sign Out brings an empty one.
#[test]
fn the_login_is_an_autofill_group() {
    use bevy_ui_cupertino::{CupertinoActivated, CupertinoButton, CupertinoTextFieldState};
    use bevy_ui_foundation::{AutofillGroup, AutofillHint, AutofillHints};

    let mut app = sample_app("cupertino-cupertinotextfield");
    let texts = |app: &mut App, content: &str| -> Vec<Entity> {
        let world = app.world_mut();
        (world.query::<(Entity, &Text)>().iter(world))
            .filter(|(_, text)| text.0 == content)
            .map(|(entity, _)| entity)
            .collect()
    };
    let fields = |app: &mut App| -> Vec<Vec<(Entity, AutofillHint)>> {
        let world = app.world_mut();
        (world
            .query_filtered::<&Children, With<AutofillGroup>>()
            .iter(world))
        .map(|group| {
            (group.iter())
                .filter_map(|field| Some((field, world.get::<AutofillHints>(field)?.0[0])))
                .collect()
        })
        .collect()
    };
    let press = |app: &mut App, label: &str| {
        let mut entity = texts(app, label)[0];
        while app.world().get::<CupertinoButton>(entity).is_none() {
            entity = app.world().get::<ChildOf>(entity).expect("button").parent();
        }
        app.world_mut().trigger(CupertinoActivated { entity });
        app.world_mut().flush();
        app.update();
    };

    let login = fields(&mut app).remove(0);
    let hints: Vec<_> = login.iter().map(|(_, hint)| *hint).collect();
    assert_eq!(hints, [AutofillHint::Username, AutofillHint::Password]);
    (app.world_mut()
        .get_mut::<CupertinoTextFieldState>(login[0].0))
    .expect("state")
    .set_value("ada");
    press(&mut app, "Sign In");
    assert!(fields(&mut app).is_empty());
    assert_eq!(texts(&mut app, "Signed in as ada").len(), 1);

    press(&mut app, "Sign Out");
    assert_eq!(fields(&mut app).len(), 1);
    assert!(texts(&mut app, "Signed in as ada").is_empty());
}
