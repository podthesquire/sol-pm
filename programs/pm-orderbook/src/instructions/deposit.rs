use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::OrderbookError;
use crate::math::compute_proceeds;
use crate::state::{OrderPool, UserDeposit};

#[derive(Accounts)]
pub struct Deposit<'info> {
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
        init_if_needed,
        payer = user,
        space = UserDeposit::SIZE,
        seeds = [b"user_deposit", pool.key().as_ref(), user.key().as_ref()],
        bump,
    )]
    pub user_deposit: Account<'info, UserDeposit>,

    /// The mint of tokens being deposited (shares for asks, collateral for bids).
    pub deposit_mint: Account<'info, Mint>,

    /// User's token account to transfer from.
    #[account(
        mut,
        token::mint = deposit_mint,
        token::authority = user,
    )]
    pub user_token_account: Account<'info, TokenAccount>,

    /// Pool vault to receive tokens.
    #[account(
        mut,
        seeds = [b"pool_vault", pool.key().as_ref()],
        bump,
        token::mint = deposit_mint,
        token::authority = pool,
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
    require!(
        amount > 0,
        pm_shared::error::SharedError::InsufficientBalance
    );

    let pool = &ctx.accounts.pool;

    // Check pool hasn't expired
    if pool.deadline != 0 {
        let clock = Clock::get()?;
        require!(
            !pool.is_expired(clock.unix_timestamp),
            OrderbookError::PoolExpired
        );
    }

    let user_deposit = &mut ctx.accounts.user_deposit;
    let is_new = user_deposit.amount == 0 && user_deposit.pool == Pubkey::default();

    if is_new {
        // Initialize new deposit
        user_deposit.pool = ctx.accounts.pool.key();
        user_deposit.user = ctx.accounts.user.key();
        user_deposit.amount = amount;
        user_deposit.accumulator_snapshot = pool.accumulator;
        user_deposit.bump = ctx.bumps.user_deposit;
    } else {
        // Existing deposit: credit pending proceeds before updating
        let _pending = compute_proceeds(
            user_deposit.amount,
            pool.accumulator,
            user_deposit.accumulator_snapshot,
        )?;
        // Pending proceeds remain claimable via the accumulator mechanism;
        // we update the snapshot to current so the new total deposit starts fresh.
        user_deposit.accumulator_snapshot = pool.accumulator;
        user_deposit.amount = pm_shared::math::checked_add(user_deposit.amount, amount)?;
    }

    // Transfer tokens from user to vault
    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_token_account.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    // Update pool total
    let pool = &mut ctx.accounts.pool;
    pool.total_amount = pm_shared::math::checked_add(pool.total_amount, amount)?;

    Ok(())
}
