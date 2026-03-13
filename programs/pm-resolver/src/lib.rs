use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod oracle;
pub mod state;

use instructions::*;

declare_id!("4FruEU3tx21AAvYNFjnChidJ2TqmJeumsWjxTEsJYFDt");

#[program]
pub mod pm_resolver {
    use super::*;

    pub fn register_condition(
        ctx: Context<RegisterCondition>,
        condition_type: u8,
        oracle_feed_a: Pubkey,
        oracle_feed_b: Pubkey,
        threshold: i64,
        operator: u8,
    ) -> Result<()> {
        instructions::register_condition::handler_register_condition(
            ctx,
            condition_type,
            oracle_feed_a,
            oracle_feed_b,
            threshold,
            operator,
        )
    }

    pub fn resolve_market(ctx: Context<ResolveMarket>, outcome: Option<bool>) -> Result<()> {
        instructions::resolve_market::handler_resolve_market(ctx, outcome)
    }

    pub fn create_price_market(
        ctx: Context<CreatePriceMarket>,
        market_id: u64,
        close_time: i64,
        oracle_feed: Pubkey,
        threshold: i64,
        operator: u8,
        resolver_fee_bps: u16,
    ) -> Result<()> {
        instructions::create_price_market::handler_create_price_market(
            ctx,
            market_id,
            close_time,
            oracle_feed,
            threshold,
            operator,
            resolver_fee_bps,
        )
    }

    pub fn create_sol_market(
        ctx: Context<CreateSolMarket>,
        market_id: u64,
        target_price: i64,
        close_time: i64,
        operator: u8,
    ) -> Result<()> {
        instructions::create_sol_market::handler_create_sol_market(
            ctx,
            market_id,
            target_price,
            close_time,
            operator,
        )
    }
}
