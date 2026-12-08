// This example demonstrates the streamables implemented in `packets.rs` can be used in both
// synchronous and asynchronous environments.

mod packets;

use std::fmt::Debug;
use std::net::SocketAddr;
use std::time::Duration;

use crate::packets::{
    ClientboundStatusState, HandshakePacket, Legacy1_6PingRequest, LegacyPingResponse, Packet,
    ServerboundStatusState,
};

#[cfg(feature = "async")]
use streamy::traits::read::ReadStream;
#[cfg(feature = "async")]
use streamy::traits::read::asynchronous::{AsyncFromStream, AsyncStreamReader};
#[cfg(feature = "async")]
use streamy::traits::write::asynchronous::{AsyncStreamWriter, AsyncToStream};
#[cfg(feature = "async")]
use tokio::io::{AsyncReadExt, AsyncWriteExt};
#[cfg(feature = "async")]
use tokio::net::TcpStream;

#[cfg(not(feature = "async"))]
use streamy::traits::read::{FromStream, StreamReader};
#[cfg(not(feature = "async"))]
use streamy::traits::write::ToStream;

const LEGACY_WAIT: Duration = Duration::from_millis(100);
const BETA_1_8_PING: &str = "Hello very super duper old client!§0§0";
const V1_4_PING: &str = "§1\x00127\x00Test\x00Hello very old client!\x000\x000";

fn status_json(protocol: i32) -> String {
    format!(
        r#"{{"version":{{"name":"Test","protocol":{protocol}}},"players":{{"max":0,"online":0}},"description":{{"text":"Hello World!"}}}}"#
    )
}

/// Legacy pings extend one another. A byte that never arrives within [`LEGACY_WAIT`] selects the
/// shorter form: nothing is Beta 1.8, `0x01` is 1.4, and `0x01 0xFA` is 1.6.
#[derive(Clone, Copy)]
enum LegacyClient {
    Beta1_8,
    V1_4,
    V1_6,
}

impl LegacyClient {
    fn label(self) -> &'static str {
        match self {
            Self::Beta1_8 => "Legacy Beta 1.8 PingResponse",
            Self::V1_4 => "Legacy 1.4 PingResponse",
            Self::V1_6 => "Legacy 1.6 PingResponse",
        }
    }

    fn text(self, protocol: u8) -> String {
        match self {
            Self::Beta1_8 => BETA_1_8_PING.to_string(),
            Self::V1_4 => V1_4_PING.to_string(),
            Self::V1_6 => format!("§1\x00{protocol}\x00Test\x00Hello old client!\x000\x000"),
        }
    }
}

enum Byte {
    Value(u8),
    Timeout,
}

/// `second` is present only after the first byte was `0x01`.
fn legacy_kind<E: Debug>(
    first: Result<Byte, E>,
    second: Option<Result<Byte, E>>,
) -> Option<LegacyClient> {
    let byte = match first {
        Ok(Byte::Timeout) => return Some(LegacyClient::Beta1_8),
        Ok(Byte::Value(byte)) => byte,
        Err(err) => {
            println!("Legacy 1.4 Check: {err:?}");
            return None;
        }
    };
    if byte != 0x01 {
        println!("Legacy 1.4 Invalid Byte {}", byte);
        return None;
    }
    match second {
        Some(Ok(Byte::Timeout)) => Some(LegacyClient::V1_4),
        Some(Ok(Byte::Value(0xFA))) => Some(LegacyClient::V1_6),
        Some(Ok(Byte::Value(x))) => {
            println!("Legacy 1.6 Invalid Byte {}", x);
            None
        }
        Some(Err(err)) => {
            println!("Legacy 1.6 Check: {err:?}");
            None
        }
        None => None,
    }
}

fn write_failed(addr: SocketAddr, what: &str, result: Result<(), impl Debug>) -> bool {
    if let Err(err) = result {
        println!("{addr} {what} {err:?}");
        true
    } else {
        false
    }
}

#[cfg(feature = "async")]
struct TokioStream(TcpStream);

#[cfg(feature = "async")]
impl ReadStream for TokioStream {
    type Error = tokio::io::Error;
}

#[cfg(feature = "async")]
impl AsyncStreamReader for TokioStream {
    async fn read_bytes_async(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error> {
        self.0.read_exact(bytes).await.map(|_| ())
    }

    async fn skip_bytes_async(&mut self, count: usize) -> Result<(), Self::Error> {
        let count = u64::try_from(count)
            .map_err(|error| tokio::io::Error::new(tokio::io::ErrorKind::InvalidInput, error))?;
        let skipped = tokio::io::copy(
            &mut AsyncReadExt::take(&mut self.0, count),
            &mut tokio::io::sink(),
        )
        .await?;
        if skipped < count {
            Err(tokio::io::Error::from(tokio::io::ErrorKind::UnexpectedEof))
        } else {
            Ok(())
        }
    }
}

#[cfg(feature = "async")]
impl AsyncStreamWriter for TokioStream {
    type Error = tokio::io::Error;

    async fn write_bytes_async(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.0.write_all(bytes).await
    }
}

#[cfg(feature = "async")]
async fn read_legacy_byte(stream: &mut TokioStream) -> Result<Byte, tokio::io::Error> {
    let mut buffer = [0u8];
    tokio::select! {
        result = stream.read_bytes_async(&mut buffer) => result.map(|()| Byte::Value(buffer[0])),
        _ = tokio::time::sleep(LEGACY_WAIT) => Ok(Byte::Timeout),
    }
}

#[cfg(feature = "async")]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:25565").await?;
    println!("Async server listening on 127.0.0.1:25565");

    loop {
        let (socket, addr) = listener.accept().await?;
        println!("Accepted connection from: {addr}");
        tokio::spawn(async move {
            let mut stream = TokioStream(socket);
            let handshake = match HandshakePacket::from_stream_async(&mut stream).await {
                Ok(handshake) => handshake,
                Err(error) => {
                    println!("{addr} Handshake {error:?}");
                    return;
                }
            };
            println!("{addr} Handshake {handshake:?}");

            match handshake {
                HandshakePacket::Modern(version) => loop {
                    match Packet::<ServerboundStatusState>::from_stream_async(&mut stream).await {
                        Ok(Packet(ServerboundStatusState::StatusRequest)) => {
                            let payload = status_json(version);
                            if write_failed(
                                addr,
                                "StatusResponse",
                                Packet(ClientboundStatusState::StatusResponse(&payload))
                                    .to_stream_async(&mut stream)
                                    .await,
                            ) {
                                break;
                            }
                        }
                        Ok(Packet(ServerboundStatusState::PingRequest(timestamp))) => {
                            if write_failed(
                                addr,
                                "PingResponse",
                                Packet(ClientboundStatusState::PongResponse(timestamp))
                                    .to_stream_async(&mut stream)
                                    .await,
                            ) {
                                break;
                            }
                        }
                        Err(error) => {
                            println!("{addr} Handshake {error:?}");
                            break;
                        }
                    }
                },
                HandshakePacket::Legacy => {
                    let first = read_legacy_byte(&mut stream).await;
                    let second = if matches!(first, Ok(Byte::Value(0x01))) {
                        Some(read_legacy_byte(&mut stream).await)
                    } else {
                        None
                    };
                    let Some(kind) = legacy_kind(first, second) else {
                        return;
                    };
                    let protocol = if let LegacyClient::V1_6 = kind {
                        match Legacy1_6PingRequest::from_stream_async(&mut stream).await {
                            Ok(request) => request.0,
                            Err(err) => {
                                println!("{addr} Legacy 1.6 Ping Request {err:?}");
                                return;
                            }
                        }
                    } else {
                        0
                    };
                    let payload = kind.text(protocol);
                    write_failed(
                        addr,
                        kind.label(),
                        LegacyPingResponse(&payload)
                            .to_stream_async(&mut stream)
                            .await,
                    );
                }
            }
        });
    }
}

#[cfg(not(feature = "async"))]
fn read_legacy_byte(stream: &mut std::net::TcpStream) -> Result<Byte, std::io::Error> {
    use std::io::ErrorKind;

    let mut buffer = [0u8];
    match stream.read_bytes(&mut buffer) {
        Err(err) if matches!(err.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
            Ok(Byte::Timeout)
        }
        other => other.map(|()| Byte::Value(buffer[0])),
    }
}

#[cfg(not(feature = "async"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::net::TcpListener;
    use std::thread;

    let listener = TcpListener::bind("127.0.0.1:25565")?;
    println!("Synchronous server listening on 127.0.0.1:25565");

    loop {
        let (socket, addr) = listener.accept()?;
        println!("Accepted connection from: {addr}");
        thread::spawn(move || {
            let mut stream = socket;
            let handshake = match HandshakePacket::from_stream(&mut stream) {
                Ok(handshake) => handshake,
                Err(error) => {
                    println!("{addr} Handshake {error:?}");
                    return;
                }
            };
            println!("{addr} Handshake {handshake:?}");

            match handshake {
                HandshakePacket::Modern(version) => loop {
                    match Packet::<ServerboundStatusState>::from_stream(&mut stream) {
                        Ok(Packet(ServerboundStatusState::StatusRequest)) => {
                            let payload = status_json(version);
                            if write_failed(
                                addr,
                                "StatusResponse",
                                Packet(ClientboundStatusState::StatusResponse(&payload))
                                    .to_stream(&mut stream),
                            ) {
                                break;
                            }
                        }
                        Ok(Packet(ServerboundStatusState::PingRequest(timestamp))) => {
                            if write_failed(
                                addr,
                                "PingResponse",
                                Packet(ClientboundStatusState::PongResponse(timestamp))
                                    .to_stream(&mut stream),
                            ) {
                                break;
                            }
                        }
                        Err(error) => {
                            println!("{addr} Handshake {error:?}");
                            break;
                        }
                    }
                },
                HandshakePacket::Legacy => {
                    if let Err(err) = stream.set_read_timeout(Some(LEGACY_WAIT)) {
                        println!("{addr} Legacy wait {err:?}");
                        return;
                    }
                    let first = read_legacy_byte(&mut stream);
                    let second = if matches!(first, Ok(Byte::Value(0x01))) {
                        Some(read_legacy_byte(&mut stream))
                    } else {
                        None
                    };
                    let kind = legacy_kind(first, second);
                    let _ = stream.set_read_timeout(None);
                    let Some(kind) = kind else { return };
                    let protocol = if let LegacyClient::V1_6 = kind {
                        match Legacy1_6PingRequest::from_stream(&mut stream) {
                            Ok(request) => request.0,
                            Err(err) => {
                                println!("{addr} Legacy 1.6 Ping Request {err:?}");
                                return;
                            }
                        }
                    } else {
                        0
                    };
                    let payload = kind.text(protocol);
                    write_failed(
                        addr,
                        kind.label(),
                        LegacyPingResponse(&payload).to_stream(&mut stream),
                    );
                }
            }
        });
    }
}
