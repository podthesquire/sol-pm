use anchor_lang::prelude::*;

#[account]
pub struct UserDeposit {
    pub pool: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub accumulator_snapshot: u128,
    pub bump: u8,
}

impl UserDeposit {
    // 8 (discriminator)
    // + 32 (pool)
    // + 32 (user)
    // + 8 (amount)
    // + 16 (accumulator_snapshot)
    // + 1 (bump)
    pub const SIZE: usize = 8 + 32 + 32 + 8 + 16 + 1;
}
