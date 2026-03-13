use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod math;
pub mod state;

use instructions::*;

declare_id!("5AtUShLVGuJCEnSaVYWoFV61RAgv39LQCdZ5DemEsoDv");

#[program]
pub mod pm_orderbook {
    use super::*;

    pub fn create_ask_pool(
        ctx: Context<CreatePool>,
        is_ask: bool,
        price_bps: u64,
        deadline: i64,
    ) -> Result<()> {
        require!(is_ask, crate::error::OrderbookError::InvalidPrice);
        instructions::create_pool::handler_create_pool(ctx, is_ask, price_bps, deadline)
    }

    pub fn create_bid_pool(
        ctx: Context<CreatePool>,
        is_ask: bool,
        price_bps: u64,
        deadline: i64,
    ) -> Result<()> {
        require!(!is_ask, crate::error::OrderbookError::InvalidPrice);
        instructions::create_pool::handler_create_pool(ctx, is_ask, price_bps, deadline)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit::handler_deposit(ctx, amount)
    }

    pub fn fill(ctx: Context<Fill>, fill_amount: u64) -> Result<()> {
        instructions::fill::handler_fill(ctx, fill_amount)
    }

    pub fn withdraw(ctx: Context<Withdraw>) -> Result<()> {
        instructions::withdraw::handler_withdraw(ctx)
    }

    pub fn claim_proceeds(ctx: Context<ClaimProceeds>) -> Result<()> {
        instructions::claim_proceeds::handler_claim_proceeds(ctx)
    }
}
