//! The auto splitting module provides a runtime for running auto splitters that
//! can control the [`Timer`](crate::timing::Timer). These auto splitters are
//! provided as WebAssembly modules.
//!
//! The [`list`] module parses the community-maintained auto splitter list and
//! looks up auto splitters by game. With the `networking` feature, it also
//! downloads the list and modules asynchronously.
//!
//! # Requirements for the Auto Splitters
//!
//! The auto splitters must provide an `update` function with the following
//! signature:
//!
//! ```rust
//! #[unsafe(no_mangle)]
//! pub extern "C" fn update() {}
//! ```
//!
//! This function is called periodically by the runtime at the configured tick
//! rate. The tick rate is 120 Hz by default, but can be changed by the auto
//! splitter.
//!
//! In addition the WebAssembly module is expected to export a memory called
//! `memory`.
//!
//! They may also optionally provide an `on_settings_button` function with the
//! following signature:
//!
//! ```rust
//! #[unsafe(no_mangle)]
//! pub extern "C" fn on_settings_button() {}
//! ```
//!
//! This function is called when the user clicks a settings button. The auto
//! splitter can retrieve the key of the button that was clicked by calling
//! `user_settings_get_button_key`.
//!
//! # API exposed to the Auto Splitters
//!
//! The following functions are provided to the auto splitters in the module
//! `env`:
//!
//! ```rust
//! # use core::num::NonZeroU64;
//!
//! #[repr(transparent)]
//! pub struct Address(pub u64);
//!
//! #[repr(transparent)]
//! pub struct NonZeroAddress(pub NonZeroU64);
//!
//! #[repr(transparent)]
//! pub struct AttachedProcess(NonZeroU64);
//!
//! #[repr(transparent)]
//! pub struct ProcessId(u64);
//!
//! #[repr(transparent)]
//! pub struct SettingsMap(NonZeroU64);
//!
//! #[repr(transparent)]
//! pub struct SettingsList(NonZeroU64);
//!
//! #[repr(transparent)]
//! pub struct SettingValue(NonZeroU64);
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq)]
//! #[repr(transparent)]
//! pub struct SettingValueType(u32);
//!
//! impl SettingValueType {
//!     /// The setting value is a settings map.
//!     pub const MAP: Self = Self(1);
//!     /// The setting value is a settings list.
//!     pub const LIST: Self = Self(2);
//!     /// The setting value is a boolean.
//!     pub const BOOL: Self = Self(3);
//!     /// The setting value is a 64-bit signed integer.
//!     pub const I64: Self = Self(4);
//!     /// The setting value is a 64-bit floating point number.
//!     pub const F64: Self = Self(5);
//!     /// The setting value is a string.
//!     pub const STRING: Self = Self(6);
//! }
//!
//! #[repr(transparent)]
//! pub struct TimerState(u32);
//!
//! impl TimerState {
//!     /// The timer is not running.
//!     pub const NOT_RUNNING: Self = Self(0);
//!     /// The timer is running.
//!     pub const RUNNING: Self = Self(1);
//!     /// The timer started but got paused. This is separate from the game
//!     /// time being paused. Game time may even always be paused.
//!     pub const PAUSED: Self = Self(2);
//!     /// The timer has ended, but didn't get reset yet.
//!     pub const ENDED: Self = Self(3);
//! }
//!
//! #[repr(transparent)]
//! pub struct MemoryRangeFlags(NonZeroU64);
//!
//! impl MemoryRangeFlags {
//!     /// The memory range is readable.
//!     pub const READ: Self = Self(match NonZeroU64::new(1 << 1) { Some(v) => v, None => panic!() });
//!     /// The memory range is writable.
//!     pub const WRITE: Self = Self(match NonZeroU64::new(1 << 2) { Some(v) => v, None => panic!() });
//!     /// The memory range is executable.
//!     pub const EXECUTE: Self = Self(match NonZeroU64::new(1 << 3) { Some(v) => v, None => panic!() });
//!     /// The memory range has a file path.
//!     pub const PATH: Self = Self(match NonZeroU64::new(1 << 4) { Some(v) => v, None => panic!() });
//! }
//!
//! unsafe extern "C" {
//!     /// Gets the state that the timer currently is in.
//!     pub safe fn timer_get_state() -> TimerState;
//!     /// Accesses the index of the split the attempt is currently on.
//!     /// If there's no attempt in progress, `-1` is returned instead.
//!     /// This returns an index that is equal to the amount of segments
//!     /// when the attempt is finished, but has not been reset.
//!     /// So you need to be careful when using this value for indexing.
//!     /// Same index does not imply same split on undo and then split.
//!     pub safe fn timer_current_split_index() -> i64;
//!     /// Whether the segment at `idx` was splitted this attempt.
//!     /// Returns `1` if the segment was splitted, or `0` if skipped.
//!     /// If `idx` is greater than or equal to the current split index,
//!     /// `-1` is returned instead.
//!     pub safe fn timer_segment_splitted(idx: u64) -> i32;
//!
//!     /// Starts the timer.
//!     pub safe fn timer_start();
//!     /// Splits the current segment.
//!     pub safe fn timer_split();
//!     /// Skips the current split.
//!     pub safe fn timer_skip_split();
//!     /// Undoes the previous split.
//!     pub safe fn timer_undo_split();
//!     /// Resets the timer and records the current attempt.
//!     pub safe fn timer_reset();
//!     /// Sets a custom key value pair. This may be arbitrary information that the
//!     /// auto splitter wants to provide for visualization. The pointers need to
//!     /// point to valid UTF-8 encoded text with the respective given length.
//!     pub fn timer_set_variable(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         value_ptr: *const u8,
//!         value_len: usize,
//!     );
//!
//!     /// Sets the game time.
//!     pub safe fn timer_set_game_time(secs: i64, nanos: i32);
//!     /// Pauses the game time. This does not pause the timer, only the
//!     /// automatic flow of time for the game time.
//!     pub safe fn timer_pause_game_time();
//!     /// Resumes the game time. This does not resume the timer, only the
//!     /// automatic flow of time for the game time.
//!     pub safe fn timer_resume_game_time();
//!
//!     /// Attaches to a process based on its name. The pointer needs to point to
//!     /// valid UTF-8 encoded text with the given length. If multiple processes
//!     /// with the same name are running, the process that most recently started
//!     /// is being attached to.
//!     pub fn process_attach(name_ptr: *const u8, name_len: usize) -> Option<AttachedProcess>;
//!     /// Attaches to a process based on its process id.
//!     pub safe fn process_attach_by_pid(pid: ProcessId) -> Option<AttachedProcess>;
//!     /// Detaches from a process.
//!     pub fn process_detach(process: AttachedProcess);
//!     /// Lists processes based on their name. The name pointer needs to point to
//!     /// valid UTF-8 encoded text with the given length. Returns `false` if
//!     /// listing the processes failed. If it was successful, the buffer is now
//!     /// filled with the process ids. They are in no specific order. The
//!     /// `list_len_ptr` will be updated to the amount of process ids that were
//!     /// found. If this is larger than the original value provided, the buffer
//!     /// provided was too small and not all process ids could be stored. This is
//!     /// still considered successful and can optionally be treated as an error
//!     /// condition by the caller by checking if the length increased and
//!     /// potentially reallocating a larger buffer. If the length decreased after
//!     /// the call, the buffer was larger than needed and the remaining entries
//!     /// are untouched.
//!     pub fn process_list_by_name(
//!         name_ptr: *const u8,
//!         name_len: usize,
//!         list_ptr: *mut ProcessId,
//!         list_len_ptr: *mut usize,
//!     ) -> bool;
//!     /// Checks whether a process is still open. You should detach from a
//!     /// process and stop using it if this returns `false`.
//!     pub fn process_is_open(process: AttachedProcess) -> bool;
//!     /// Reads memory from a process at the address given. This will write
//!     /// the memory to the buffer given. Returns `false` if this fails.
//!     pub fn process_read(
//!         process: AttachedProcess,
//!         address: Address,
//!         buf_ptr: *mut u8,
//!         buf_len: usize,
//!     ) -> bool;
//!     /// Gets the address of a module in a process. The pointer needs to point to
//!     /// valid UTF-8 encoded text with the given length.
//!     pub fn process_get_module_address(
//!         process: AttachedProcess,
//!         name_ptr: *const u8,
//!         name_len: usize,
//!     ) -> Option<NonZeroAddress>;
//!     /// Gets the size of a module in a process. The pointer needs to point to
//!     /// valid UTF-8 encoded text with the given length.
//!     pub fn process_get_module_size(
//!         process: AttachedProcess,
//!         name_ptr: *const u8,
//!         name_len: usize,
//!     ) -> Option<NonZeroU64>;
//!     /// Stores the file system path of a module in a process in the buffer
//!     /// given. The pointer to the module name needs to point to valid UTF-8
//!     /// encoded text with the given length. The path is a path that is
//!     /// accessible through the WASI file system, so a Windows path of
//!     /// `C:\foo\bar.exe` would be returned as `/mnt/c/foo/bar.exe`. Returns
//!     /// `false` if the buffer is too small. After this call, no matter whether
//!     /// it was successful or not, the `buf_len_ptr` will be set to the required
//!     /// buffer size. If `false` is returned and the `buf_len_ptr` got set to 0,
//!     /// the path or the module does not exist or it failed to get read. The path
//!     /// is guaranteed to be valid UTF-8 and is not nul-terminated.
//!     pub fn process_get_module_path(
//!         process: AttachedProcess,
//!         name_ptr: *const u8,
//!         name_len: usize,
//!         buf_ptr: *mut u8,
//!         buf_len_ptr: *mut usize,
//!     ) -> bool;
//!     /// Stores the file system path of the executable in the buffer given. The
//!     /// path is a path that is accessible through the WASI file system, so a
//!     /// Windows path of `C:\foo\bar.exe` would be returned as
//!     /// `/mnt/c/foo/bar.exe`. Returns `false` if the buffer is too small. After
//!     /// this call, no matter whether it was successful or not, the `buf_len_ptr`
//!     /// will be set to the required buffer size. If `false` is returned and the
//!     /// `buf_len_ptr` got set to 0, the path does not exist or failed to get
//!     /// read. The path is guaranteed to be valid UTF-8 and is not
//!     /// nul-terminated.
//!     pub fn process_get_path(
//!         process: AttachedProcess,
//!         buf_ptr: *mut u8,
//!         buf_len_ptr: *mut usize,
//!     ) -> bool;
//!     /// Gets the number of memory ranges in a given process.
//!     pub fn process_get_memory_range_count(process: AttachedProcess) -> Option<NonZeroU64>;
//!     /// Gets the start address of a memory range by its index.
//!     pub fn process_get_memory_range_address(
//!         process: AttachedProcess,
//!         idx: u64,
//!     ) -> Option<NonZeroAddress>;
//!     /// Gets the size of a memory range by its index.
//!     pub fn process_get_memory_range_size(process: AttachedProcess, idx: u64) -> Option<NonZeroU64>;
//!     /// Gets the flags of a memory range by its index.
//!     pub fn process_get_memory_range_flags(process: AttachedProcess, idx: u64) -> Option<MemoryRangeFlags>;
//!
//!     /// Sets the tick rate of the runtime. This influences the amount of
//!     /// times the `update` function is called per second.
//!     pub safe fn runtime_set_tick_rate(ticks_per_second: f64);
//!     /// Prints a log message for debugging purposes. The pointer needs to point
//!     /// to valid UTF-8 encoded text with the given length.
//!     pub fn runtime_print_message(text_ptr: *const u8, text_len: usize);
//!     /// Stores the name of the operating system that the runtime is running
//!     /// on in the buffer given. Returns `false` if the buffer is too small.
//!     /// After this call, no matter whether it was successful or not, the
//!     /// `buf_len_ptr` will be set to the required buffer size. The name is
//!     /// guaranteed to be valid UTF-8 and is not nul-terminated.
//!     /// Example values: `windows`, `linux`, `macos`
//!     pub fn runtime_get_os(buf_ptr: *mut u8, buf_len_ptr: *mut usize) -> bool;
//!     /// Stores the name of the architecture that the runtime is running on
//!     /// in the buffer given. Returns `false` if the buffer is too small.
//!     /// After this call, no matter whether it was successful or not, the
//!     /// `buf_len_ptr` will be set to the required buffer size. The name is
//!     /// guaranteed to be valid UTF-8 and is not nul-terminated.
//!     /// Example values: `x86`, `x86_64`, `arm`, `aarch64`
//!     pub fn runtime_get_arch(buf_ptr: *mut u8, buf_len_ptr: *mut usize) -> bool;
//!
//!     /// Adds a new boolean setting that the user can modify. This will return
//!     /// either the specified default value or the value that the user has set.
//!     /// The key is used to store the setting and needs to be unique across all
//!     /// types of settings. The pointers need to point to valid UTF-8 encoded
//!     /// text with the respective given length.
//!     pub fn user_settings_add_bool(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!         default_value: bool,
//!     ) -> bool;
//!     /// Adds a new title to the user settings. This is used to group settings
//!     /// together. The heading level determines the size of the title. The top
//!     /// level titles use a heading level of 0. The key needs to be unique across
//!     /// all types of settings. The pointers need to point to valid UTF-8 encoded
//!     /// text with the respective given length.
//!     pub fn user_settings_add_title(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!         heading_level: u32,
//!     );
//!     /// Adds a new button to the user settings. This is used to trigger an
//!     /// action in the auto splitter. The key needs to be unique across all
//!     /// types of settings and is not persisted in the settings map. The
//!     /// pointers need to point to valid UTF-8 encoded text with the respective
//!     /// given length. When the user clicks the button, the auto splitter's
//!     /// `on_settings_button` export is called.
//!     pub fn user_settings_add_button(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!     );
//!     /// Adds a new choice setting that the user can modify. This allows the user
//!     /// to choose between various options. The key is used to store the setting
//!     /// in the settings map and needs to be unique across all types of settings.
//!     /// The description is what's shown to the user. The key of the default
//!     /// option to show needs to be specified. The pointers need to point to
//!     /// valid UTF-8 encoded text with the respective given length.
//!     pub fn user_settings_add_choice(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!         default_option_key_ptr: *const u8,
//!         default_option_key_len: usize,
//!     );
//!     /// Adds a new option to a choice setting. The key needs to match the key of
//!     /// the choice setting that it's supposed to be added to. The option key is
//!     /// used as the value to store when the user chooses this option. The
//!     /// description is what's shown to the user. The pointers need to point to
//!     /// valid UTF-8 encoded text with the respective given length. Returns
//!     /// `true` if the option is at this point in time chosen by the user.
//!     pub fn user_settings_add_choice_option(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         option_key_ptr: *const u8,
//!         option_key_len: usize,
//!         option_description_ptr: *const u8,
//!         option_description_len: usize,
//!     ) -> bool;
//!     /// Adds a new file select setting that the user can modify. This allows the
//!     /// user to choose a file from the file system. The key is used to store the
//!     /// path of the file in the settings map and needs to be unique across all
//!     /// types of settings. The description is what's shown to the user. The
//!     /// pointers need to point to valid UTF-8 encoded text with the respective
//!     /// given length. The path is a path that is accessible through the WASI
//!     /// file system, so a Windows path of `C:\foo\bar.exe` would be stored as
//!     /// `/mnt/c/foo/bar.exe`.
//!     pub fn user_settings_add_file_select(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!     );
//!     /// Adds a filter to a file select setting. The key needs to match the key
//!     /// of the file select setting that it's supposed to be added to. The
//!     /// description is what's shown to the user for the specific filter. The
//!     /// description is optional. You may provide a null pointer if you don't
//!     /// want to specify a description. The pattern is a [glob
//!     /// pattern](https://en.wikipedia.org/wiki/Glob_(programming)) that is used
//!     /// to filter the files. The pattern generally only supports `*` wildcards,
//!     /// not `?` or brackets. This may however differ between frontends.
//!     /// Additionally `;` can't be used in Windows's native file dialog if it's
//!     /// part of the pattern. Multiple patterns may be specified by separating
//!     /// them with ASCII space characters. There are operating systems where glob
//!     /// patterns are not supported. A best effort lookup of the fitting MIME
//!     /// type may be used by a frontend on those operating systems instead. The
//!     /// pointers need to point to valid UTF-8 encoded text with the respective
//!     /// given length.
//!     pub fn user_settings_add_file_select_name_filter(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!         pattern_ptr: *const u8,
//!         pattern_len: usize,
//!     );
//!     /// Adds a filter to a file select setting. The key needs to match the key
//!     /// of the file select setting that it's supposed to be added to. The MIME
//!     /// type is what's used to filter the files. Most operating systems do not
//!     /// support MIME types, but the frontends are encouraged to look up the file
//!     /// extensions that are associated with the MIME type and use those as a
//!     /// filter in those cases. You may also use wildcards as part of the MIME
//!     /// types such as `image/*`. The support likely also varies between
//!     /// frontends however. The pointers need to point to valid UTF-8 encoded
//!     /// text with the respective given length.
//!     pub fn user_settings_add_file_select_mime_filter(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         mime_type_ptr: *const u8,
//!         mime_type_len: usize,
//!     );
//!     /// Adds a new text input setting that the user can modify. This allows the
//!     /// user to enter a free-form string. The key is used to store the value in
//!     /// the settings map and needs to be unique across all types of settings.
//!     /// The description is what's shown to the user. The default value is used
//!     /// if the key is not yet present in the settings map. The pointers need to
//!     /// point to valid UTF-8 encoded text with the respective given length.
//!     pub fn user_settings_add_text_input(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         description_ptr: *const u8,
//!         description_len: usize,
//!         default_value_ptr: *const u8,
//!         default_value_len: usize,
//!     );
//!     /// Adds a tooltip to a setting based on its key. A tooltip is useful for
//!     /// explaining the purpose of a setting to the user. The pointers need to
//!     /// point to valid UTF-8 encoded text with the respective given length.
//!     pub fn user_settings_set_tooltip(
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         tooltip_ptr: *const u8,
//!         tooltip_len: usize,
//!     );
//!     /// Stores the key of the settings button that is currently being invoked
//!     /// in the buffer given. Returns `false` if the buffer is too small or if
//!     /// no settings button is currently being invoked. After this call, no
//!     /// matter whether it was successful or not, the `buf_len_ptr` will be set
//!     /// to the required buffer size. If `false` is returned and the
//!     /// `buf_len_ptr` got set to 0, no settings button is currently being
//!     /// invoked. The key is guaranteed to be valid UTF-8 and is not
//!     /// nul-terminated.
//!     pub fn user_settings_get_button_key(buf_ptr: *mut u8, buf_len_ptr: *mut usize) -> bool;
//!
//!     /// Creates a new settings map. You own the settings map and are responsible
//!     /// for freeing it.
//!     pub safe fn settings_map_new() -> SettingsMap;
//!     /// Frees a settings map.
//!     pub fn settings_map_free(map: SettingsMap);
//!     /// Loads a copy of the currently set global settings map. Any changes to it
//!     /// are only perceived if it's stored back. You own the settings map and are
//!     /// responsible for freeing it.
//!     pub safe fn settings_map_load() -> SettingsMap;
//!     /// Stores a copy of the settings map as the new global settings map. This
//!     /// will overwrite the previous global settings map. You still retain
//!     /// ownership of the map, which means you still need to free it. There's a
//!     /// chance that the settings map was changed in the meantime, so those
//!     /// changes could get lost. Prefer using `settings_map_store_if_unchanged`
//!     /// if you want to avoid that.
//!     pub fn settings_map_store(map: SettingsMap);
//!     /// Stores a copy of the new settings map as the new global settings map if
//!     /// the map has not changed in the meantime. This is done by comparing the
//!     /// old map. You still retain ownership of both maps, which means you still
//!     /// need to free them. Returns `true` if the map was stored successfully.
//!     /// Returns `false` if the map was changed in the meantime.
//!     pub fn settings_map_store_if_unchanged(old_map: SettingsMap, new_map: SettingsMap) -> bool;
//!     /// Copies a settings map. No changes inside the copy affect the original
//!     /// settings map. You own the new settings map and are responsible for
//!     /// freeing it.
//!     pub fn settings_map_copy(map: SettingsMap) -> SettingsMap;
//!     /// Inserts a copy of the setting value into the settings map based on the
//!     /// key. If the key already exists, it will be overwritten. You still retain
//!     /// ownership of the setting value, which means you still need to free it.
//!     /// The pointer needs to point to valid UTF-8 encoded text with the given
//!     /// length.
//!     pub fn settings_map_insert(
//!         map: SettingsMap,
//!         key_ptr: *const u8,
//!         key_len: usize,
//!         value: SettingValue,
//!     );
//!     /// Gets a copy of the setting value from the settings map based on the key.
//!     /// Returns `None` if the key does not exist. Any changes to it are only
//!     /// perceived if it's stored back. You own the setting value and are
//!     /// responsible for freeing it. The pointer needs to point to valid UTF-8
//!     /// encoded text with the given length.
//!     pub fn settings_map_get(
//!         map: SettingsMap,
//!         key_ptr: *const u8,
//!         key_len: usize,
//!     ) -> Option<SettingValue>;
//!     /// Gets the length of a settings map.
//!     pub fn settings_map_len(map: SettingsMap) -> u64;
//!     /// Gets the key of a setting value from the settings map based on the index
//!     /// by storing it into the buffer provided. Returns `false` if the buffer is
//!     /// too small. After this call, no matter whether it was successful or not,
//!     /// the `buf_len_ptr` will be set to the required buffer size. If `false` is
//!     /// returned and the `buf_len_ptr` got set to 0, the index is out of bounds.
//!     /// The key is guaranteed to be valid UTF-8 and is not nul-terminated.
//!     pub fn settings_map_get_key_by_index(
//!         map: SettingsMap,
//!         idx: u64,
//!         buf_ptr: *mut u8,
//!         buf_len_ptr: *mut usize,
//!     ) -> bool;
//!     /// Gets a copy of the setting value from the settings map based on the
//!     /// index. Returns `None` if the index is out of bounds. Any changes to it
//!     /// are only perceived if it's stored back. You own the setting value and
//!     /// are responsible for freeing it.
//!     pub fn settings_map_get_value_by_index(map: SettingsMap, idx: u64) -> Option<SettingValue>;
//!
//!     /// Creates a new settings list. You own the settings list and are
//!     /// responsible for freeing it.
//!     pub safe fn settings_list_new() -> SettingsList;
//!     /// Frees a settings list.
//!     pub fn settings_list_free(list: SettingsList);
//!     /// Copies a settings list. No changes inside the copy affect the original
//!     /// settings list. You own the new settings list and are responsible for
//!     /// freeing it.
//!     pub fn settings_list_copy(list: SettingsList) -> SettingsList;
//!     /// Gets the length of a settings list.
//!     pub fn settings_list_len(list: SettingsList) -> u64;
//!     /// Gets a copy of the setting value from the settings list based on the
//!     /// index. Returns `None` if the index is out of bounds. Any changes to it
//!     /// are only perceived if it's stored back. You own the setting value and
//!     /// are responsible for freeing it.
//!     pub fn settings_list_get(list: SettingsList, idx: u64) -> Option<SettingValue>;
//!     /// Pushes a copy of the setting value to the end of the settings list. You
//!     /// still retain ownership of the setting value, which means you still need
//!     /// to free it.
//!     pub fn settings_list_push(list: SettingsList, value: SettingValue);
//!     /// Inserts a copy of the setting value into the settings list at the index
//!     /// given. Returns `false` if the index is out of bounds. No matter what
//!     /// happens, you still retain ownership of the setting value, which means
//!     /// you still need to free it.
//!     pub fn settings_list_insert(list: SettingsList, idx: u64, value: SettingValue) -> bool;
//!
//!     /// Creates a new setting value from a settings map. The value is a copy of
//!     /// the settings map. Any changes to the original settings map afterwards
//!     /// are not going to be perceived by the setting value. You own the setting
//!     /// value and are responsible for freeing it. You also retain ownership of
//!     /// the settings map, which means you still need to free it.
//!     pub fn setting_value_new_map(value: SettingsMap) -> SettingValue;
//!     /// Creates a new setting value from a settings list. The value is a copy of
//!     /// the settings list. Any changes to the original settings list afterwards
//!     /// are not going to be perceived by the setting value. You own the setting
//!     /// value and are responsible for freeing it. You also retain ownership of
//!     /// the settings list, which means you still need to free it.
//!     pub fn setting_value_new_list(value: SettingsList) -> SettingValue;
//!     /// Creates a new boolean setting value. You own the setting value and are
//!     /// responsible for freeing it.
//!     pub safe fn setting_value_new_bool(value: bool) -> SettingValue;
//!     /// Creates a new 64-bit signed integer setting value. You own the setting
//!     /// value and are responsible for freeing it.
//!     pub safe fn setting_value_new_i64(value: i64) -> SettingValue;
//!     /// Creates a new 64-bit floating point setting value. You own the setting
//!     /// value and are responsible for freeing it.
//!     pub safe fn setting_value_new_f64(value: f64) -> SettingValue;
//!     /// Creates a new string setting value. The pointer needs to point to valid
//!     /// UTF-8 encoded text with the given length. You own the setting value and
//!     /// are responsible for freeing it.
//!     pub fn setting_value_new_string(value_ptr: *const u8, value_len: usize) -> SettingValue;
//!     /// Frees a setting value.
//!     pub fn setting_value_free(value: SettingValue);
//!     /// Copies a setting value. No changes inside the copy affect the original
//!     /// setting value. You own the new setting value and are responsible for
//!     /// freeing it.
//!     pub fn setting_value_copy(value: SettingValue) -> SettingValue;
//!     /// Gets the type of a setting value.
//!     pub fn setting_value_get_type(value: SettingValue) -> SettingValueType;
//!     /// Gets the value of a setting value as a settings map by storing it into
//!     /// the pointer provided. Returns `false` if the setting value is not a
//!     /// settings map. No value is stored into the pointer in that case. No
//!     /// matter what happens, you still retain ownership of the setting value,
//!     /// which means you still need to free it. You own the settings map and are
//!     /// responsible for freeing it.
//!     pub fn setting_value_get_map(value: SettingValue, value_ptr: *mut SettingsMap) -> bool;
//!     /// Gets the value of a setting value as a settings list by storing it into
//!     /// the pointer provided. Returns `false` if the setting value is not a
//!     /// settings list. No value is stored into the pointer in that case. No
//!     /// matter what happens, you still retain ownership of the setting value,
//!     /// which means you still need to free it. You own the settings list and are
//!     /// responsible for freeing it.
//!     pub fn setting_value_get_list(value: SettingValue, value_ptr: *mut SettingsList) -> bool;
//!     /// Gets the value of a boolean setting value by storing it into the pointer
//!     /// provided. Returns `false` if the setting value is not a boolean. No
//!     /// value is stored into the pointer in that case. No matter what happens,
//!     /// you still retain ownership of the setting value, which means you still
//!     /// need to free it.
//!     pub fn setting_value_get_bool(value: SettingValue, value_ptr: *mut bool) -> bool;
//!     /// Gets the value of a 64-bit signed integer setting value by storing it
//!     /// into the pointer provided. Returns `false` if the setting value is not a
//!     /// 64-bit signed integer. No value is stored into the pointer in that case.
//!     /// No matter what happens, you still retain ownership of the setting value,
//!     /// which means you still need to free it.
//!     pub fn setting_value_get_i64(value: SettingValue, value_ptr: *mut i64) -> bool;
//!     /// Gets the value of a 64-bit floating point setting value by storing it
//!     /// into the pointer provided. Returns `false` if the setting value is not a
//!     /// 64-bit floating point number. No value is stored into the pointer in
//!     /// that case. No matter what happens, you still retain ownership of the
//!     /// setting value, which means you still need to free it.
//!     pub fn setting_value_get_f64(value: SettingValue, value_ptr: *mut f64) -> bool;
//!     /// Gets the value of a string setting value by storing it into the buffer
//!     /// provided. Returns `false` if the buffer is too small or if the setting
//!     /// value is not a string. After this call, no matter whether it was
//!     /// successful or not, the `buf_len_ptr` will be set to the required buffer
//!     /// size. If `false` is returned and the `buf_len_ptr` got set to 0, the
//!     /// setting value is not a string. The string is guaranteed to be valid
//!     /// UTF-8 and is not nul-terminated. No matter what happens, you still
//!     /// retain ownership of the setting value, which means you still need to
//!     /// free it.
//!     pub fn setting_value_get_string(
//!         value: SettingValue,
//!         buf_ptr: *mut u8,
//!         buf_len_ptr: *mut usize,
//!     ) -> bool;
//! }
//! ```
//!
//! On top of the runtime's API, there's also WASI 0.1 support. Considering WASI
//! itself is still in preview, the API is subject to change. Auto splitters
//! using WASI may need to be recompiled in the future. Limitations of the WASI
//! support:
//!
//! - `stdout` and `stdin` are unbound. Those streams currently do nothing.
//! - `stderr` is available for logging purposes. It is line buffered. Only
//!   completed lines or flushing it will cause the output to be logged.
//! - The file system is currently almost entirely empty. The host's file system
//!   is accessible through `/mnt`. It is entirely read-only. Windows paths are
//!   mapped to `/mnt/c`, `/mnt/d`, etc. to match WSL.
//! - There are no environment variables.
//! - There are no command line arguments.
//! - There is no networking.
//! - There is no threading.
//! - Time and random numbers are available.

pub mod list;

use crate::{
    event::{self, TimerQuery},
    platform::Arc,
    run::{StoredAutoSplitterSettings, StoredAutoSplitterSettingsParseError},
    timing::TimerPhase,
};
use arc_swap::ArcSwapOption;
use livesplit_auto_splitting::{
    AutoSplitter, Config, CreationError, LogLevel, Timer as AutoSplitTimer, TimerState,
};
pub use livesplit_auto_splitting::{settings, wasi_path};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

/// An error that the [`Runtime`] can return.
#[derive(Debug)]
pub enum Error {
    /// The runtime thread unexpectedly stopped.
    ThreadStopped,
    /// Failed loading the auto splitter.
    LoadFailed {
        /// The underlying error.
        source: CreationError,
    },
    /// Tried reloading the auto splitter when no auto splitter is loaded
    ImpossibleReload,
    /// Failed reading the auto splitter file.
    ReadFileFailed {
        /// The underlying error.
        source: io::Error,
    },
    /// Failed reading the auto splitter settings.
    SettingsLoadFailed,
    /// Failed parsing the auto splitter settings stored in the splits file.
    StoredSettingsLoadFailed {
        /// The underlying parsing error.
        source: StoredAutoSplitterSettingsParseError,
    },
    /// The asked setting was not found.
    SettingNotFound,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ThreadStopped => f.write_str("The runtime thread unexpectedly stopped."),
            Self::LoadFailed { .. } => f.write_str("Failed loading the auto splitter."),
            Self::ImpossibleReload => {
                f.write_str("Tried reloading the auto splitter when no auto splitter is loaded")
            }
            Self::ReadFileFailed { .. } => f.write_str("Failed reading the auto splitter file."),
            Self::SettingsLoadFailed => f.write_str("Failed reading the auto splitter settings."),
            Self::StoredSettingsLoadFailed { .. } => {
                f.write_str("Failed parsing the auto splitter settings stored in the splits file.")
            }
            Self::SettingNotFound => f.write_str("The asked setting was not found."),
        }
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::LoadFailed { source } => Some(source),
            Self::ReadFileFailed { source } => Some(source),
            Self::StoredSettingsLoadFailed { source } => Some(source),
            _ => None,
        }
    }
}

/// An auto splitter runtime that allows using an auto splitter provided as a
/// WebAssembly module to control a timer.
pub struct Runtime<T: event::CommandSink + TimerQuery + Send + Sync + 'static> {
    shared_state: Arc<SharedState<T>>,
    changed_sender: Sender<()>,
    start_updates: Option<Sender<()>>,
    runtime: livesplit_auto_splitting::Runtime,
    loaded_path: ArcSwapOption<PathBuf>,
    timer: ArcSwapOption<T>,
}

struct SharedState<T: 'static> {
    auto_splitter: ArcSwapOption<AutoSplitter<Timer<Arc<T>>>>,
    watchdog_state: Mutex<WatchdogState>,
    watchdog_state_update: Condvar,
}

enum WatchdogState {
    Unloaded,
    Shutdown,
    Tick(Instant),
}

impl<T> SharedState<T> {
    fn update_watchdog(&self, watchdog_state: WatchdogState) -> Result<(), ()> {
        let mut state = self.watchdog_state.lock().map_err(drop)?;
        // The owner may start updates and immediately drop the runtime before
        // the worker gets scheduled. Shutdown must remain the final state.
        if matches!(*state, WatchdogState::Shutdown) {
            return Err(());
        }
        *state = watchdog_state;
        self.watchdog_state_update.notify_one();
        Ok(())
    }
}

impl<T: event::CommandSink + TimerQuery + Send + Sync + 'static> Drop for Runtime<T> {
    fn drop(&mut self) {
        let _ = self.shared_state.update_watchdog(WatchdogState::Shutdown);
        if let Some(auto_splitter) = &*self.shared_state.auto_splitter.load() {
            let _ = self.unload();
            auto_splitter.interrupt_handle().interrupt();
        }
    }
}

impl<T: event::CommandSink + TimerQuery + Send + Sync + 'static> Default for Runtime<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: event::CommandSink + TimerQuery + Send + Sync + 'static> Runtime<T> {
    /// Starts the runtime. Doesn't actually load an auto splitter until
    /// [`load`][Runtime::load] is called.
    pub fn new() -> Self {
        let mut runtime = Self::new_suspended();
        runtime.start_updates();
        runtime
    }

    /// Creates a runtime that can load a module and configure its settings
    /// without running its first update. Call [`start_updates`](Self::start_updates)
    /// when the timer is ready to accept commands. Dropping a suspended
    /// runtime discards the module without running an update.
    pub fn new_suspended() -> Self {
        let (start_updates, start_receiver) = mpsc::channel();
        let (changed_sender, changed_receiver) = mpsc::channel();
        let shared_state = Arc::new(SharedState {
            auto_splitter: ArcSwapOption::from(None),
            watchdog_state: Mutex::new(WatchdogState::Unloaded),
            watchdog_state_update: Condvar::new(),
        });

        thread::Builder::new()
            .name("Auto Splitting Runtime".into())
            .spawn({
                let shared_state = shared_state.clone();
                move || {
                    // Wait outside the tick loop and its watchdog deadline.
                    // Dropping an unselected module closes the start channel.
                    if start_receiver.recv().is_ok() {
                        run(shared_state, changed_receiver);
                    }
                }
            })
            .unwrap();

        thread::Builder::new()
            .name("Auto Splitting Watchdog".into())
            .spawn({
                let shared_state = shared_state.clone();
                move || {
                    watchdog(shared_state);
                }
            })
            .unwrap();

        Self {
            shared_state,
            changed_sender,
            start_updates: Some(start_updates),
            // TODO: unwrap?
            runtime: livesplit_auto_splitting::Runtime::new(Config::default()).unwrap(),
            loaded_path: ArcSwapOption::from(None),
            timer: ArcSwapOption::from(None),
        }
    }

    /// Enables updates for the currently loaded module and any subsequent
    /// loads. Calling this again or on a runtime created with [`new`](Self::new)
    /// leaves the running module and its tick schedule intact.
    pub fn start_updates(&mut self) {
        if let Some(start) = self.start_updates.take() {
            start
                .send(())
                .expect("the worker holds its receiver until updates start");
        }
    }

    /// Attempts to load a WebAssembly file containing an auto splitter module
    /// from the specified path.
    ///
    /// The settings stored in the timer's run are passed to the auto splitter
    /// during instantiation. Settings without a stored script path are accepted
    /// for compatibility with frontends that provide a fixed script externally.
    /// When a path is stored, it needs to match `path` so settings from a
    /// previously selected auto splitter are not applied to a different one.
    pub fn load_from_path(&self, timer: T, path: PathBuf) -> Result<(), Error> {
        let timer = Arc::new(timer);
        self.timer.store(Some(timer.clone()));
        self.unload()?;

        let settings_map = {
            let timer = timer.get_timer();
            settings_map_for_path(timer.run(), &path)
                .map_err(|source| Error::StoredSettingsLoadFailed { source })?
        };

        self.load_with_settings(timer, path, settings_map)
    }

    /// Loads the auto splitter configured in the timer's run together with its
    /// stored settings. If no script path is configured, the currently loaded
    /// auto splitter is unloaded and [`None`] is returned.
    ///
    /// This is the preferred entry point when a frontend opens or replaces a
    /// splits file, as it keeps parsing, unloading, and instantiation entirely
    /// within livesplit-core.
    pub fn load(&self, timer: T) -> Result<Option<PathBuf>, Error> {
        let timer = Arc::new(timer);
        self.timer.store(Some(timer.clone()));
        self.unload()?;

        let stored_settings = {
            let timer = timer.get_timer();
            timer
                .run()
                .stored_auto_splitter_settings()
                .map_err(|source| Error::StoredSettingsLoadFailed { source })?
        };

        let path = stored_settings
            .script_path()
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        let settings_map = (!stored_settings.settings_map().is_empty())
            .then(|| stored_settings.into_settings_map());

        // A run's selection is authoritative. In particular, a missing or
        // invalid replacement must not leave the previous run's module active.
        let Some(path) = path else {
            return Ok(None);
        };

        self.load_with_settings(timer, path.clone(), settings_map)?;
        Ok(Some(path))
    }

    fn load_with_settings(
        &self,
        timer: Arc<T>,
        path: PathBuf,
        settings_map: Option<settings::Map>,
    ) -> Result<(), Error> {
        let data = fs::read(&path).map_err(|e| Error::ReadFileFailed { source: e })?;

        let auto_splitter = self
            .runtime
            .compile(&data)
            .map_err(|e| Error::LoadFailed { source: e })?
            .instantiate(Timer(timer), settings_map, None)
            .map_err(|e| Error::LoadFailed { source: e })?;

        self.shared_state
            .auto_splitter
            .store(Some(Arc::new(auto_splitter)));
        self.loaded_path.store(Some(Arc::new(path)));

        self.changed_sender
            .send(())
            .map_err(|_| Error::ThreadStopped)
    }

    /// Unloads the current auto splitter. This will _not_ return an error if
    /// there isn't currently an auto splitter loaded, only if the runtime
    /// thread stops unexpectedly.
    pub fn unload(&self) -> Result<(), Error> {
        self.shared_state.auto_splitter.store(None);
        self.loaded_path.store(None);

        self.changed_sender
            .send(())
            .map_err(|_| Error::ThreadStopped)
    }

    /// Returns the path of the currently loaded auto splitter.
    pub fn loaded_path(&self) -> Option<PathBuf> {
        self.loaded_path.load_full().as_deref().cloned()
    }

    /// Stores the currently loaded auto splitter path and its live settings map
    /// in the run of the timer provided to [`load`](Self::load) or
    /// [`load_from_path`](Self::load_from_path).
    ///
    /// Frontends should call this before saving splits and whenever they want
    /// the active run to reflect runtime-side setting changes. If no auto
    /// splitter is loaded, any previously stored path and settings are cleared.
    pub fn store_settings(&self) {
        let Some(timer) = self.timer.load_full() else {
            return;
        };

        let mut stored_settings = StoredAutoSplitterSettings::new();
        stored_settings.set_script_path(
            self.loaded_path()
                .map(|path| path.to_string_lossy().into_owned()),
        );

        if let Some(settings_map) = self.settings_map().filter(|map| !map.is_empty()) {
            stored_settings.set_settings_map(settings_map);
        }

        drop(timer.set_auto_splitter_settings(stored_settings));
    }

    /// Accesses a copy of the currently stored settings. The auto splitter can
    /// change these at any time. If you intend to make modifications to the
    /// settings, you need to set them again via
    /// [`set_settings_map`](Self::set_settings_map) or
    /// [`set_settings_map_if_unchanged`](Self::set_settings_map_if_unchanged).
    pub fn settings_map(&self) -> Option<settings::Map> {
        Some(
            self.shared_state
                .auto_splitter
                .load()
                .as_ref()?
                .settings_map(),
        )
    }

    /// Unconditionally sets the settings map.
    pub fn set_settings_map(&self, map: settings::Map) -> Option<()> {
        self.shared_state
            .auto_splitter
            .load()
            .as_ref()?
            .set_settings_map(map);
        Some(())
    }

    /// Sets the settings map if it didn't change in the meantime. Returns
    /// [`true`] if it got set and [`false`] if it didn't. The auto splitter may
    /// by itself change the settings map within each update. So changing the
    /// settings from outside may race the auto splitter. You may use this to
    /// reapply the changes if the auto splitter changed the settings in the
    /// meantime. Returns [`None`] if there is no auto splitter loaded.
    pub fn set_settings_map_if_unchanged(
        &self,
        old: &settings::Map,
        new: settings::Map,
    ) -> Option<bool> {
        Some(
            self.shared_state
                .auto_splitter
                .load()
                .as_ref()?
                .set_settings_map_if_unchanged(old, new),
        )
    }

    /// Accesses all the settings widgets that are meant to be shown to and
    /// modified by the user. The auto splitter may change these settings
    /// widgets within each update. You should change the settings widgets that
    /// are shown whenever this changes. This list can't tear. Any changes from
    /// within the auto splitter can only be perceived once the auto splitter
    /// tick is complete. Any changes the user does to these widgets should be
    /// applied to the settings map and stored back.
    pub fn settings_widgets(&self) -> Option<Arc<Vec<settings::Widget>>> {
        Some(
            self.shared_state
                .auto_splitter
                .load()
                .as_ref()?
                .settings_widgets(),
        )
    }

    /// Invokes the auto splitter's `on_settings_button` export for the given
    /// settings button key. Returns [`None`] if there is no auto splitter
    /// loaded. If the auto splitter traps, it is unloaded.
    pub fn invoke_settings_button(&self, key: &str) -> Option<()> {
        let auto_splitter = self.shared_state.auto_splitter.load();
        let auto_splitter = auto_splitter.as_ref()?;
        if let Err(e) = auto_splitter.invoke_settings_button(key) {
            self.shared_state.auto_splitter.store(None);
            log::error!(target: "Auto Splitter", "Unloaded, because the script trapped: {:?}", e);
            let _ = self.changed_sender.send(());
        }
        Some(())
    }
}

fn settings_map_for_path(
    run: &crate::Run,
    path: &Path,
) -> Result<Option<settings::Map>, StoredAutoSplitterSettingsParseError> {
    let stored_settings = run.stored_auto_splitter_settings()?;
    let belongs_to_path = stored_settings
        .script_path()
        .is_none_or(|stored_path| Path::new(stored_path) == path);

    Ok(
        (belongs_to_path && !stored_settings.settings_map().is_empty())
            .then(|| stored_settings.into_settings_map()),
    )
}

// This newtype is required because [`SharedTimer`](crate::timing::SharedTimer)
// is an Arc<RwLock<T>>, so we can't implement the trait directly on it.
struct Timer<E>(E);

impl<E: event::CommandSink + TimerQuery + Send + 'static> AutoSplitTimer for Timer<E> {
    fn state(&self) -> TimerState {
        match self.0.get_timer().current_phase() {
            TimerPhase::NotRunning => TimerState::NotRunning,
            TimerPhase::Running => TimerState::Running,
            TimerPhase::Paused => TimerState::Paused,
            TimerPhase::Ended => TimerState::Ended,
        }
    }

    fn current_split_index(&self) -> Option<usize> {
        self.0.get_timer().current_split_index()
    }

    fn segment_splitted(&self, idx: usize) -> Option<bool> {
        let t = self.0.get_timer();
        if idx >= t.current_split_index()? {
            return None;
        }
        Some(
            t.run()
                .segments()
                .get(idx)?
                .split_time()
                .real_time
                .is_some(),
        )
    }

    fn start(&mut self) {
        drop(self.0.start());
    }

    fn split(&mut self) {
        drop(self.0.split());
    }

    fn skip_split(&mut self) {
        drop(self.0.skip_split());
    }

    fn undo_split(&mut self) {
        drop(self.0.undo_split());
    }

    fn reset(&mut self) {
        // A module can start the next attempt on the very next instruction.
        // Tell the frontend to record this attempt without waiting for input.
        drop(self.0.reset(Some(true)));
    }

    fn set_game_time(&mut self, time: time::Duration) {
        drop(self.0.set_game_time(time.into()));
    }

    fn pause_game_time(&mut self) {
        drop(self.0.pause_game_time());
    }

    fn resume_game_time(&mut self) {
        drop(self.0.resume_game_time());
    }

    fn set_variable(&mut self, name: &str, value: &str) {
        drop(self.0.set_custom_variable(name.into(), value.into()));
    }

    fn log_auto_splitter(&mut self, message: fmt::Arguments) {
        log::info!(target: "Auto Splitter", "{message}");
    }

    fn log_runtime(&mut self, message: fmt::Arguments, log_level: LogLevel) {
        let level = match log_level {
            LogLevel::Trace => log::Level::Trace,
            LogLevel::Debug => log::Level::Debug,
            LogLevel::Info => log::Level::Info,
            LogLevel::Warning => log::Level::Warn,
            LogLevel::Error => log::Level::Error,
        };
        log::log!(target: "Auto Splitter", level, "{message}");
    }
}

fn run<T: event::CommandSink + TimerQuery + Send + Sync>(
    shared_state: Arc<SharedState<T>>,
    changed_receiver: Receiver<()>,
) {
    'back_to_not_having_an_auto_splitter: loop {
        if shared_state
            .update_watchdog(WatchdogState::Unloaded)
            .is_err()
        {
            return;
        }

        while shared_state.auto_splitter.load().is_none() {
            if changed_receiver.recv().is_err() {
                return;
            }
        }

        log::info!(target: "Auto Splitter", "Loaded auto splitter");
        let mut next_tick = Instant::now();

        if shared_state
            .update_watchdog(WatchdogState::Tick(next_tick))
            .is_err()
        {
            return;
        }

        loop {
            let result =
                changed_receiver.recv_timeout(next_tick.saturating_duration_since(Instant::now()));

            let Some(auto_splitter) = &*shared_state.auto_splitter.load() else {
                log::info!(target: "Auto Splitter", "Unloaded");
                continue 'back_to_not_having_an_auto_splitter;
            };
            let auto_splitter = &**auto_splitter;

            match result {
                Ok(()) => {
                    log::info!(target: "Auto Splitter", "Replaced auto splitter");
                    next_tick = Instant::now();
                    if shared_state
                        .update_watchdog(WatchdogState::Tick(next_tick))
                        .is_err()
                    {
                        return;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    // Actually the default happy path.
                }
            }

            // Intentionally not part of the if let to ensure the lock is
            // released early.
            let result = auto_splitter.lock().update();

            if let Err(e) = result {
                shared_state.auto_splitter.store(None);
                log::error!(target: "Auto Splitter", "Unloaded, because the script trapped: {:?}", e);
                continue 'back_to_not_having_an_auto_splitter;
            }

            next_tick = next_tick
                .checked_add(auto_splitter.tick_rate())
                .unwrap_or(next_tick);

            if shared_state
                .update_watchdog(WatchdogState::Tick(next_tick))
                .is_err()
            {
                return;
            }
        }
    }
}

fn watchdog<T: event::CommandSink + TimerQuery + Send + Sync>(shared_state: Arc<SharedState<T>>) {
    const TIMEOUT: Duration = Duration::from_secs(5);
    let mut has_timed_out = false;

    let Ok(mut state) = shared_state.watchdog_state.lock() else {
        return;
    };

    loop {
        state = match *state {
            WatchdogState::Unloaded => match shared_state.watchdog_state_update.wait(state) {
                Ok(new_state) => new_state,
                _ => return,
            },
            WatchdogState::Shutdown => return,
            WatchdogState::Tick(next_tick) => {
                let timeout_instant = next_tick.checked_add(TIMEOUT).unwrap_or(next_tick);
                let timeout_duration = timeout_instant.saturating_duration_since(Instant::now());

                let Ok((new_state, result)) = shared_state
                    .watchdog_state_update
                    .wait_timeout(state, timeout_duration)
                else {
                    return;
                };

                if result.timed_out() {
                    if !has_timed_out {
                        log::error!(target: "Auto Splitter", "timeout, no update in {} seconds", TIMEOUT.as_secs_f32());
                        has_timed_out = true;
                    }
                    if let Some(auto_splitter) = &*shared_state.auto_splitter.load() {
                        auto_splitter.interrupt_handle().interrupt();
                    }
                } else {
                    has_timed_out = false;
                }

                new_state
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT_PATH: &str = "Auto Splitters/Game.wasm";

    #[test]
    fn suspended_runtime_preserves_the_first_update() {
        // The fixture calls timer_start exactly once, on its first update.
        // A retry on every tick would hide a first update consumed too early.
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/auto_splitting/start_once.wasm");
        let mut run = crate::Run::new();
        run.push_segment(crate::Segment::new("Finish"));
        let timer = crate::Timer::new(run).unwrap().into_shared();

        for start in [false, true] {
            let mut runtime = Runtime::new_suspended();
            runtime.load_from_path(timer.clone(), path.clone()).unwrap();
            assert_eq!(runtime.loaded_path().as_deref(), Some(path.as_path()));
            assert_eq!(
                timer.read().unwrap().current_phase(),
                TimerPhase::NotRunning
            );

            if start {
                runtime.start_updates();
                runtime.start_updates();
                let deadline = Instant::now() + Duration::from_secs(5);
                while timer.read().unwrap().current_phase() == TimerPhase::NotRunning {
                    assert!(
                        Instant::now() < deadline,
                        "the first update should start the timer"
                    );
                    thread::yield_now();
                }
            }

            // Wait for both workers to exit before observing the final phase:
            // dropping a suspended runtime must never release its first update.
            let workers = Arc::downgrade(&runtime.shared_state);
            drop(runtime);
            let deadline = Instant::now() + Duration::from_secs(5);
            while workers.strong_count() != 0 {
                assert!(
                    Instant::now() < deadline,
                    "runtime workers should exit on drop"
                );
                thread::yield_now();
            }
            let expected = if start {
                TimerPhase::Running
            } else {
                TimerPhase::NotRunning
            };
            assert_eq!(timer.read().unwrap().current_phase(), expected);
        }
    }

    #[test]
    fn stored_settings_are_only_loaded_for_their_script() {
        let mut run = crate::Run::new();
        let mut stored_settings = StoredAutoSplitterSettings::new();
        stored_settings.set_script_path(Some(SCRIPT_PATH));

        let mut settings_map = settings::Map::new();
        settings_map.insert("enabled".into(), settings::Value::Bool(true));
        stored_settings.set_settings_map(settings_map.clone());
        run.set_stored_auto_splitter_settings(&stored_settings);

        assert_eq!(
            settings_map_for_path(&run, Path::new(SCRIPT_PATH)).unwrap(),
            Some(settings_map)
        );
        assert_eq!(
            settings_map_for_path(&run, Path::new("Auto Splitters/Other.wasm")).unwrap(),
            None
        );
    }

    #[test]
    fn settings_without_a_script_path_support_fixed_script_frontends() {
        let mut run = crate::Run::new();
        let mut stored_settings = StoredAutoSplitterSettings::new();
        let mut settings_map = settings::Map::new();
        settings_map.insert("enabled".into(), settings::Value::Bool(true));
        stored_settings.set_settings_map(settings_map.clone());
        run.set_stored_auto_splitter_settings(&stored_settings);

        assert_eq!(
            settings_map_for_path(&run, Path::new(SCRIPT_PATH)).unwrap(),
            Some(settings_map)
        );
    }

    #[test]
    fn foreign_operating_system_paths_do_not_match_local_paths() {
        let paths = [
            (
                r"C:\Auto Splitters\Game.wasm",
                "/home/runner/auto-splitters/Game.wasm",
            ),
            (
                "/home/runner/auto-splitters/Game.wasm",
                r"C:\Auto Splitters\Game.wasm",
            ),
        ];

        for (stored_path, local_path) in paths {
            let mut run = crate::Run::new();
            let mut stored_settings = StoredAutoSplitterSettings::new();
            stored_settings.set_script_path(Some(stored_path));

            let mut settings_map = settings::Map::new();
            settings_map.insert("enabled".into(), settings::Value::Bool(true));
            stored_settings.set_settings_map(settings_map);
            run.set_stored_auto_splitter_settings(&stored_settings);

            // A path from another operating system cannot identify the local
            // script, so its settings must not leak into the replacement.
            assert_eq!(
                settings_map_for_path(&run, Path::new(local_path)).unwrap(),
                None
            );
        }
    }

    #[test]
    fn foreign_operating_system_script_path_is_reported_as_load_error() {
        let foreign_path = if cfg!(windows) {
            "/home/__livesplit_foreign_path_test__/missing.wasm"
        } else {
            r"Z:\__livesplit_foreign_path_test__\missing.wasm"
        };

        let mut run = crate::Run::new();
        run.push_segment(crate::Segment::new("Segment"));
        let mut stored_settings = StoredAutoSplitterSettings::new();
        stored_settings.set_script_path(Some(foreign_path));
        run.set_stored_auto_splitter_settings(&stored_settings);

        let timer = crate::Timer::new(run).unwrap().into_shared();
        let runtime = Runtime::new();

        assert!(matches!(
            runtime.load(timer),
            Err(Error::ReadFileFailed { .. })
        ));
        assert_eq!(runtime.loaded_path(), None);
    }

    #[test]
    fn runtime_stores_settings_in_the_timer_it_loaded() {
        let mut run = crate::Run::new();
        run.push_segment(crate::Segment::new("Segment"));

        let mut stored_settings = StoredAutoSplitterSettings::new();
        let mut settings_map = settings::Map::new();
        settings_map.insert("enabled".into(), settings::Value::Bool(true));
        stored_settings.set_settings_map(settings_map);
        run.set_stored_auto_splitter_settings(&stored_settings);

        let timer = crate::Timer::new(run).unwrap().into_shared();
        let runtime = Runtime::new();

        assert_eq!(runtime.load(timer.clone()).unwrap(), None);
        runtime.store_settings();

        assert!(
            timer
                .read()
                .unwrap()
                .run()
                .stored_auto_splitter_settings()
                .unwrap()
                .is_empty()
        );
    }
}
