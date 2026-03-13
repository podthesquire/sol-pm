use anchor_lang::prelude::*;

#[account]
pub struct Market {
    pub market_id: u64,
    pub authority: Pubkey,
    pub resolver: Pubkey,
    pub collateral_mint: Pubkey,
    pub collateral_vault: Pubkey,
    pub yes_mint: Pubkey,
    pub no_mint: Pubkey,
    pub close_time: i64,
    pub resolved: bool,
    pub outcome: bool,
    pub can_close_early: bool,
    pub is_parimutuel: bool,
    pub collateral_locked: u64,
    pub yes_supply: u64,
    pub no_supply: u64,
    pub resolver_fee_bps: u16,
    pub payout_per_share: u64,
    pub bump: u8,
}

impl Market {
    // 8 (discriminator)
    // + 8 (market_id)
    // + 32 (authority)
    // + 32 (resolver)
    // + 32 (collateral_mint)
    // + 32 (collateral_vault)
    // + 32 (yes_mint)
    // + 32 (no_mint)
    // + 8 (close_time)
    // + 1 (resolved)
    // + 1 (outcome)
    // + 1 (can_close_early)
    // + 1 (is_parimutuel)
    // + 8 (collateral_locked)
    // + 8 (yes_supply)
    // + 8 (no_supply)
    // + 2 (resolver_fee_bps)
    // + 8 (payout_per_share)
    // + 1 (bump)
    pub const SIZE: usize =
        8 + 8 + 32 + 32 + 32 + 32 + 32 + 32 + 8 + 1 + 1 + 1 + 1 + 8 + 8 + 8 + 2 + 8 + 1;

    pub fn is_expired(&self, current_time: i64) -> bool {
        current_time >= self.close_time
    }

    pub fn can_resolve(&self, current_time: i64) -> bool {
        self.is_expired(current_time) || self.can_close_early
    }
}
