//! A Timer provides all the capabilities necessary for doing speedrun attempts.

use super::{Nullablec_char, output_str, output_time, output_time_span, output_vec, str};
use crate::run::{NullableOwnedRun, OwnedRun};
#[cfg(feature = "shared-timer")]
use crate::shared_timer::OwnedSharedTimer;
use livesplit_core::{
    Run, Time, TimeSpan, Timer, TimerPhase, TimingMethod,
    event::{Error, Event},
    run::saver::{self, livesplit::IoWrite},
};
use std::os::raw::c_char;

/// type
pub type OwnedTimer = Box<Timer>;
/// type
pub type NullableOwnedTimer = Option<OwnedTimer>;

/// Creates a new Timer based on a Run object storing all the information
/// about the splits. The Run object needs to have at least one segment, so
/// that the Timer can store the final time. If a Run object with no
/// segments is provided, the Timer creation fails and <NULL> is returned.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_new(run: OwnedRun) -> NullableOwnedTimer {
    Timer::new(*run).ok().map(Box::new)
}

/// Consumes the Timer and creates a Shared Timer that can be shared across
/// multiple threads with multiple owners.
#[unsafe(no_mangle)]
#[cfg(feature = "shared-timer")]
pub extern "C" fn Timer_into_shared(this: OwnedTimer) -> OwnedSharedTimer {
    Box::new((*this).into_shared())
}

/// Takes out the Run from the Timer and resets the current attempt if there
/// is one in progress. If the splits are to be updated, all the information
/// of the current attempt is stored in the Run's history. Otherwise the
/// current attempt's information is discarded.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_into_run(this: OwnedTimer, update_splits: bool) -> OwnedRun {
    Box::new((*this).into_run(update_splits))
}

/// drop
#[unsafe(no_mangle)]
pub extern "C" fn Timer_drop(this: OwnedTimer) {
    drop(this);
}

/// Replaces the Run object used by the Timer with the Run object provided. If
/// the Run provided contains no segments, it can't be used for timing and is
/// not being modified. Otherwise the Run that was in use by the Timer gets
/// stored in the Run object provided. Before the Run is returned, the current
/// attempt is reset and the splits are being updated depending on the
/// `update_splits` parameter. The return value indicates whether the Run got
/// replaced successfully.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Timer_replace_run(
    this: &mut Timer,
    run: &mut Run,
    update_splits: bool,
) -> bool {
    #[cfg(panic = "abort")]
    {
        // SAFETY: This working correctly relies on panic = "abort", as a panic
        // would leave the run in an uninitialized state.
        let result = this.replace_run(unsafe { core::ptr::read(run) }, update_splits);
        let was_successful = result.is_ok();
        let result = match result {
            Ok(r) | Err(r) => r,
        };
        // SAFETY: We can now safely write back the result.
        unsafe {
            core::ptr::write(run, result);
        }
        was_successful
    }
    #[cfg(not(panic = "abort"))]
    {
        let taken = core::mem::replace(run, Run::new());
        let result = this.replace_run(taken, update_splits);
        let was_successful = result.is_ok();
        let result = match result {
            Ok(r) | Err(r) => r,
        };
        *run = result;
        was_successful
    }
}

/// Sets the Run object used by the Timer with the Run object provided. If the
/// Run provided contains no segments, it can't be used for timing and gets
/// returned again. If the Run object can be set, the original Run object in use
/// by the Timer is disposed by this method and <NULL> is returned.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_set_run(this: &mut Timer, run: OwnedRun) -> NullableOwnedRun {
    this.set_run(*run).err().map(Box::new)
}

/// Accesses the index of the split the attempt is currently on. If there's
/// no attempt in progress, `-1` is returned instead. This returns an
/// index that is equal to the amount of segments when the attempt is
/// finished, but has not been reset. So you need to be careful when using
/// this value for indexing.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_current_split_index(this: &Timer) -> isize {
    this.current_split_index().map_or(-1, |i| i as isize)
}

fn convert(result: Result<Event, Error>) -> i32 {
    match result {
        Ok(a) => a as i32,
        Err(e) => -1 - (e as i32),
    }
}

/// Starts the Timer if there is no attempt in progress. If that's not the
/// case, nothing happens.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_start(this: &mut Timer) -> i32 {
    convert(this.start())
}

/// If an attempt is in progress, stores the current time as the time of the
/// current split. The attempt ends if the last split time is stored.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_split(this: &mut Timer) -> i32 {
    convert(this.split())
}

/// Starts a new attempt or stores the current time as the time of the
/// current split. The attempt ends if the last split time is stored.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_split_or_start(this: &mut Timer) -> i32 {
    convert(this.split_or_start())
}

/// Skips the current split if an attempt is in progress and the
/// current split is not the last split.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_skip_split(this: &mut Timer) -> i32 {
    convert(this.skip_split())
}

/// Removes the split time from the last split if an attempt is in progress
/// and there is a previous split. The Timer Phase also switches to
/// `Running` if it previously was `Ended`.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_undo_split(this: &mut Timer) -> i32 {
    convert(this.undo_split())
}

/// Checks whether the current attempt has new best segment times in any of the
/// segments (for both TimingMethods) or a new Personal Best (for the current
/// TimingMethod). This can be used to ask the user whether to update the splits
/// when resetting.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_current_attempt_has_new_best_times(this: &Timer) -> bool {
    this.current_attempt_has_new_best_times()
}

/// Resets the current attempt if there is one in progress. If the splits
/// are to be updated, all the information of the current attempt is stored
/// in the Run's history. Otherwise the current attempt's information is
/// discarded.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_reset(this: &mut Timer, update_splits: bool) -> i32 {
    convert(this.reset(update_splits))
}

/// Resets the current attempt if there is one in progress. The splits are
/// updated such that the current attempt's split times are being stored as
/// the new Personal Best.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_reset_and_set_attempt_as_pb(this: &mut Timer) -> i32 {
    convert(this.reset_and_set_attempt_as_pb())
}

/// Pauses an active attempt that is not paused.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_pause(this: &mut Timer) -> i32 {
    convert(this.pause())
}

/// Resumes an attempt that is paused.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_resume(this: &mut Timer) -> i32 {
    convert(this.resume())
}

/// Toggles an active attempt between `Paused` and `Running`.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_toggle_pause(this: &mut Timer) -> i32 {
    convert(this.toggle_pause())
}

/// Toggles an active attempt between `Paused` and `Running` or starts an
/// attempt if there's none in progress.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_toggle_pause_or_start(this: &mut Timer) -> i32 {
    convert(this.toggle_pause_or_start())
}

/// Undoes all pauses in the current attempt's Real Time, including each
/// recorded split's Real Time. Game Time is adjusted as well, unless
/// `Timer_set_game_time` has been called at any point in this attempt.
/// If the attempt is paused, it also resumes that attempt.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_undo_all_pauses(this: &mut Timer) -> i32 {
    convert(this.undo_all_pauses())
}

/// Returns the currently selected Timing Method.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_current_timing_method(this: &Timer) -> TimingMethod {
    this.current_timing_method()
}

/// Sets the current Timing Method to the Timing Method provided.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_set_current_timing_method(this: &mut Timer, method: TimingMethod) {
    this.set_current_timing_method(method);
}

/// Toggles between the Real Time and Game Time timing methods.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_toggle_timing_method(this: &mut Timer) {
    this.toggle_timing_method();
}

/// Returns the current comparison that is being compared against. This may
/// be a custom comparison or one of the Comparison Generators.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_current_comparison(this: &Timer) -> *const c_char {
    output_str(this.current_comparison())
}

/// Tries to set the current comparison to the comparison specified. If the
/// comparison doesn't exist <FALSE> is returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Timer_set_current_comparison(
    this: &mut Timer,
    comparison: *const c_char,
) -> i32 {
    // SAFETY: The caller guarantees that `comparison` is valid.
    convert(this.set_current_comparison(unsafe { str(comparison) }))
}

/// Switches the current comparison to the next comparison in the list.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_switch_to_next_comparison(this: &mut Timer) {
    this.switch_to_next_comparison();
}

/// Switches the current comparison to the previous comparison in the list.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_switch_to_previous_comparison(this: &mut Timer) {
    this.switch_to_previous_comparison();
}

/// Returns whether Game Time is currently initialized. Game Time
/// automatically gets uninitialized for each new attempt.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_is_game_time_initialized(this: &Timer) -> bool {
    this.is_game_time_initialized()
}

/// Initializes Game Time for the current attempt. Game Time automatically
/// gets uninitialized for each new attempt.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_initialize_game_time(this: &mut Timer) -> i32 {
    convert(this.initialize_game_time())
}

/// Deinitializes Game Time for the current attempt.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_deinitialize_game_time(this: &mut Timer) {
    this.deinitialize_game_time();
}

/// Returns whether the Game Timer is currently paused. If the Game Timer is
/// not paused, it automatically increments similar to Real Time.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_is_game_time_paused(this: &Timer) -> bool {
    this.is_game_time_paused()
}

/// Pauses the Game Timer such that it doesn't automatically increment
/// similar to Real Time.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_pause_game_time(this: &mut Timer) -> i32 {
    convert(this.pause_game_time())
}

/// Resumes the Game Timer such that it automatically increments similar to
/// Real Time, starting from the Game Time it was paused at.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_resume_game_time(this: &mut Timer) -> i32 {
    convert(this.resume_game_time())
}

/// Sets the Game Time to the time specified. This also works if the Game
/// Time is paused, which can be used as a way of updating the Game Timer
/// periodically without it automatically moving forward. This ensures that
/// the Game Timer never shows any time that is not coming from the game.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_set_game_time(this: &mut Timer, time: &TimeSpan) -> i32 {
    convert(this.set_game_time(*time))
}

/// Accesses the loading times. Loading times are defined as Game Time - Real Time.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_loading_times(this: &Timer) -> *const TimeSpan {
    output_time_span(this.loading_times())
}

/// Instead of setting the Game Time directly, this method can be used to
/// just specify the amount of time the game has been loading. The Game Time
/// is then automatically determined by Real Time - Loading Times.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_set_loading_times(this: &mut Timer, time: &TimeSpan) -> i32 {
    convert(this.set_loading_times(*time))
}

/// Sets the value of a custom variable with the name specified. If the variable
/// does not exist, a temporary variable gets created that will not be stored in
/// the splits file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Timer_set_custom_variable(
    this: &mut Timer,
    name: *const c_char,
    value: *const c_char,
) {
    // SAFETY: The caller guarantees that `name` and `value` are valid.
    this.set_custom_variable(unsafe { str(name) }, unsafe { str(value) });
}

/// Returns the current Timer Phase.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_current_phase(this: &Timer) -> TimerPhase {
    this.current_phase()
}

/// Accesses the Run in use by the Timer.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_get_run(this: &Timer) -> &Run {
    this.run()
}

/// Saves the Run in use by the Timer as a LiveSplit splits file (*.lss).
#[unsafe(no_mangle)]
pub extern "C" fn Timer_save_as_lss(this: &Timer) -> *const c_char {
    output_vec(|o| {
        saver::livesplit::save_timer(this, IoWrite(o)).unwrap();
    })
}

/// Saves a running or paused attempt as an opaque string, or returns <NULL>
/// otherwise. Save the Run itself alongside this string. Saving the Timer as
/// a splits file would commit the unfinished attempt to the history.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_save_attempt(this: &Timer) -> *const Nullablec_char {
    this.save_attempt().map_or_else(std::ptr::null, output_str)
}

/// Restores a saved attempt on an idle timer loaded with the corresponding
/// Run. Returns false without changing the timer if restoration fails.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn Timer_restore_attempt(this: &mut Timer, attempt: *const c_char) -> bool {
    // SAFETY: The caller guarantees that `attempt` is a valid string.
    this.restore_attempt(unsafe { str(attempt) })
}

/// Marks the Run as unmodified, so that it is known that all the changes
/// have been saved.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_mark_as_unmodified(this: &mut Timer) {
    this.mark_as_unmodified();
}

/// Prints out debug information representing the whole state of the Timer. This
/// is being written to stdout.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_print_debug(#[allow(unused)] this: &Timer) {
    // WebAssembly doesn't have stdout unless we use WASI or Emscripten.
    #[cfg(not(all(
        target_family = "wasm",
        not(any(target_os = "wasi", target_os = "emscripten"))
    )))]
    println!("{this:#?}");
}

/// Returns the current time of the Timer. The Game Time is <NULL> if the Game
/// Time has not been initialized.
#[unsafe(no_mangle)]
pub extern "C" fn Timer_current_time(this: &Timer) -> *const Time {
    output_time(this.snapshot().current_time())
}
