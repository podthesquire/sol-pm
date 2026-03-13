use anchor_lang::prelude::*;

#[account]
pub struct UserVaultPosition {
    pub market: Pubkey,
    pub user: Pubkey,
    pub lp_shares: u64,        // user's share of the vault
    pub yes_reward_debt: u128, // MasterChef-style reward debt (scaled 1e18)
    pub no_reward_debt: u128,
    pub bump: u8,
}

impl UserVaultPosition {
    // 8  (discriminator)
    // + 32 (market)
    // + 32 (user)
    // + 8  (lp_shares)
    // + 16 (yes_reward_debt)
    // + 16 (no_reward_debt)
    // + 1  (bump)
    pub const SIZE: usize = 8 + 32 + 32 + 8 + 16 + 16 + 1;
}
