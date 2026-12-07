#![doc = include_str!("../README.md")]
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

pub use abstract_bits_derive::abstract_bits;
pub use arbitrary_int::traits::Integer;
pub use arbitrary_int::*;

mod error;
pub use error::{FromBytesError, ReadErrorCause, ToBytesError};

pub trait AbstractBits {
    const MIN_BITS: usize;
    const MAX_BITS: usize;
    /// To get the amount written use [`BitWriter::bits_written`]
    /// or [`BitWriter::bytes_written`]
    fn write_abstract_bits(&self, writer: &mut BitWriter) -> Result<(), ToBytesError>;
    /// To get the amount read use [`BitReader::bits_read`]
    /// or [`BitReader::bytes_read`]
    fn read_abstract_bits(reader: &mut BitReader) -> Result<Self, FromBytesError>
    where
        Self: Sized;

    /// Serialize to an exactly-sized bit buffer. Lossless for every type,
    /// including those whose length is not a multiple of 8 bits. Use
    /// [`to_abstract_bytes`](AbstractBits::to_abstract_bytes) for byte output.
    fn to_abstract_bits(&self) -> Result<Bits, ToBytesError> {
        let needed_bytes = Self::MAX_BITS.div_ceil(8);
        let mut bytes = alloc::vec![0u8; needed_bytes];
        let mut writer = BitWriter::from(bytes.as_mut_slice());
        self.write_abstract_bits(&mut writer)?;
        let len = writer.bits_written();
        bytes.truncate(len.div_ceil(8));
        Ok(Bits { bytes, len })
    }

    /// Deserialize from a bit buffer as produced by
    /// [`to_abstract_bits`](AbstractBits::to_abstract_bits).
    fn from_abstract_bits(bits: &Bits) -> Result<Self, FromBytesError>
    where
        Self: Sized,
    {
        let mut reader = BitReader::from(bits);
        Self::read_abstract_bits(&mut reader)
    }

    /// Serialize to bytes, zero-padding the final byte up to a whole byte if needed.
    fn to_abstract_bytes(&self) -> Result<Vec<u8>, ToBytesError> {
        Ok(self.to_abstract_bits()?.into_vec())
    }

    /// Deserialize from a byte slice.
    fn from_abstract_bytes(bytes: &[u8]) -> Result<Self, FromBytesError>
    where
        Self: Sized,
    {
        let mut reader = BitReader::from(bytes);
        Self::read_abstract_bits(&mut reader)
    }
}

macro_rules! impl_abstract_bits_for_arbitrary_int {
    ($wrapper:ident, $base_type:ty, $write_method:ident, $read_method: ident) => {
        impl<const N: usize> AbstractBits for arbitrary_int::$wrapper<$base_type, N> {
            const MIN_BITS: usize = Self::BITS;
            const MAX_BITS: usize = Self::BITS;

            fn write_abstract_bits(
                &self,
                writer: &mut BitWriter,
            ) -> Result<(), ToBytesError> {
                writer
                    .$write_method(Self::BITS, self.to_unsigned().value())
                    .map_err(|cause| ToBytesError::BufferTooSmall {
                        ty: core::any::type_name::<Self>(),
                        cause,
                    })
            }

            fn read_abstract_bits(reader: &mut BitReader) -> Result<Self, FromBytesError>
            where
                Self: Sized,
            {
                use FromBytesError::ReadPrimitive;
                let raw = reader.$read_method(Self::BITS).map_err(|cause| {
                    ReadPrimitive(ReadErrorCause::NotEnoughInput {
                        ty: core::any::type_name::<Self>(),
                        cause,
                    })
                })?;
                // sign-extends the raw two's complement pattern for signed types
                Ok(Self::from_unsigned(
                    <Self as Integer>::UnsignedInteger::new(raw),
                ))
            }
        }
    };
}

impl_abstract_bits_for_arbitrary_int! {UInt, u8, write_u8, read_u8}
impl_abstract_bits_for_arbitrary_int! {UInt, u16, write_u16, read_u16}
impl_abstract_bits_for_arbitrary_int! {UInt, u32, write_u32, read_u32}
impl_abstract_bits_for_arbitrary_int! {UInt, u64, write_u64, read_u64}
impl_abstract_bits_for_arbitrary_int! {Int, i8, write_u8, read_u8}
impl_abstract_bits_for_arbitrary_int! {Int, i16, write_u16, read_u16}
impl_abstract_bits_for_arbitrary_int! {Int, i32, write_u32, read_u32}
impl_abstract_bits_for_arbitrary_int! {Int, i64, write_u64, read_u64}

macro_rules! impl_abstract_bits_for_core_int {
    ($type:ty, $write_method:ident, $read_method:ident, $bits:literal) => {
        impl AbstractBits for $type {
            const MIN_BITS: usize = core::mem::size_of::<Self>() * 8;
            const MAX_BITS: usize = core::mem::size_of::<Self>() * 8;

            fn write_abstract_bits(
                &self,
                writer: &mut BitWriter,
            ) -> Result<(), ToBytesError> {
                writer.$write_method($bits, *self).map_err(|cause| {
                    ToBytesError::BufferTooSmall {
                        ty: core::any::type_name::<Self>(),
                        cause,
                    }
                })
            }

            fn read_abstract_bits(reader: &mut BitReader) -> Result<Self, FromBytesError>
            where
                Self: Sized,
            {
                use FromBytesError::ReadPrimitive;
                reader.$read_method($bits).map_err(|cause| {
                    ReadPrimitive(ReadErrorCause::NotEnoughInput {
                        ty: core::any::type_name::<Self>(),
                        cause,
                    })
                })
            }
        }
    };
}

impl_abstract_bits_for_core_int! {u8, write_u8, read_u8, 8}
impl_abstract_bits_for_core_int! {u16, write_u16, read_u16, 16}
impl_abstract_bits_for_core_int! {u32, write_u32, read_u32, 32}
impl_abstract_bits_for_core_int! {u64, write_u64, read_u64, 64}
impl_abstract_bits_for_core_int! {i8, write_i8, read_i8, 8}
impl_abstract_bits_for_core_int! {i16, write_i16, read_i16, 16}
impl_abstract_bits_for_core_int! {i32, write_i32, read_i32, 32}
impl_abstract_bits_for_core_int! {i64, write_i64, read_i64, 64}

impl AbstractBits for bool {
    const MIN_BITS: usize = 1;
    const MAX_BITS: usize = 1;

    fn write_abstract_bits(&self, writer: &mut BitWriter) -> Result<(), ToBytesError> {
        writer
            .write_bit(*self)
            .map_err(|cause| ToBytesError::BufferTooSmall {
                ty: core::any::type_name::<Self>(),
                cause,
            })
    }

    fn read_abstract_bits(reader: &mut BitReader) -> Result<Self, FromBytesError>
    where
        Self: Sized,
    {
        use FromBytesError::ReadPrimitive;
        reader.read_bit().map_err(|cause| {
            ReadPrimitive(ReadErrorCause::NotEnoughInput {
                ty: core::any::type_name::<Self>(),
                cause,
            })
        })
    }
}

impl<const N: usize, T: AbstractBits + Sized> AbstractBits for [T; N] {
    const MIN_BITS: usize = T::MIN_BITS * N;
    const MAX_BITS: usize = T::MAX_BITS * N;

    fn write_abstract_bits(&self, writer: &mut BitWriter) -> Result<(), ToBytesError> {
        for element in self.iter() {
            element.write_abstract_bits(writer)?;
        }
        Ok(())
    }
    fn read_abstract_bits(reader: &mut BitReader) -> Result<Self, FromBytesError>
    where
        Self: Sized,
    {
        let mut res = Vec::new();
        for _ in 0..N {
            res.push(T::read_abstract_bits(reader)?);
        }

        res.try_into()
            .map_err(|_| unreachable!("for loop ensures vec length matches array's"))
    }
}

/// An exactly-sized bit buffer in LSB form. The bits of the last byte past `len` are
/// zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bits {
    bytes: Vec<u8>,
    len: usize,
}

impl Bits {
    /// The number of bits.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The bits, zero-padded up to a whole byte.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bits, zero-padded up to a whole byte.
    pub fn into_vec(self) -> Vec<u8> {
        self.bytes
    }
}

/// Read `n_bits` (at most 64) starting at bit `pos`, least significant first. A field
/// spans up to 9 bytes, so it is gathered a byte at a time.
fn get_bits(buf: &[u8], pos: usize, n_bits: usize) -> u64 {
    let mut value = 0u64;
    let mut done = 0;
    while done < n_bits {
        let bit = pos + done;
        let take = (8 - bit % 8).min(n_bits - done);
        let chunk = (buf[bit / 8] >> (bit % 8)) & (0xFF >> (8 - take));
        value |= u64::from(chunk) << done;
        done += take;
    }
    value
}

/// Overwrite `n_bits` (at most 64) starting at bit `pos` with the low bits of `value`.
fn set_bits(buf: &mut [u8], pos: usize, n_bits: usize, value: u64) {
    let mut done = 0;
    while done < n_bits {
        let bit = pos + done;
        let take = (8 - bit % 8).min(n_bits - done);
        let mask = (0xFF >> (8 - take)) << (bit % 8);
        let chunk = ((value >> done) as u8) << (bit % 8);
        buf[bit / 8] = (buf[bit / 8] & !mask) | (chunk & mask);
        done += take;
    }
}

pub struct BitReader<'a> {
    pos: usize,
    buf: &'a [u8],
    /// The readable length of `buf`, in bits.
    len: usize,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error(
    "Need to read beyond end of provided buffer to read {n_bits}. \
    Buffer is missing {bits_needed} bits"
)]
pub struct UnexpectedEndOfBits {
    pub n_bits: usize,
    pub bits_needed: usize,
}

macro_rules! read_primitive {
    ($name:ident, $ty:ty) => {
        fn $name(&mut self, n_bits: usize) -> Result<$ty, UnexpectedEndOfBits> {
            if self.len < self.pos + n_bits {
                Err(UnexpectedEndOfBits {
                    n_bits,
                    bits_needed: self.pos + n_bits - self.len,
                })
            } else {
                let value = get_bits(self.buf, self.pos, n_bits);
                self.pos += n_bits;
                Ok(value as $ty)
            }
        }
    };
}

impl BitReader<'_> {
    pub fn bits_read(&self) -> usize {
        self.pos
    }
    /// 12 bits read corresponds to 2 bytes read
    pub fn bytes_read(&self) -> usize {
        self.pos.div_ceil(8)
    }
    pub fn skip(&mut self, n_bits: usize) -> Result<(), UnexpectedEndOfBits> {
        if self.pos + n_bits > self.len {
            Err(UnexpectedEndOfBits {
                n_bits,
                bits_needed: (self.pos + n_bits + 1) - self.len,
            })
        } else {
            self.pos += n_bits;
            Ok(())
        }
    }
    fn read_bit(&mut self) -> Result<bool, UnexpectedEndOfBits> {
        if self.pos >= self.len {
            return Err(UnexpectedEndOfBits {
                n_bits: 1,
                bits_needed: 1,
            });
        }
        let bit = get_bits(self.buf, self.pos, 1) == 1;
        self.pos += 1;
        Ok(bit)
    }

    read_primitive! {read_u8, u8}
    read_primitive! {read_u16, u16}
    read_primitive! {read_u32, u32}
    read_primitive! {read_u64, u64}
    read_primitive! {read_i8, i8}
    read_primitive! {read_i16, i16}
    read_primitive! {read_i32, i32}
    read_primitive! {read_i64, i64}
}

impl BitReader<'_> {
    pub fn remaining_bits(&self) -> usize {
        self.len - self.pos
    }
}

impl<'a> From<&'a [u8]> for BitReader<'a> {
    fn from(bytes: &'a [u8]) -> Self {
        Self {
            pos: 0,
            buf: bytes,
            len: bytes.len() * 8,
        }
    }
}

impl<'a> From<&'a Bits> for BitReader<'a> {
    fn from(bits: &'a Bits) -> Self {
        Self {
            pos: 0,
            buf: &bits.bytes,
            len: bits.len,
        }
    }
}

pub struct BitWriter<'a> {
    pos: usize,
    buf: &'a mut [u8],
}

impl core::fmt::Debug for BitWriter<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("BitWriter\n")?;
        f.write_fmt(format_args!("\tpos: {}\n", self.pos))?;
        f.write_fmt(format_args!("\tbuf: {} bits\n", self.buf.len() * 8))
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error(
    "Buffer is too small to serialize `{n_bits}` into. \
    Buffer needs to be at least {bits_needed} bits extra"
)]
pub struct BufferTooSmall {
    pub n_bits: usize,
    pub bits_needed: usize,
}

macro_rules! write_primitive {
    ($name:ident, $ty:ty) => {
        fn $name(&mut self, n_bits: usize, val: $ty) -> Result<(), BufferTooSmall> {
            if self.pos + n_bits > self.len() {
                Err(BufferTooSmall {
                    n_bits,
                    bits_needed: (self.pos + n_bits) - self.len(),
                })
            } else {
                set_bits(self.buf, self.pos, n_bits, val as u64);
                self.pos += n_bits;
                Ok(())
            }
        }
    };
}

impl BitWriter<'_> {
    /// The length of the buffer, in bits.
    fn len(&self) -> usize {
        self.buf.len() * 8
    }
    pub fn bits_written(&self) -> usize {
        self.pos
    }
    /// 12 bits read corresponds to 2 bytes read
    pub fn bytes_written(&self) -> usize {
        self.pos.div_ceil(8)
    }
    pub fn skip(&mut self, n_bits: usize) -> Result<(), BufferTooSmall> {
        if self.pos + n_bits > self.len() {
            Err(BufferTooSmall {
                n_bits,
                bits_needed: (self.pos + n_bits + 1) - self.len(),
            })
        } else {
            self.pos += n_bits;
            Ok(())
        }
    }
    fn write_bit(&mut self, bit: bool) -> Result<(), BufferTooSmall> {
        if self.pos >= self.len() {
            Err(BufferTooSmall {
                n_bits: 1,
                bits_needed: 1,
            })
        } else {
            set_bits(self.buf, self.pos, 1, u64::from(bit));
            self.pos += 1;
            Ok(())
        }
    }

    write_primitive!(write_u8, u8);
    write_primitive!(write_u16, u16);
    write_primitive!(write_u32, u32);
    write_primitive!(write_u64, u64);
    write_primitive!(write_i8, i8);
    write_primitive!(write_i16, i16);
    write_primitive!(write_i32, i32);
    write_primitive!(write_i64, i64);
}

impl<'a> From<&'a mut [u8]> for BitWriter<'a> {
    fn from(buf: &'a mut [u8]) -> Self {
        Self { pos: 0, buf }
    }
}
