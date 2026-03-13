use anchor_lang::prelude::*;

use crate::error::AmmError;
use crate::state::{AmmPool, PriceHistoryBuffer};

/// Compute output amount for an exact-input swap using the constant product formula.
/// Returns (amount_out, fee_amount).
pub fn compute_swap_output(
    amount_in: u64,
    reserve_in: u64,
    reserve_out: u64,
    fee_bps: u16,
) -> Result<(u64, u64)> {
    require!(amount_in > 0, AmmError::InvalidAmount);
    require!(reserve_in > 0 && reserve_out > 0, AmmError::ZeroLiquidity);

    let fee_amount = pm_shared::math::bps_mul_ceil(amount_in, fee_bps)?;
    let amount_in_after_fee = pm_shared::math::checked_sub(amount_in, fee_amount)?;

    // out = (reserve_out * amount_in_after_fee) / (reserve_in + amount_in_after_fee)
    let numerator = (reserve_out as u128)
        .checked_mul(amount_in_after_fee as u128)
        .ok_or_else(|| error!(AmmError::InvalidAmount))?;
    let denominator = (reserve_in as u128)
        .checked_add(amount_in_after_fee as u128)
        .ok_or_else(|| error!(AmmError::InvalidAmount))?;

    let amount_out = (numerator / denominator) as u64;
    require!(amount_out > 0, AmmError::InsufficientLiquidity);

    Ok((amount_out, fee_amount))
}

/// Compute required input amount for an exact-output swap.
/// Returns (amount_in, fee_amount).
pub fn compute_swap_input(
    amount_out: u64,
    reserve_in: u64,
    reserve_out: u64,
    fee_bps: u16,
) -> Result<(u64, u64)> {
    require!(amount_out > 0, AmmError::InvalidAmount);
    require!(reserve_in > 0 && reserve_out > 0, AmmError::ZeroLiquidity);
    require!(amount_out < reserve_out, AmmError::InsufficientLiquidity);

    // amount_in_before_fee = (reserve_in * amount_out) / (reserve_out - amount_out) + 1
    let numerator = (reserve_in as u128)
        .checked_mul(amount_out as u128)
        .ok_or_else(|| error!(AmmError::InvalidAmount))?;
    let denominator = (reserve_out as u128)
        .checked_sub(amount_out as u128)
        .ok_or_else(|| error!(AmmError::InvalidAmount))?;

    let amount_in_before_fee = (numerator / denominator) as u64 + 1;

    // Total input = amount_in_before_fee / (1 - fee_bps/10000)
    // = amount_in_before_fee * 10000 / (10000 - fee_bps)
    let amount_in =
        pm_shared::math::safe_mul_div_ceil(amount_in_before_fee, 10_000, 10_000 - fee_bps as u64)?;

    let fee_amount = pm_shared::math::checked_sub(amount_in, amount_in_before_fee)?;

    Ok((amount_in, fee_amount))
}

/// Compute the dynamic fee for a swap.
///
/// Components:
/// 1. Bootstrap decay: max_fee_bps -> min_fee_bps over bootstrap_window
/// 2. Skew fee: quadratic based on reserve imbalance
/// 3. Asymmetric fee: linear adjustment based on trade direction vs skew
/// 4. Volatility fee: scaled from price_history.volatility()
/// 5. Total capped at fee_cap_bps
pub fn compute_dynamic_fee(
    pool: &AmmPool,
    is_yes_to_no: bool,
    amount: u64,
    current_time: i64,
    price_history: &PriceHistoryBuffer,
) -> Result<u16> {
    let cfg = &pool.fee_config;

    // 1. Bootstrap decay: linearly interpolate from max_fee_bps to min_fee_bps
    let elapsed = current_time.saturating_sub(pool.bootstrap_time) as u64;
    let base_fee = if elapsed >= cfg.bootstrap_window as u64 {
        cfg.min_fee_bps
    } else {
        let range = cfg.max_fee_bps.saturating_sub(cfg.min_fee_bps) as u64;
        let decay = range * elapsed / cfg.bootstrap_window as u64;
        cfg.max_fee_bps - decay as u16
    };

    // 2. Skew fee: quadratic based on reserve imbalance
    // skew_ratio = abs(yes - no) / (yes + no)
    // skew_fee = max_skew_fee_bps * skew_ratio^2
    let total_reserves = pool.yes_reserve as u128 + pool.no_reserve as u128;
    let skew_fee = if total_reserves == 0 {
        0u16
    } else {
        let diff = if pool.yes_reserve >= pool.no_reserve {
            (pool.yes_reserve - pool.no_reserve) as u128
        } else {
            (pool.no_reserve - pool.yes_reserve) as u128
        };
        // skew_ratio scaled by 10000 for bps precision
        let skew_ratio_bps = diff * 10_000 / total_reserves;
        // skew_fee = max_skew_fee_bps * (skew_ratio_bps)^2 / 10000^2
        let skew_sq = skew_ratio_bps * skew_ratio_bps;
        (cfg.max_skew_fee_bps as u128 * skew_sq / (10_000u128 * 10_000u128)) as u16
    };

    // 3. Asymmetric fee: penalize trades that worsen the skew
    // If pool is skewed toward YES (yes_reserve > no_reserve) and trade is YES->NO,
    // that reduces the skew (good) so asymmetric_fee = 0.
    // If trade worsens skew, add linear fee.
    let asymmetric_fee = if total_reserves == 0 {
        0u16
    } else {
        let yes_heavy = pool.yes_reserve > pool.no_reserve;
        let worsens_skew = (is_yes_to_no && !yes_heavy) || (!is_yes_to_no && yes_heavy);
        if worsens_skew {
            // Scale by trade size relative to total reserves
            let impact = (amount as u128) * 10_000 / total_reserves;
            let fee = impact * cfg.max_skew_fee_bps as u128 / 10_000;
            fee.min(cfg.max_skew_fee_bps as u128) as u16
        } else {
            0
        }
    };

    // 4. Volatility fee: based on recent price standard deviation
    let vol = price_history.volatility();
    // Scale: if vol >= 500 bps std dev, max out at max_volatility_fee_bps
    let volatility_fee = if vol >= 500 {
        cfg.max_volatility_fee_bps
    } else {
        (cfg.max_volatility_fee_bps as u64 * vol / 500) as u16
    };

    // 5. Sum and cap
    let total = (base_fee as u32)
        .saturating_add(skew_fee as u32)
        .saturating_add(asymmetric_fee as u32)
        .saturating_add(volatility_fee as u32);
    let capped = total.min(cfg.fee_cap_bps as u32) as u16;

    Ok(capped)
}

/// Compute price impact in bps for a given swap.
pub fn compute_price_impact_bps(amount_in: u64, reserve_in: u64, reserve_out: u64) -> Result<u16> {
    require!(reserve_in > 0 && reserve_out > 0, AmmError::ZeroLiquidity);

    // Spot price before = reserve_out / reserve_in (scaled by 10000)
    let spot_before = (reserve_out as u128) * 10_000 / (reserve_in as u128);

    // Effective price = reserve_out - amount_out (but we need amount_out first)
    // After swap: new_reserve_in = reserve_in + amount_in, new_reserve_out = k / new_reserve_in
    let k = (reserve_in as u128) * (reserve_out as u128);
    let new_reserve_in = (reserve_in as u128) + (amount_in as u128);
    let new_reserve_out = k / new_reserve_in;

    // Spot price after = new_reserve_out / new_reserve_in (scaled by 10000)
    let spot_after = new_reserve_out * 10_000 / new_reserve_in;

    // Price impact = (spot_before - spot_after) / spot_before * 10000
    let impact = if spot_before > spot_after {
        (spot_before - spot_after) * 10_000 / spot_before
    } else {
        0
    };

    Ok(impact as u16)
}

/// Integer square root using Newton's method.
pub fn sqrt(n: u128) -> u64 {
    if n == 0 {
        return 0;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x as u64
}

/// Update TWAP cumulative price accumulators.
pub fn update_twap(pool: &mut AmmPool, current_slot: u64) {
    if pool.last_observation_slot == 0 {
        pool.last_observation_slot = current_slot;
        return;
    }

    let slots_elapsed = current_slot.saturating_sub(pool.last_observation_slot);
    if slots_elapsed == 0 {
        return;
    }

    let yes_price = pool.yes_price_bps() as u128;
    let no_price = pool.no_price_bps() as u128;

    pool.cumulative_yes_price = pool
        .cumulative_yes_price
        .wrapping_add(yes_price * slots_elapsed as u128);
    pool.cumulative_no_price = pool
        .cumulative_no_price
        .wrapping_add(no_price * slots_elapsed as u128);

    pool.last_observation_slot = current_slot;
}
