use embassy_stm32::pac::xspi::vals::*;

/// The u8s are numbers of bytes (NOT the value that goes into the registers)
/// and the bools are DTR enabled or not.
#[derive(Copy, Clone)]
pub enum Phase { None, Single(u8, bool), Octal(u8, bool) }

macro_rules! from_bits_into {
    ($output_type:ident) => {
        impl Into<$output_type> for Phase {
            fn into(self) -> $output_type {
                match self {
                    Phase::None => $output_type::from_bits(0),
                    Phase::Single(_, _) => $output_type::from_bits(1),
                    Phase::Octal(_, _) => $output_type::from_bits(4),
                }
            }
        }
    };
}

from_bits_into!(WccrImode);
from_bits_into!(WccrAdmode);
from_bits_into!(WccrDmode);
from_bits_into!(CcrImode);
from_bits_into!(CcrAdmode);
from_bits_into!(CcrDmode);

macro_rules! size_into {
    ($output_type:ident) => {
        impl Into<$output_type> for Phase {
            fn into(self) -> $output_type {
                match self {
                    Phase::None => $output_type::from_bits(0),
                    Phase::Single(len, _) => $output_type::from_bits(len - 1),
                    Phase::Octal(len, _) => $output_type::from_bits(len - 1),
                }
            }
        }
    };
}

size_into!(CcrIsize);
size_into!(CcrAdsize);

// Extract the DTR bool from the phases that exist
impl Into<bool> for Phase {
    fn into(self) -> bool {
        match self {
            Phase::None => false,
            Phase::Single(_, dtr) => dtr,
            Phase::Octal(_, dtr) => dtr
        }
    }
}

// Extract the length, so we can apply it to the DLR (which takes a len, not a bitfield)
impl Into<u32> for Phase {
    fn into(self) -> u32 {
        match self {
            Phase::None => 0,
            Phase::Single(len, _) => (len - 1) as u32,
            Phase::Octal(len, _) => (len - 1) as u32
        }
    }
}