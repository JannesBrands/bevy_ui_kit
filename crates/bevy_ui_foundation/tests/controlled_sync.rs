//! Integration tests for the controlled-native bridge helper
//! ([`bevy_ui_foundation::controlled_sync`]).

// Integration tests assert on reconciled state: unwraps and assertion
// failures here are test failures, not production panics.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use bevy::prelude::*;
use bevy_ui_foundation::controlled_sync::{ControlledOutcome, ControlledSync, reconcile};

#[test]
fn no_consensus_both_sides_equal_is_unchanged_and_sets_consensus() {
    // WP-17/REA-01: with no agreement yet, both sides already holding the
    // same value is agreement, not a native lead — the outcome is
    // `Unchanged` (no caller-side value comparison needed for events) and
    // the consensus is still established.
    let mut sync = ControlledSync::new();
    let outcome = reconcile(Some(&1), &1, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Unchanged(1));
    assert_eq!(sync.last_agreed(), Some(&1));
}

#[test]
fn no_consensus_native_differs_from_own_native_wins() {
    // First adoption: an external native set before any agreement counts
    // as a native change even when the own side holds another value.
    let mut sync = ControlledSync::new();
    let outcome = reconcile(Some(&2), &1, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Native(2));
    assert_eq!(sync.last_agreed(), Some(&2));
}

#[test]
fn consensus_native_unchanged_own_changed_own_wins() {
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(Some(&1), &2, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Own(2));
    assert_eq!(sync.last_agreed(), Some(&2));
}

#[test]
fn consensus_native_changed_own_unchanged_native_wins() {
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(Some(&2), &1, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Native(2));
    assert_eq!(sync.last_agreed(), Some(&2));
}

#[test]
fn both_changed_disagreeing_native_wins() {
    // Cupertino-checkbox priority (WP-17/REA-01): when both sides moved
    // away from the consensus to disagreeing values, the native side
    // leads — unconditionally, without proposal counting.
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(Some(&2), &3, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Native(2));
    assert_eq!(sync.last_agreed(), Some(&2));
}

#[test]
fn both_moved_to_same_value_is_unchanged_and_advances_consensus() {
    // WP-17/REA-01: both sides moved to the same value — no leader, no
    // event-worthy change, but the consensus still advances so the next
    // reconcile is a plain no-op.
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(Some(&2), &2, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Unchanged(2));
    assert_eq!(sync.last_agreed(), Some(&2));

    let follow_up = reconcile(Some(&2), &2, &mut sync);
    assert_eq!(follow_up, ControlledOutcome::Unchanged(2));
}

#[test]
fn unchanged_reconcile_leaves_consensus_untouched() {
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(Some(&1), &1, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Unchanged(1));
    assert_eq!(sync.last_agreed(), Some(&1));
}

#[test]
fn adopt_reset_and_adopted_constructor_semantics() {
    // `adopted()` is the spawn-time constructor form (WP-17/REA-01): it
    // starts the marker at the agreed value, exactly like `new` + `adopt`.
    let mut sync = ControlledSync::adopted(4);
    assert_eq!(sync.last_agreed(), Some(&4));
    sync.adopt(5);
    assert_eq!(sync.last_agreed(), Some(&5));
    sync.reset();
    assert_eq!(sync.last_agreed(), None);
    // After reset the next native value is a first adoption again.
    let outcome = reconcile(Some(&9), &6, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Native(9));
}

#[test]
fn native_absent_own_changed_own_wins() {
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(None, &2, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Own(2));
    assert_eq!(sync.last_agreed(), Some(&2));
}

#[test]
fn native_absent_own_is_consensus_unchanged() {
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let outcome = reconcile(None, &1, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Unchanged(1));
    assert_eq!(sync.last_agreed(), Some(&1));
}

#[test]
fn native_absent_no_consensus_own_adopted() {
    let mut sync = ControlledSync::new();
    let outcome = reconcile(None, &7, &mut sync);
    assert_eq!(outcome, ControlledOutcome::Own(7));
    assert_eq!(sync.last_agreed(), Some(&7));
}

#[test]
fn after_own_result_follow_up_reconcile_is_unchanged() {
    // Exactly-once: once the own change is written back and adopted as the
    // consensus, the next reconcile with both sides at that value is a
    // no-op instead of re-reporting the own change.
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let first = reconcile(Some(&1), &2, &mut sync);
    assert_eq!(first, ControlledOutcome::Own(2));
    let second = reconcile(Some(&2), &2, &mut sync);
    assert_eq!(second, ControlledOutcome::Unchanged(2));
    assert_eq!(sync.last_agreed(), Some(&2));
}

#[test]
fn after_native_result_follow_up_reconcile_is_unchanged() {
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let first = reconcile(Some(&2), &1, &mut sync);
    assert_eq!(first, ControlledOutcome::Native(2));
    // Caller writes the own state to 2; the next reconcile is a no-op.
    let second = reconcile(Some(&2), &2, &mut sync);
    assert_eq!(second, ControlledOutcome::Unchanged(2));
}

#[test]
fn outcome_accessors_report_the_leading_side() {
    let native = ControlledOutcome::Native(1);
    assert!(native.is_native());
    assert!(!native.is_own());
    assert!(!native.is_unchanged());
    assert_eq!(native.value(), &1);

    let own = ControlledOutcome::Own(2);
    assert!(own.is_own());
    assert!(!own.is_native());
    assert!(!own.is_unchanged());
    assert_eq!(own.value(), &2);

    let unchanged = ControlledOutcome::Unchanged(3);
    assert!(unchanged.is_unchanged());
    assert!(!unchanged.is_native());
    assert!(!unchanged.is_own());
    assert_eq!(unchanged.value(), &3);
}

#[test]
fn works_with_clone_only_values() {
    let mut sync = ControlledSync::new();
    sync.adopt(String::from("on"));
    let outcome = reconcile(Some(&String::from("off")), &String::from("on"), &mut sync);
    assert_eq!(outcome, ControlledOutcome::Native(String::from("off")));
    assert_eq!(sync.last_agreed().map(String::as_str), Some("off"));
}

#[derive(Component)]
struct OwnValue(i32);

#[derive(Component)]
struct NativeValue(i32);

#[test]
fn controlled_sync_as_component_reconciles_via_query() {
    let mut world = World::new();
    let mut sync = ControlledSync::new();
    sync.adopt(1);
    let entity = world.spawn((sync, NativeValue(1), OwnValue(2))).id();

    let mut query = world.query::<(&mut ControlledSync<i32>, &NativeValue, &OwnValue)>();
    let mut outcomes = Vec::new();
    for (mut sync, native, own) in query.iter_mut(&mut world) {
        outcomes.push(reconcile(Some(&native.0), &own.0, &mut sync));
    }

    assert_eq!(outcomes, vec![ControlledOutcome::Own(2)]);
    let sync = world
        .get::<ControlledSync<i32>>(entity)
        .expect("spawned sync");
    assert_eq!(sync.last_agreed(), Some(&2));
}
