use crate::{
    AtomicDateTime, Run, Time, TimeSpan, TimeStamp, TimingMethod,
    event::{Error, Event, Result},
    platform::prelude::*,
};

/// A monotonic timestamp is meaningful only in the process that created it.
/// Keep elapsed time carried over from a previous process separately so that
/// resuming a paused attempt and undoing pauses use the same clock as splits.
#[derive(Debug, Clone)]
pub struct AttemptClock {
    anchor: TimeStamp,
    carried: TimeSpan,
}

impl AttemptClock {
    pub fn new(carried: TimeSpan) -> Self {
        Self {
            anchor: TimeStamp::now(),
            carried,
        }
    }

    pub fn elapsed(&self) -> TimeSpan {
        self.carried + (TimeStamp::now() - self.anchor)
    }
}

#[derive(Debug, Clone)]
pub struct ActiveAttempt {
    pub state: State,
    /// The date time when the attempt started.
    pub attempt_started: AtomicDateTime,
    /// Measures total elapsed time across application restarts.
    pub clock: AttemptClock,
    /// The original offset gets kept around to undo the pauses.
    pub original_offset: TimeSpan,
    /// The adjusted offset gets modified as pauses get accumulated.
    pub adjusted_offset: TimeSpan,
    /// The accumulated pause time when each split was recorded.
    /// Slots for skipped splits contain zero. Undoing pauses consumes these
    /// records so the same correction cannot be applied twice.
    pub split_pause_times: Vec<TimeSpan>,
    pub game_time_paused_at: Option<TimeSpan>,
    pub loading_times: Option<TimeSpan>,
    /// Whether Game Time was explicitly set at any point in this attempt.
    /// Keep this across reinitialization and undone splits: correcting only
    /// some Game Time values could mix incompatible sources of timing data.
    pub game_time_was_set: bool,
}

#[derive(Debug, Clone)]
pub enum State {
    NotEnded {
        current_split_index: usize,
        time_paused_at: Option<TimeSpan>,
    },
    Ended {
        attempt_ended: AtomicDateTime,
    },
}

pub struct TimerTime {
    pub real_time: TimeSpan,
    pub game_time: Option<TimeSpan>,
}

impl From<TimerTime> for Time {
    fn from(time: TimerTime) -> Self {
        Time {
            real_time: Some(time.real_time),
            game_time: time.game_time,
        }
    }
}

impl ActiveAttempt {
    pub fn current_time(&self, run: &Run) -> TimerTime {
        let real_time = match self.state {
            State::Ended { .. } => {
                let Time {
                    real_time,
                    game_time,
                } = run.segments().last().unwrap().split_time();

                return TimerTime {
                    real_time: real_time.unwrap_or_default(),
                    game_time,
                };
            }
            State::NotEnded { time_paused_at, .. } => {
                time_paused_at.unwrap_or_else(|| self.clock.elapsed() + self.adjusted_offset)
            }
        };

        let game_time = self
            .game_time_paused_at
            .or_else(|| Some(real_time - self.loading_times?));

        TimerTime {
            real_time,
            game_time,
        }
    }

    pub fn get_pause_time(&self) -> Option<TimeSpan> {
        if let State::NotEnded {
            time_paused_at: Some(pause_time),
            ..
        } = self.state
        {
            return Some(self.clock.elapsed() + self.original_offset - pause_time);
        }

        if self.original_offset != self.adjusted_offset {
            Some(self.original_offset - self.adjusted_offset)
        } else {
            None
        }
    }

    pub fn set_loading_times(&mut self, time: TimeSpan, run: &Run) {
        self.loading_times = Some(time);
        if self.game_time_paused_at.is_some() {
            self.game_time_paused_at = Some(self.current_time(run).real_time - time);
        }
    }

    pub fn prepare_split(&mut self, run: &Run) -> Result<(usize, Time, Event)> {
        let State::NotEnded {
            current_split_index,
            time_paused_at,
        } = &mut self.state
        else {
            return Err(Error::RunFinished);
        };

        if time_paused_at.is_some() {
            return Err(Error::TimerPaused);
        }

        let real_time = self.clock.elapsed() + self.adjusted_offset;

        if real_time < TimeSpan::zero() {
            return Err(Error::NegativeTime);
        }

        let game_time = self
            .game_time_paused_at
            .or_else(|| Some(real_time - self.loading_times?));

        let previous_split_index = *current_split_index;
        *current_split_index += 1;

        let event = if *current_split_index == run.len() {
            self.state = State::Ended {
                attempt_ended: AtomicDateTime::now(),
            };
            Event::Finished
        } else {
            Event::Splitted
        };

        Ok((
            previous_split_index,
            Time {
                real_time: Some(real_time),
                game_time,
            },
            event,
        ))
    }

    pub const fn current_split_index(&self) -> Option<usize> {
        match self.state {
            State::NotEnded {
                current_split_index,
                ..
            } => Some(current_split_index),
            State::Ended { .. } => None,
        }
    }

    pub const fn current_split_index_mut(&mut self) -> Option<&mut usize> {
        match &mut self.state {
            State::NotEnded {
                current_split_index,
                ..
            } => Some(current_split_index),
            State::Ended { .. } => None,
        }
    }

    pub const fn current_split_index_overflowing(&self, run: &Run) -> usize {
        match self.state {
            State::NotEnded {
                current_split_index,
                ..
            } => current_split_index,
            State::Ended { .. } => run.len(),
        }
    }

    pub fn update_times(&self, run: &mut Run, timing_method: TimingMethod) {
        self.update_attempt_history(run);
        update_best_segments(run);
        update_pb_splits(run, timing_method);
        run.update_segment_history(self.current_split_index_overflowing(run));
    }

    pub fn update_attempt_history(&self, run: &mut Run) {
        let (attempt_ended, time) = match self.state {
            State::NotEnded { .. } => (AtomicDateTime::now(), Time::new()),
            State::Ended { attempt_ended } => {
                (attempt_ended, run.segments().last().unwrap().split_time())
            }
        };

        let pause_time = self.get_pause_time();

        run.add_attempt(
            time,
            Some(self.attempt_started),
            Some(attempt_ended),
            pause_time,
        );
    }
}

fn update_best_segments(run: &mut Run) {
    let mut previous_split_time_rta = Some(TimeSpan::zero());
    let mut previous_split_time_game_time = Some(TimeSpan::zero());

    for split in run.segments_mut() {
        let mut new_best_segment = split.best_segment_time();
        if let Some(split_time) = split.split_time().real_time {
            let current_segment = previous_split_time_rta.map(|previous| split_time - previous);
            previous_split_time_rta = Some(split_time);
            if split
                .best_segment_time()
                .real_time
                .is_none_or(|b| current_segment.is_some_and(|c| c < b))
            {
                new_best_segment.real_time = current_segment;
            }
        }
        if let Some(split_time) = split.split_time().game_time {
            let current_segment =
                previous_split_time_game_time.map(|previous| split_time - previous);
            previous_split_time_game_time = Some(split_time);
            if split
                .best_segment_time()
                .game_time
                .is_none_or(|b| current_segment.is_some_and(|c| c < b))
            {
                new_best_segment.game_time = current_segment;
            }
        }
        split.set_best_segment_time(new_best_segment);
    }
}

fn update_pb_splits(run: &mut Run, method: TimingMethod) {
    let (split_time, pb_split_time) = {
        let last_segment = run.segments().last().unwrap();
        (
            last_segment.split_time()[method],
            last_segment.personal_best_split_time()[method],
        )
    };
    if split_time.is_some_and(|s| pb_split_time.is_none_or(|pb| s < pb)) {
        super::set_run_as_pb(run);
    }
}
