use streamy::{
    primitives::{I16BE, I64BE, U8BE, U16BE},
    streamable,
    traits::read::FromStream,
    traits::write::ToStream,
};

#[cfg(feature = "async")]
use streamy::traits::read::asynchronous::AsyncFromStream;
#[cfg(feature = "async")]
use streamy::traits::write::asynchronous::AsyncToStream;

trait FixedLength {
    fn size(&self) -> usize;
}

#[derive(Debug)]
pub enum PacketError {
    VarIntTooLong,
    NegativeAbsolute,
    NonStatusIntent,
    UnknownPacketId,
}

pub struct Legacy1_6PingRequest(pub u8);

streamable! {
    impl Legacy1_6PingRequest {
        fn read() -> Result<Self, PacketError> {
            let code_units = stream!(I16BE)?;
            skip!(code_units.0 as usize * 2)?;
            let remaining = stream!(I16BE)?;
            let version = stream!(U8BE)?;
            skip!(remaining.0 as usize - 1)?;

            Ok(Self(version.0))
        }
    }
}

pub struct LegacyPingResponse<'a>(pub &'a str);

streamable! {
    impl LegacyPingResponse<'_> {
        fn write(&self) {
            stream!(&U8BE(0xFF))?;
            stream!(&I16BE(self.0.encode_utf16().count() as i16))?;
            for char in self.0.encode_utf16() {
                stream!(&U16BE(char))?;
            }
        }
    }
}

enum HandshakeType {
    Modern(i32),
    Legacy,
}

streamable! {
    impl HandshakeType {
        fn read() -> Result<Self, PacketError> {
            let mut buffer = [0; 5];
            bytes!(&mut buffer[..1])?;
            if buffer[0] == 0xFE {
                return Ok(Self::Legacy);
            }

            for count in 1..5 {
                if let Ok(value) = VarInt::from_stream(&mut &buffer[..count]) {
                    return Ok(Self::Modern(value.0));
                }
                bytes!(&mut buffer[count..count + 1])?;
            }
            Err(PacketError::VarIntTooLong)?
        }
    }
}

pub struct VarInt(pub i32);

impl FixedLength for VarInt {
    fn size(&self) -> usize {
        ((self.0 as u32 | 1).ilog2() / 7 + 1) as usize
    }
}

streamable! {
    impl VarInt {
        fn read() -> Result<Self, PacketError> {
            let mut result = 0;

            for offset in (0..32).step_by(7) {
                let current_byte = stream!(U8BE)?;

                result |= ((current_byte & 0x7F) as u32) << offset;
                if (current_byte & 0x80) == 0 {
                    return Ok(VarInt(result as i32));
                }
            }

            Err(PacketError::VarIntTooLong)?
        }
        fn write(&self) {
            let mut value = self.0 as u32;
            while (value & !0x7F) != 0 {
                stream!(&U8BE(value as u8 | 0x80))?;
                value >>= 7;
            }

            stream!(&U8BE(value as u8))?;
        }
    }
}

#[derive(Debug)]
pub enum HandshakePacket {
    Modern(i32),
    Legacy,
}

streamable! {
    impl HandshakePacket {
        fn read() -> Result<Self, PacketError> {
            let HandshakeType::Modern(length) = stream!(HandshakeType)? else {
                return Ok(Self::Legacy);
            };
            let Ok(length) = usize::try_from(length) else {
                Err(PacketError::NegativeAbsolute)?
            };

            // Length covers the packet id, protocol, host, port, and intent.
            // The host string and the following u16 port are skipped together.
            Ok(limited!(discard length, {
                if stream!(VarInt)?.0 != 0 {
                    Err(PacketError::UnknownPacketId)?
                }
                let version = stream!(VarInt)?;
                let Ok(host_len) = usize::try_from(stream!(VarInt)?.0) else {
                    Err(PacketError::NegativeAbsolute)?
                };
                limited!(discard host_len + 2, {});
                if stream!(VarInt)?.0 != 1 {
                    Err(PacketError::NonStatusIntent)?
                }
                Self::Modern(version.0)
            }))
        }
    }
}

#[derive(Debug)]
pub enum ServerboundStatusState {
    StatusRequest,
    PingRequest(i64),
}

streamable! {
    impl ServerboundStatusState {
        fn read() -> Result<Self, PacketError> {
            match stream!(VarInt)?.0 {
                0 => Ok(Self::StatusRequest),
                1 => Ok(Self::PingRequest(stream!(I64BE)?.0)),
                _ => Err(PacketError::UnknownPacketId)?,
            }
        }
    }
}

#[derive(Debug)]
pub enum ClientboundStatusState<'a> {
    StatusResponse(&'a str),
    PongResponse(i64),
}

impl FixedLength for ClientboundStatusState<'_> {
    fn size(&self) -> usize {
        1 + match self {
            Self::StatusResponse(json) => VarInt(json.len() as i32).size() + json.len(),
            Self::PongResponse(_) => 8,
        }
    }
}

streamable! {
    impl ['a] ClientboundStatusState<'a> {
        fn write(&self) {
            match self {
                Self::StatusResponse(json) => {
                    stream!(&U8BE(0))?;
                    stream!(&VarInt(json.len() as i32))?;
                    bytes!(&json.as_bytes())?;
                }
                Self::PongResponse(value) => {
                    stream!(&U8BE(1))?;
                    stream!(&I64BE(*value))?;
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct Packet<S>(pub S);
streamable! {
    impl [S] Packet<S> {
        async { S: AsyncFromStream<Error = PacketError> }
        fn read() -> Result<Self, PacketError>
        where { S: FromStream<Error = PacketError> }
        {
            let Ok(length) = usize::try_from(stream!(VarInt)?.0) else {
                Err(PacketError::NegativeAbsolute)?
            };
            Ok(Self(limited!(discard length, { stream!(S)? })))
        }
        async { S: AsyncToStream + FixedLength }
        fn write(&self)
        where { S: ToStream + FixedLength }
        {
            stream!(&VarInt(self.0.size() as i32))?;
            stream!(&self.0)?;
        }
    }
}
