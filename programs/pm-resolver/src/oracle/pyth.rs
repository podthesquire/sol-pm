use anchor_lang::prelude::*;

use crate::error::ResolverError;

const MAX_CONFIDENCE_RATIO_BPS: u64 = 500;
const BPS_DENOMINATOR: u64 = 10_000;

/// Manually parsed Pyth PriceUpdateV2 data.
/// Layout (after 8-byte Anchor discriminator):
///   write_authority: Pubkey (32)
///   verification_level: u8 (1)
///   price_message:
///     feed_id: [u8; 32]
///     price: i64
///     conf: u64
///     exponent: i32
///     publish_time: i64
///     prev_publish_time: i64
///     ema_price: i64
///     ema_conf: u64
///   posted_slot: u64
pub struct PythPrice {
    pub feed_id: [u8; 32],
    pub price: i64,
    pub conf: u64,
    pub exponent: i32,
    pub publish_time: i64,
}

const DISC_LEN: usize = 8;
const WRITE_AUTH_LEN: usize = 32;
const VERIFY_LEN: usize = 1;
const FEED_ID_OFFSET: usize = DISC_LEN + WRITE_AUTH_LEN + VERIFY_LEN;
const PRICE_OFFSET: usize = FEED_ID_OFFSET + 32;
const CONF_OFFSET: usize = PRICE_OFFSET + 8;
const EXPONENT_OFFSET: usize = CONF_OFFSET + 8;
const PUBLISH_TIME_OFFSET: usize = EXPONENT_OFFSET + 4;
const MIN_ACCOUNT_SIZE: usize = PUBLISH_TIME_OFFSET + 8;

/// Parse a Pyth PriceUpdateV2 account and return validated price data.
pub fn get_price(
    oracle_account: &AccountInfo,
    max_staleness_secs: u64,
    clock: &Clock,
) -> Result<PythPrice> {
    let data = oracle_account.try_borrow_data()?;
    require!(
        data.len() >= MIN_ACCOUNT_SIZE,
        ResolverError::InvalidOracleFeed
    );

    let mut feed_id = [0u8; 32];
    feed_id.copy_from_slice(&data[FEED_ID_OFFSET..FEED_ID_OFFSET + 32]);

    let price = i64::from_le_bytes(data[PRICE_OFFSET..PRICE_OFFSET + 8].try_into().unwrap());
    let conf = u64::from_le_bytes(data[CONF_OFFSET..CONF_OFFSET + 8].try_into().unwrap());
    let exponent = i32::from_le_bytes(
        data[EXPONENT_OFFSET..EXPONENT_OFFSET + 4]
            .try_into()
            .unwrap(),
    );
    let publish_time = i64::from_le_bytes(
        data[PUBLISH_TIME_OFFSET..PUBLISH_TIME_OFFSET + 8]
            .try_into()
            .unwrap(),
    );

    // Staleness check
    let age = clock.unix_timestamp.saturating_sub(publish_time) as u64;
    require!(age <= max_staleness_secs, ResolverError::StalePriceFeed);

    // Confidence check
    let abs_price = price.unsigned_abs();
    if abs_price > 0 {
        let max_conf = abs_price * MAX_CONFIDENCE_RATIO_BPS / BPS_DENOMINATOR;
        require!(conf <= max_conf, ResolverError::ConfidenceTooWide);
    }

    Ok(PythPrice {
        feed_id,
        price,
        conf,
        exponent,
        publish_time,
    })
}
