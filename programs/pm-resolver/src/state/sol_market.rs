use anchor_lang::prelude::*;

#[account]
pub struct SolMarketFactory {
    pub authority: Pubkey,
    pub pyth_sol_feed: Pubkey,
    pub market_count: u64,
    pub bump: u8,
}

impl SolMarketFactory {
    // 8 (discriminator)
    // + 32 (authority)
    // + 32 (pyth_sol_feed)
    // + 8 (market_count)
    // + 1 (bump)
    pub const SIZE: usize = 8 + 32 + 32 + 8 + 1;
}
