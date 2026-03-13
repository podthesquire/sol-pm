use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod math;
pub mod state;

use instructions::*;

declare_id!("6zmapSbzauK9tMi9X47DQLYPLUhyHREXHaqeerMGCp37");

#[program]
pub mod pm_amm {
    use super::*;

    pub fn create_pool(ctx: Context<CreatePool>, fee_config: state::FeeConfigData) -> Result<()> {
        instructions::create_pool::handler_create_pool(ctx, fee_config)
    }

    pub fn add_liquidity(
        ctx: Context<AddLiquidity>,
        yes_amount: u64,
        no_amount: u64,
        min_lp_tokens: u64,
    ) -> Result<()> {
        instructions::add_liquidity::handler_add_liquidity(
            ctx,
            yes_amount,
            no_amount,
            min_lp_tokens,
        )
    }

    pub fn remove_liquidity(
        ctx: Context<RemoveLiquidity>,
        lp_amount: u64,
        min_yes: u64,
        min_no: u64,
    ) -> Result<()> {
        instructions::remove_liquidity::handler_remove_liquidity(ctx, lp_amount, min_yes, min_no)
    }

    pub fn swap_exact_in(
        ctx: Context<Swap>,
        amount_in: u64,
        minimum_amount_out: u64,
        is_yes_to_no: bool,
    ) -> Result<()> {
        instructions::swap::handler_exact_in(ctx, amount_in, minimum_amount_out, is_yes_to_no)
    }

    pub fn swap_exact_out(
        ctx: Context<Swap>,
        amount_out: u64,
        maximum_amount_in: u64,
        is_yes_to_no: bool,
    ) -> Result<()> {
        instructions::swap::handler_exact_out(ctx, amount_out, maximum_amount_in, is_yes_to_no)
    }
}
