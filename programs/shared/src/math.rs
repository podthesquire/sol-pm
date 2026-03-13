use anchor_lang::prelude::*;

use crate::error::SharedError;

pub const BPS_DENOMINATOR: u64 = 10_000;
pub const USDC_DECIMALS: u8 = 6;
pub const PRICE_SCALE: u64 = 1_000_000; // 1e6 for price calculations

/// (a * b) / c using u128 intermediate to prevent overflow. Rounds down.
pub fn safe_mul_div(a: u64, b: u64, c: u64) -> Result<u64> {
    require!(c != 0, SharedError::DivisionByZero);
    let numerator = (a as u128)
        .checked_mul(b as u128)
        .ok_or_else(|| error!(SharedError::MathOverflow))?;
    let result = numerator / (c as u128);
    u64::try_from(result).map_err(|_| error!(SharedError::MathOverflow))
}

/// (a * b) / c using u128 intermediate to prevent overflow. Rounds up (protocol-favorable).
pub fn safe_mul_div_ceil(a: u64, b: u64, c: u64) -> Result<u64> {
    require!(c != 0, SharedError::DivisionByZero);
    let numerator = (a as u128)
        .checked_mul(b as u128)
        .ok_or_else(|| error!(SharedError::MathOverflow))?;
    let c_128 = c as u128;
    let result = numerator
        .checked_add(c_128 - 1)
        .ok_or_else(|| error!(SharedError::MathOverflow))?
        / c_128;
    u64::try_from(result).map_err(|_| error!(SharedError::MathOverflow))
}

/// Multiply amount by basis points: (amount * bps) / 10_000. Rounds down.
pub fn bps_mul(amount: u64, bps: u16) -> Result<u64> {
    safe_mul_div(amount, bps as u64, BPS_DENOMINATOR)
}

/// Multiply amount by basis points: (amount * bps) / 10_000. Rounds up.
pub fn bps_mul_ceil(amount: u64, bps: u16) -> Result<u64> {
    safe_mul_div_ceil(amount, bps as u64, BPS_DENOMINATOR)
}

/// Overflow-checked addition.
pub fn checked_add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b)
        .ok_or_else(|| error!(SharedError::MathOverflow))
}

/// Overflow-checked subtraction.
pub fn checked_sub(a: u64, b: u64) -> Result<u64> {
    a.checked_sub(b)
        .ok_or_else(|| error!(SharedError::MathOverflow))
}
