//! Fixed-width numbers in a chosen byte order.
//!
//! Each wrapper stores one number in its public field `.0` and implements
//! [`FromStream`](crate::traits::read::FromStream) and
//! [`ToStream`](crate::traits::write::ToStream). The read error is `!`, so a
//! failed read is
//! [`DecodeInterrupt::StreamError`](crate::DecodeInterrupt::StreamError).
//! `BE` names are big-endian and `LE` names are little-endian. With this
//! crate's `async` feature, each wrapper also implements the asynchronous
//! read and write traits.
//!
//! An integer wrapper implements [`From`] and [`Into`] for its integer, and
//! the usual equality, ordering, and hashing traits. The wrapper is the
//! left-hand side of comparison, arithmetic, bitwise, and shift operators.
//! The right-hand side is that integer or another value of the same wrapper.
//! Arithmetic, bitwise, and shift operators return the integer. Assigning
//! operators modify the wrapper. A shift count is any count the stored
//! integer accepts, or another value of the same wrapper, which shifts by its
//! stored integer. Signed wrappers also implement negation, which returns the
//! integer.
//!
//! A float wrapper implements [`From`] and [`Into`] for its float. The wrapper
//! is the left-hand side of ordering and arithmetic. The right-hand side is
//! that float or another value of the same wrapper. Arithmetic and negation
//! return the float. Comparisons follow the float, so a NaN compares unequal
//! to itself.
//!
//! | Number | Big-endian | Little-endian |
//! | --- | --- | --- |
//! | [`u8`] | [`U8BE`] | [`U8LE`] |
//! | [`u16`] | [`U16BE`] | [`U16LE`] |
//! | [`u32`] | [`U32BE`] | [`U32LE`] |
//! | [`u64`] | [`U64BE`] | [`U64LE`] |
//! | [`u128`] | [`U128BE`] | [`U128LE`] |
//! | [`i8`] | [`I8BE`] | [`I8LE`] |
//! | [`i16`] | [`I16BE`] | [`I16LE`] |
//! | [`i32`] | [`I32BE`] | [`I32LE`] |
//! | [`i64`] | [`I64BE`] | [`I64LE`] |
//! | [`i128`] | [`I128BE`] | [`I128LE`] |
//! | [`f32`] | [`F32BE`] | [`F32LE`] |
//! | [`f64`] | [`F64BE`] | [`F64LE`] |

macro_rules! forward_assign {
    ($wrapper:ident, $assign:ident, $method:ident, $rhs_ty:ty, $rhs:ident $(. $field:tt)?) => {
        impl core::ops::$assign<$rhs_ty> for $wrapper {
            #[inline]
            fn $method(&mut self, $rhs: $rhs_ty) {
                core::ops::$assign::$method(&mut self.0, $rhs $(. $field)?);
            }
        }
    };
}

macro_rules! forward_assigns {
    ($wrapper:ident, $type:ty, $assign:ident, $method:ident) => {
        forward_assign!($wrapper, $assign, $method, $type, rhs);
        forward_assign!($wrapper, $assign, $method, Self, rhs.0);
    };
}

// `$result` is returned for both right-hand sides. Arithmetic and bitwise
// operators pass the number through.
macro_rules! forward_binop {
    (
        $wrapper:ident,
        $type:ty,
        $output:ty,
        $trait:ident,
        $method:ident,
        $assign:ident,
        $assign_method:ident,
        |$value:ident| $result:expr
    ) => {
        forward_binop!(
            @rhs $wrapper, $output, $trait, $method, $type, rhs, |$value| $result
        );
        forward_binop!(
            @rhs $wrapper, $output, $trait, $method, Self, rhs.0, |$value| $result
        );
        forward_assigns!($wrapper, $type, $assign, $assign_method);
    };
    (
        @rhs
        $wrapper:ident,
        $output:ty,
        $trait:ident,
        $method:ident,
        $rhs_ty:ty,
        $rhs:ident $(. $field:tt)?,
        |$value:ident| $result:expr
    ) => {
        impl core::ops::$trait<$rhs_ty> for $wrapper {
            type Output = $output;

            #[inline]
            fn $method(self, $rhs: $rhs_ty) -> $output {
                let $value = core::ops::$trait::$method(self.0, $rhs $(. $field)?);
                $result
            }
        }
    };
}

macro_rules! forward_arith {
    ($wrapper:ident, $type:ty, $($trait:ident, $method:ident, $assign:ident, $assign_method:ident);* $(;)?) => {$(
        forward_binop!(
            $wrapper, $type, $type, $trait, $method, $assign, $assign_method, |value| value
        );
    )*};
}

macro_rules! forward_bits {
    ($wrapper:ident, $type:ty, $($trait:ident, $method:ident, $assign:ident, $assign_method:ident);* $(;)?) => {$(
        forward_binop!(
            $wrapper, $type, $type, $trait, $method, $assign, $assign_method, |value| value
        );
    )*};
}

macro_rules! forward_shift {
    (
        $wrapper:ident,
        $type:ty,
        $trait:ident,
        $method:ident,
        $op:tt,
        $assign:ident,
        $assign_method:ident,
        $assign_op:tt,
        $rhs:ty,
        $count:ident $(. $field:tt)?
    ) => {
        impl core::ops::$trait<$rhs> for $wrapper {
            type Output = $type;

            #[inline]
            fn $method(self, $count: $rhs) -> $type {
                self.0 $op $count $(. $field)?
            }
        }

        impl core::ops::$assign<$rhs> for $wrapper {
            #[inline]
            fn $assign_method(&mut self, $count: $rhs) {
                self.0 $assign_op $count $(. $field)?;
            }
        }
    };
}

// The integer already shifts by every standard count type. One generic impl
// covers those counts. Shifting by the wrapper itself is a separate impl so
// the count is the stored integer.
macro_rules! forward_shifts {
    ($wrapper:ident, $type:ty, $rhs:ty, $count:ident $(. $field:tt)?) => {
        forward_shift!(
            $wrapper, $type, Shl, shl, <<, ShlAssign, shl_assign, <<=, $rhs, $count $(. $field)?
        );
        forward_shift!(
            $wrapper, $type, Shr, shr, >>, ShrAssign, shr_assign, >>=, $rhs, $count $(. $field)?
        );
    };
    ($wrapper:ident, $type:ty) => {
        impl<Count> core::ops::Shl<Count> for $wrapper
        where
            $type: core::ops::Shl<Count, Output = $type>,
        {
            type Output = $type;

            #[inline]
            fn shl(self, count: Count) -> $type {
                self.0 << count
            }
        }

        impl<Count> core::ops::Shr<Count> for $wrapper
        where
            $type: core::ops::Shr<Count, Output = $type>,
        {
            type Output = $type;

            #[inline]
            fn shr(self, count: Count) -> $type {
                self.0 >> count
            }
        }

        impl<Count> core::ops::ShlAssign<Count> for $wrapper
        where
            $type: core::ops::ShlAssign<Count>,
        {
            #[inline]
            fn shl_assign(&mut self, count: Count) {
                self.0 <<= count;
            }
        }

        impl<Count> core::ops::ShrAssign<Count> for $wrapper
        where
            $type: core::ops::ShrAssign<Count>,
        {
            #[inline]
            fn shr_assign(&mut self, count: Count) {
                self.0 >>= count;
            }
        }

        forward_shifts!($wrapper, $type, $wrapper, count.0);
    };
}

macro_rules! impl_negation {
    ($wrapper:ident, $type:ty) => {
        impl core::ops::Neg for $wrapper {
            type Output = $type;

            #[inline]
            fn neg(self) -> $type {
                -self.0
            }
        }
    };
}

macro_rules! impl_primitive {
    (
        $wrapper:ident,
        $type:ty,
        $count:literal,
        $from_func:ident,
        $to_func:ident,
        $endian:literal
    ) => {
        #[doc = concat!(
            "A `",
            stringify!($type),
            "` in ",
            $endian,
            " order.\n\nReading and writing use ",
            stringify!($count),
            " bytes. The read error is `!`, so a failure is a stream error. The wrapper implements [`From`] and [`Into`] for `",
            stringify!($type),
            "`, and the usual equality, ordering, and hashing traits. It is the left-hand side when comparing, computing, or shifting with that integer or another `",
            stringify!($wrapper),
            "`. Arithmetic, bitwise, and shift operators return the `",
            stringify!($type),
            "`. Assigning operators modify the wrapper. A shift count is any count the stored integer accepts, or another `",
            stringify!($wrapper),
            "`. It also implements [`FromStream`](crate::traits::read::FromStream) and [`ToStream`](crate::traits::write::ToStream). With this crate's `async` feature it also implements the asynchronous read and write traits."
        )]
        #[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $wrapper(
            /// The stored integer.
            pub $type,
        );

        impl From<$type> for $wrapper {
            fn from(value: $type) -> Self {
                Self(value)
            }
        }

        #[allow(clippy::from_over_into)]
        impl Into<$type> for $wrapper {
            fn into(self) -> $type {
                self.0
            }
        }

        impl PartialEq<$type> for $wrapper {
            #[inline]
            fn eq(&self, other: &$type) -> bool {
                self.0 == *other
            }
        }

        impl PartialOrd<$type> for $wrapper {
            #[inline]
            fn partial_cmp(&self, other: &$type) -> Option<core::cmp::Ordering> {
                self.0.partial_cmp(other)
            }
        }

        forward_arith!(
            $wrapper,
            $type,
            Add, add, AddAssign, add_assign;
            Sub, sub, SubAssign, sub_assign;
            Mul, mul, MulAssign, mul_assign;
            Div, div, DivAssign, div_assign;
            Rem, rem, RemAssign, rem_assign;
        );
        forward_bits!(
            $wrapper,
            $type,
            BitAnd, bitand, BitAndAssign, bitand_assign;
            BitOr, bitor, BitOrAssign, bitor_assign;
            BitXor, bitxor, BitXorAssign, bitxor_assign;
        );
        forward_shifts!($wrapper, $type);

        impl core::ops::Not for $wrapper {
            type Output = $type;

            #[inline]
            fn not(self) -> $type {
                !self.0
            }
        }

        $crate::streamable! {
            impl $wrapper {
                fn read() {
                    let mut buffer = [0; $count];
                    bytes!(&mut buffer)?;
                    let result = <$type>::$from_func(buffer);
                    Ok($wrapper(result))
                }
                fn write(&self) {
                    let buffer = self.0.$to_func();
                    bytes!(&buffer)?;
                }
            }
        }
    };
}

macro_rules! unsigned_primitive {
    ($wrapper:ident, $type:ty, $count:literal, be) => {
        impl_primitive!(
            $wrapper,
            $type,
            $count,
            from_be_bytes,
            to_be_bytes,
            "big-endian"
        );
    };
    ($wrapper:ident, $type:ty, $count:literal, le) => {
        impl_primitive!(
            $wrapper,
            $type,
            $count,
            from_le_bytes,
            to_le_bytes,
            "little-endian"
        );
    };
}

// The unsigned wrapper, plus negation.
macro_rules! signed_primitive {
    ($wrapper:ident, $type:ty, $count:literal, $endian:ident) => {
        unsigned_primitive!($wrapper, $type, $count, $endian);
        impl_negation!($wrapper, $type);
    };
}

macro_rules! float_primitive {
    ($wrapper:ident, $type:ty, $count:literal, $from_func:ident, $to_func:ident, $endian:literal) => {
        #[doc = concat!(
            "A `",
            stringify!($type),
            "` in ",
            $endian,
            " order.\n\nReading and writing use ",
            stringify!($count),
            " bytes. The read error is `!`, so a failure is a stream error. The wrapper implements [`From`] and [`Into`] for `",
            stringify!($type),
            "`. It is the left-hand side when comparing or computing with that float or another `",
            stringify!($wrapper),
            "`. Arithmetic and negation return the `",
            stringify!($type),
            "`. Comparisons follow the float, so a NaN compares unequal to itself. It also implements [`FromStream`](crate::traits::read::FromStream) and [`ToStream`](crate::traits::write::ToStream). With this crate's `async` feature it also implements the asynchronous read and write traits."
        )]
        #[derive(Copy, Clone, Debug, Default, PartialEq, PartialOrd)]
        pub struct $wrapper(
            /// The stored float.
            pub $type,
        );

        impl From<$type> for $wrapper {
            fn from(value: $type) -> Self {
                Self(value)
            }
        }

        #[allow(clippy::from_over_into)]
        impl Into<$type> for $wrapper {
            fn into(self) -> $type {
                self.0
            }
        }

        impl PartialEq<$type> for $wrapper {
            #[inline]
            fn eq(&self, other: &$type) -> bool {
                self.0 == *other
            }
        }

        impl PartialOrd<$type> for $wrapper {
            #[inline]
            fn partial_cmp(&self, other: &$type) -> Option<core::cmp::Ordering> {
                self.0.partial_cmp(other)
            }
        }

        forward_arith!(
            $wrapper,
            $type,
            Add, add, AddAssign, add_assign;
            Sub, sub, SubAssign, sub_assign;
            Mul, mul, MulAssign, mul_assign;
            Div, div, DivAssign, div_assign;
            Rem, rem, RemAssign, rem_assign;
        );
        impl_negation!($wrapper, $type);

        $crate::streamable! {
            impl $wrapper {
                fn read() {
                    let mut buffer = [0; $count];
                    bytes!(&mut buffer)?;
                    let result = <$type>::$from_func(buffer);
                    Ok($wrapper(result))
                }
                fn write(&self) {
                    let buffer = self.0.$to_func();
                    bytes!(&buffer)?;
                }
            }
        }
    };
}

unsigned_primitive!(U8BE, u8, 1, be);
unsigned_primitive!(U8LE, u8, 1, le);
signed_primitive!(I8BE, i8, 1, be);
signed_primitive!(I8LE, i8, 1, le);

unsigned_primitive!(U16BE, u16, 2, be);
unsigned_primitive!(U16LE, u16, 2, le);
signed_primitive!(I16BE, i16, 2, be);
signed_primitive!(I16LE, i16, 2, le);

unsigned_primitive!(U32BE, u32, 4, be);
unsigned_primitive!(U32LE, u32, 4, le);
signed_primitive!(I32BE, i32, 4, be);
signed_primitive!(I32LE, i32, 4, le);

unsigned_primitive!(U64BE, u64, 8, be);
unsigned_primitive!(U64LE, u64, 8, le);
signed_primitive!(I64BE, i64, 8, be);
signed_primitive!(I64LE, i64, 8, le);

unsigned_primitive!(U128BE, u128, 16, be);
unsigned_primitive!(U128LE, u128, 16, le);
signed_primitive!(I128BE, i128, 16, be);
signed_primitive!(I128LE, i128, 16, le);

float_primitive!(F32BE, f32, 4, from_be_bytes, to_be_bytes, "big-endian");
float_primitive!(F32LE, f32, 4, from_le_bytes, to_le_bytes, "little-endian");
float_primitive!(F64BE, f64, 8, from_be_bytes, to_be_bytes, "big-endian");
float_primitive!(F64LE, f64, 8, from_le_bytes, to_le_bytes, "little-endian");

#[cfg(test)]
mod tests {
    use super::{I16BE, U16BE};

    #[test]
    fn integer_operators() {
        assert!(U16BE(3) == 3 && U16BE(3) != 4 && U16BE(3) < 4 && U16BE(3) > 2);
        assert!(U16BE(3) <= U16BE(3) && I16BE(-2) < 1);

        assert_eq!(U16BE(3) + 2, 5);
        assert_eq!(U16BE(3) + U16BE(2), 5);
        assert_eq!(U16BE(10) - 4, 6);
        assert_eq!(U16BE(3) * 4, 12);
        assert_eq!(U16BE(10) / 3, 3);
        assert_eq!(U16BE(10) % 3, 1);
        assert_eq!(U16BE(0b1100) & 0b1010, 0b1000);
        assert_eq!(U16BE(0b1100) | 0b0011, 0b1111);
        assert_eq!(U16BE(0b1100) ^ 0b0101, 0b1001);
        assert_eq!(!U16BE(0), u16::MAX);
        assert_eq!(U16BE(1) << 3, 8);
        assert_eq!(U16BE(0b1000) >> 2u8, 2u16);
        assert_eq!(U16BE(1) << U16BE(4), 16);

        let mut value = U16BE(1);
        value += 4;
        value <<= 1;
        value >>= U16BE(1);
        assert_eq!(value, U16BE(5));
        assert_eq!(-I16BE(4), -4);
    }

    #[test]
    fn floats_keep_their_bytes() {
        use crate::traits::read::FromStream;
        use crate::traits::write::ToStream;

        use super::{F32BE, F32LE, F64BE, F64LE};

        let mut buffer = [0u8; 8];
        F32BE(1.0).to_stream(&mut &mut buffer[..]).unwrap();
        assert_eq!(&buffer[..4], &1.0f32.to_be_bytes());
        F32LE(1.0).to_stream(&mut &mut buffer[..]).unwrap();
        assert_eq!(&buffer[..4], &1.0f32.to_le_bytes());
        F64BE(1.0).to_stream(&mut &mut buffer[..]).unwrap();
        assert_eq!(buffer, 1.0f64.to_be_bytes());
        F64LE(1.0).to_stream(&mut &mut buffer[..]).unwrap();
        assert_eq!(buffer, 1.0f64.to_le_bytes());

        let bits = 0x7fc0_0001;
        F32BE(f32::from_bits(bits))
            .to_stream(&mut &mut buffer[..])
            .unwrap();
        assert_eq!(
            F32BE::from_stream(&mut &buffer[..]).unwrap().0.to_bits(),
            bits
        );
        assert_eq!(F32BE(1.5) + F32BE(0.5), 2.0);
        assert!(F32BE(1.0) < 2.0);
        assert_eq!(-F64LE(1.5), -1.5);
    }
}
