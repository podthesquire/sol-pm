use anchor_lang::prelude::*;

use super::fee_config::FeeConfigData;

#[account]
pub struct AmmPool {
    pub market: Pubkey,
    pub yes_mint: Pubkey,
    pub no_mint: Pubkey,
    pub yes_vault: Pubkey,
    pub no_vault: Pubkey,
    pub lp_mint: Pubkey,
    pub yes_reserve: u64,
    pub no_reserve: u64,
    pub lp_supply: u64,
    pub fee_config: FeeConfigData,
    pub bootstrap_time: i64,
    pub last_observation_slot: u64,
    pub cumulative_yes_price: u128,
    pub cumulative_no_price: u128,
    pub bump: u8,
}

impl AmmPool {
    // 8 (discriminator)
    // + 32 (market)
    // + 32 (yes_mint)
    // + 32 (no_mint)
    // + 32 (yes_vault)
    // + 32 (no_vault)
    // + 32 (lp_mint)
    // + 8 (yes_reserve)
    // + 8 (no_reserve)
    // + 8 (lp_supply)
    // + 16 (fee_config)
    // + 8 (bootstrap_time)
    // + 8 (last_observation_slot)
    // + 16 (cumulative_yes_price)
    // + 16 (cumulative_no_price)
    // + 1 (bump)
    pub const SIZE: usize =
        8 + 32 + 32 + 32 + 32 + 32 + 32 + 8 + 8 + 8 + FeeConfigData::SIZE + 8 + 8 + 16 + 16 + 1;

    /// Constant product k = yes_reserve * no_reserve
    pub fn k(&self) -> u128 {
        (self.yes_reserve as u128) * (self.no_reserve as u128)
    }

    /// YES price in bps: no_reserve * 10000 / (yes_reserve + no_reserve)
    pub fn yes_price_bps(&self) -> u64 {
        let total = self.yes_reserve as u128 + self.no_reserve as u128;
        if total == 0 {
            return 5000; // 50/50 default
        }
        ((self.no_reserve as u128) * 10_000 / total) as u64
    }

    /// NO price in bps: complement of YES price
    pub fn no_price_bps(&self) -> u64 {
        10_000 - self.yes_price_bps()
    }
}
