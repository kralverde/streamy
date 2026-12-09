# streamy

streamy is a `no_std` crate for streaming fixed-length and length-prefixed payloads from a byte stream. A payload is described once, in a `streamable!` block. That block is the synchronous read and write. With the `async` feature, the same block is also the asynchronous implementation: the macro puts `.await` on each helper, and the function stays the one you wrote.

## Features

Every feature is off unless you enable it. With none of them, `&[u8]` reads and `&mut [u8]` writes. A short slice returns `EndOfInput`.

* `std` implements the read traits for every `std::io::Read` and the write traits for every `std::io::Write`. A short read returns `std::io::Error`.
* `async` adds the asynchronous read and write traits. The same `streamable!` block is that implementation. `&[u8]` reads and `&mut [u8]` writes. `Blocking` wraps a sync stream and calls its sync methods. That future blocks the current thread while the sync stream blocks.
* `tuples` implements the read and write traits for tuples of 1 to 12 elements. Arrays and `()` are implemented either way.

## How `streamable!` is laid out

![streamable! in source order](docs/streamable.svg)

The diagram follows the macro in source order. A solid box is required. A dashed box is optional. `fn read` and `fn write` sit side by side, and either may be written first. `async { ... }` immediately before `fn` supplies the bounds for the async impl. Omit that block and the async impl copies the bounds on the sync function. An empty `async { }` adds no bounds of its own.

The examples under the diagram open when the file is opened directly: [docs/streamable.svg](docs/streamable.svg).

## Fixed fields, then a prefix

`stream!` of a primitive, and `bytes!` into an array of known size, read a fixed number of bytes. A length prefix is one of those fixed fields followed by `limited!`. `limited!(discard length, { ... })` reads inside that many bytes and skips whatever the body left over. `limited!(keep length, { ... })` leaves those leftover bytes in the stream. `remaining!()` inside the block is how many of those bytes are still allowed.

This frame is a `u16` length, then a `u8` kind and a `u32` nonce. The length counts the bytes after itself.

```rust
use streamy::primitives::{U8BE, U16BE, U32BE};
use streamy::streamable;
use streamy::traits::read::FromStream;
use streamy::traits::write::ToStream;

#[derive(Debug, PartialEq, Eq)]
enum FrameError {
    Length,
}

#[derive(Debug, PartialEq, Eq)]
struct Frame {
    kind: u8,
    nonce: u32,
}

streamable! {
    impl Frame {
        fn read() -> Result<Self, FrameError> {
            let length = usize::from(stream!(U16BE)?.0);
            if length < 5 {
                Err(FrameError::Length)?
            }
            limited!(discard length, {
                let kind = stream!(U8BE)?.0;
                let nonce = stream!(U32BE)?.0;
                Ok(Frame { kind, nonce })
            })
        }

        fn write(&self) {
            stream!(&U16BE(5))?;
            stream!(&U8BE(self.kind))?;
            stream!(&U32BE(self.nonce))?;
        }
    }
}

let frame = Frame { kind: 1, nonce: 7 };
let mut buffer = [0u8; 7];
frame.to_stream(&mut &mut buffer[..]).unwrap();
let decoded = Frame::from_stream(&mut &buffer[..]).unwrap();
assert_eq!(decoded, frame);

#[cfg(feature = "async")]
let _ = async || {
    use streamy::traits::read::asynchronous::AsyncFromStream;
    use streamy::traits::write::asynchronous::AsyncToStream;

    let mut buffer = [0u8; 7];
    frame.to_stream_async(&mut &mut buffer[..]).await.unwrap();
    let decoded = Frame::from_stream_async(&mut &buffer[..]).await.unwrap();
    assert_eq!(decoded, frame);
};
```

By default the stream is `&[u8]` for a read and `&mut [u8]` for a write. The `std` feature implements the same traits for every `std::io::Read` and `std::io::Write`.

## One block for sync and async

```toml
streamy = { version = "0.1", features = ["async"] }
```

`fn read` and `fn write` above then implement the async traits as well. `stream!`, `bytes!`, `skip!`, and `limited!` are the await points. A generic `stream!(T)` needs `T: AsyncFromStream` inside `async { ... }` when the sync bounds do not already state it.

## Libraries write each payload once

A library can describe its payloads with `streamable!` and leaves the byte stream to the caller. One body is the synchronous read and write.

`examples/minecraft` is a length-prefixed protocol written this way. The sync server and the async server are the sockets around the same packet types.

## License

streamy is licensed under the [MIT license](LICENSE).
