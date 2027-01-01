//! PHP's call stack for the recursions that are as deep as a template.
//!
//! PHP keeps the frames of its functions on the heap. The frames of this
//! port are on the thread's stack, which has a fixed size, and a full
//! stack stops the whole process. A program that reads templates at run
//! time ([`crate::interpreter`]) gets their nesting from its users, so
//! each of these recursions starts its next level with [`with_room`].
//!
//! Upstream: none

/// The stack that must be free when a level starts.
const RED_ZONE: usize = 256 * 1024;

/// The size of each new part of the stack.
const SEGMENT: usize = 4 * 1024 * 1024;

/// Runs `call` with at least 256 KiB of free stack: on the thread's stack
/// when it has that much free, and else on a new part from the heap.
pub fn with_room<T>(call: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(RED_ZONE, SEGMENT, call)
}
