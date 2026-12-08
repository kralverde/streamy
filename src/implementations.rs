//! Built-in [`StreamReader`](crate::traits::read::StreamReader) and
//! [`StreamWriter`](crate::traits::write::StreamWriter) implementations.
//!
//! # Without `std`
//!
//! `&[u8]` implements [`StreamReader`](crate::traits::read::StreamReader).
//! `&mut [u8]` implements [`StreamWriter`](crate::traits::write::StreamWriter).
//! A read, skip, or write that needs more bytes than the slice has left
//! returns [`EndOfInput`] and leaves the slice unchanged.
//!
//! # With `std`
//!
//! Every `std::io::Read` implements [`StreamReader`](crate::traits::read::StreamReader).
//! [`read_bytes`](crate::traits::read::StreamReader::read_bytes) calls
//! `Read::read_exact`. [`skip_bytes`](crate::traits::read::StreamReader::skip_bytes)
//! copies into `std::io::sink`. Bytes copied before the reader ends are
//! consumed. The call returns `std::io::ErrorKind::UnexpectedEof` when the
//! reader ends before `count` bytes. A count that does not fit in `u64`
//! returns `std::io::ErrorKind::InvalidInput`.
//!
//! A reader that implements `std::io::Seek` can skip by seeking. Wrap that
//! reader and implement [`StreamReader`](crate::traits::read::StreamReader) so
//! [`skip_bytes`](crate::traits::read::StreamReader::skip_bytes) moves the
//! position.
//!
//! Every `std::io::Write` implements [`StreamWriter`](crate::traits::write::StreamWriter).
//! [`write_bytes`](crate::traits::write::StreamWriter::write_bytes) calls
//! `Write::write_all`.
//!
//! # Limited readers
//!
//! [`LimitedReader`] reads at most a chosen number of bytes from another
//! reader. A call that asks for more than the limit leaves the inner reader
//! unchanged and returns the stream error built from [`OutOfBytes`]. A smaller
//! call is forwarded, and the inner reader's error is returned unchanged.
//! See [`streamable`](crate::streamable) for reading through one.
//! [`crate::traits::read::ReadStream::Error`] implements `From<OutOfBytes>`.
//!
//! # With `async`
//!
//! `&[u8]` implements the asynchronous reader and `&mut [u8]` implements the
//! asynchronous writer. Each future calls the matching sync slice method.
//! `Blocking` wraps a sync reader or writer. Its future calls the sync method
//! and blocks the current thread while that call blocks. `LimitedReader` also
//! implements the asynchronous reader when its inner reader does. The future
//! awaits the inner reader and applies the same limit.

/// A slice ran out of bytes.
///
/// This error is available with and without the `std` feature. With the
/// feature off, [`StreamReader`](crate::traits::read::StreamReader) for
/// `&[u8]` and [`StreamWriter`](crate::traits::write::StreamWriter) for
/// `&mut [u8]` return it when a read, skip, or write asks for more bytes than
/// the slice has left. The slice is left unchanged. With the feature on, those
/// slices implement `std::io::Read` and `std::io::Write`, so the same calls
/// return `std::io::Error`. A reader that wants this error implements
/// [`ReadStream`](crate::traits::read::ReadStream) with `Error = EndOfInput`.
/// [`LimitedReader`] builds that error from [`OutOfBytes`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EndOfInput;

impl core::fmt::Display for EndOfInput {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("end of input")
    }
}

impl From<OutOfBytes> for EndOfInput {
    fn from(_: OutOfBytes) -> Self {
        EndOfInput
    }
}

#[cfg(not(feature = "std"))]
mod default {
    use crate::traits::{
        read::{ReadStream, StreamReader},
        write::StreamWriter,
    };

    use super::EndOfInput;

    impl ReadStream for &[u8] {
        type Error = EndOfInput;
    }

    impl StreamReader for &[u8] {
        fn read_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
            if let Some(data) = self.split_off(..bytes.len()) {
                bytes.copy_from_slice(data);
                Ok(())
            } else {
                Err(EndOfInput)
            }
        }

        fn skip_bytes(&mut self, count: usize) -> Result<(), Self::Error> {
            if self.split_off(..count).is_some() {
                Ok(())
            } else {
                Err(EndOfInput)
            }
        }
    }

    impl StreamWriter for &mut [u8] {
        type Error = EndOfInput;

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
            if let Some(data) = self.split_off_mut(..bytes.len()) {
                data.copy_from_slice(bytes);
                Ok(())
            } else {
                Err(EndOfInput)
            }
        }
    }
}

#[cfg(feature = "std")]
mod std {
    use crate::traits::{
        read::{ReadStream, StreamReader},
        write::StreamWriter,
    };

    extern crate std;

    impl std::error::Error for super::EndOfInput {}

    impl From<super::OutOfBytes> for std::io::Error {
        fn from(_: super::OutOfBytes) -> Self {
            std::io::Error::from(std::io::ErrorKind::UnexpectedEof)
        }
    }

    impl<R> ReadStream for R
    where
        R: std::io::Read + ?Sized,
    {
        type Error = std::io::Error;
    }

    impl<R> StreamReader for R
    where
        R: std::io::Read + ?Sized,
    {
        fn read_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
            self.read_exact(bytes)
        }

        fn skip_bytes(&mut self, count: usize) -> Result<(), Self::Error> {
            let count = u64::try_from(count)
                .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
            let skipped =
                std::io::copy(&mut std::io::Read::take(self, count), &mut std::io::sink())?;
            if skipped < count {
                Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof))
            } else {
                Ok(())
            }
        }
    }

    impl<W> StreamWriter for W
    where
        W: std::io::Write + ?Sized,
    {
        type Error = std::io::Error;

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
            self.write_all(bytes)?;
            Ok(())
        }
    }
}

mod limited {
    use crate::traits::read::{ReadStream, StreamReader};

    #[cfg(feature = "async")]
    use crate::traits::read::asynchronous::AsyncStreamReader;

    /// A reader that can produce at most `limit` bytes from an inner reader.
    ///
    /// A read or skip larger than [`remaining`](Self::remaining) leaves the
    /// inner reader unchanged and returns the stream error built from
    /// [`OutOfBytes`]. A smaller call is forwarded, and the inner reader's
    /// error is returned unchanged.
    ///
    /// Dropping the wrapper ends the borrow, so the inner reader can be used
    /// again. [`discard_remaining`](Self::discard_remaining) skips bytes still
    /// inside the limit first.
    ///
    /// With the `async` feature, this type also implements the asynchronous
    /// reader when `R` does. That future awaits the inner reader.
    ///
    /// ```
    /// use streamy::implementations::LimitedReader;
    /// use streamy::traits::read::StreamReader;
    ///
    /// let mut input = &[1u8, 2, 3][..];
    /// {
    ///     let mut limited = LimitedReader::new(&mut input, 2);
    ///     let mut buf = [0; 2];
    ///     limited.read_bytes(&mut buf).unwrap();
    ///     assert_eq!(buf, [1, 2]);
    ///     assert!(limited.read_bytes(&mut [0; 1]).is_err());
    /// }
    /// assert_eq!(input, &[3][..]);
    /// ```
    #[derive(Debug)]
    pub struct LimitedReader<'a, R> {
        inner: &'a mut R,
        remaining: usize,
    }

    /// The call asked for more bytes than a [`LimitedReader`] still allows.
    ///
    /// The wrapped reader is unchanged.
    /// [`ReadStream::Error`](crate::traits::read::ReadStream::Error) implements
    /// `From<OutOfBytes>` and builds the stream error from this value.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct OutOfBytes;

    impl<'a, R> LimitedReader<'a, R> {
        /// Limits `inner` to `limit` bytes.
        ///
        /// A limit of zero allows empty reads and skips. Any larger request
        /// returns the stream error built from [`OutOfBytes`].
        pub fn new(inner: &'a mut R, limit: usize) -> Self {
            Self {
                inner,
                remaining: limit,
            }
        }

        /// Bytes still allowed.
        pub fn remaining(&self) -> usize {
            self.remaining
        }

        /// Skips the bytes still allowed and sets the remaining count to zero.
        ///
        /// The skip is forwarded to the wrapped reader for exactly the
        /// remaining count, so the result is the wrapped reader's error.
        /// [`OutOfBytes`] is not produced here.
        pub fn discard_remaining(&mut self) -> Result<(), R::Error>
        where
            R: StreamReader,
        {
            self.inner.skip_bytes(self.remaining)?;
            self.remaining = 0;
            Ok(())
        }

        /// Skips the bytes still allowed and sets the remaining count to zero.
        ///
        /// This is the asynchronous form of [`discard_remaining`](Self::discard_remaining).
        #[cfg(feature = "async")]
        pub async fn discard_remaining_async(&mut self) -> Result<(), R::Error>
        where
            R: AsyncStreamReader,
        {
            self.inner.skip_bytes_async(self.remaining).await?;
            self.remaining = 0;
            Ok(())
        }
    }

    impl<R> ReadStream for LimitedReader<'_, R>
    where
        R: ReadStream,
    {
        type Error = R::Error;
    }

    impl<R> StreamReader for LimitedReader<'_, R>
    where
        R: StreamReader,
    {
        fn read_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
            if bytes.len() > self.remaining {
                return Err(Self::Error::from(OutOfBytes));
            }
            self.inner.read_bytes(bytes)?;
            self.remaining -= bytes.len();
            Ok(())
        }

        fn skip_bytes(&mut self, count: usize) -> Result<(), Self::Error> {
            if count > self.remaining {
                return Err(Self::Error::from(OutOfBytes));
            }
            self.inner.skip_bytes(count)?;
            self.remaining -= count;
            Ok(())
        }
    }

    #[cfg(feature = "async")]
    impl<R> AsyncStreamReader for LimitedReader<'_, R>
    where
        R: AsyncStreamReader,
    {
        async fn read_bytes_async(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
            if bytes.len() > self.remaining {
                return Err(Self::Error::from(OutOfBytes));
            }
            self.inner.read_bytes_async(bytes).await?;
            self.remaining -= bytes.len();
            Ok(())
        }

        async fn skip_bytes_async(&mut self, count: usize) -> Result<(), Self::Error> {
            if count > self.remaining {
                return Err(Self::Error::from(OutOfBytes));
            }
            self.inner.skip_bytes_async(count).await?;
            self.remaining -= count;
            Ok(())
        }
    }
}

pub use limited::{LimitedReader, OutOfBytes};

#[cfg(feature = "async")]
mod asynchronous {
    use crate::traits::{
        read::{ReadStream, StreamReader, asynchronous::AsyncStreamReader},
        write::{StreamWriter, asynchronous::AsyncStreamWriter},
    };

    impl AsyncStreamReader for &[u8] {
        async fn read_bytes_async(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
            self.read_bytes(bytes)
        }

        async fn skip_bytes_async(&mut self, count: usize) -> Result<(), Self::Error> {
            self.skip_bytes(count)
        }
    }

    impl AsyncStreamWriter for &mut [u8] {
        type Error = <Self as StreamWriter>::Error;

        async fn write_bytes_async(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
            self.write_bytes(bytes)
        }
    }

    /// A sync byte stream called from asynchronous code.
    ///
    /// The future runs the sync method on the inner stream and then completes.
    /// That call blocks the current thread for as long as the sync stream
    /// blocks. Wrapping the stream names that blocking.
    ///
    /// ```
    /// use streamy::implementations::Blocking;
    /// use streamy::primitives::U8BE;
    /// use streamy::traits::read::asynchronous::AsyncFromStream;
    ///
    /// # smol::block_on(async {
    /// let mut stream = Blocking(&b"\x2A"[..]);
    /// let value = U8BE::from_stream_async(&mut stream).await.unwrap();
    /// assert_eq!(value.0, 0x2A);
    /// # });
    /// ```
    #[derive(Debug, Clone, Copy)]
    pub struct Blocking<T>(pub T);

    impl<R> ReadStream for Blocking<R>
    where
        R: ReadStream,
    {
        type Error = R::Error;
    }

    impl<R> AsyncStreamReader for Blocking<R>
    where
        R: StreamReader,
    {
        async fn read_bytes_async(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
            self.0.read_bytes(bytes)
        }

        async fn skip_bytes_async(&mut self, count: usize) -> Result<(), Self::Error> {
            self.0.skip_bytes(count)
        }
    }

    impl<W> AsyncStreamWriter for Blocking<W>
    where
        W: StreamWriter,
    {
        type Error = W::Error;

        async fn write_bytes_async(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
            self.0.write_bytes(bytes)
        }
    }
}

#[cfg(feature = "async")]
pub use asynchronous::Blocking;

#[cfg(test)]
mod test {
    const PAYLOAD: &[u8; 35] = b"this is the best test payload ever!";

    macro_rules! build_tests {
        ($mode:ident $name:ident, $stream:expr) => {
            mod $name {
                use super::*;
                build_tests!(@imports $mode);

                #[test]
                fn read_and_skip() {
                    build_tests!(@run $mode {
                        let mut stream = $stream;
                        let mut buffer = [0; 4];
                        build_tests!(@read $mode stream, &mut buffer).unwrap();
                        assert_eq!(&buffer, b"this");
                        build_tests!(@read $mode stream, &mut [0; 0]).unwrap();
                        build_tests!(@skip $mode stream, 0).unwrap();

                        let mut stream = $stream;
                        assert!(build_tests!(@read $mode stream, &mut [0; PAYLOAD.len() + 1]).is_err());
                        let mut stream = $stream;
                        assert!(build_tests!(@skip $mode stream, PAYLOAD.len() + 1).is_err());

                        let mut stream = $stream;
                        build_tests!(@skip $mode stream, 12).unwrap();
                        let mut buffer = [0; 4];
                        build_tests!(@read $mode stream, &mut buffer).unwrap();
                        assert_eq!(&buffer, b"best");
                    });
                }
            }
        };

        (@imports sync) => {
            use crate::traits::read::StreamReader;
        };
        (@imports async) => {
            use crate::traits::read::asynchronous::AsyncStreamReader;
        };

        (@read sync $stream:ident, $bytes:expr) => {
            $stream.read_bytes($bytes)
        };
        (@read async $stream:ident, $bytes:expr) => {
            $stream.read_bytes_async($bytes).await
        };
        (@skip sync $stream:ident, $count:expr) => {
            $stream.skip_bytes($count)
        };
        (@skip async $stream:ident, $count:expr) => {
            $stream.skip_bytes_async($count).await
        };

        (@run sync $body:expr) => {
            $body
        };
        (@run async $body:expr) => {
            smol::block_on(async { $body })
        };
    }

    build_tests!(sync sync, &PAYLOAD[..]);

    #[cfg(feature = "async")]
    build_tests!(async asynchronous, &PAYLOAD[..]);

    macro_rules! build_write_tests {
        ($mode:ident $name:ident, $backend:ident) => {
            mod $name {
                build_write_tests!(@prelude $backend);
                build_write_tests!(@imports $mode);

                #[test]
                fn write() {
                    build_write_tests!(@run $mode {
                        let mut buffer = [0xA5; 8];
                        {
                            let mut stream = build_write_tests!(@open $backend buffer);
                            build_write_tests!(@write $mode stream, b"").unwrap();
                            build_write_tests!(@write $mode stream, b"this").unwrap();
                        }
                        assert_eq!(&buffer[..4], b"this");
                        assert_eq!(&buffer[4..], &[0xA5; 4]);

                        // A full slice rejects the whole write. `write_all` keeps the prefix.
                        let mut buffer = [0xA5; 4];
                        let overflow = {
                            let mut stream = build_write_tests!(@open $backend buffer);
                            build_write_tests!(@write $mode stream, b"this is too long")
                        };
                        assert!(overflow.is_err(), "{overflow:?}");
                        build_write_tests!(@after_overflow $backend buffer);
                    });
                }
            }
        };

        (@prelude plain) => {};

        (@imports sync) => {
            use crate::traits::write::StreamWriter;
        };
        (@imports async) => {
            use crate::traits::write::asynchronous::AsyncStreamWriter;
        };

        (@open plain $buffer:ident) => {
            &mut $buffer[..]
        };

        (@write sync $stream:ident, $bytes:expr) => {
            $stream.write_bytes($bytes)
        };
        (@write async $stream:ident, $bytes:expr) => {
            $stream.write_bytes_async($bytes).await
        };

        (@after_overflow plain $buffer:ident) => {
            #[cfg(not(feature = "std"))]
            assert_eq!($buffer, [0xA5; 4]);
            #[cfg(feature = "std")]
            assert_eq!($buffer, *b"this");
        };

        (@run sync $body:expr) => {
            $body
        };
        (@run async $body:expr) => {
            smol::block_on(async { $body })
        };
    }

    build_write_tests!(sync write_sync, plain);

    #[cfg(feature = "async")]
    build_write_tests!(async write_async, plain);

    #[cfg(feature = "std")]
    struct OneByteReader {
        data: &'static [u8],
        pos: usize,
    }

    #[cfg(feature = "std")]
    impl OneByteReader {
        fn new(data: &'static [u8]) -> Self {
            Self { data, pos: 0 }
        }

        fn take_one(&mut self) -> Option<u8> {
            let byte = *self.data.get(self.pos)?;
            self.pos += 1;
            Some(byte)
        }
    }

    #[cfg(feature = "std")]
    mod short_std {
        extern crate std;

        use super::{OneByteReader, PAYLOAD};
        use crate::traits::read::StreamReader;

        impl std::io::Read for OneByteReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if buf.is_empty() {
                    return Ok(0);
                }
                match self.take_one() {
                    Some(byte) => {
                        buf[0] = byte;
                        Ok(1)
                    }
                    None => Ok(0),
                }
            }
        }

        #[test]
        fn read_and_skip_one_byte_at_a_time() {
            let mut stream = OneByteReader::new(PAYLOAD);
            let mut buffer = [0; PAYLOAD.len()];
            stream.read_bytes(&mut buffer).unwrap();
            assert_eq!(&buffer, PAYLOAD);

            let mut stream = OneByteReader::new(PAYLOAD);
            stream.skip_bytes(12).unwrap();
            let mut buffer = [0; 4];
            stream.read_bytes(&mut buffer).unwrap();
            assert_eq!(&buffer, b"best");

            assert!(
                OneByteReader::new(PAYLOAD)
                    .read_bytes(&mut [0; PAYLOAD.len() + 1])
                    .is_err()
            );
            assert!(
                OneByteReader::new(PAYLOAD)
                    .skip_bytes(PAYLOAD.len() + 1)
                    .is_err()
            );
        }
    }

    mod limited_reader {
        use crate::implementations::LimitedReader;
        use crate::traits::read::StreamReader;

        #[test]
        fn limit_bounds_the_reader() {
            let mut input = &[1u8, 2, 3, 4][..];
            {
                let mut limited = LimitedReader::new(&mut input, 2);
                assert!(limited.read_bytes(&mut [0; 3]).is_err());
                assert!(limited.skip_bytes(3).is_err());
                assert_eq!(limited.remaining(), 2);
            }
            assert_eq!(input, &[1, 2, 3, 4][..]);

            {
                let mut limited = LimitedReader::new(&mut input, 0);
                limited.read_bytes(&mut []).unwrap();
                limited.skip_bytes(0).unwrap();
                assert_eq!(limited.remaining(), 0);
                assert!(limited.read_bytes(&mut [0; 1]).is_err());
            }
            assert_eq!(input, &[1, 2, 3, 4][..]);

            {
                let mut limited = LimitedReader::new(&mut input, 3);
                let mut buf = [0; 1];
                limited.read_bytes(&mut buf).unwrap();
                assert_eq!(buf, [1]);
                limited.skip_bytes(1).unwrap();
                limited.discard_remaining().unwrap();
                assert_eq!(limited.remaining(), 0);
            }
            assert_eq!(input, &[4][..]);

            let mut input = &[1u8][..];
            {
                let mut limited = LimitedReader::new(&mut input, 4);
                #[cfg(not(feature = "std"))]
                {
                    use crate::implementations::EndOfInput;
                    assert_eq!(limited.read_bytes(&mut [0; 2]), Err(EndOfInput));
                }
                #[cfg(feature = "std")]
                assert!(limited.read_bytes(&mut [0; 2]).is_err());
                assert_eq!(limited.remaining(), 4);
            }
            #[cfg(not(feature = "std"))]
            assert_eq!(input, &[1][..]);

            #[cfg(feature = "async")]
            smol::block_on(async {
                use crate::traits::read::asynchronous::AsyncStreamReader;

                let mut input = &[1u8, 2, 3, 4][..];
                {
                    let mut limited = LimitedReader::new(&mut input, 2);
                    assert!(limited.read_bytes_async(&mut [0; 3]).await.is_err());
                    limited.read_bytes_async(&mut [0; 1]).await.unwrap();
                    limited.discard_remaining_async().await.unwrap();
                    assert_eq!(limited.remaining(), 0);
                }
                assert_eq!(input, &[3, 4][..]);
            });
        }
    }
}
