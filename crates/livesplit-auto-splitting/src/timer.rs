use std::fmt;

/// Represents the state that a timer is in.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Hash)]
pub enum TimerState {
    /// The timer is not running.
    #[default]
    NotRunning = 0,
    /// The timer is running.
    Running = 1,
    /// The timer started but got paused. This is separate from the game time
    /// being paused. Game time may even always be paused.
    Paused = 2,
    /// The timer has ended, but didn't get reset yet.
    Ended = 3,
}

/// Whether the timer compares against real time or game time.
#[repr(u8)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TimingMethod {
    /// Compare against real time.
    RealTime = 0,
    /// Compare against game time.
    GameTime = 1,
}

/// The level of criticalness of a log message.
pub enum LogLevel {
    /// A trace message. This is the least critical and most verbose message.
    Trace,
    /// A debug message. This is a message that is useful for debugging.
    Debug,
    /// An info message. This is a message that provides information.
    Info,
    /// A warning message. This is a message that warns about something that
    /// may be problematic.
    Warning,
    /// An error message. This is a message that indicates an error.
    Error,
}

/// A timer that can be controlled by an auto splitter.
pub trait Timer: Send + 'static {
    /// Returns the current state of the timer.
    fn state(&self) -> TimerState;
    /// Accesses the index of the split the attempt is currently on.
    /// If there's no attempt in progress, [`None`] is returned instead.
    /// This returns an index that is equal to the amount of segments
    /// when the attempt is finished, but has not been reset.
    /// So you need to be careful when using this value for indexing.
    /// Same index does not imply same split on undo and then split.
    fn current_split_index(&self) -> Option<usize>;
    /// Whether the segment at `idx` was splitted this attempt.
    /// Returns `Some(true)` if the segment was splitted,
    /// or `Some(false)` if skipped.
    /// If `idx` is greater than or equal to the current split index,
    /// [`None`] is returned instead.
    fn segment_splitted(&self, idx: usize) -> Option<bool>;
    /// Starts the timer.
    fn start(&mut self);
    /// Splits the current segment.
    fn split(&mut self);
    /// Skips the current split.
    fn skip_split(&mut self);
    /// Undoes the previous split.
    fn undo_split(&mut self);
    /// Resets the timer and records the current attempt.
    fn reset(&mut self);
    /// Sets the game time.
    fn set_game_time(&mut self, time: time::Duration);
    /// Pauses the game time. This does not pause the timer, only the automatic
    /// flow of time for the game time.
    fn pause_game_time(&mut self);
    /// Resumes the game time. This does not resume the timer, only the
    /// automatic flow of time for the game time.
    fn resume_game_time(&mut self);
    /// Sets whether the timer compares against real time or game time.
    fn set_timing_method(&mut self, _method: TimingMethod) {}
    /// Sets a custom key value pair. This may be arbitrary information that the
    /// auto splitter wants to provide for visualization.
    fn set_variable(&mut self, key: &str, value: &str);
    /// Logs a message from the auto splitter.
    fn log_auto_splitter(&mut self, message: fmt::Arguments);
    /// Logs a message from the runtime.
    fn log_runtime(&mut self, message: fmt::Arguments, log_level: LogLevel);
}
