//! The 64-bit seed of an Onpu, kept as a decimal string in JSON.
//!
//! JSON numbers above 2^53 lose bits in a browser, so the seed is never a JSON
//! number. `inku-pipeline`'s `DecimalU64` would bring that crate's
//! dependencies into the WASM synthesizer, so this crate keeps its own.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A `u64` written as its shortest decimal string (`"0"`, `"9264011820739041537"`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DecimalSeed(pub u64);

/// Why a string is not a [`DecimalSeed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalSeedError {
    Empty,
    NotDecimal,
    LeadingZero,
    Overflow,
}

impl fmt::Display for DecimalSeedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "empty seed",
            Self::NotDecimal => "seed is not ASCII decimal digits",
            Self::LeadingZero => "seed has a leading zero",
            Self::Overflow => "seed exceeds u64",
        })
    }
}

impl std::error::Error for DecimalSeedError {}

impl FromStr for DecimalSeed {
    type Err = DecimalSeedError;

    /// Only the shortest form is accepted, so one seed has one spelling and
    /// one digest.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty() {
            return Err(DecimalSeedError::Empty);
        }
        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(DecimalSeedError::NotDecimal);
        }
        if text.len() > 1 && text.starts_with('0') {
            return Err(DecimalSeedError::LeadingZero);
        }
        text.parse::<u64>()
            .map(Self)
            .map_err(|_| DecimalSeedError::Overflow)
    }
}

impl fmt::Display for DecimalSeed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl Serialize for DecimalSeed {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DecimalSeed {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DecimalVisitor;

        impl Visitor<'_> for DecimalVisitor {
            type Value = DecimalSeed;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a u64 as a decimal string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<DecimalSeed, E> {
                value.parse().map_err(E::custom)
            }
        }

        deserializer.deserialize_str(DecimalVisitor)
    }
}
