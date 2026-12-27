//! Property tests for the app crate, in one test binary so the (large) app links once: the
//! settings file, undo/redo and the paste stack.
mod paste_stack;
mod settings;
mod undo;
