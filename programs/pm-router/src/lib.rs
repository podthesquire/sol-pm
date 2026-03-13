use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod math;
pub mod state;

use instructions::*;

declare_id!("9jsyndsMRXX5pkLRNhZ7eomDKPMh8fnjADdRmjyWr8fL");

#[program]
pub mod pm_router {
    use super::*;

    pub fn deposit_vault(
        ctx: Context<DepositVault>,
        yes_amount: u64,
        no_amount: u64,
    ) -> Result<()> {
        instructions::deposit_vault::handler_deposit_vault(ctx, yes_amount, no_amount)
    }

    pub fn withdraw_vault(ctx: Context<WithdrawVault>, lp_shares: u64) -> Result<()> {
        instructions::withdraw_vault::handler_withdraw_vault(ctx, lp_shares)
    }

    pub fn buy(ctx: Context<Buy>, amount_in: u64, min_shares_out: u64, is_yes: bool) -> Result<()> {
        instructions::buy::handler_buy(ctx, amount_in, min_shares_out, is_yes)
    }

    pub fn sell(ctx: Context<Sell>, shares_in: u64, min_usdc_out: u64, is_yes: bool) -> Result<()> {
        instructions::sell::handler_sell(ctx, shares_in, min_usdc_out, is_yes)
    }

    pub fn rebalance(ctx: Context<Rebalance>) -> Result<()> {
        instructions::rebalance::handler_rebalance(ctx)
    }

    pub fn claim_rewards(ctx: Context<ClaimRewards>) -> Result<()> {
        instructions::claim_rewards::handler_claim_rewards(ctx)
    }
}
