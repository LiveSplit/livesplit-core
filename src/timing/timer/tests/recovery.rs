use super::{run, timer};
use crate::{
    Time, TimeSpan, Timer, TimerPhase,
    run::{parser, saver},
};
use serde_json::{Value, json};

// Go through the format an application actually persists. Saving a Timer
// rather than its Run here would append a provisional attempt to history.
fn reload_run(timer: &Timer) -> Timer {
    let mut lss = String::new();
    saver::livesplit::save_run(timer.run(), &mut lss).unwrap();
    Timer::new(parser::livesplit::parse(&lss).unwrap()).unwrap()
}

fn after_delay(timer: &Timer, seconds: i64) -> String {
    // Simulate closing the application without sleeping or relying on the
    // speed of the test machine.
    let mut state: Value = serde_json::from_str(&timer.save_attempt().unwrap()).unwrap();
    let then = state["saved_at"].as_i64().unwrap();
    state["saved_at"] = json!(then - seconds * 1_000_000_000);
    state.to_string()
}

#[test]
fn running_attempt_continues_without_finalizing_history() {
    let mut original = timer();
    assert!(original.save_attempt().is_none());
    original.start().unwrap();
    let started = original.active_attempt.as_ref().unwrap().attempt_started;
    original.set_custom_variable("Puzzles", "1");
    original.split().unwrap();
    original.skip_split().unwrap();
    original.set_custom_variable("Puzzles", "2");

    let mut restored = reload_run(&original);
    assert!(restored.restore_attempt(&after_delay(&original, 3600)));
    assert_eq!(restored.current_phase(), TimerPhase::Running);
    assert_eq!(restored.current_split_index(), Some(2));
    assert!(
        restored
            .snapshot()
            .current_time()
            .real_time
            .unwrap()
            .total_seconds()
            >= 3600.
    );
    assert!(restored.current_attempt_duration().total_seconds() >= 3600.);
    assert_eq!(
        restored.run().segment(0).split_time(),
        original.run().segment(0).split_time()
    );
    assert_eq!(restored.run().segment(0).variables()["Puzzles"], "1");
    assert_eq!(
        restored.run().metadata().custom_variable_value("Puzzles"),
        Some("2")
    );
    assert_eq!(restored.run().segment(1).split_time(), Time::default());
    assert_eq!(restored.run().attempt_count(), 1);
    assert!(restored.run().attempt_history().is_empty());
    assert!(restored.run().has_been_modified());
    assert_eq!(restored.get_pause_time(), None);

    restored.split().unwrap();
    assert_eq!(restored.current_phase(), TimerPhase::Ended);
    assert!(restored.save_attempt().is_none());
    restored.reset(true).unwrap();
    assert_eq!(restored.run().attempt_count(), 1);
    assert_eq!(restored.run().attempt_history().len(), 1);
    assert_eq!(restored.run().attempt_history()[0].started(), Some(started));
    assert!(restored.save_attempt().is_none());
}

#[test]
fn paused_attempt_stays_frozen_across_multiple_reloads() {
    let mut splits = run();
    splits.set_offset(TimeSpan::from_seconds(-20.0));
    let mut original = Timer::new(splits).unwrap();
    original.start().unwrap();
    original.pause().unwrap();
    original.skip_split().unwrap();
    let frozen = original.snapshot().current_time();
    let mut second = reload_run(&original);
    assert!(second.restore_attempt(&after_delay(&original, 60)));
    assert_eq!(second.snapshot().current_time(), frozen);
    let mut third = reload_run(&second);
    assert!(third.restore_attempt(&after_delay(&second, 120)));
    assert_eq!(third.current_phase(), TimerPhase::Paused);
    assert_eq!(third.current_split_index(), Some(1));
    assert_eq!(third.snapshot().current_time(), frozen);
    assert!(third.get_pause_time().unwrap().total_seconds() >= 180.);
    third.undo_split().unwrap();
    third.resume().unwrap();
    assert!(third.get_pause_time().unwrap().total_seconds() >= 180.);
    assert_eq!(third.current_split_index(), Some(0));
    assert!(third.snapshot().current_time().real_time.unwrap() < TimeSpan::zero());
    third.undo_all_pauses().unwrap();
    assert!(
        third
            .snapshot()
            .current_time()
            .real_time
            .unwrap()
            .total_seconds()
            >= 160.
    );
}

#[test]
fn restores_frozen_game_time_and_split_pause_corrections_once() {
    let mut original = timer();
    original.start().unwrap();
    original.pause().unwrap();
    let mut next = reload_run(&original);
    assert!(next.restore_attempt(&after_delay(&original, 10)));
    next.resume().unwrap();
    next.initialize_game_time().unwrap();
    next.set_game_time(TimeSpan::from_seconds(123.0)).unwrap();
    next.pause_game_time().unwrap();
    next.split().unwrap();
    next.skip_split().unwrap();
    let before = next.run().segment(0).split_time();
    let pause = next.get_pause_time().unwrap();

    let mut restored = reload_run(&next);
    assert!(restored.restore_attempt(&after_delay(&next, 30)));
    assert!(restored.is_game_time_paused());
    assert_eq!(
        restored.snapshot().current_time().game_time,
        before.game_time
    );
    restored.undo_all_pauses().unwrap();
    let after = restored.run().segment(0).split_time();
    assert_eq!(after.real_time, Some(before.real_time.unwrap() + pause));
    assert_eq!(after.game_time, before.game_time);
    assert_eq!(restored.run().segment(1).split_time(), Time::default());
    let mut again = reload_run(&restored);
    assert!(again.restore_attempt(&restored.save_attempt().unwrap()));
    again.undo_all_pauses().unwrap();
    assert_eq!(again.run().segment(0).split_time(), after);
}

#[test]
fn wall_clock_regression_does_not_rewind_the_attempt() {
    let mut original = timer();
    original.start().unwrap();
    original.split().unwrap();
    let before = original.snapshot().current_time().real_time;
    let mut restored = reload_run(&original);
    assert!(restored.restore_attempt(&after_delay(&original, -3600)));
    assert!(restored.snapshot().current_time().real_time >= before);
    restored.undo_split().unwrap();
    restored.split().unwrap();
    assert!(restored.run().segment(0).split_time().real_time >= before);
}

#[test]
fn rejects_bad_records_and_active_destinations_atomically() {
    let mut original = timer();
    original.start().unwrap();
    original.split().unwrap();
    let valid = original.save_attempt().unwrap();
    let mut dest = reload_run(&original);
    dest.mark_as_unmodified();
    assert!(!dest.restore_attempt("{"));
    for (key, value) in [
        ("version", json!(99)),
        ("segments", json!(["B", "A", "C"])),
        ("attempt_count", json!(42)),
        ("elapsed", json!(-1)),
        ("started_at", json!("invalid")),
        ("adjusted_offset", json!(1)),
        (
            "splits",
            json!([{"real":null, "game":1, "pause":0, "variables":[]}]),
        ),
    ] {
        let mut data: Value = serde_json::from_str(&valid).unwrap();
        data[key] = value;
        assert!(!dest.restore_attempt(&data.to_string()), "{key}");
        assert_eq!(dest.current_phase(), TimerPhase::NotRunning);
        assert_eq!(dest.run().segment(0).split_time(), Time::default());
        assert!(!dest.run().has_been_modified());
    }
    assert!(dest.restore_attempt(&valid));
    dest.skip_split().unwrap();
    assert!(!dest.restore_attempt(&valid));
    assert_eq!(dest.current_split_index(), Some(2));
}

#[test]
fn ordinary_game_time_advances_with_the_same_loading_times() {
    let mut original = timer();
    original.start().unwrap();
    let loads = TimeSpan::from_milliseconds(1234.5);
    original.set_loading_times(loads).unwrap();
    let mut restored = reload_run(&original);
    assert!(restored.restore_attempt(&after_delay(&original, 75)));
    let now = restored.snapshot().current_time();
    assert!(now.real_time.unwrap().total_seconds() >= 75.);
    assert_eq!(now.game_time, Some(now.real_time.unwrap() - loads));
    assert_eq!(restored.loading_times(), loads);
}

#[test]
fn sub_microsecond_offset_round_trips_with_the_stored_run() {
    let mut splits = run();
    splits.set_offset(crate::platform::Duration::nanoseconds(-123_456_789).into());
    let mut original = Timer::new(splits).unwrap();
    original.start().unwrap();
    original.pause().unwrap();
    let mut dest = reload_run(&original);
    assert!(dest.restore_attempt(&original.save_attempt().unwrap()));
    assert_eq!(
        dest.snapshot().current_time(),
        original.snapshot().current_time()
    );
}
