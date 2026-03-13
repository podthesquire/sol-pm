use anchor_lang::prelude::*;

#[account]
pub struct BootstrapVault {
    pub market: Pubkey,
    pub yes_vault: Pubkey,           // token account for YES shares
    pub no_vault: Pubkey,            // token account for NO shares
    pub yes_shares: u64,             // tracked YES inventory
    pub no_shares: u64,              // tracked NO inventory
    pub total_lp_shares: u64,        // total LP participation shares
    pub yes_rewards_per_share: u128, // accumulated rewards (scaled 1e18)
    pub no_rewards_per_share: u128,
    pub last_update: i64,
    pub twap_cumulative: u128,
    pub twap_last_slot: u64,
    pub bump: u8,
}

impl BootstrapVault {
    // 8  (discriminator)
    // + 32 (market)
    // + 32 (yes_vault)
    // + 32 (no_vault)
    // + 8  (yes_shares)
    // + 8  (no_shares)
    // + 8  (total_lp_shares)
    // + 16 (yes_rewards_per_share)
    // + 16 (no_rewards_per_share)
    // + 8  (last_update)
    // + 16 (twap_cumulative)
    // + 8  (twap_last_slot)
    // + 1  (bump)
    pub const SIZE: usize = 8 + 32 + 32 + 32 + 8 + 8 + 8 + 16 + 16 + 8 + 16 + 8 + 1;
}
