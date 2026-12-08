//! Read and write traits.
//!
//! See [`streamable`](crate::streamable) for implementing the value traits.
//!
//! [`read`] decodes a value from a [`StreamReader`](read::StreamReader).
//! [`mod@write`] encodes a value into a [`StreamWriter`](write::StreamWriter).
//! [`ReadError`](read::ReadError) names the error a value produces when it
//! rejects its input. [`ReadStream`](read::ReadStream) names the error a byte
//! stream produces. [`crate::DecodeInterrupt`] keeps that error separate
//! from a stream failure. [`FromStreamWithState`](read::FromStreamWithState)
//! and [`ToStreamWithState`](write::ToStreamWithState) carry caller-owned
//! state. The byte-stream traits are implemented in
//! [`crate::implementations`].

/// Traits for reading a value from a byte stream.
pub mod read {
    use crate::DecodeInterrupt;

    /// The error a value produces when it rejects its input.
    ///
    /// [`FromStream`] and [`FromStreamWithState`] require this trait. With this
    /// crate's `async` feature, the asynchronous read traits require it too.
    /// Those traits share this associated type and do not declare their own.
    ///
    /// See [`streamable`](crate::streamable) for implementing this trait.
    pub trait ReadError {
        /// The error produced when the value rejects its input.
        ///
        /// A stream failure is [`DecodeInterrupt::StreamError`] and carries
        /// [`ReadStream::Error`]. [`DecodeInterrupt::ValueError`] carries this
        /// type.
        type Error;
    }

    /// A value that can read itself from a byte stream.
    ///
    /// The read error is [`ReadError::Error`]. See
    /// [`streamable`](crate::streamable) for implementing this trait. The
    /// asynchronous counterpart is separate and is present with the `async`
    /// feature.
    pub trait FromStream: ReadError + Sized {
        /// Read `Self` from `stream`.
        ///
        /// [`DecodeInterrupt::ValueError`] carries [`ReadError::Error`].
        /// [`DecodeInterrupt::StreamError`] carries [`ReadStream::Error`].
        /// If the stream returns an error, there are no guarantees about its
        /// state.
        fn from_stream<S>(stream: &mut S) -> Result<Self, DecodeInterrupt<Self::Error, S::Error>>
        where
            S: StreamReader;
    }

    /// A value that reads itself with caller-owned state.
    ///
    /// The read error is [`ReadError::Error`]. See
    /// [`streamable`](crate::streamable) for implementing this trait.
    pub trait FromStreamWithState: ReadError + Sized {
        /// Data the caller keeps across reads.
        ///
        /// Each call borrows it mutably. The caller owns the value between calls.
        type State;

        /// Read `Self`, updating `state`.
        ///
        /// [`DecodeInterrupt::ValueError`] carries [`ReadError::Error`].
        /// [`DecodeInterrupt::StreamError`] carries [`ReadStream::Error`].
        /// If the stream returns an error, there are no guarantees about its
        /// state.
        fn from_stream_with_state<S>(
            state: &mut Self::State,
            stream: &mut S,
        ) -> Result<Self, DecodeInterrupt<Self::Error, S::Error>>
        where
            S: StreamReader;
    }

    /// The error a byte stream produces when it cannot produce bytes.
    ///
    /// [`StreamReader`] requires this trait. With this crate's `async` feature,
    /// the asynchronous reader requires it too. Those traits share this
    /// associated type and do not declare their own.
    pub trait ReadStream {
        /// Failure while producing bytes.
        ///
        /// [`OutOfBytes`](crate::implementations::OutOfBytes) builds a new error
        /// of this type in the case of being wrapped by a limited stream.
        type Error: From<crate::implementations::OutOfBytes>;
    }

    /// A source of bytes for [`FromStream`] and [`FromStreamWithState`].
    ///
    /// The error is [`ReadStream::Error`].
    /// If the stream returns an error, there are no guarantees about its state.
    pub trait StreamReader: ReadStream {
        /// Fill `bytes` from the stream.
        ///
        /// Every byte of the slice is filled. A short read is an error. An empty
        /// slice succeeds and consumes nothing.
        fn read_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error>;

        /// Discard `count` bytes.
        ///
        /// Fewer than `count` bytes remaining is an error. A count of zero
        /// succeeds and consumes nothing.
        fn skip_bytes(&mut self, count: usize) -> Result<(), Self::Error>;
    }

    /// Asynchronous read traits.
    ///
    /// Present when this crate is compiled with the `async` feature. Each method
    /// returns a [`Future`]. See [`streamable`](crate::streamable) for
    /// implementing [`AsyncFromStream`](asynchronous::AsyncFromStream) and
    /// [`AsyncFromStreamWithState`](asynchronous::AsyncFromStreamWithState).
    #[cfg(feature = "async")]
    pub mod asynchronous {
        use crate::DecodeInterrupt;

        /// A value that can read itself from an asynchronous byte stream.
        ///
        /// This is the asynchronous counterpart of [`super::FromStream`]. The
        /// read error is [`super::ReadError::Error`]. Implementing this trait
        /// requires [`super::ReadError`]. It does not require
        /// [`super::FromStream`].
        pub trait AsyncFromStream: super::ReadError + Sized {
            /// Read `Self` from `stream`.
            ///
            /// The future's output uses [`DecodeInterrupt`] the same way
            /// [`super::FromStream::from_stream`] does. If the stream returns
            /// an error, there are no guarantees about its state.
            fn from_stream_async<S>(
                stream: &mut S,
            ) -> impl Future<Output = Result<Self, DecodeInterrupt<Self::Error, S::Error>>>
            where
                S: AsyncStreamReader;
        }

        /// A value that reads itself asynchronously with caller-owned state.
        ///
        /// This is the asynchronous counterpart of [`super::FromStreamWithState`].
        /// See [`streamable`](crate::streamable) for implementing this trait.
        /// The read error is [`super::ReadError::Error`]. This trait's `State`
        /// is separate from [`super::FromStreamWithState::State`].
        pub trait AsyncFromStreamWithState: super::ReadError + Sized {
            /// Data the caller keeps across reads.
            ///
            /// Each call borrows it mutably. The caller owns the value between calls.
            type State;

            /// Read `Self`, updating `state`.
            ///
            /// The future's output uses [`DecodeInterrupt`] the same way
            /// [`super::FromStreamWithState::from_stream_with_state`] does. If
            /// the stream returns an error, there are no guarantees about its
            /// state.
            fn from_stream_with_state_async<S>(
                state: &mut Self::State,
                stream: &mut S,
            ) -> impl Future<Output = Result<Self, DecodeInterrupt<Self::Error, S::Error>>>
            where
                S: AsyncStreamReader;
        }

        /// An asynchronous source of bytes.
        ///
        /// This is the asynchronous counterpart of [`super::StreamReader`].
        /// The error is [`super::ReadStream::Error`].
        /// `&[u8]` implements it by calling the sync slice methods.
        pub trait AsyncStreamReader: super::ReadStream {
            /// Fill `bytes` from the stream.
            ///
            /// The future completes with the same contract as
            /// [`super::StreamReader::read_bytes`]: the whole slice is filled,
            /// and a short read is an error.
            fn read_bytes_async(
                &mut self,
                bytes: &mut [u8],
            ) -> impl Future<Output = Result<(), Self::Error>>;

            /// Discard `count` bytes.
            ///
            /// The future completes with the same contract as
            /// [`super::StreamReader::skip_bytes`].
            fn skip_bytes_async(
                &mut self,
                count: usize,
            ) -> impl Future<Output = Result<(), Self::Error>>;
        }
    }
}

/// Traits for writing a value to a byte stream.
pub mod write {
    /// A value that can write itself to a byte stream.
    ///
    /// See [`streamable`](crate::streamable) for implementing this trait. The
    /// asynchronous counterpart is separate and is present with the `async`
    /// feature.
    ///
    /// The value has no error type of its own. A failure is [`StreamWriter::Error`].
    /// If the stream returns an error, there are no guarantees about its state.
    pub trait ToStream {
        /// Write `self` to `stream`.
        fn to_stream<S>(&self, stream: &mut S) -> Result<(), S::Error>
        where
            S: StreamWriter;
    }

    /// A value that writes itself with caller-owned state.
    ///
    /// See [`streamable`](crate::streamable) for implementing this trait.
    ///
    /// The value has no error type of its own. A failure is [`StreamWriter::Error`].
    /// If the stream returns an error, there are no guarantees about its state.
    pub trait ToStreamWithState {
        /// Data the caller keeps across writes.
        ///
        /// Each call borrows it mutably. The caller owns the value between calls.
        type State;

        /// Write `self`, updating `state`.
        fn to_stream_with_state<S>(
            &self,
            state: &mut Self::State,
            stream: &mut S,
        ) -> Result<(), S::Error>
        where
            S: StreamWriter;
    }

    /// A sink for bytes produced by [`ToStream`] and [`ToStreamWithState`].
    ///
    /// If the stream returns an error, there are no guarantees about its state.
    pub trait StreamWriter {
        /// Failure while accepting bytes.
        type Error;

        /// Write every byte of `bytes`.
        ///
        /// A short write is an error. An empty slice succeeds and writes nothing.
        fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;
    }

    /// Asynchronous write traits.
    ///
    /// Present when this crate is compiled with the `async` feature. Each method
    /// returns a [`Future`]. See [`streamable`](crate::streamable) for
    /// implementing [`AsyncToStream`](asynchronous::AsyncToStream) and
    /// [`AsyncToStreamWithState`](asynchronous::AsyncToStreamWithState).
    #[cfg(feature = "async")]
    pub mod asynchronous {
        /// A value that can write itself to an asynchronous byte stream.
        ///
        /// This is the asynchronous counterpart of [`super::ToStream`]. The value
        /// has no error type of its own. A failure is [`AsyncStreamWriter::Error`].
        /// If the stream returns an error, there are no guarantees about its
        /// state. Implementing this trait does not require [`super::ToStream`].
        pub trait AsyncToStream {
            /// Write `self` to `stream`.
            fn to_stream_async<S>(
                &self,
                stream: &mut S,
            ) -> impl Future<Output = Result<(), S::Error>>
            where
                S: AsyncStreamWriter;
        }

        /// A value that writes itself asynchronously with caller-owned state.
        ///
        /// This is the asynchronous counterpart of [`super::ToStreamWithState`].
        /// See [`streamable`](crate::streamable) for implementing this trait.
        /// The value has no error type of its own. A failure is
        /// [`AsyncStreamWriter::Error`]. If the stream returns an error, there
        /// are no guarantees about its state. This trait's `State` is separate from
        /// [`super::ToStreamWithState::State`].
        pub trait AsyncToStreamWithState {
            /// Data the caller keeps across writes.
            ///
            /// Each call borrows it mutably. The caller owns the value between calls.
            type State;

            /// Write `self`, updating `state`.
            fn to_stream_with_state_async<S>(
                &self,
                state: &mut Self::State,
                stream: &mut S,
            ) -> impl Future<Output = Result<(), S::Error>>
            where
                S: AsyncStreamWriter;
        }

        /// An asynchronous sink for bytes.
        ///
        /// This is the asynchronous counterpart of [`super::StreamWriter`].
        pub trait AsyncStreamWriter {
            /// Failure while accepting bytes.
            type Error;

            /// Write every byte of `bytes`.
            ///
            /// The future completes with the same contract as
            /// [`super::StreamWriter::write_bytes`].
            fn write_bytes_async(
                &mut self,
                bytes: &[u8],
            ) -> impl Future<Output = Result<(), Self::Error>>;
        }
    }
}
