use anchor_lang::prelude::*;

use pm_shared::error::SharedError;

pub const REWARD_PRECISION: u128 = 1_000_000_000_000_000_000; // 1e18

/// Base OTC spread: 100 bps (1%).
const BASE_SPREAD_BPS: u64 = 100;

/// Maximum OTC spread: 500 bps (5%).
const MAX_SPREAD_BPS: u64 = 500;

/// Maximum imbalance boost: 400 bps.
const MAX_IMBALANCE_BOOST_BPS: u64 = 400;

/// Maximum time boost: 200 bps.
const MAX_TIME_BOOST_BPS: u64 = 200;

/// Time horizon for full time boost decay (seconds).
const TIME_DECAY_HORIZON: u64 = 3600;

/// Maximum depletion per fill: 30%.
const DEPLETION_CAP_BPS: u64 = 3_000;

/// Compute the OTC spread in basis points.
///
/// Spread = base + imbalance_boost + time_boost, capped at MAX_SPREAD_BPS.
/// - `imbalance_ratio`: 0..10_000 representing how skewed the vault is (0 = balanced, 10_000 = fully one-sided).
/// - `time_since_last_trade`: seconds since the last vault fill.
pub fn compute_otc_spread(
    base_spread_bps: u64,
    imbalance_ratio: u64,
    time_since_last_trade: u64,
) -> u64 {
    // Quadratic imbalance boost: (ratio / 10_000)^2 * MAX_IMBALANCE_BOOST_BPS
    let ratio_clamped = imbalance_ratio.min(10_000);
    let imbalance_boost =
        (ratio_clamped as u128) * (ratio_clamped as u128) * (MAX_IMBALANCE_BOOST_BPS as u128)
            / (10_000u128 * 10_000u128);

    // Linear time boost: (time / horizon) * MAX_TIME_BOOST_BPS, capped
    let time_clamped = time_since_last_trade.min(TIME_DECAY_HORIZON);
    let time_boost =
        (time_clamped as u128) * (MAX_TIME_BOOST_BPS as u128) / (TIME_DECAY_HORIZON as u128);

    let base = base_spread_bps.max(BASE_SPREAD_BPS) as u128;
    let total = base + imbalance_boost + time_boost;
    let capped = total.min(MAX_SPREAD_BPS as u128);

    capped as u64
}

/// Compute the maximum fill amount from vault inventory, capped at 30% depletion.
///
/// Returns the actual fillable amount (may be less than `fill_amount`).
pub fn compute_vault_depletion(fill_amount: u64, current_inventory: u64) -> Result<u64> {
    if current_inventory == 0 {
        return Ok(0);
    }

    // 30% of current inventory
    let max_fill = (current_inventory as u128)
        .checked_mul(DEPLETION_CAP_BPS as u128)
        .ok_or_else(|| error!(SharedError::MathOverflow))?
        / 10_000u128;

    let max_fill_u64 = u64::try_from(max_fill).map_err(|_| error!(SharedError::MathOverflow))?;

    Ok(fill_amount.min(max_fill_u64))
}

/// Calculate pending reward for a user position (MasterChef-style).
///
/// pending = (lp_shares * reward_per_share / REWARD_PRECISION) - reward_debt
pub fn pending_reward(lp_shares: u64, reward_per_share: u128, reward_debt: u128) -> u64 {
    let accumulated = (lp_shares as u128).saturating_mul(reward_per_share) / REWARD_PRECISION;

    accumulated.saturating_sub(reward_debt) as u64
}
