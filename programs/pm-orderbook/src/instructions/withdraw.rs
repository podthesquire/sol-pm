use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::OrderbookError;
use crate::math::compute_proceeds;
use crate::state::{OrderPool, UserDeposit};

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [
            b"order_pool",
            pool.market.as_ref(),
            &[pool.side_byte()],
            pool.price_bps.to_le_bytes().as_ref(),
        ],
        bump = pool.bump,
    )]
    pub pool: Account<'info, OrderPool>,

    #[account(
        mut,
        seeds = [b"user_deposit", pool.key().as_ref(), user.key().as_ref()],
        bump = user_deposit.bump,
        constraint = user_deposit.pool == pool.key(),
        constraint = user_deposit.user == user.key(),
    )]
    pub user_deposit: Account<'info, UserDeposit>,

    /// Pool vault holding deposited tokens.
    #[account(
        mut,
        seeds = [b"pool_vault", pool.key().as_ref()],
        bump,
        token::authority = pool,
    )]
    pub vault: Account<'info, TokenAccount>,

    /// Mint of the token being withdrawn (shares for asks, USDC for bids).
    pub withdraw_mint: Account<'info, Mint>,

    /// User's token account to receive withdrawn tokens.
    #[account(
        mut,
        token::mint = withdraw_mint,
        token::authority = user,
    )]
    pub user_token_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_withdraw(ctx: Context<Withdraw>) -> Result<()> {
    let pool = &ctx.accounts.pool;
    let user_deposit = &ctx.accounts.user_deposit;

    // Calculate user's share of fills via the accumulator
    let _user_filled_proceeds = compute_proceeds(
        user_deposit.amount,
        pool.accumulator,
        user_deposit.accumulator_snapshot,
    )?;

    // The user's filled portion (in deposit token units) is derived from proceeds.
    // For asks: proceeds are USDC, filled_share = proceeds * 10000 / price_bps (shares filled)
    // For bids: proceeds are shares, filled_share = proceeds * 10000 / price_bps (USDC filled)
    // Simpler: user's proportion of total fills
    let user_filled_amount = if pool.filled_amount == 0 || pool.total_amount == 0 {
        0u64
    } else {
        pm_shared::math::safe_mul_div(user_deposit.amount, pool.filled_amount, pool.total_amount)?
    };

    let unfilled = pm_shared::math::checked_sub(user_deposit.amount, user_filled_amount)?;
    require!(unfilled > 0, OrderbookError::NothingToWithdraw);

    // PDA signer seeds for the pool
    let market_key = pool.market;
    let side_byte = [pool.side_byte()];
    let price_bytes = pool.price_bps.to_le_bytes();
    let bump = [pool.bump];
    let pool_seeds: &[&[&[u8]]] = &[&[
        b"order_pool",
        market_key.as_ref(),
        side_byte.as_ref(),
        price_bytes.as_ref(),
        bump.as_ref(),
    ]];

    // Transfer unfilled tokens back to user
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.vault.to_account_info(),
                to: ctx.accounts.user_token_account.to_account_info(),
                authority: ctx.accounts.pool.to_account_info(),
            },
            pool_seeds,
        ),
        unfilled,
    )?;

    // Update pool state
    let pool = &mut ctx.accounts.pool;
    pool.total_amount = pm_shared::math::checked_sub(pool.total_amount, unfilled)?;

    // Update user deposit
    let user_deposit = &mut ctx.accounts.user_deposit;
    user_deposit.amount = pm_shared::math::checked_sub(user_deposit.amount, unfilled)?;

    Ok(())
}
