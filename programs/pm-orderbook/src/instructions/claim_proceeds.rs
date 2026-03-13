use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::OrderbookError;
use crate::math::compute_proceeds;
use crate::state::{OrderPool, UserDeposit};

#[derive(Accounts)]
pub struct ClaimProceeds<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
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

    /// Proceeds vault holding fill proceeds (USDC for asks, shares for bids).
    #[account(
        mut,
        seeds = [b"proceeds_vault", pool.key().as_ref()],
        bump,
        token::authority = pool,
    )]
    pub proceeds_vault: Account<'info, TokenAccount>,

    /// Mint of the proceeds token.
    pub proceeds_mint: Account<'info, Mint>,

    /// User's token account to receive proceeds.
    #[account(
        mut,
        token::mint = proceeds_mint,
        token::authority = user,
    )]
    pub user_proceeds_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_claim_proceeds(ctx: Context<ClaimProceeds>) -> Result<()> {
    let pool = &ctx.accounts.pool;
    let user_deposit = &ctx.accounts.user_deposit;

    let proceeds_owed = compute_proceeds(
        user_deposit.amount,
        pool.accumulator,
        user_deposit.accumulator_snapshot,
    )?;

    require!(proceeds_owed > 0, OrderbookError::NoProceeds);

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

    // Transfer proceeds to user
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.proceeds_vault.to_account_info(),
                to: ctx.accounts.user_proceeds_account.to_account_info(),
                authority: ctx.accounts.pool.to_account_info(),
            },
            pool_seeds,
        ),
        proceeds_owed,
    )?;

    // Update accumulator snapshot so user can't double-claim
    let user_deposit = &mut ctx.accounts.user_deposit;
    user_deposit.accumulator_snapshot = pool.accumulator;

    Ok(())
}
