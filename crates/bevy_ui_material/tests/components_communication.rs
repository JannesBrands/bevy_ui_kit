//! Headless integration tests for the five Communication components.
//!
//! Everything runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, asset server, or GPU. The tests exercise the builder invariants, the
//! animation state machines, the FIFO snackbar queue, and the dismissal event.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::expect_used, clippy::float_cmp_const)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::test_app_with_communication;

use bevy::color::Color;
use bevy_ui_material::components::communication::{
    MAX_BADGE_LABEL_CHARS, Md3Badge, Md3BadgeState, Md3LoadingIndicator, Md3ProgressIndicator,
    Md3Snackbar, Md3SnackbarQueue, Md3Tooltip, WAVE_DURATION_SECS, WAVE_HEAD_DOT_DIAMETER_DP,
    WAVE_INDETERMINATE_FILL_DURATION_SECS, truncate_badge_label,
};
use bevy_ui_material::{Md3Theme, SemanticToken};

#[test]
fn badge_large_is_verbatim_and_count_truncates() {
    let dot = Md3Badge::small().build();
    assert!(dot.is_dot());
    assert_eq!(dot.label(), None);
    assert_eq!(dot.char_count(), 0);

    let count = Md3Badge::count(42).build();
    assert_eq!(count.label(), Some("42"));
    assert_eq!(count.char_count(), 2);

    let capped_count = Md3Badge::count(1_234).build();
    assert_eq!(capped_count.label(), Some("999+"));
    assert_eq!(capped_count.char_count(), MAX_BADGE_LABEL_CHARS);

    // `large(label)` is verbatim (Flutter's label is an arbitrary widget,
    // `badge.dart:159-162`); only the count path truncates.
    let long = Md3Badge::large("ABCDEF").build();
    assert_eq!(long.label(), Some("ABCDEF"));
    assert_eq!(long.char_count(), 6);

    let direct = Md3BadgeState::large("toolong");
    assert_eq!(direct.label(), Some("toolong"));

    assert_eq!(truncate_badge_label("AB"), "AB");
    assert_eq!(truncate_badge_label("ABCD"), "ABCD");
    assert_eq!(truncate_badge_label("ABCDE"), "ABC+");
}

#[test]
fn badge_uses_error_and_on_error_roles() {
    let app = test_app_with_communication();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    assert_eq!(Md3BadgeState::badge_color(&scheme), scheme.error);
    assert_eq!(Md3BadgeState::text_color(&scheme), scheme.on_error);
    assert_eq!(Md3BadgeState::badge_token(), SemanticToken::Error);
    assert_eq!(Md3BadgeState::text_token(), SemanticToken::OnError);
}

#[test]
fn linear_progress_supports_determinate_wavy_and_end_stop() {
    let state = Md3ProgressIndicator::linear()
        .determinate(0.4)
        .with_track_height(6.0)
        .wavy()
        .build();

    assert_eq!(state.value(), Some(0.4));
    assert_eq!(state.percent(), Some(40));
    assert_eq!(state.fill_fraction(), 0.4);
    assert_eq!(state.track_height_dp, 6.0);
    assert!(state.is_wavy());
    assert!((state.wave_amplitude_dp() - 3.0).abs() < f32::EPSILON);

    // Flutter's 2023 default paints no stop dot and no track gap
    // (`progress_indicator.dart:595`); the post-2023 style derives both.
    assert!(state.end_stop().is_none(), "2023 default has no stop dot");
    assert!(state.is_year2023());
    assert_eq!(state.effective_track_gap_dp(), 0.0);
    let modern = Md3ProgressIndicator::linear()
        .determinate(0.4)
        .year2023(false)
        .build();
    assert!(!modern.is_year2023());
    assert_eq!(modern.effective_track_gap_dp(), 4.0);
    let stop = modern.end_stop().expect("post-2023 style derives the stop");
    assert!((stop.offset_fraction - 1.0).abs() < f32::EPSILON);
    assert!(stop.diameter_dp >= 2.0);

    let flat = Md3ProgressIndicator::linear()
        .determinate(0.25)
        .flat()
        .build();
    assert!(!flat.is_wavy());
    assert_eq!(flat.wave_amplitude_dp(), 0.0);
}

#[test]
fn indeterminate_progress_animates_and_respects_reduced_motion() {
    let mut state = Md3ProgressIndicator::circular().indeterminate().build();

    assert!(state.is_indeterminate());
    assert_eq!(state.value(), None);
    assert_eq!(state.percent(), None);
    assert!(state.circular_sweep_radians() > 0.0);

    let initial_phase = state.phase;
    state.advance(0.5, false);
    assert!(state.phase > initial_phase);
    assert!(state.phase < 1.0);
    assert!(state.wave_phase > 0.0);

    state.advance(100.0, false);
    assert!(state.phase < 1.0);

    let mut reduced = Md3ProgressIndicator::linear().indeterminate().build();
    reduced.advance(10.0, true);
    assert!((reduced.phase - 0.25).abs() < f32::EPSILON);
    assert_eq!(reduced.wave_phase, 0.0);
}

/// Pins the Flutter gallery wavy semantics (`communication.dart:582,
/// 598-600,619-622,637-653`): a determinate track never animates its wave
/// phase and clips at its value, while an indeterminate track sweeps its
/// fill linearly `0.0..1.0` every 1400 ms inside the 1800 ms wave cycle and
/// wraps back to zero. The head dot is the 5 dp circle over the 4 dp track
/// dots.
#[test]
fn wavy_progress_freezes_when_determinate_and_sweeps_when_indeterminate() {
    assert_eq!(WAVE_HEAD_DOT_DIAMETER_DP, 5.0);
    assert_eq!(WAVE_INDETERMINATE_FILL_DURATION_SECS, 1.4);
    assert_eq!(WAVE_DURATION_SECS, 1.8);

    let mut determinate = Md3ProgressIndicator::linear()
        .determinate(0.65)
        .wavy()
        .build();
    for delta in [0.35, 1.4, 2.0] {
        determinate.advance(delta, false);
        assert_eq!(determinate.wave_phase, 0.0, "determinate wave phase frozen");
        assert_eq!(determinate.effective_wave_phase(), 0.0);
        assert_eq!(determinate.wave_fill_fraction(false), Some(0.65));
        assert_eq!(determinate.wave_fill_fraction(true), Some(0.65));
    }

    // Switching from a travelling indeterminate state to determinate resets
    // the wave to the static reference frame instead of freezing mid-travel.
    let mut switched = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .build();
    switched.advance(0.5, false);
    assert!(switched.wave_phase > 0.0);
    switched.set_value(0.65);
    switched.advance(0.5, false);
    assert_eq!(switched.wave_phase, 0.0);
    assert_eq!(switched.effective_wave_phase(), 0.0);
    assert_eq!(switched.wave_fill_fraction(false), Some(0.65));

    // Indeterminate value(t) follows the Flutter controller exactly: the
    // 1800 ms controller value is the wave phase, and the fill is
    // `(controller * 1800 / 1400) % 1`. Inside the first cycle that is a
    // clean 0.0..1.0 sweep every 1400 ms; in later cycles the same formula
    // repeats every 1800 ms (a full sweep in the first 1400 ms of each
    // cycle, then a partial 0.0..0.286 restart), instead of running on an
    // independent 1400 ms clock.
    let samples: [(f32, f32, f32); 6] = [
        // (elapsed secs, expected wave phase, expected fill)
        (0.35, 0.35 / 1.8, 0.25),
        (0.7, 0.7 / 1.8, 0.5),
        (1.05, 1.05 / 1.8, 0.75),
        (1.75, 1.75 / 1.8, 0.25),
        (
            2.0,
            (2.0 / 1.8) % 1.0,
            ((2.0 / 1.8) % 1.0 * (1.8 / 1.4)) % 1.0,
        ),
        (3.6, 0.0, 0.0),
    ];
    for (elapsed, expected_phase, expected_fill) in samples {
        let mut state = Md3ProgressIndicator::linear()
            .indeterminate()
            .wavy()
            .build();
        state.advance(elapsed, false);
        assert!(
            (state.effective_wave_phase() - expected_phase).abs() < 1e-3,
            "wave phase at {elapsed}s: {} vs {expected_phase}",
            state.effective_wave_phase()
        );
        let fill = state.wave_fill_fraction(false).expect("animated fill");
        assert!(
            (fill - expected_fill).abs() < 1e-3,
            "fill at {elapsed}s: {fill} vs {expected_fill}"
        );
    }

    // The wrap point itself lands back at the start of the sweep.
    let mut wrapped = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .build();
    wrapped.advance(WAVE_INDETERMINATE_FILL_DURATION_SECS, false);
    let fill = wrapped.wave_fill_fraction(false).expect("animated fill");
    assert!(
        fill < 1e-3 || (1.0 - fill) < 1e-3,
        "fill wraps at 1.4s, got {fill}"
    );
    assert!(
        (wrapped.effective_wave_phase() - 1.4 / 1.8).abs() < 1e-3,
        "wave phase does not wrap with the fill: {}",
        wrapped.effective_wave_phase()
    );

    // Reduced Motion: static phase and an unclipped (full) indeterminate fill.
    let mut reduced = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .build();
    reduced.advance(1.0, true);
    assert_eq!(reduced.wave_phase, 0.0);
    assert_eq!(reduced.effective_wave_phase(), 0.0);
    assert_eq!(reduced.wave_fill_fraction(true), None);
}

#[test]
fn progress_values_are_clamped_and_stop_can_be_hidden() {
    let state = Md3ProgressIndicator::linear()
        .determinate(4.5)
        .without_end_stop()
        .build();

    assert_eq!(state.value(), Some(1.0));
    assert_eq!(state.percent(), Some(100));
    assert!(state.end_stop().is_none());
}

/// Flutter only asserts a positive `minHeight` for the linear track
/// (`progress_indicator.dart:433-438`): a 40 dp height survives instead of
/// clamping to the former 24 dp ceiling, while invalid values repair.
#[test]
fn progress_track_height_has_no_upper_bound() {
    let tall = Md3ProgressIndicator::linear()
        .determinate(0.5)
        .with_track_height(40.0)
        .build();
    assert_eq!(tall.track_height_dp, 40.0);

    let mut state = tall;
    state.set_track_height(0.5);
    assert_eq!(state.track_height_dp, 0.5, "sub-1dp heights are legal too");
    state.set_track_height(f32::NAN);
    assert_eq!(
        state.track_height_dp, 4.0,
        "non-finite repairs to the default"
    );
    state.set_track_height(-3.0);
    assert_eq!(
        state.track_height_dp, 4.0,
        "non-positive repairs to the default"
    );
}

/// Flutter rounds the determinate percentage (`round()`,
/// `progress_indicator.dart:146-160`): 12.5 % publishes as 13, not 12.
#[test]
fn progress_percent_rounds_like_flutter() {
    let state = Md3ProgressIndicator::linear().determinate(0.125).build();
    assert_eq!(state.percent(), Some(13));
    let state = Md3ProgressIndicator::linear().determinate(0.124).build();
    assert_eq!(state.percent(), Some(12));
}

/// `with_size`/`with_stroke_width`/`with_track_gap` carry Flutter's circular
/// `constraints` minimum, `strokeWidth` and `trackGap`
/// (`progress_indicator.dart:1599-1605`); invalid values repair.
#[test]
fn progress_size_stroke_and_gap_overrides_repair() {
    let state = Md3ProgressIndicator::circular()
        .determinate(0.5)
        .with_size(48.0)
        .with_stroke_width(6.0)
        .year2023(false)
        .with_track_gap(8.0)
        .build();
    assert_eq!(state.effective_size_dp(), 48.0);
    assert_eq!(state.effective_stroke_width_dp(), 6.0);
    assert_eq!(state.effective_track_gap_dp(), 8.0);
    assert_eq!(state.size_dp, Some(48.0));

    let repaired = Md3ProgressIndicator::circular()
        .with_size(0.0)
        .with_stroke_width(f32::NAN)
        .build();
    assert_eq!(repaired.effective_size_dp(), 36.0);
    assert_eq!(repaired.effective_stroke_width_dp(), 4.0);
    assert_eq!(
        repaired.effective_track_gap_dp(),
        0.0,
        "the 2023 style never paints a gap"
    );
}

#[test]
fn loading_indicator_switches_variant_and_morphs_shapes() {
    let contained = Md3LoadingIndicator::contained().build();
    assert!(contained.is_contained());
    assert!(contained.is_active());

    let uncontained = Md3LoadingIndicator::uncontained().build();
    assert!(!uncontained.is_contained());

    let mut loading = Md3LoadingIndicator::uncontained().build();
    assert_eq!(loading.shape_index(), 0);
    loading.advance(0.5, false);
    assert_eq!(loading.shape_index(), 0, "still the first morph at 0.5 s");
    assert!(
        (loading.spring_progress() - 0.9947).abs() < 0.002,
        "spring at 0.5 s: {}",
        loading.spring_progress()
    );
    loading.advance(0.2, false);
    assert_eq!(loading.shape_index(), 1, "second morph after 650 ms");

    let mut reduced = Md3LoadingIndicator::contained().build();
    reduced.advance(0.5, true);
    assert_eq!(reduced.shape_index(), 0, "first shape under Reduced Motion");
    assert_eq!(reduced.spring_progress(), 0.0);
}

#[test]
fn snackbar_queue_is_fifo_with_actions_and_dismissal() {
    // Flutter derives `persist` from the action (`snack_bar.dart:303`)
    // independently of the duration: an action snackbar with a duration
    // still never expires unless `persist(false)` is explicit.
    let persisted = Md3Snackbar::new("Saved")
        .with_duration(2.0)
        .with_action("Undo")
        .build();
    assert!(persisted.is_persistent());
    assert_eq!(persisted.duration_secs, Some(2.0));
    assert_eq!(persisted.remaining_secs(), None);

    let mut queue = Md3SnackbarQueue::default();
    let first = queue.push(
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .persist(false)
            .with_duration(2.0),
    );
    let second = queue.push(Md3Snackbar::new("Offline").non_dismissive().persistent());

    assert_eq!(queue.len(), 2);
    assert!(!queue.is_empty());

    let current = queue.current().expect("first snackbar is visible");
    assert_eq!(current.id, first);
    assert_eq!(current.message, "Saved");
    assert_eq!(current.action(), Some("Undo"));
    assert!(current.is_dismissible());
    assert_eq!(current.remaining_secs(), Some(2.0));

    assert!(queue.advance_timer(1.0).is_none());
    let expired = queue.advance_timer(1.0).expect("timer expired");
    assert_eq!(expired.id, first);

    let current = queue.current().expect("second snackbar advanced");
    assert_eq!(current.id, second);
    assert!(!current.is_dismissible());
    assert!(current.is_persistent());
    assert_eq!(current.remaining_secs(), None);

    let dismissed = queue.dismiss(second).expect("second snackbar dismissed");
    assert_eq!(dismissed.message, "Offline");
    assert!(queue.is_empty());
}

#[test]
fn rich_tooltip_supports_title_text_actions_and_long_press() {
    let mut state = Md3Tooltip::rich("Keyboard shortcut", "Press Ctrl+S to save")
        .add_action("Learn more")
        .with_long_press_delay(0.3)
        .build();

    assert!(state.is_rich());
    assert_eq!(state.title(), Some("Keyboard shortcut"));
    assert_eq!(state.supporting_text(), "Press Ctrl+S to save");
    assert_eq!(state.actions().len(), 1);
    assert_eq!(state.actions()[0].label, "Learn more");

    assert!(!state.advance_long_press(0.2));
    assert!(state.advance_long_press(0.2));

    let untitled = Md3Tooltip::rich_without_title("Body only").build();
    assert!(untitled.is_rich());
    assert_eq!(untitled.title(), None);
    assert_eq!(untitled.supporting_text(), "Body only");

    let upgraded = Md3Tooltip::plain("Body").with_title("Title").build();
    assert!(upgraded.is_rich());
    assert_eq!(upgraded.title(), Some("Title"));
    assert_eq!(upgraded.supporting_text(), "Body");
}

#[test]
fn tooltip_and_snackbar_use_their_semantic_roles() {
    let app = test_app_with_communication();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Changed pin (old: `scheme.inverse_surface`, opaque): Flutter's plain
    // tooltip decoration is grey 700 at 0.9 alpha in light mode
    // (`Color(0xe6616161)`, `material/tooltip.dart`), not the inverseSurface
    // token. The snackbar below keeps the opaque token.
    assert_eq!(
        bevy_ui_material::components::communication::Md3TooltipState::surface_color(&scheme),
        Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3TooltipState::plain_background_color(
            &scheme
        ),
        Color::srgba_u8(0x61, 0x61, 0x61, 0xE6)
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3TooltipState::text_color(&scheme),
        Color::WHITE,
        "light plain tooltip text is Colors.white, not inverseOnSurface"
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3SnackbarEntry::container_color(&scheme),
        scheme.inverse_surface
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3SnackbarEntry::text_color(&scheme),
        scheme.inverse_on_surface
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3SnackbarEntry::action_color(&scheme),
        scheme.inverse_primary
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3SnackbarEntry::container_token(),
        SemanticToken::InverseSurface
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3TooltipState::surface_token(),
        SemanticToken::SurfaceContainer
    );
    assert_eq!(
        bevy_ui_material::components::communication::Md3TooltipState::supporting_text_token(),
        SemanticToken::OnSurfaceVariant
    );
}
