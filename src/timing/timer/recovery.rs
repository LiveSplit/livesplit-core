//! Recovery data is deliberately separate from a splits file. Saving a timer
//! as LSS finalizes a copy of the attempt, which would count it twice if we
//! then continued that same attempt after a restart.

use super::{ActiveAttempt, AttemptClock, State, Timer};
use crate::{
    AtomicDateTime, Time, TimeSpan,
    platform::{DateTime, Duration, prelude::*},
    run::CustomVariable,
};
use serde_derive::{Deserialize, Serialize};

const VERSION: u8 = 1;

// Keep the exact time, including for negative start offsets. This is an
// opaque string at the bindings boundary, so the nanoseconds never have to
// round-trip through a JavaScript Number.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(into = "i128", try_from = "i128")]
struct Span(TimeSpan);

impl From<Span> for i128 {
    fn from(span: Span) -> Self {
        Duration::from(span.0).whole_nanoseconds()
    }
}

impl TryFrom<i128> for Span {
    type Error = core::num::TryFromIntError;

    fn try_from(nanos: i128) -> Result<Self, Self::Error> {
        // Bound durations read from disk before doing arithmetic on them.
        Ok(Self(Duration::nanoseconds(nanos.try_into()?).into()))
    }
}

#[derive(Serialize, Deserialize)]
struct Split {
    real: Option<Span>,
    game: Option<Span>,
    pause: Span,
    variables: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct Recovery {
    version: u8,
    game: String,
    category: String,
    segments: Vec<String>,
    attempt_count: u32,
    started_at: i128,
    synced: bool,
    saved_at: i128,
    elapsed: Span,
    original_offset: Span,
    adjusted_offset: Span,
    paused_at: Option<Span>,
    game_time_paused_at: Option<Span>,
    loading_times: Option<Span>,
    game_time_was_set: bool,
    variables: Vec<(String, CustomVariable)>,
    // One entry for each completed or skipped segment. The length is the
    // current index, even when the last action was to skip a split.
    splits: Vec<Split>,
}

impl Timer {
    /// Saves a running or paused attempt as an opaque string. Persist it
    /// together with the current [Run](crate::Run) from [`Timer::run`], not
    /// a finalized copy of the timer. An idle or finished timer returns
    /// [`None`]. The format is for crash recovery, not long-term archival.
    pub fn save_attempt(&self) -> Option<String> {
        let active = self.active_attempt.as_ref()?;
        let State::NotEnded {
            current_split_index,
            time_paused_at,
        } = active.state
        else {
            return None;
        };

        let saved_at = AtomicDateTime::now().time.unix_timestamp_nanos();
        let elapsed = active.clock.elapsed();
        let run = self.run();
        let segments = run.segments();
        let splits = segments[..current_split_index]
            .iter()
            .enumerate()
            .map(|(i, segment)| {
                let time = segment.split_time();
                Split {
                    real: time.real_time.map(Span),
                    game: time.game_time.map(Span),
                    // Skipped splits and splits after undo_all_pauses may have no
                    // slot in the pause vector.
                    pause: Span(active.split_pause_times.get(i).copied().unwrap_or_default()),
                    variables: segment
                        .variables()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                }
            })
            .collect();

        serde_json::to_string(&Recovery {
            version: VERSION,
            game: run.game_name().to_owned(),
            category: run.category_name().to_owned(),
            segments: segments.iter().map(|s| s.name().to_owned()).collect(),
            attempt_count: run.attempt_count(),
            started_at: active.attempt_started.time.unix_timestamp_nanos(),
            synced: active.attempt_started.synced_with_atomic_clock,
            saved_at,
            elapsed: Span(elapsed),
            original_offset: Span(active.original_offset),
            adjusted_offset: Span(active.adjusted_offset),
            paused_at: time_paused_at.map(Span),
            game_time_paused_at: active.game_time_paused_at.map(Span),
            loading_times: active.loading_times.map(Span),
            game_time_was_set: active.game_time_was_set,
            variables: run
                .metadata()
                .custom_variables()
                .map(|(k, v)| (k.to_owned(), v.clone()))
                .collect(),
            splits,
        })
        .ok()
    }

    /// Restores a [saved attempt](Self::save_attempt) on an idle timer loaded
    /// with the corresponding Run. Running attempts include the time away.
    /// A paused attempt stays frozen, even if the application was closed for
    /// several days. Returns `false` without changing the timer for malformed,
    /// mismatched or unsupported data, or if an attempt is already active.
    pub fn restore_attempt(&mut self, data: &str) -> bool {
        if self.active_attempt.is_some() {
            return false;
        }
        let Ok(record) = serde_json::from_str::<Recovery>(data) else {
            return false;
        };
        let Some(active) = record.restore_clock(self) else {
            return false;
        };
        // All fallible validation is complete. In particular we must not
        // call start() here: the stored Run already counts this attempt.
        for segment in self.run.segments_mut() {
            segment.clear_split_info();
        }
        for (segment, split) in self.run.segments_mut().iter_mut().zip(record.splits) {
            segment.set_split_time(Time {
                real_time: split.real.map(|x| x.0),
                game_time: split.game.map(|x| x.0),
            });
            segment.variables_mut().extend(split.variables);
        }
        for (name, value) in record.variables {
            *self.run.metadata_mut().custom_variable_mut(name) = value;
        }
        self.active_attempt = Some(active);
        self.run.mark_as_modified();
        true
    }
}

impl Recovery {
    fn restore_clock(&self, timer: &Timer) -> Option<ActiveAttempt> {
        let run = timer.run();
        let zero = TimeSpan::zero();
        let pause = self.original_offset.0 - self.adjusted_offset.0;
        if self.version != VERSION
            || self.game != run.game_name()
            || self.category != run.category_name()
            || self.attempt_count != run.attempt_count()
            || self.splits.len() >= run.len()
            || self
                .segments
                .iter()
                .map(String::as_str)
                .ne(run.segments().iter().map(|s| s.name()))
            || self.original_offset.0 != run.offset()
            || self.elapsed.0 < zero
            || pause < zero
            || pause > self.elapsed.0
        {
            return None;
        }

        let mut last_real = zero;
        let mut last_pause = zero;
        let at_save = self.elapsed.0 + self.adjusted_offset.0;
        let displayed = self.paused_at.map_or(at_save, |t| t.0);
        if displayed > at_save || displayed < self.original_offset.0 {
            return None;
        }
        for split in &self.splits {
            if let Some(Span(time)) = split.real {
                if time < last_real
                    || time > displayed
                    || split.pause.0 < last_pause
                    || split.pause.0 > pause
                {
                    return None;
                }
                last_real = time;
                last_pause = split.pause.0;
            } else if split.game.is_some() || split.pause.0 != zero || !split.variables.is_empty() {
                return None;
            }
        }

        let started = DateTime::from_unix_timestamp_nanos(self.started_at).ok()?;
        let saved = DateTime::from_unix_timestamp_nanos(self.saved_at).ok()?;
        // Bridge the two monotonic clocks exactly once. If the wall clock
        // moved backwards, don't make the runner lose already recorded time.
        let away = (AtomicDateTime::now() - saved).max(zero);
        Some(ActiveAttempt {
            state: State::NotEnded {
                current_split_index: self.splits.len(),
                time_paused_at: self.paused_at.map(|t| t.0),
            },
            attempt_started: AtomicDateTime::new(started, self.synced),
            clock: AttemptClock::new(self.elapsed.0 + away),
            original_offset: self.original_offset.0,
            adjusted_offset: self.adjusted_offset.0,
            split_pause_times: self.splits.iter().map(|s| s.pause.0).collect(),
            game_time_paused_at: self.game_time_paused_at.map(|t| t.0),
            loading_times: self.loading_times.map(|t| t.0),
            game_time_was_set: self.game_time_was_set,
        })
    }
}
