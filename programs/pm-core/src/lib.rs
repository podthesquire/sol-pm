use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc");

#[program]
pub mod pm_core {
    use super::*;

    pub fn create_market(
        ctx: Context<CreateMarket>,
        market_id: u64,
        close_time: i64,
        resolver: Pubkey,
        can_close_early: bool,
        is_parimutuel: bool,
        resolver_fee_bps: u16,
    ) -> Result<()> {
        instructions::create_market::handler_create_market(
            ctx,
            market_id,
            close_time,
            resolver,
            can_close_early,
            is_parimutuel,
            resolver_fee_bps,
        )
    }

    pub fn split(ctx: Context<Split>, amount: u64) -> Result<()> {
        instructions::split::handler_split(ctx, amount)
    }

    pub fn merge(ctx: Context<Merge>, amount: u64) -> Result<()> {
        instructions::merge::handler_merge(ctx, amount)
    }

    pub fn resolve(ctx: Context<Resolve>, outcome: bool) -> Result<()> {
        instructions::resolve::handler_resolve(ctx, outcome)
    }

    pub fn claim(ctx: Context<Claim>) -> Result<()> {
        instructions::claim::handler_claim(ctx)
    }

    pub fn close_market(ctx: Context<CloseMarket>) -> Result<()> {
        instructions::close_market::handler_close_market(ctx)
    }
}
