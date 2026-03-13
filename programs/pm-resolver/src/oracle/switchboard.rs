use anchor_lang::prelude::*;

use crate::error::ResolverError;

/// Minimal representation of a Switchboard V2 aggregator's price fields.
/// This is a placeholder — we deserialize only the fields we need to avoid
/// pulling in the full Switchboard SDK.
///
/// Layout (offsets from Switchboard V2 AggregatorAccountData):
///   - latest_confirmed_round starts at offset 112
///   - within that round, result (SwitchboardDecimal) is at offset 0
///   - SwitchboardDecimal: mantissa (i128, 16 bytes) + scale (u32, 4 bytes)
///   - round_open_timestamp (i64) is at offset 24 within the round struct
const LATEST_ROUND_OFFSET: usize = 112;
const ROUND_RESULT_OFFSET: usize = 0;
const ROUND_TIMESTAMP_OFFSET: usize = 24;
const MANTISSA_SIZE: usize = 16;
const SCALE_SIZE: usize = 4;

/// Read a price from a Switchboard V2 aggregator account.
///
/// Returns the price as an `i64` — the mantissa divided by 10^scale,
/// then multiplied by 10^8 to match Pyth-style fixed-point representation.
/// This is a best-effort placeholder; production use should integrate the
/// full Switchboard SDK for proper deserialization.
pub fn get_price(
    feed_account: &AccountInfo,
    max_staleness_secs: i64,
    current_time: i64,
) -> Result<i64> {
    let data = feed_account.try_borrow_data()?;

    let round_start = LATEST_ROUND_OFFSET;
    let mantissa_start = round_start + ROUND_RESULT_OFFSET;
    let scale_start = mantissa_start + MANTISSA_SIZE;
    let timestamp_start = round_start + ROUND_TIMESTAMP_OFFSET;

    // Bounds check
    let min_len = timestamp_start + 8;
    require!(data.len() >= min_len, ResolverError::InvalidOracleFeed);

    // Read mantissa (i128 LE)
    let mantissa = i128::from_le_bytes(
        data[mantissa_start..mantissa_start + MANTISSA_SIZE]
            .try_into()
            .map_err(|_| error!(ResolverError::InvalidOracleFeed))?,
    );

    // Read scale (u32 LE)
    let scale = u32::from_le_bytes(
        data[scale_start..scale_start + SCALE_SIZE]
            .try_into()
            .map_err(|_| error!(ResolverError::InvalidOracleFeed))?,
    );

    // Read timestamp (i64 LE)
    let timestamp = i64::from_le_bytes(
        data[timestamp_start..timestamp_start + 8]
            .try_into()
            .map_err(|_| error!(ResolverError::InvalidOracleFeed))?,
    );

    // Staleness check
    let age = current_time.saturating_sub(timestamp);
    require!(age <= max_staleness_secs, ResolverError::StalePriceFeed);

    // Convert to fixed-point i64: mantissa / 10^scale
    // Switchboard decimals typically have scale <= 20
    let divisor: i128 = 10_i128.checked_pow(scale).unwrap_or(1);
    let price = mantissa / divisor;

    i64::try_from(price).map_err(|_| error!(ResolverError::InvalidOracleFeed))
}
