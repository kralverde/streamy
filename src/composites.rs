//! Arrays and tuples of streaming values.
//!
//! See [`streamable`](crate::streamable) for reading and writing these types.
//! `[T; N]` reads and writes `N` values of `T`, from the first index to the
//! last. The read error is `T::Error`. An empty array reads and writes nothing,
//! and a state-carrying call leaves the state unchanged.
//!
//! `()` reads and writes nothing.
//!
//! The `tuples` feature implements the same traits for tuples of 1 to 12
//! elements. Elements are read and written from left to right. The tuple's
//! read error is the first element's [`ReadError::Error`]. Every later element
//! has that same error. A write has no value error of its own.
//!
//! An array implements [`FromStreamWithState`] and [`ToStreamWithState`] when
//! `T` does. The state type is `T::State`. With the `tuples` feature, a tuple
//! of 1 to 12 elements implements those traits when every element does. The
//! state type is the first element's state. Every later element uses that same
//! state, and on a read it also has the first element's error. The caller
//! passes one state value. Each element reads or writes with it, from first
//! to last.
//!
//! A failure from one element stops the read or write. Earlier elements have
//! already been consumed, and later elements are left untouched.
//!
//! With this crate's `async` feature, arrays and `()` also implement the
//! asynchronous read and write traits, including the state-carrying forms.
//! Tuples do too when the `tuples` feature is enabled. The asynchronous state
//! type follows the same rule as the synchronous one.
//!
//! ```
//! use streamy::primitives::U16BE;
//! use streamy::traits::read::FromStream;
//! use streamy::traits::write::ToStream;
//!
//! let value = [U16BE(1), U16BE(2)];
//! let mut buffer = [0u8; 4];
//! value.to_stream(&mut &mut buffer[..]).unwrap();
//! assert_eq!(buffer, [0x00, 0x01, 0x00, 0x02]);
//!
//! let decoded = <[U16BE; 2]>::from_stream(&mut &buffer[..]).unwrap();
//! assert_eq!(decoded, value);
//! ```

use crate::traits::read::{FromStream, FromStreamWithState, ReadError};
use crate::traits::write::{ToStream, ToStreamWithState};

#[cfg(feature = "async")]
use crate::traits::read::asynchronous::{AsyncFromStream, AsyncFromStreamWithState};
#[cfg(feature = "async")]
use crate::traits::write::asynchronous::{AsyncToStream, AsyncToStreamWithState};

fn assemble<T, const N: usize>(slots: [Option<T>; N]) -> [T; N] {
    slots.map(|slot| match slot {
        Some(value) => value,
        None => unreachable!("every element was read"),
    })
}

crate::streamable! {
    impl [T, const N: usize] [T; N]
    where { T: ReadError }
    {
        async { T: AsyncFromStream }
        fn read() -> Result<Self, T::Error>
        where { T: FromStream }
        {
            let mut slots = core::array::from_fn(|_| None);
            for slot in &mut slots {
                *slot = Some(stream!(T)?);
            }
            Ok(assemble(slots))
        }
    }
}

crate::streamable! {
    impl [T, const N: usize] [T; N] {
        async { T: AsyncToStream }
        fn write(&self)
        where { T: ToStream }
        {
            for value in self {
                stream!(value)?;
            }
        }
    }
}

// `ReadError` for `[T; N]` comes from the read above.
crate::streamable! {
    impl [T, const N: usize] [T; N] {
        async { T: AsyncFromStreamWithState }
        fn read(state: &mut T::State) -> Result<Self, Self::Error>
        where { T: FromStreamWithState }
        {
            let mut slots = core::array::from_fn(|_| None);
            for slot in &mut slots {
                *slot = Some(stream_with_state!(state => T)?);
            }
            Ok(assemble(slots))
        }
    }
}

crate::streamable! {
    impl [T, const N: usize] [T; N] {
        async { T: AsyncToStreamWithState }
        fn write(&self, state: &mut T::State)
        where { T: ToStreamWithState }
        {
            for value in self {
                stream_with_state!(state => value)?;
            }
        }
    }
}

crate::streamable! {
    impl () {
        fn read() {
            Ok(())
        }
        fn write(&self) {
            let _ = self;
        }
    }
}

#[cfg(feature = "tuples")]
macro_rules! impl_tuple {
    ($first:ident $(, $rest:ident)* $(,)?) => {
        crate::streamable! {
            impl [$first $(, $rest)*] ($first, $($rest,)*)
            where {
                $first: ReadError
                $(, $rest: ReadError<Error = $first::Error>)*
            }
            {
                async {
                    $first: AsyncFromStream
                    $(, $rest: AsyncFromStream)*
                }
                fn read() -> Result<Self, $first::Error>
                where {
                    $first: FromStream
                    $(, $rest: FromStream)*
                }
                {
                    Ok((
                        stream!($first)?,
                        $(stream!($rest)?,)*
                    ))
                }
            }
        }

        crate::streamable! {
            impl [$first $(, $rest)*] ($first, $($rest,)*) {
                async {
                    $first: AsyncToStream
                    $(, $rest: AsyncToStream)*
                }
                fn write(&self)
                where {
                    $first: ToStream
                    $(, $rest: ToStream)*
                }
                {
                    #[allow(non_snake_case)]
                    let ($first, $($rest,)*) = self;
                    stream!($first)?;
                    $(stream!($rest)?;)*
                }
            }
        }

        // `ReadError` for the tuple comes from the read above.
        crate::streamable! {
            impl [$first $(, $rest)*] ($first, $($rest,)*) {
                async {
                    $first: AsyncFromStreamWithState
                    $(, $rest: AsyncFromStreamWithState<State = $first::State, Error = $first::Error>)*
                }
                fn read(state: &mut $first::State) -> Result<Self, Self::Error>
                where {
                    $first: FromStreamWithState
                    $(, $rest: FromStreamWithState<State = $first::State, Error = $first::Error>)*
                }
                {
                    Ok((
                        stream_with_state!(state => $first)?,
                        $(stream_with_state!(state => $rest)?,)*
                    ))
                }
            }
        }

        crate::streamable! {
            impl [$first $(, $rest)*] ($first, $($rest,)*) {
                async {
                    $first: AsyncToStreamWithState
                    $(, $rest: AsyncToStreamWithState<State = $first::State>)*
                }
                fn write(&self, state: &mut $first::State)
                where {
                    $first: ToStreamWithState
                    $(, $rest: ToStreamWithState<State = $first::State>)*
                }
                {
                    #[allow(non_snake_case)]
                    let ($first, $($rest,)*) = self;
                    stream_with_state!(state => $first)?;
                    $(stream_with_state!(state => $rest)?;)*
                }
            }
        }
    };
}

#[cfg(feature = "tuples")]
impl_tuple!(A);
#[cfg(feature = "tuples")]
impl_tuple!(A, B);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F, G);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F, G, H);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F, G, H, I);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F, G, H, I, J);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F, G, H, I, J, K);
#[cfg(feature = "tuples")]
impl_tuple!(A, B, C, D, E, F, G, H, I, J, K, L);

#[cfg(test)]
mod tests {
    use crate::DecodeInterrupt;
    use crate::primitives::U8BE;
    #[cfg(feature = "tuples")]
    use crate::primitives::U16BE;
    use crate::traits::read::{FromStream, FromStreamWithState, ReadError};
    use crate::traits::write::{ToStream, ToStreamWithState};

    #[cfg(feature = "tuples")]
    fn round_trip<T>(value: &T, buffer: &mut [u8], expected: &[u8])
    where
        T: FromStream + ToStream + PartialEq + core::fmt::Debug,
        T::Error: core::fmt::Debug,
    {
        value.to_stream(&mut &mut *buffer).unwrap();
        assert_eq!(&*buffer, expected);
        assert_eq!(&T::from_stream(&mut &*buffer).unwrap(), value);
    }

    struct Marker;

    crate::streamable! {
        impl Marker {
            fn write(&self) {
                let _ = self;
            }
        }
    }

    #[test]
    fn array_write_does_not_need_read_error() {
        [Marker, Marker].to_stream(&mut &mut [0u8; 0][..]).unwrap();
        #[cfg(feature = "tuples")]
        {
            (Marker,).to_stream(&mut &mut [0u8; 0][..]).unwrap();
            (Marker, Marker).to_stream(&mut &mut [0u8; 0][..]).unwrap();
        }

        #[cfg(feature = "async")]
        smol::block_on(async {
            use crate::traits::write::asynchronous::AsyncToStream;
            [Marker, Marker]
                .to_stream_async(&mut &mut [0u8; 0][..])
                .await
                .unwrap();
            #[cfg(feature = "tuples")]
            {
                (Marker,)
                    .to_stream_async(&mut &mut [0u8; 0][..])
                    .await
                    .unwrap();
                (Marker, Marker)
                    .to_stream_async(&mut &mut [0u8; 0][..])
                    .await
                    .unwrap();
            }
        });
    }

    #[test]
    fn round_trip_array_and_tuple() {
        let mut reader = &b"ab"[..];
        let empty: [U8BE; 0] = [];
        assert_eq!(<[U8BE; 0]>::from_stream(&mut reader).unwrap(), empty);
        assert_eq!(<()>::from_stream(&mut reader).unwrap(), ());
        assert_eq!(reader, b"ab");

        let mut buffer = [0xA5; 2];
        <[U8BE; 0]>::to_stream(&[], &mut &mut buffer[..]).unwrap();
        ().to_stream(&mut &mut buffer[..]).unwrap();
        assert_eq!(buffer, [0xA5; 2]);

        #[cfg(feature = "tuples")]
        {
            let value = ([U16BE(1), U16BE(2)], (U8BE(3),), ());
            round_trip(&value, &mut [0u8; 5], &[0x00, 0x01, 0x00, 0x02, 3]);

            round_trip(
                &(
                    U8BE(1),
                    U8BE(2),
                    U8BE(3),
                    U8BE(4),
                    U8BE(5),
                    U8BE(6),
                    U8BE(7),
                    U8BE(8),
                    U8BE(9),
                    U8BE(10),
                    U8BE(11),
                    U8BE(12),
                ),
                &mut [0u8; 12],
                &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
            );

            #[cfg(feature = "async")]
            smol::block_on(async {
                use crate::traits::read::asynchronous::AsyncFromStream;
                use crate::traits::write::asynchronous::AsyncToStream;
                let mut buffer = [0u8; 5];
                value.to_stream_async(&mut &mut buffer[..]).await.unwrap();
                assert_eq!(buffer, [0x00, 0x01, 0x00, 0x02, 3]);
                assert_eq!(
                    &<([U16BE; 2], (U8BE,), ())>::from_stream_async(&mut &buffer[..])
                        .await
                        .unwrap(),
                    &value
                );
            });
        }
    }

    struct Reject;

    impl ReadError for Reject {
        type Error = &'static str;
    }

    impl FromStream for Reject {
        fn from_stream<S>(stream: &mut S) -> Result<Self, DecodeInterrupt<Self::Error, S::Error>>
        where
            S: crate::traits::read::StreamReader,
        {
            let mut byte = [0; 1];
            stream
                .read_bytes(&mut byte)
                .map_err(DecodeInterrupt::StreamError)?;
            Err(DecodeInterrupt::ValueError("no"))
        }
    }

    #[test]
    fn a_failed_element_stops_the_read() {
        let mut input = &[1u8, 2][..];
        assert!(matches!(
            <[Reject; 2]>::from_stream(&mut input),
            Err(DecodeInterrupt::ValueError("no"))
        ));
        assert_eq!(input, &[2]);

        let mut state = 0u8;
        let mut input = &[1u8, 2][..];
        assert!(matches!(
            <[Stop; 2]>::from_stream_with_state(&mut state, &mut input),
            Err(DecodeInterrupt::ValueError("stop"))
        ));
        assert_eq!((state, input), (1, &[2][..]));

        #[cfg(feature = "tuples")]
        {
            let mut input = &[1u8, 2][..];
            assert!(matches!(
                <(Reject, Reject)>::from_stream(&mut input),
                Err(DecodeInterrupt::ValueError("no"))
            ));
            assert_eq!(input, &[2]);

            let mut state = 0u8;
            let mut input = &[1u8, 2][..];
            assert!(matches!(
                <(Stop, Stop)>::from_stream_with_state(&mut state, &mut input),
                Err(DecodeInterrupt::ValueError("stop"))
            ));
            assert_eq!((state, input), (1, &[2][..]));
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Indexed(u8);

    crate::streamable! {
        impl Indexed {
            fn read(state: &mut u8) {
                let mut byte = [0; 1];
                bytes!(&mut byte)?;
                *state += 1;
                Ok(Indexed(byte[0]))
            }
        }
    }

    #[test]
    fn elements_share_one_state() {
        let mut state = 0u8;
        let mut input = &[10u8, 20][..];
        assert_eq!(
            <[Indexed; 2]>::from_stream_with_state(&mut state, &mut input).unwrap(),
            [Indexed(10), Indexed(20)]
        );
        assert_eq!((state, input), (2, &[][..]));

        let mut state = 7u8;
        let mut input = &b"ab"[..];
        let empty: [Indexed; 0] = [];
        assert_eq!(
            <[Indexed; 0]>::from_stream_with_state(&mut state, &mut input).unwrap(),
            empty
        );
        assert_eq!((state, input), (7, &b"ab"[..]));

        #[cfg(feature = "tuples")]
        {
            let mut input = &[30u8][..];
            assert_eq!(
                <(Indexed,)>::from_stream_with_state(&mut state, &mut input).unwrap(),
                (Indexed(30),)
            );
            assert_eq!(state, 8);
        }

        #[cfg(feature = "async")]
        smol::block_on(async {
            use crate::traits::read::asynchronous::AsyncFromStreamWithState;
            let mut state = 0u8;
            let mut input = &[10u8, 20][..];
            assert_eq!(
                <[Indexed; 2]>::from_stream_with_state_async(&mut state, &mut input)
                    .await
                    .unwrap(),
                [Indexed(10), Indexed(20)]
            );
            assert_eq!(state, 2);
        });
    }

    struct Stop;

    crate::streamable! {
        impl Stop {
            fn read(state: &mut u8) -> Result<Self, &'static str> {
                let mut byte = [0; 1];
                bytes!(&mut byte)?;
                *state += 1;
                Err(DecodeInterrupt::ValueError("stop"))
            }
        }
    }

    struct Noted(u8);

    crate::streamable! {
        impl Noted {
            fn write(&self, state: &mut u8) {
                stream!(&U8BE(self.0))?;
                *state += 1;
            }
        }
    }

    #[test]
    fn elements_share_one_write_state() {
        let mut state = 0u8;
        let mut buffer = [0u8; 2];
        [Noted(10), Noted(20)]
            .to_stream_with_state(&mut state, &mut &mut buffer[..])
            .unwrap();
        assert_eq!((buffer, state), ([10, 20], 2));

        let mut state = 4u8;
        let mut buffer = [0xA5; 2];
        let empty: [Noted; 0] = [];
        empty
            .to_stream_with_state(&mut state, &mut &mut buffer[..])
            .unwrap();
        assert_eq!((buffer, state), ([0xA5; 2], 4));

        let mut state = 0u8;
        let mut buffer = [0u8; 1];
        assert!(
            [Noted(4), Noted(5)]
                .to_stream_with_state(&mut state, &mut &mut buffer[..])
                .is_err()
        );
        assert_eq!((buffer, state), ([4], 1));

        #[cfg(feature = "tuples")]
        {
            let mut buffer = [0u8; 1];
            (Noted(30),)
                .to_stream_with_state(&mut state, &mut &mut buffer[..])
                .unwrap();
            assert_eq!((buffer, state), ([30], 2));
        }

        #[cfg(feature = "async")]
        smol::block_on(async {
            use crate::traits::write::asynchronous::AsyncToStreamWithState;
            let mut state = 0u8;
            let mut buffer = [0u8; 2];
            [Noted(10), Noted(20)]
                .to_stream_with_state_async(&mut state, &mut &mut buffer[..])
                .await
                .unwrap();
            assert_eq!((buffer, state), ([10, 20], 2));
        });
    }
}
