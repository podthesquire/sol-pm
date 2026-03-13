use anchor_lang::prelude::*;

#[account]
pub struct OrderPool {
    pub market: Pubkey,
    pub is_ask: bool,
    pub share_mint: Pubkey,
    pub price_bps: u64,
    pub total_amount: u64,
    pub filled_amount: u64,
    pub proceeds: u64,
    pub accumulator: u128,
    pub deadline: i64,
    pub bump: u8,
}

impl OrderPool {
    // 8 (discriminator)
    // + 32 (market)
    // + 1 (is_ask)
    // + 32 (share_mint)
    // + 8 (price_bps)
    // + 8 (total_amount)
    // + 8 (filled_amount)
    // + 8 (proceeds)
    // + 16 (accumulator)
    // + 8 (deadline)
    // + 1 (bump)
    pub const SIZE: usize = 8 + 32 + 1 + 32 + 8 + 8 + 8 + 8 + 16 + 8 + 1;

    pub fn unfilled_amount(&self) -> u64 {
        self.total_amount.saturating_sub(self.filled_amount)
    }

    pub fn is_expired(&self, current_time: i64) -> bool {
        self.deadline != 0 && current_time >= self.deadline
    }

    pub fn side_byte(&self) -> u8 {
        if self.is_ask {
            1
        } else {
            0
        }
    }
}
