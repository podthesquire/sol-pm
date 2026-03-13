use anchor_lang::prelude::*;
use pm_shared::error::SharedError;

pub const ACCUMULATOR_PRECISION: u128 = 1_000_000_000_000_000_000; // 1e18

/// Calculate proceeds owed to a depositor based on accumulator delta.
/// proceeds = deposit_amount * (current_accumulator - snapshot_accumulator) / PRECISION
pub fn compute_proceeds(
    deposit_amount: u64,
    current_accumulator: u128,
    snapshot_accumulator: u128,
) -> Result<u64> {
    if current_accumulator <= snapshot_accumulator {
        return Ok(0);
    }
    let delta = current_accumulator
        .checked_sub(snapshot_accumulator)
        .ok_or_else(|| error!(SharedError::MathOverflow))?;
    let numerator = (deposit_amount as u128)
        .checked_mul(delta)
        .ok_or_else(|| error!(SharedError::MathOverflow))?;
    let result = numerator / ACCUMULATOR_PRECISION;
    u64::try_from(result).map_err(|_| error!(SharedError::MathOverflow))
}

/// Update the accumulator after a fill.
/// new_accumulator = current_accumulator + (proceeds * PRECISION) / remaining_amount
pub fn update_accumulator(
    current_accumulator: u128,
    proceeds: u64,
    remaining_amount: u64,
) -> Result<u128> {
    require!(remaining_amount > 0, SharedError::DivisionByZero);
    let increment = (proceeds as u128)
        .checked_mul(ACCUMULATOR_PRECISION)
        .ok_or_else(|| error!(SharedError::MathOverflow))?
        / (remaining_amount as u128);
    current_accumulator
        .checked_add(increment)
        .ok_or_else(|| error!(SharedError::MathOverflow))
}
