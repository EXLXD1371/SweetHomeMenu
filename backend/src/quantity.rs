//! Exact quantities: one unit is stored as 1,000,000 millionths, never as REAL.
use std::{fmt, str::FromStr};

pub const SCALE: i64 = 1_000_000;
pub const MAX_SCALED: i64 = 1_000_000_000_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity(i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidQuantity;

impl fmt::Display for InvalidQuantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("数量必须大于 0、不超过一万亿，且最多 6 位小数")
    }
}
impl std::error::Error for InvalidQuantity {}

impl Quantity {
    pub fn from_scaled(value: i64) -> Result<Self, InvalidQuantity> {
        if (1..=MAX_SCALED).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidQuantity)
        }
    }
    pub fn scaled(self) -> i64 {
        self.0
    }
    /// For merging two rows; aggregate lists may need a wider accumulator (i128).
    pub fn checked_add(self, other: Self) -> Result<Self, InvalidQuantity> {
        Self::from_scaled(self.0.checked_add(other.0).ok_or(InvalidQuantity)?)
    }
}

impl FromStr for Quantity {
    type Err = InvalidQuantity;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
        if whole.is_empty()
            || !whole.bytes().all(|c| c.is_ascii_digit())
            || fraction.len() > 6
            || !fraction.bytes().all(|c| c.is_ascii_digit())
            || (value.contains('.') && fraction.is_empty())
        {
            return Err(InvalidQuantity);
        }
        let whole: i64 = whole.parse().map_err(|_| InvalidQuantity)?;
        let fraction: i64 = if fraction.is_empty() {
            0
        } else {
            fraction.parse::<i64>().map_err(|_| InvalidQuantity)?
                * 10_i64.pow(6 - fraction.len() as u32)
        };
        let scaled = whole
            .checked_mul(SCALE)
            .and_then(|n| n.checked_add(fraction))
            .ok_or(InvalidQuantity)?;
        Self::from_scaled(scaled)
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.0 / SCALE;
        let fraction = self.0 % SCALE;
        if fraction == 0 {
            write!(f, "{whole}")
        } else {
            write!(
                f,
                "{whole}.{}",
                format!("{fraction:06}").trim_end_matches('0')
            )
        }
    }
}
