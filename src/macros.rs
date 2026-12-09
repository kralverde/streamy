// Compiled with streamy, so this follows streamy's `async` feature.
// A `#[cfg]` on the generated impl would be checked in the caller's crate.
#[cfg(feature = "async")]
#[macro_export]
#[doc(hidden)]
macro_rules! __if_async {
    ($($item:item)*) => {
        $($item)*
    };
}

#[cfg(not(feature = "async"))]
#[macro_export]
#[doc(hidden)]
macro_rules! __if_async {
    ($($item:item)*) => {};
}

/// Implement streaming read and write from one body.
///
/// Each function becomes the
/// matching trait impl, and the sections below are the optional pieces of
/// that invocation. With this crate's `async` feature, the same body also
/// implements the async traits. That feature belongs to this crate. A
/// downstream crate does not grow an `async` feature of its own.
///
/// ```
/// use streamy::primitives::U8BE;
/// use streamy::streamable;
/// use streamy::traits::read::FromStream;
/// use streamy::traits::write::ToStream;
///
/// struct Byte(u8);
///
/// streamable! {
///     impl Byte {
///         fn read() {
///             let value = stream!(U8BE)?.0;
///             Ok(Byte(value))
///         }
///         fn write(&self) {
///             stream!(&U8BE(self.0))?;
///         }
///     }
/// }
///
/// fn main() {
///     let value = Byte(0x11);
///     let mut buffer = [0u8; 1];
///     value.to_stream(&mut &mut buffer[..]).unwrap();
///     let decoded = Byte::from_stream(&mut &buffer[..]).unwrap();
///     assert_eq!(decoded.0, 0x11);
/// }
/// ```
///
/// # Syntax
///
/// One of `fn read` and `fn write` is present. Both may be present. At most
/// one of each appears. The outline shows every optional piece together; each
/// section below is one of those pieces.
///
/// ```text
/// streamable! {
///     impl [T, U] Name<T, U>
///     where {
///         U: Default,
///     }
///     {
///         async { T: AsyncFromStream<Error = !> }
///         fn read(state: &mut ReadState) -> Result<Self, Error>
///         where { T: FromStream<Error = !> }
///         { ... }
///
///         async { T: AsyncToStream }
///         fn write(&self, state: &mut WriteState)
///         where { T: ToStream }
///         { ... }
///     }
/// }
/// ```
///
/// ## `impl`
///
/// `impl Name` names the type. `impl [T, U] Name<T, U>` adds generics. The
/// brackets hold type parameters, lifetimes, and const parameters, as in
/// `[T]`, `['a, T]`, or `[T, const N: usize]`. The type after the brackets can
/// be a path, `[T; N]`, a tuple, or `()`. Predicates go in `where { ... }`.
/// The named type is `Self` in every generated impl.
///
/// ## `where` on `impl`
///
/// `where { ... }` is copied onto every generated impl, including
/// [`ReadError`](crate::traits::read::ReadError). A function's `where { ... }`
/// is that function's sync bounds and is left off
/// [`ReadError`](crate::traits::read::ReadError). Omit the clause when every
/// generated impl is unconditional.
///
/// ## `fn read`
///
/// `fn read()` implements [`ReadError`](crate::traits::read::ReadError) and
/// [`FromStream`](crate::traits::read::FromStream).
///
/// `fn read(state: &mut State)` implements
/// [`FromStreamWithState`](crate::traits::read::FromStreamWithState) for that
/// same body. `state` is the name the body uses for the `&mut State` borrow.
/// The parameter's type becomes
/// [`FromStreamWithState::State`](crate::traits::read::FromStreamWithState::State).
///
/// ## The return type of `fn read`
///
/// This `Result` names [`ReadError::Error`](crate::traits::read::ReadError::Error).
/// The generated method still returns
/// [`DecodeInterrupt`](crate::DecodeInterrupt). There are three forms.
///
/// * Omitting the return type implements [`ReadError`](crate::traits::read::ReadError)
///   with `Error = !`. A value whose read cannot fail uses this form.
/// * `-> Result<Self, Error>` implements [`ReadError`](crate::traits::read::ReadError)
///   with that error type. The type is resolved with the `where` clause on `impl`.
/// * `-> Result<Self, Self::Error>` implements the read trait and leaves an
///   existing [`ReadError`](crate::traits::read::ReadError) in place.
///
/// ## `fn write`
///
/// `fn write(&self)` implements [`ToStream`](crate::traits::write::ToStream).
/// The receiver is `self`.
///
/// `fn write(&self, state: &mut State)` implements
/// [`ToStreamWithState`](crate::traits::write::ToStreamWithState) for that same
/// body. `state` is the name the body uses, and its type becomes
/// [`ToStreamWithState::State`](crate::traits::write::ToStreamWithState::State).
///
/// The body is a list of statements. The macro ends it with `Ok(())`. A write
/// has no value error of its own: a failure is the writer's error. It is assumed
/// that a value that is writable cannot be falliable when being serialized. A
/// write-only invocation leaves [`ReadError`](crate::traits::read::ReadError)
/// unimplemented.
///
/// ## State on each direction
///
/// Read state and write state are chosen separately. One function can take
/// `state: &mut State` while the other takes none, and the two state types can
/// differ. With the `async` feature, the sync impl and the async impl both use
/// that parameter's type as `State`. `FromStreamWithState::State` and
/// `AsyncFromStreamWithState::State` are separate associated types, and the
/// write traits follow the same rule. A bound that names both traits names the
/// state it means.
///
/// ## `where` on the function
///
/// `where { ... }` after the signature is that direction's sync bounds. The
/// `where` clause on `impl` is still included. `T: FromStream<Error = !>`
/// constrains `T`: it says `T`'s read error is `!`. It does not set this type's
/// error. `stream!(T)?` accepts a `T::Error` of `Self::Error`. It also accepts
/// `!`: an infallible read has no value error, and `?` keeps the stream error
/// under this read's value error. A read whose error is some `E` writes
/// `Error = E`, or `Error = Self::Error` when
/// [`ReadError`](crate::traits::read::ReadError) is already implemented.
///
/// ## `async { ... }`
///
/// `async { ... }` sits immediately before `fn read` or `fn write`.
///
/// A block that is present replaces that function's sync bounds on the async
/// impl. An empty `async { }` replaces them with no bounds of its own. The
/// `where` clause on `impl` is still included, with the traits written there.
///
/// Omitting the block copies the function's sync bounds onto the async impl
/// as written, together with the `where` clause on `impl`. A generic
/// `stream!(T)` in the async impl needs `T: AsyncFromStream` written in a
/// present block. Predicates are resolved in the enclosing module. The async
/// impl is type-checked only when streamy's `async` feature is on.
///
/// # Helpers
///
/// `stream!`, `stream_with_state!`, `bytes!`, and `skip!` are defined inside each
/// generated function. `limited!` is defined inside each generated read.
/// `remaining!()` is defined inside each `limited!` block. The I/O helpers are
/// the only I/O operations, and in the async impl they are the only `.await`
/// points. `remaining!()` reads the limit counter and does not await.
///
/// On read:
///
/// * `stream!(Type)` reads a [`FromStream`](crate::traits::read::FromStream) value.
///   `?` propagates its error. A value error of `!` becomes this read's value
///   error, and the stream error stays a stream error.
/// * `stream_with_state!(state => Type)` reads with that value's state.
/// * `bytes!(&mut buf)` fills a `&mut [u8]`.
/// * `skip!(count)` skips `count` bytes, where `count` is a `usize`.
/// * `limited!(keep count, { ... })` reads through a
///   [`LimitedReader`](crate::implementations::LimitedReader) that allows
///   `count` bytes. `keep` leaves unread bytes in the stream. The block
///   shadows the stream with a
///   [`LimitedReader`](crate::implementations::LimitedReader), and the helpers
///   inside the block read that reader. `remaining!()` is how many of those
///   bytes are still allowed. A nested `limited!` reports that inner limit.
///   `?` and `return` leave the function.
///   The block's value is the value of its body. A stream error, including a
///   limit error, propagates with `?`.
///
///   After the block, the original stream is what later helpers read.
/// * `limited!(discard count, { ... })` does the same, then skips bytes still
///   inside the limit when the block produces a value. A failed skip propagates
///   as [`DecodeInterrupt::StreamError`](crate::DecodeInterrupt::StreamError).
///
/// ```
/// use streamy::streamable;
/// use streamy::traits::read::FromStream;
///
/// struct Pair(u8, u8);
///
/// streamable! {
///     impl Pair {
///         fn read() {
///             let first = limited!(discard 3, {
///                 let mut byte = [0; 1];
///                 bytes!(&mut byte)?;
///                 byte[0]
///             });
///             let mut byte = [0; 1];
///             bytes!(&mut byte)?;
///             Ok(Pair(first, byte[0]))
///         }
///     }
/// }
///
/// let value = Pair::from_stream(&mut &[9u8, 1, 2, 7][..]).unwrap();
/// assert_eq!((value.0, value.1), (9, 7));
/// ```
///
/// On write:
///
/// * `stream!(&value)` writes a [`ToStream`](crate::traits::write::ToStream) value.
///   The argument is a reference. An owned place is written as `&place`. A
///   place that is already a reference is passed as that reference.
/// * `stream_with_state!(state => &value)` writes with that value's state.
///   The value follows the same reference rule as `stream!`.
/// * `bytes!(slice)` writes a `&[u8]`.
///
/// On read, `bytes!` and `skip!` turn a stream failure into
/// [`DecodeInterrupt::StreamError`](crate::DecodeInterrupt::StreamError). On
/// write, `bytes!` returns the writer's error directly. `skip!` is a read
/// helper. If the stream returns an error, there are no guarantees about its
/// state.
#[macro_export]
macro_rules! streamable {
    // `impl [generics] Type where { ... } { ... }`.
    // Slots: generics, type, impl bounds, read state, read error, read body,
    // write state, write body, read bounds, read async, write bounds, write async.
    (impl [$($generics:tt)*] $ty:ty where { $($impl_where:tt)* } { $($fns:tt)* }) => {
        $crate::streamable!(@go [ [$($generics)*] [$ty] [$($impl_where)*] [] [@unset] [] [] [] [] [] [] [] ] $($fns)*);
    };
    // `impl [generics] Type { ... }`.
    (impl [$($generics:tt)*] $ty:ty { $($fns:tt)* }) => {
        $crate::streamable!(@go [ [$($generics)*] [$ty] [] [] [@unset] [] [] [] [] [] [] [] ] $($fns)*);
    };
    // `impl Type where { ... } { ... }`.
    (impl $ty:ty where { $($impl_where:tt)* } { $($fns:tt)* }) => {
        $crate::streamable!(@go [ [] [$ty] [$($impl_where)*] [] [@unset] [] [] [] [] [] [] [] ] $($fns)*);
    };
    // `impl Type { ... }`, including `[T; N]`, `()`, and tuples.
    (impl $ty:ty { $($fns:tt)* }) => {
        $crate::streamable!(@go [ [] [$ty] [] [] [@unset] [] [] [] [] [] [] [] ] $($fns)*);
    };

    // `fn read() -> Result<Self, Self::Error>`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn read() -> Result<Self, Self::Error> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [] [] [@ready] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn read() -> Result<Self, Error>`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn read() -> Result<Self, $value_error:ty> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [] [] [$value_error] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn read()` with no return type, so the value error is `!`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn read() $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [] [] [!] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn read(state) -> Result<Self, Self::Error>`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn read($state:ident: &mut $state_ty:ty $(,)?) -> Result<Self, Self::Error> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [] [$state: $state_ty] [@ready] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn read(state) -> Result<Self, Error>`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn read($state:ident: &mut $state_ty:ty $(,)?) -> Result<Self, $value_error:ty> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [] [$state: $state_ty] [$value_error] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn read(state)` with no return type, so the value error is `!`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn read($state:ident: &mut $state_ty:ty $(,)?) $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [] [$state: $state_ty] [!] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn write(&self)`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn write(&$receiver:ident $(,)?) $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_write $($slots)* [] $receiver [] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `fn write(&self, state)`. The async impl copies the function bounds.
    (@go [$($slots:tt)*] fn write(&$receiver:ident, $state:ident: &mut $state_ty:ty $(,)?) $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_write $($slots)* [] $receiver [$state: $state_ty] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn read() -> Result<Self, Self::Error>`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn read() -> Result<Self, Self::Error> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [keep $($async_where)*] [] [@ready] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn read() -> Result<Self, Error>`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn read() -> Result<Self, $value_error:ty> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [keep $($async_where)*] [] [$value_error] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn read()` with no return type, so the value error is `!`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn read() $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [keep $($async_where)*] [] [!] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn read(state) -> Result<Self, Self::Error>`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn read($state:ident: &mut $state_ty:ty $(,)?) -> Result<Self, Self::Error> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [keep $($async_where)*] [$state: $state_ty] [@ready] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn read(state) -> Result<Self, Error>`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn read($state:ident: &mut $state_ty:ty $(,)?) -> Result<Self, $value_error:ty> $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [keep $($async_where)*] [$state: $state_ty] [$value_error] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn read(state)` with no return type, so the value error is `!`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn read($state:ident: &mut $state_ty:ty $(,)?) $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_read $($slots)* [keep $($async_where)*] [$state: $state_ty] [!] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn write(&self)`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn write(&$receiver:ident $(,)?) $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_write $($slots)* [keep $($async_where)*] $receiver [] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // `async { ... } fn write(&self, state)`. The block replaces the function bounds.
    (@go [$($slots:tt)*] async { $($async_where:tt)* } fn write(&$receiver:ident, $state:ident: &mut $state_ty:ty $(,)?) $(where { $($fn_where:tt)* })? { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@finish_write $($slots)* [keep $($async_where)*] $receiver [$state: $state_ty] [$($($fn_where)*)?] { $($body)* } $($rest)*);
    };
    // Every function has been parsed. Move the bodies to the front and generate the impls.
    (@go [ [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt $read_error:tt $read_body:tt $write_state:tt $write_body:tt [$($read_where:tt)*] $read_async:tt [$($write_where:tt)*] $write_async:tt ]) => {
        $crate::streamable!(@emit $read_body $write_body [$($generics)*] [$($ty)*] [$($impl_where)*] $read_state $read_error [$($read_where)*] $read_async $write_state [$($write_where)*] $write_async);
    };

    // Store this read. The read body slot is empty, so this is the first `fn read`.
    (@finish_read [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $prev_read_state:tt $prev_read_error:tt [] $write_state:tt $write_body:tt [$($prev_read_where:tt)*] $prev_read_async:tt [$($write_where:tt)*] $write_async:tt $read_async:tt $read_state:tt $read_error:tt [$($read_where:tt)*] { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@go [ [$($generics)*] [$($ty)*] [$($impl_where)*] $read_state $read_error [{ $($body)* }] $write_state $write_body [$($read_where)*] $read_async [$($write_where)*] $write_async ] $($rest)*);
    };
    // Store this write. The write body slot is empty, so this is the first `fn write`.
    (@finish_write [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt $read_error:tt $read_body:tt $prev_write_state:tt [] [$($read_where:tt)*] $read_async:tt [$($prev_write_where:tt)*] $prev_write_async:tt $write_async:tt $receiver:ident $write_state:tt [$($write_where:tt)*] { $($body:tt)* } $($rest:tt)*) => {
        $crate::streamable!(@go [ [$($generics)*] [$($ty)*] [$($impl_where)*] $read_state $read_error $read_body $write_state [$receiver { $($body)* }] [$($read_where)*] $read_async [$($write_where)*] $write_async ] $($rest)*);
    };

    // Read and write. The read error is already `Self::Error`, so skip `ReadError`.
    (@emit [{ $($read_body:tt)* }] [$receiver:ident { $($write_body:tt)* }] [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt [@ready] [$($read_where:tt)*] $read_async:tt $write_state:tt [$($write_where:tt)*] $write_async:tt) => {
        $crate::streamable!(@apply read [$($impl_where)*] [$($read_where)*] $read_async [$($generics)*] [$($ty)*] $read_state [!] { $($read_body)* });
        $crate::streamable!(@apply write [$($impl_where)*] [$($write_where)*] $write_async [$($generics)*] [$($ty)*] $write_state [!] [$receiver] { $($write_body)* });
    };
    // Read and write. Emit `ReadError` for the read function's error type.
    (@emit [{ $($read_body:tt)* }] [$receiver:ident { $($write_body:tt)* }] [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt [$value_error:ty] [$($read_where:tt)*] $read_async:tt $write_state:tt [$($write_where:tt)*] $write_async:tt) => {
        $crate::streamable!(@emit_sync [$($generics)*] [$($ty)*] [$($impl_where)*] $crate::traits::read::ReadError {
            type Error = $value_error;
        });
        $crate::streamable!(@apply read [$($impl_where)*] [$($read_where)*] $read_async [$($generics)*] [$($ty)*] $read_state [$value_error] { $($read_body)* });
        $crate::streamable!(@apply write [$($impl_where)*] [$($write_where)*] $write_async [$($generics)*] [$($ty)*] $write_state [!] [$receiver] { $($write_body)* });
    };
    // Read only. The error is already `Self::Error`.
    (@emit [{ $($read_body:tt)* }] [] [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt [@ready] [$($read_where:tt)*] $read_async:tt $write_state:tt [$($write_where:tt)*] $write_async:tt) => {
        $crate::streamable!(@apply read [$($impl_where)*] [$($read_where)*] $read_async [$($generics)*] [$($ty)*] $read_state [!] { $($read_body)* });
    };
    // Read only. Emit `ReadError` for this error type.
    (@emit [{ $($read_body:tt)* }] [] [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt [$value_error:ty] [$($read_where:tt)*] $read_async:tt $write_state:tt [$($write_where:tt)*] $write_async:tt) => {
        $crate::streamable!(@emit_sync [$($generics)*] [$($ty)*] [$($impl_where)*] $crate::traits::read::ReadError {
            type Error = $value_error;
        });
        $crate::streamable!(@apply read [$($impl_where)*] [$($read_where)*] $read_async [$($generics)*] [$($ty)*] $read_state [$value_error] { $($read_body)* });
    };
    // Write only.
    (@emit [] [$receiver:ident { $($write_body:tt)* }] [$($generics:tt)*] [$($ty:tt)*] [$($impl_where:tt)*] $read_state:tt $read_error:tt [$($read_where:tt)*] $read_async:tt $write_state:tt [$($write_where:tt)*] $write_async:tt) => {
        $crate::streamable!(@apply write [$($impl_where)*] [$($write_where)*] $write_async [$($generics)*] [$($ty)*] $write_state [!] [$receiver] { $($write_body)* });
    };

    // Emit the sync read impl, and the async impl when that feature is on.
    (@apply read [$($impl_where:tt)*] [$($fn_where:tt)*] $read_async:tt [$($generics:tt)*] [$($ty:tt)*] $state:tt [$value_error:ty] { $($body:tt)* }) => {
        $crate::streamable!(@concat [$($impl_where)*] [$($fn_where)*] @method read [$($generics)*] [$($ty)*]
            $crate::traits::read::StreamReader
            [$crate::traits::read::FromStream { fn } from_stream]
            [$crate::traits::read::FromStreamWithState { fn } from_stream_with_state]
            helpers {
                [$crate::traits::read::FromStream => from_stream]
                [$crate::traits::read::FromStreamWithState => from_stream_with_state]
                [$crate::traits::read::StreamReader::read_bytes => $crate::traits::read::StreamReader::skip_bytes {}]
                [discard_remaining {}]
            }
            $state [$value_error] { $($body)* });
        $crate::__if_async! {
            $crate::streamable!(@use_async [$($impl_where)*] [$($fn_where)*] $read_async @method read [$($generics)*] [$($ty)*]
                $crate::traits::read::asynchronous::AsyncStreamReader
                [$crate::traits::read::asynchronous::AsyncFromStream { async fn } from_stream_async]
                [$crate::traits::read::asynchronous::AsyncFromStreamWithState { async fn } from_stream_with_state_async]
                helpers {
                    [$crate::traits::read::asynchronous::AsyncFromStream => from_stream_async .await]
                    [$crate::traits::read::asynchronous::AsyncFromStreamWithState => from_stream_with_state_async .await]
                    [$crate::traits::read::asynchronous::AsyncStreamReader::read_bytes_async => $crate::traits::read::asynchronous::AsyncStreamReader::skip_bytes_async { .await }]
                    [discard_remaining_async { .await }]
                }
                $state [$value_error] { $($body)* });
        }
    };
    // Emit the sync write impl, and the async impl when that feature is on.
    (@apply write [$($impl_where:tt)*] [$($fn_where:tt)*] $write_async:tt [$($generics:tt)*] [$($ty:tt)*] $state:tt [$value_error:ty] [$receiver:ident] { $($body:tt)* }) => {
        $crate::streamable!(@concat [$($impl_where)*] [$($fn_where)*] @method write [$($generics)*] [$($ty)*]
            $crate::traits::write::StreamWriter
            [$crate::traits::write::ToStream { fn } to_stream]
            [$crate::traits::write::ToStreamWithState { fn } to_stream_with_state]
            helpers {
                [$crate::traits::write::ToStream::to_stream {}]
                [$crate::traits::write::ToStreamWithState::to_stream_with_state {}]
                [write_bytes {}]
            }
            $state [$value_error] [$receiver] { $($body)* });
        $crate::__if_async! {
            $crate::streamable!(@use_async [$($impl_where)*] [$($fn_where)*] $write_async @method write [$($generics)*] [$($ty)*]
                $crate::traits::write::asynchronous::AsyncStreamWriter
                [$crate::traits::write::asynchronous::AsyncToStream { async fn } to_stream_async]
                [$crate::traits::write::asynchronous::AsyncToStreamWithState { async fn } to_stream_with_state_async]
                helpers {
                    [$crate::traits::write::asynchronous::AsyncToStream::to_stream_async { .await }]
                    [$crate::traits::write::asynchronous::AsyncToStreamWithState::to_stream_with_state_async { .await }]
                    [write_bytes_async { .await }]
                }
                $state [$value_error] [$receiver] { $($body)* });
        }
    };
    // `async { ... }` is present. Those bounds replace the function bounds on the async impl.
    (@use_async [$($impl_where:tt)*] [$($fn_where:tt)*] [keep $($async_where:tt)*] $($rest:tt)*) => {
        $crate::streamable!(@concat [$($impl_where)*] [$($async_where)*] $($rest)*);
    };
    // `async { ... }` is absent. The async impl uses the function bounds.
    (@use_async [$($impl_where:tt)*] [$($fn_where:tt)*] [] $($rest:tt)*) => {
        $crate::streamable!(@concat [$($impl_where)*] [$($fn_where)*] $($rest)*);
    };
    // Join the impl bounds and the function bounds with a comma.
    (@concat [$($impl_bounds:tt)+] [$($fn_bounds:tt)+] @method $kind:ident [$($generics:tt)*] [$($ty:tt)*] $($rest:tt)*) => {
        $crate::streamable!(@method $kind [$($generics)*] [$($ty)*] [$($impl_bounds)*, $($fn_bounds)*] $($rest)*);
    };
    // Only the impl bounds are present.
    (@concat [$($impl_bounds:tt)+] [] @method $kind:ident [$($generics:tt)*] [$($ty:tt)*] $($rest:tt)*) => {
        $crate::streamable!(@method $kind [$($generics)*] [$($ty)*] [$($impl_bounds)*] $($rest)*);
    };
    // Only the function bounds are present.
    (@concat [] [$($fn_bounds:tt)+] @method $kind:ident [$($generics:tt)*] [$($ty:tt)*] $($rest:tt)*) => {
        $crate::streamable!(@method $kind [$($generics)*] [$($ty)*] [$($fn_bounds)*] $($rest)*);
    };
    // Both bound lists are empty, so the impl has no `where` clause.
    (@concat [] [] @method $kind:ident [$($generics:tt)*] [$($ty:tt)*] $($rest:tt)*) => {
        $crate::streamable!(@method $kind [$($generics)*] [$($ty)*] [] $($rest)*);
    };

    // Plain read method. The state-method spec is ignored.
    (@method read [$($generics:tt)*] [$($ty:tt)*] [$($bounds:tt)*] $stream_bound:path [$trait_path:path { $($fn_intro:tt)* } $fn_name:ident] [$($other:tt)*] helpers { $($helpers:tt)* } [] [$value_error:ty] { $($body:tt)* }) => {
        $crate::streamable!(@emit_sync [$($generics)*] [$($ty)*] [$($bounds)*] $trait_path {
            $($fn_intro)* $fn_name<__S>(
                _streamy_stream: &mut __S,
            ) -> Result<Self, $crate::DecodeInterrupt<Self::Error, __S::Error>>
            where
                __S: $stream_bound,
            {
                $crate::streamable!(@bind_read $($helpers)* _streamy_stream);
                $($body)*
            }
        });
    };
    // Stateful read method. The plain-method spec is ignored.
    (@method read [$($generics:tt)*] [$($ty:tt)*] [$($bounds:tt)*] $stream_bound:path [$($other:tt)*] [$trait_path:path { $($fn_intro:tt)* } $fn_name:ident] helpers { $($helpers:tt)* } [$state:ident: $state_ty:ty] [$value_error:ty] { $($body:tt)* }) => {
        $crate::streamable!(@emit_sync [$($generics)*] [$($ty)*] [$($bounds)*] $trait_path {
            type State = $state_ty;
            $($fn_intro)* $fn_name<__S>(
                $state: &mut Self::State,
                _streamy_stream: &mut __S,
            ) -> Result<Self, $crate::DecodeInterrupt<Self::Error, __S::Error>>
            where
                __S: $stream_bound,
            {
                $crate::streamable!(@bind_read $($helpers)* _streamy_stream);
                $($body)*
            }
        });
    };
    // Plain write method. The state-method spec is ignored.
    (@method write [$($generics:tt)*] [$($ty:tt)*] [$($bounds:tt)*] $stream_bound:path [$trait_path:path { $($fn_intro:tt)* } $fn_name:ident] [$($other:tt)*] helpers { $($helpers:tt)* } [] [$value_error:ty] [$receiver:ident] { $($body:tt)* }) => {
        $crate::streamable!(@emit_sync [$($generics)*] [$($ty)*] [$($bounds)*] $trait_path {
            $($fn_intro)* $fn_name<__S>($receiver: &Self, _streamy_stream: &mut __S) -> Result<(), __S::Error>
            where
                __S: $stream_bound,
            {
                $crate::streamable!(@bind_write $($helpers)* _streamy_stream);
                $($body)*
                Ok(())
            }
        });
    };
    // Stateful write method. The plain-method spec is ignored.
    (@method write [$($generics:tt)*] [$($ty:tt)*] [$($bounds:tt)*] $stream_bound:path [$($other:tt)*] [$trait_path:path { $($fn_intro:tt)* } $fn_name:ident] helpers { $($helpers:tt)* } [$state:ident: $state_ty:ty] [$value_error:ty] [$receiver:ident] { $($body:tt)* }) => {
        $crate::streamable!(@emit_sync [$($generics)*] [$($ty)*] [$($bounds)*] $trait_path {
            type State = $state_ty;
            $($fn_intro)* $fn_name<__S>(
                $receiver: &Self,
                $state: &mut Self::State,
                _streamy_stream: &mut __S,
            ) -> Result<(), __S::Error>
            where
                __S: $stream_bound,
            {
                $crate::streamable!(@bind_write $($helpers)* _streamy_stream);
                $($body)*
                Ok(())
            }
        });
    };

    // `impl<Generics> Trait for Type where Bounds`.
    (@emit_sync [$($generics:tt)+] [$($ty:tt)*] [$($bounds:tt)+] $trait_path:path { $($body:tt)* }) => {
        impl<$($generics)*> $trait_path for $($ty)*
        where
            $($bounds)*
        {
            $($body)*
        }
    };
    // `impl<Generics> Trait for Type`.
    (@emit_sync [$($generics:tt)+] [$($ty:tt)*] [] $trait_path:path { $($body:tt)* }) => {
        impl<$($generics)*> $trait_path for $($ty)* {
            $($body)*
        }
    };
    // `impl Trait for Type where Bounds`.
    (@emit_sync [] [$($ty:tt)*] [$($bounds:tt)+] $trait_path:path { $($body:tt)* }) => {
        impl $trait_path for $($ty)*
        where
            $($bounds)*
        {
            $($body)*
        }
    };
    // `impl Trait for Type`.
    (@emit_sync [] [$($ty:tt)*] [] $trait_path:path { $($body:tt)* }) => {
        impl $trait_path for $($ty)* {
            $($body)*
        }
    };

    // Define `stream!`, `bytes!`, `skip!`, and `limited!` for a read function.
    (@bind_read
        [$read_trait:path => $read_method:ident $($read_await:tt)*]
        [$state_trait:path => $state_method:ident $($state_await:tt)*]
        [$bytes_fn:path => $skip_fn:path { $($io_await:tt)* }]
        [$discard:ident { $($discard_await:tt)* }]
        $stream:ident
    ) => {
        #[allow(unused_macros)]
        macro_rules! stream {
            ($stream_type:ty) => {
                $crate::streamable!(@reinterrupt <$stream_type as $read_trait>::$read_method($stream) $($read_await)*)
            };
        }
        #[allow(unused_macros)]
        macro_rules! stream_with_state {
            ($state:expr => $stream_type:ty) => {{
                let state: &mut <$stream_type as $state_trait>::State = $state;
                $crate::streamable!(@reinterrupt <$stream_type as $state_trait>::$state_method(state, $stream) $($state_await)*)
            }};
        }
        #[allow(unused_macros)]
        macro_rules! bytes {
            ($bytes:expr) => {{
                let bytes: &mut [u8] = $bytes;
                $bytes_fn($stream, bytes) $($io_await)* .map_err($crate::DecodeInterrupt::StreamError)
            }};
        }
        #[allow(unused_macros)]
        macro_rules! skip {
            ($count:expr) => {{
                let count: usize = $count;
                $skip_fn($stream, count) $($io_await)* .map_err($crate::DecodeInterrupt::StreamError)
            }};
        }
        #[allow(unused_macros)]
        macro_rules! streamy_limit {
            ($mode:ident $limit_stream:expr, $count:expr, $body:tt) => {{
                let mut _streamy_stream =
                    $crate::implementations::LimitedReader::new($limit_stream, $count);
                #[allow(unused_macros)]
                macro_rules! stream {
                    ($limited_type:ty) => {
                        $crate::streamable!(@reinterrupt <$limited_type as $read_trait>::$read_method(&mut _streamy_stream) $($read_await)*)
                    };
                }
                #[allow(unused_macros)]
                macro_rules! stream_with_state {
                    ($limited_state:expr => $limited_type:ty) => {{
                        let state: &mut <$limited_type as $state_trait>::State = $limited_state;
                        $crate::streamable!(@reinterrupt <$limited_type as $state_trait>::$state_method(state, &mut _streamy_stream) $($state_await)*)
                    }};
                }
                #[allow(unused_macros)]
                macro_rules! bytes {
                    ($limited_bytes:expr) => {{
                        let bytes: &mut [u8] = $limited_bytes;
                        $bytes_fn(&mut _streamy_stream, bytes) $($io_await)* .map_err($crate::DecodeInterrupt::StreamError)
                    }};
                }
                #[allow(unused_macros)]
                macro_rules! skip {
                    ($limited_skip:expr) => {{
                        let count: usize = $limited_skip;
                        $skip_fn(&mut _streamy_stream, count) $($io_await)* .map_err($crate::DecodeInterrupt::StreamError)
                    }};
                }
                #[allow(unused_macros)]
                macro_rules! limited {
                    (keep $limited_count:expr, $limited_body:tt) => {
                        streamy_limit!(keep &mut _streamy_stream, $limited_count, $limited_body)
                    };
                    (discard $limited_count:expr, $limited_body:tt) => {
                        streamy_limit!(discard &mut _streamy_stream, $limited_count, $limited_body)
                    };
                }
                #[allow(unused_macros)]
                macro_rules! remaining {
                    () => {
                        _streamy_stream.remaining()
                    };
                }
                let _streamy_value = $body;
                $crate::streamable!(@limit_end $mode $discard { $($discard_await)* } _streamy_stream);
                _streamy_value
            }};
        }
        #[allow(unused_macros)]
        macro_rules! limited {
            (keep $count:expr, $body:tt) => {
                streamy_limit!(keep &mut *$stream, $count, $body)
            };
            (discard $count:expr, $body:tt) => {
                streamy_limit!(discard &mut *$stream, $count, $body)
            };
        }
    };
    // Define `stream!`, `stream_with_state!`, and `bytes!` for a write function.
    (@bind_write
        [$write_fn:path { $($write_await:tt)* }]
        [$state_fn:path { $($state_await:tt)* }]
        [$bytes_method:ident { $($bytes_await:tt)* }]
        $stream:ident
    ) => {
        #[allow(unused_macros)]
        macro_rules! stream {
            ($value:expr) => {
                $write_fn($value, $stream) $($write_await)*
            };
        }
        #[allow(unused_macros)]
        macro_rules! stream_with_state {
            ($state:expr => $value:expr) => {
                $state_fn($value, $state, $stream) $($state_await)*
            };
        }
        #[allow(unused_macros)]
        macro_rules! bytes {
            ($bytes:expr) => {{
                let bytes: &[u8] = $bytes;
                $stream.$bytes_method(bytes) $($bytes_await)*
            }};
        }
    };

    // Rebuild the interrupt so `?` can give a `!` value error this read's error.
    (@reinterrupt $result:expr) => {{
        #[allow(unreachable_code)]
        match $result {
            ::core::result::Result::Ok(value) => ::core::result::Result::Ok(value),
            ::core::result::Result::Err($crate::DecodeInterrupt::StreamError(error)) => {
                ::core::result::Result::Err($crate::DecodeInterrupt::StreamError(error))
            }
            ::core::result::Result::Err($crate::DecodeInterrupt::ValueError(error)) => {
                ::core::result::Result::Err($crate::DecodeInterrupt::ValueError(error))
            }
        }
    }};

    // `limited!(discard count, ...)` skips bytes still inside the limit.
    (@limit_end discard $discard:ident { $($discard_await:tt)* } $reader:ident) => {
        $reader.$discard() $($discard_await)* .map_err($crate::DecodeInterrupt::StreamError)?;
    };
    // `limited!(keep count, ...)` leaves unread bytes in place.
    (@limit_end keep $($unused:tt)*) => {};

    // `where` after a return type is not `where { ... }`.
    (@go [$($slots:tt)*] fn read() -> $error:ty where $($rest:tt)*) => {
        compile_error!(concat!(
            "`where` is written `where { ... }`\n",
            "example: `fn read() -> Result<Self, ParseError> where { T: FromStream } { ... }`",
        ));
    };
    (@go [$($slots:tt)*] fn read($state:ident: &mut $state_ty:ty $(,)?) -> $error:ty where $($rest:tt)*) => {
        compile_error!(concat!(
            "`where` is written `where { ... }`\n",
            "example: `fn read(state: &mut State) -> Result<Self, ParseError> where { T: FromStream } { ... }`",
        ));
    };
    // `where` on `fn read()` is not `where { ... }`.
    (@go [$($slots:tt)*] fn read() where $($rest:tt)*) => {
        compile_error!(concat!(
            "`where` is written `where { ... }`\n",
            "example: `fn read() where { T: FromStream } { ... }`",
        ));
    };
    // `where` on `fn read(state)` is not `where { ... }`.
    (@go [$($slots:tt)*] fn read($state:ident: &mut $state_ty:ty $(,)?) where $($rest:tt)*) => {
        compile_error!(concat!(
            "`where` is written `where { ... }`\n",
            "example: `fn read(state: &mut State) where { T: FromStream } { ... }`",
        ));
    };
    // `where` on `fn write(&self)` is not `where { ... }`.
    (@go [$($slots:tt)*] fn write(&$receiver:ident $(,)?) where $($rest:tt)*) => {
        compile_error!(concat!(
            "`where` is written `where { ... }`\n",
            "example: `fn write(&self) where { T: ToStream } { ... }`",
        ));
    };
    // `where` on `fn write(&self, state)` is not `where { ... }`.
    (@go [$($slots:tt)*] fn write(&$receiver:ident, $state:ident: &mut $state_ty:ty $(,)?) where $($rest:tt)*) => {
        compile_error!(concat!(
            "`where` is written `where { ... }`\n",
            "example: `fn write(&self, state: &mut State) where { T: ToStream } { ... }`",
        ));
    };
    // The return type of `fn read()` is not `Result<Self, _>`.
    (@go [$($slots:tt)*] fn read() -> $($rest:tt)*) => {
        compile_error!(concat!(
            "`fn read` returns `Result<Self, Error>` or `Result<Self, Self::Error>`, followed by `{ ... }`\n",
            "example: `fn read() -> Result<Self, ParseError> { ... }`",
        ));
    };
    // The return type of `fn read(state)` is not `Result<Self, _>`.
    (@go [$($slots:tt)*] fn read($state:ident: &mut $state_ty:ty $(,)?) -> $($rest:tt)*) => {
        compile_error!(concat!(
            "`fn read` returns `Result<Self, Error>` or `Result<Self, Self::Error>`, followed by `{ ... }`\n",
            "example: `fn read(state: &mut State) -> Result<Self, ParseError> { ... }`",
        ));
    };
    // `async` must be `async { ... }` immediately before `fn`.
    (@go [$($slots:tt)*] async $($rest:tt)*) => {
        compile_error!(concat!(
            "`async { ... }` comes immediately before `fn read` or `fn write`\n",
            "example: `async { T: AsyncFromStream } fn read() -> Result<Self, ParseError> { ... }`\n",
            "`async fn read()` is not the syntax. An empty `async { }` adds no bounds",
        ));
    };
    // `fn read` has parameters other than `()` or `(state: &mut State)`.
    (@go [$($slots:tt)*] fn read $($rest:tt)*) => {
        compile_error!(concat!(
            "`fn read` takes `()` or `(state: &mut State)`\n",
            "example: `fn read(state: &mut Cursor) { ... }`",
        ));
    };
    // `fn write` has parameters other than `(&self)` or `(&self, state)`.
    (@go [$($slots:tt)*] fn write $($rest:tt)*) => {
        compile_error!(concat!(
            "`fn write` takes `(&self)` or `(&self, state: &mut State)`\n",
            "example: `fn write(&self, state: &mut Cursor) { ... }`",
        ));
    };
    // The function is neither `fn read` nor `fn write`.
    (@go [$($slots:tt)*] fn $fn_name:ident $($rest:tt)*) => {
        compile_error!(concat!(
            "expected `fn read` or `fn write`, found `fn ",
            stringify!($fn_name),
            "`\n",
            "example: `fn read() { ... }`",
        ));
    };
    // The next token is neither `fn` nor `async`.
    (@go [$($slots:tt)*] $token:tt $($rest:tt)*) => {
        compile_error!(concat!(
            "expected `fn read` or `fn write`, found ",
            stringify!($token),
            "\n",
            "example: `fn read() { ... } fn write(&self) { ... }`",
        ));
    };
    // A second `fn read`. This follows the `@finish_read` arm that stores the first one.
    (@finish_read $($rest:tt)*) => {
        compile_error!(concat!(
            "`fn read` can only be declared once\n",
            "one function is `fn read()` or `fn read(state: &mut State)`",
        ));
    };
    // A second `fn write`. This follows the `@finish_write` arm that stores the first one.
    (@finish_write $($rest:tt)*) => {
        compile_error!(concat!(
            "`fn write` can only be declared once\n",
            "one function is `fn write(&self)` or `fn write(&self, state: &mut State)`",
        ));
    };
    // Neither `fn read` nor `fn write` was given.
    (@emit [] [] $($rest:tt)*) => {
        compile_error!(concat!(
            "`streamable!` needs `fn read`, `fn write`, or both\n",
            "example: `impl Byte { fn read() { ... } fn write(&self) { ... } }`",
        ));
    };
    // The header is not `impl Type` or `impl [generics] Type`.
    (impl $($rest:tt)*) => {
        compile_error!(concat!(
            "expected `impl Type { ... }` or `impl [generics] Type where { ... } { ... }`\n",
            "example: `impl Byte { fn read() { ... } }`\n",
            "example: `impl [T] Name<T> where { T: FromStream } { fn read() { ... } }`",
        ));
    };
    // An internal rule name was not recognized.
    (@ $token:tt $($rest:tt)*) => {
        compile_error!(concat!(
            "invalid `streamable!` syntax near ",
            stringify!($token),
        ));
    };
    // The invocation does not start with `impl`.
    ($($rest:tt)*) => {
        compile_error!(concat!(
            "`streamable!` starts with `impl`\n",
            "example: `impl Byte { fn read() { ... } }`",
        ));
    };
}

#[cfg(test)]
mod tests {
    use crate::{
        DecodeInterrupt,
        primitives::{I32BE, I64BE, U8BE},
        traits::{
            read::{FromStream, FromStreamWithState, ReadError, StreamReader},
            write::{StreamWriter, ToStream, ToStreamWithState},
        },
    };

    #[cfg(feature = "async")]
    use crate::traits::{
        read::asynchronous::{AsyncFromStream, AsyncFromStreamWithState, AsyncStreamReader},
        write::asynchronous::{AsyncStreamWriter, AsyncToStream, AsyncToStreamWithState},
    };

    #[derive(Debug, PartialEq, Eq)]
    struct Test {
        x: i32,
        y: u8,
        z: i64,
    }

    streamable! {
        impl Test {
        fn read() {
            let x = stream!(I32BE)?.into();
            let y = stream!(U8BE)?.into();
            skip!(1)?;
            let z = stream!(I64BE)?.into();

            Ok(Test { x, y, z })
        }
        fn write(&self) {
            stream!(&I32BE(self.x))?;
            stream!(&U8BE(self.y))?;
            bytes!(&[0])?;
            stream!(&I64BE(self.z))?;
        }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Swap {
        A(i64),
        B(u8),
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Counted(u8);

    streamable! {
        impl Counted {
            fn read() {
                Ok(Counted(stream!(U8BE)?.0))
            }
        }
    }

    streamable! {
        impl Counted {
            fn read(state: &mut u8) -> Result<Self, Self::Error> {
                *state += 1;
                Ok(Counted(stream!(U8BE)?.0))
            }
        }
    }

    #[derive(Debug)]
    struct Named(u8);

    streamable! {
        impl Named {
            fn read() -> Result<Self, &'static str> {
                Ok(Named(stream!(U8BE)?.0))
            }
        }
    }

    #[test]
    fn an_infallible_read_uses_question_mark() {
        let value = Named::from_stream(&mut &[4u8][..]).unwrap();
        assert_eq!(value.0, 4);

        let mut empty: &[u8] = &[];
        let error = Named::from_stream(&mut empty).unwrap_err();
        assert!(matches!(error, DecodeInterrupt::StreamError(_)));
    }

    #[test]
    fn read_error_can_already_exist() {
        let mut state = 0u8;
        let value = Counted::from_stream_with_state(&mut state, &mut &[9u8][..]).unwrap();
        assert_eq!(value, Counted(9));
        assert_eq!(state, 1);
        assert_eq!(Counted::from_stream(&mut &[4u8][..]).unwrap(), Counted(4));
    }

    streamable! {
        impl Swap {
        fn read(state: &mut bool) {
            let switch = *state;
            *state = !switch;
            if switch {
                let value = stream!(I64BE)?.into();
                Ok(Swap::A(value))
            } else {
                let value = stream!(U8BE)?.into();
                Ok(Swap::B(value))
            }
        }
        fn write(&self, state: &mut bool) {
            let _switch = *state;
            match self {
                Swap::A(value) => {
                    stream!(&I64BE(*value))?;
                }
                Swap::B(value) => {
                    stream!(&U8BE(*value))?;
                }
            }
        }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Wrap<T>(T);

    streamable! {
        impl [T] Wrap<T>
        where { T: FromStream<Error = !> + ToStream }
        {
        async { T: AsyncFromStream<Error = !> }
        fn read() {
            let value = stream!(T)?;
            Ok(Wrap(value))
        }
        async { T: AsyncToStream }
        fn write(&self) {
            stream!(&self.0)?;
        }
        }
    }

    // Each present direction either takes `&mut State` or does not.
    #[derive(Debug, PartialEq, Eq)]
    struct PairReadState(u8);

    streamable! {
        impl PairReadState {
        fn read(state: &mut u8) {
            *state += 1;
            Ok(PairReadState(stream!(U8BE)?.0))
        }
        fn write(&self) {
            stream!(&U8BE(self.0))?;
        }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct PairWriteState(u8);

    streamable! {
        impl PairWriteState {
        fn read() {
            Ok(PairWriteState(stream!(U8BE)?.0))
        }
        fn write(&self, state: &mut u16) {
            *state += 1;
            stream!(&U8BE(self.0))?;
        }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct AloneRead(u8);

    streamable! {
        impl AloneRead {
        fn read() {
            Ok(AloneRead(stream!(U8BE)?.0))
        }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct AloneReadState(u8);

    streamable! {
        impl AloneReadState {
        fn read(state: &mut u32) {
            *state += 1;
            Ok(AloneReadState(stream!(U8BE)?.0))
        }
        }
    }

    struct AloneWrite(u8);

    streamable! {
        impl AloneWrite {
        fn write(&self) {
            stream!(&U8BE(self.0))?;
        }
        }
    }

    struct AloneWriteState(u8);

    streamable! {
        impl AloneWriteState {
        fn write(&self, state: &mut u64) {
            *state += 1;
            stream!(&U8BE(self.0))?;
        }
        }
    }

    #[test]
    fn state_declaration_powerset() {
        let mut reads = 0u8;
        let value = PairReadState::from_stream_with_state(&mut reads, &mut &[4u8][..]).unwrap();
        let mut out = [0u8; 1];
        value.to_stream(&mut &mut out[..]).unwrap();
        assert_eq!((value, reads, out), (PairReadState(4), 1, [4]));

        let value = PairWriteState::from_stream(&mut &[4u8][..]).unwrap();
        let mut writes = 0u16;
        let mut out = [0u8; 1];
        value
            .to_stream_with_state(&mut writes, &mut &mut out[..])
            .unwrap();
        assert_eq!((value, writes, out), (PairWriteState(4), 1, [4]));

        assert_eq!(
            AloneRead::from_stream(&mut &[4u8][..]).unwrap(),
            AloneRead(4)
        );

        let mut reads = 0u32;
        assert_eq!(
            AloneReadState::from_stream_with_state(&mut reads, &mut &[4u8][..]).unwrap(),
            AloneReadState(4)
        );
        assert_eq!(reads, 1);

        let mut out = [0u8; 1];
        AloneWrite(4).to_stream(&mut &mut out[..]).unwrap();
        assert_eq!(out, [4]);

        let mut writes = 0u64;
        let mut out = [0u8; 1];
        AloneWriteState(4)
            .to_stream_with_state(&mut writes, &mut &mut out[..])
            .unwrap();
        assert_eq!((out, writes), ([4], 1));
    }

    #[derive(Debug, PartialEq, Eq)]
    struct ReadOnly;

    impl ReadError for ReadOnly {
        type Error = !;
    }

    impl FromStream for ReadOnly {
        fn from_stream<S>(_: &mut S) -> Result<Self, DecodeInterrupt<Self::Error, S::Error>>
        where
            S: StreamReader,
        {
            Ok(ReadOnly)
        }
    }

    #[cfg(feature = "async")]
    impl AsyncFromStream for ReadOnly {
        async fn from_stream_async<S>(
            _: &mut S,
        ) -> Result<Self, DecodeInterrupt<Self::Error, S::Error>>
        where
            S: AsyncStreamReader,
        {
            Ok(ReadOnly)
        }
    }

    #[cfg(feature = "async")]
    struct AsyncOnly;

    #[cfg(feature = "async")]
    impl ReadError for AsyncOnly {
        type Error = u8;
    }

    #[cfg(feature = "async")]
    impl AsyncFromStream for AsyncOnly {
        async fn from_stream_async<S>(
            _: &mut S,
        ) -> Result<Self, DecodeInterrupt<Self::Error, S::Error>>
        where
            S: AsyncStreamReader,
        {
            Err(DecodeInterrupt::ValueError(1))
        }
    }

    #[cfg(feature = "async")]
    #[test]
    fn async_read_uses_the_shared_error() {
        smol::block_on(async {
            let result = AsyncOnly::from_stream_async(&mut &[][..]).await;
            assert!(matches!(result, Err(DecodeInterrupt::ValueError(1))));
        });
    }

    #[derive(Debug, PartialEq, Eq)]
    struct WriteOnly(u8);

    impl ToStream for WriteOnly {
        fn to_stream<S>(&self, stream: &mut S) -> Result<(), S::Error>
        where
            S: StreamWriter,
        {
            U8BE(self.0).to_stream(stream)
        }
    }

    #[cfg(feature = "async")]
    impl AsyncToStream for WriteOnly {
        async fn to_stream_async<S>(&self, stream: &mut S) -> Result<(), S::Error>
        where
            S: AsyncStreamWriter,
        {
            U8BE(self.0).to_stream_async(stream).await
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Only<T, U>(T, U);

    streamable! {
        impl [T, U] Only<T, U>
        where { U: Default }
        {
        async { T: AsyncFromStream<Error = !> }
        fn read()
        where { T: FromStream<Error = !> }
        {
            let value = stream!(T)?;
            Ok(Only(value, U::default()))
        }
        async { T: AsyncToStream }
        fn write(&self)
        where { T: ToStream }
        {
            let _ = U::default();
            stream!(&self.0)?;
        }
        }
    }

    fn assert_infallible<T: FromStream<Error = !>>() {}
    fn assert_infallible_state<T: FromStreamWithState<Error = !>>() {}

    #[test]
    fn read_error_defaults_to_never() {
        assert_infallible::<Test>();
        assert_infallible_state::<Swap>();
    }

    macro_rules! exercise {
        ($mode:ident $name:ident) => {
            mod $name {
                use super::*;

                #[test]
                fn generated_impls() {
                    exercise!(@run $mode {
                        let test = Test {
                            x: -0xB00B,
                            y: 0x69,
                            z: -0x30307734,
                        };
                        let mut buffer = [0u8; 14];
                        exercise!(@to $mode test, &mut &mut buffer[..]).unwrap();
                        let decoded = exercise!(@from $mode Test, &mut &buffer[..]).unwrap();
                        assert_eq!(decoded, test);

                        let items = [
                            Swap::A(-0x13515),
                            Swap::B(0x67),
                            Swap::A(0x51515),
                            Swap::B(0x55),
                        ];
                        let mut buffer = [0u8; 18];
                        let mut stream = &mut buffer[..];
                        let mut state = true;
                        for item in &items {
                            exercise!(@to_state $mode item, &mut state, &mut stream).unwrap();
                        }
                        let mut stream = &buffer[..];
                        let mut state = true;
                        for item in &items {
                            let decoded =
                                exercise!(@from_state $mode Swap, &mut state, &mut stream).unwrap();
                            assert_eq!(item, &decoded);
                        }

                        let value = Wrap(U8BE(0x11));
                        let mut buffer = [0u8; 1];
                        exercise!(@to $mode value, &mut &mut buffer[..]).unwrap();
                        assert_eq!(
                            exercise!(@from $mode Wrap::<U8BE>, &mut &buffer[..]).unwrap(),
                            value
                        );

                        let decoded =
                            exercise!(@from $mode Only::<ReadOnly, u8>, &mut &[][..]).unwrap();
                        assert_eq!(decoded, Only(ReadOnly, 0));
                        let value = Only(WriteOnly(0x2A), 1u8);
                        let mut buffer = [0u8; 1];
                        exercise!(@to $mode value, &mut &mut buffer[..]).unwrap();
                        assert_eq!(buffer, [0x2A]);
                    });
                }
            }
        };

        (@run sync $body:expr) => {
            $body
        };
        (@run async $body:expr) => {
            smol::block_on(async { $body })
        };

        (@to sync $value:expr, $stream:expr) => {
            ($value).to_stream($stream)
        };
        (@to async $value:expr, $stream:expr) => {
            ($value).to_stream_async($stream).await
        };
        (@from sync $ty:ty, $stream:expr) => {
            <$ty>::from_stream($stream)
        };
        (@from async $ty:ty, $stream:expr) => {
            <$ty>::from_stream_async($stream).await
        };
        (@to_state sync $value:expr, $state:expr, $stream:expr) => {
            ($value).to_stream_with_state($state, $stream)
        };
        (@to_state async $value:expr, $state:expr, $stream:expr) => {
            ($value).to_stream_with_state_async($state, $stream).await
        };
        (@from_state sync $ty:ty, $state:expr, $stream:expr) => {
            <$ty>::from_stream_with_state($state, $stream)
        };
        (@from_state async $ty:ty, $state:expr, $stream:expr) => {
            <$ty>::from_stream_with_state_async($state, $stream).await
        };
    }

    exercise!(sync sync);

    #[cfg(feature = "async")]
    exercise!(async asynchronous);

    #[derive(Debug, PartialEq, Eq)]
    struct Noted(u8);

    streamable! {
        impl Noted {
            fn read(state: &mut u8) {
                *state += 1;
                Ok(Noted(stream!(U8BE)?.0))
            }
        }
    }

    /// One read walks every successful `limited!` shape.
    ///
    /// Groups are discard, keep, skip-then-discard, nested discard, and a
    /// stateful read. Each group ends with the next byte from the original stream.
    #[derive(Debug, PartialEq, Eq)]
    struct Window(u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8);

    streamable! {
        impl Window {
            fn read() {
                let discarded = limited!(discard 3, { stream!(U8BE)?.0 });
                let after_discard = stream!(U8BE)?.0;
                let kept = limited!(keep 3, { stream!(U8BE)?.0 });
                let after_kept = stream!(U8BE)?.0;
                let kept_rest = stream!(U8BE)?.0;
                let skipped = limited!(discard 3, {
                    skip!(2)?;
                    stream!(U8BE)?.0
                });
                let after_skip = stream!(U8BE)?.0;
                let (inner, mid) = limited!(discard 4, {
                    let inner = limited!(discard 2, { stream!(U8BE)?.0 });
                    let mid = stream!(U8BE)?.0;
                    (inner, mid)
                });
                let after_nested = stream!(U8BE)?.0;
                let mut state = 0u8;
                let noted = limited!(discard 2, { stream_with_state!(&mut state => Noted)? });
                let after_noted = stream!(U8BE)?.0;
                Ok(Window(
                    discarded,
                    after_discard,
                    kept,
                    after_kept,
                    kept_rest,
                    skipped,
                    after_skip,
                    inner,
                    mid,
                    after_nested,
                    noted.0,
                    after_noted,
                    state,
                ))
            }
        }
    }

    /// `state` selects `stream!`, `skip!`, or `bytes!` asking for more than the limit.
    struct OverLimit;

    streamable! {
        impl OverLimit {
            fn read(state: &mut u8) {
                match *state {
                    0 => {
                        limited!(keep 0, { stream!(U8BE)?.0 });
                    }
                    1 => {
                        limited!(keep 3, { skip!(4)? });
                    }
                    _ => {
                        limited!(keep 0, {
                            let mut byte = [0; 1];
                            bytes!(&mut byte)?;
                            byte[0]
                        });
                    }
                }
                Ok(OverLimit)
            }
        }
    }

    #[derive(Debug)]
    struct ShortReader;

    streamable! {
        impl ShortReader {
            fn read() {
                limited!(keep 4, {
                    let _ = stream!(U8BE)?;
                    stream!(U8BE)?.0
                });
                Ok(ShortReader)
            }
        }
    }

    /// `remaining!()` reports the bytes the current limit still allows.
    #[derive(Debug, PartialEq, Eq)]
    struct Remainder(usize, u8, usize, usize);

    streamable! {
        impl Remainder {
            fn read() {
                let (before, value, after, inner) = limited!(discard 4, {
                    let before = remaining!();
                    let value = stream!(U8BE)?.0;
                    let inner = limited!(discard 2, { remaining!() });
                    let after = remaining!();
                    (before, value, after, inner)
                });
                Ok(Remainder(before, value, after, inner))
            }
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct CheckedWindow(u8, u8);

    streamable! {
        impl CheckedWindow {
            fn read() -> Result<Self, &'static str> {
                let value = limited!(discard 3, {
                    let mut byte = [0; 1];
                    bytes!(&mut byte)?;
                    if byte[0] == 0 {
                        return Err(DecodeInterrupt::ValueError("zero"));
                    }
                    byte[0]
                });
                let mut after = [0; 1];
                bytes!(&mut after)?;
                Ok(CheckedWindow(value, after[0]))
            }
        }
    }

    const WINDOW: &[u8] = &[9, 1, 2, 7, 9, 1, 2, 1, 2, 9, 7, 1, 2, 3, 4, 5, 9, 1, 7];

    #[test]
    fn limited_scope() {
        macro_rules! check {
            ($read:ident, $state:ident, $($await:tt)*) => {{
                assert_eq!(
                    Window::$read(&mut &WINDOW[..]) $($await)* .unwrap(),
                    Window(9, 7, 9, 1, 2, 9, 7, 1, 3, 5, 9, 7, 1)
                );
                for mut state in 0..3u8 {
                    let mut input = &[9u8, 8, 7, 6][..];
                    assert!(OverLimit::$state(&mut state, &mut input) $($await)* .is_err());
                    assert_eq!(input, &[9, 8, 7, 6][..]);
                }
                assert_eq!(
                    CheckedWindow::$read(&mut &[9u8, 1, 2, 7][..]) $($await)* .unwrap(),
                    CheckedWindow(9, 7)
                );
                assert_eq!(
                    Remainder::$read(&mut &[9u8, 1, 2, 3][..]) $($await)* .unwrap(),
                    Remainder(4, 9, 1, 2)
                );
                assert!(matches!(
                    CheckedWindow::$read(&mut &[0u8, 1, 2, 7][..]) $($await)* .unwrap_err(),
                    DecodeInterrupt::ValueError("zero")
                ));
            }};
        }

        check!(from_stream, from_stream_with_state,);
        #[cfg(not(feature = "std"))]
        {
            use crate::implementations::EndOfInput;
            assert_eq!(
                ShortReader::from_stream(&mut &[1u8][..]).unwrap_err(),
                DecodeInterrupt::StreamError(EndOfInput)
            );
        }
        #[cfg(feature = "std")]
        assert!(ShortReader::from_stream(&mut &[1u8][..]).is_err());

        #[cfg(feature = "async")]
        smol::block_on(async {
            check!(from_stream_async, from_stream_with_state_async, .await);
            assert!(
                ShortReader::from_stream_async(&mut &[1u8][..])
                    .await
                    .is_err()
            );
        });
    }
}
