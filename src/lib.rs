//! Streaming encode and decode.
//!
//! The crate is `no_std`. Every feature is off unless you enable it.
//! A value reads itself through [`FromStream`](crate::traits::read::FromStream)
//! and writes itself through [`ToStream`](crate::traits::write::ToStream).
//! Caller-owned state uses
//! [`FromStreamWithState`](crate::traits::read::FromStreamWithState) and
//! [`ToStreamWithState`](crate::traits::write::ToStreamWithState).
//! [`DecodeInterrupt`] keeps a value error separate from a stream failure.
//! See [`streamable`] for implementing these traits.
//!
//! ```
//! use streamy::primitives::U16BE;
//! use streamy::traits::read::FromStream;
//! use streamy::traits::write::ToStream;
//!
//! let value = U16BE(0x0102);
//! let mut buffer = [0u8; 2];
//! value.to_stream(&mut &mut buffer[..]).unwrap();
//! assert_eq!(buffer, [0x01, 0x02]);
//!
//! let decoded = U16BE::from_stream(&mut &buffer[..]).unwrap();
//! assert_eq!(decoded, value);
//! ```
//!
//! [`primitives`] are fixed-width numbers. [`composites`] are arrays, `()`,
//! and tuples when the `tuples` feature is on. [`implementations`] are the
//! byte streams. [`traits`] are the read and write traits.
//!
//! # Features
//!
//! * `std` implements [`StreamReader`](crate::traits::read::StreamReader) for
//!   every `std::io::Read` and [`StreamWriter`](crate::traits::write::StreamWriter)
//!   for every `std::io::Write`.
//! * `async` adds the asynchronous read and write traits. `&[u8]` implements
//!   the asynchronous reader and `&mut [u8]` implements the asynchronous
//!   writer. `Blocking` wraps a sync stream and calls its sync methods; that
//!   future blocks the current thread while the sync stream blocks.
//! * `tuples` implements the read and write traits for tuples of 1 to 12
//!   elements. Arrays and `()` are implemented either way.

#![no_std]

use core::fmt::{Display, Formatter};

pub mod composites;
pub mod implementations;
mod macros;
pub mod primitives;
pub mod traits;

/// A read stopped because the value failed or the stream failed.
/// There are no guarantees about the stream's state after an interrupt.
///
/// [`FromStream`](crate::traits::read::FromStream) and
/// [`FromStreamWithState`](crate::traits::read::FromStreamWithState) return
/// this type. See [`streamable`] for implementing a read. `V` is the value's
/// [`ReadError::Error`](crate::traits::read::ReadError::Error). `S` is
/// [`ReadStream::Error`](crate::traits::read::ReadStream::Error). A value whose
/// read cannot fail uses `!` for `V`. A write fails with the writer's own error.
///
/// Both sides display through this type. With the `std` feature, this type
/// implements `std::error::Error` when `V` and `S` do. `source` returns the
/// side that failed.
#[must_use = "the state of a stream is not known after an interrupt"]
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum DecodeInterrupt<V, S> {
    ValueError(V),
    StreamError(S),
}

impl<V, S> From<V> for DecodeInterrupt<V, S> {
    fn from(value: V) -> Self {
        Self::ValueError(value)
    }
}

impl<V, S> Display for DecodeInterrupt<V, S>
where
    V: Display,
    S: Display,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ValueError(error) => write!(f, "value error: {error}"),
            Self::StreamError(error) => write!(f, "stream error: {error}"),
        }
    }
}

#[cfg(feature = "std")]
mod std {
    use super::*;

    extern crate std;

    impl<V, S> std::error::Error for DecodeInterrupt<V, S>
    where
        V: std::error::Error + 'static,
        S: std::error::Error + 'static,
    {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            match self {
                Self::ValueError(error) => Some(error),
                Self::StreamError(error) => Some(error),
            }
        }
    }
}
