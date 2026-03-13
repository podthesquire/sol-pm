use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::OrderbookError;
use crate::math::update_accumulator;
use crate::state::OrderPool;

#[derive(Accounts)]
pub struct Fill<'info> {
    #[account(mut)]
    pub filler: Signer<'info>,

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

    /// Pool vault holding deposited tokens (shares for asks, USDC for bids).
    #[account(
        mut,
        seeds = [b"pool_vault", pool.key().as_ref()],
        bump,
        token::authority = pool,
    )]
    pub vault: Account<'info, TokenAccount>,

    /// Mint of the token the filler sends (USDC for asks, shares for bids).
    pub filler_send_mint: Account<'info, Mint>,

    /// Mint of the token the filler receives (shares for asks, USDC for bids).
    pub filler_receive_mint: Account<'info, Mint>,

    /// Filler's account for the token they send.
    #[account(
        mut,
        token::mint = filler_send_mint,
        token::authority = filler,
    )]
    pub filler_send_account: Account<'info, TokenAccount>,

    /// Filler's account for the token they receive (from the vault).
    #[account(
        mut,
        token::mint = filler_receive_mint,
        token::authority = filler,
    )]
    pub filler_receive_account: Account<'info, TokenAccount>,

    /// Proceeds vault — holds incoming proceeds from fills.
    /// Separate from the deposit vault; seeded differently.
    #[account(
        mut,
        seeds = [b"proceeds_vault", pool.key().as_ref()],
        bump,
        token::authority = pool,
    )]
    pub proceeds_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,

    pub system_program: Program<'info, System>,
}

pub fn handler_fill(ctx: Context<Fill>, fill_amount: u64) -> Result<()> {
    require!(
        fill_amount > 0,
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

    let unfilled = pool.unfilled_amount();
    require!(
        fill_amount <= unfilled,
        OrderbookError::FillExceedsAvailable
    );

    // Calculate the cost/payout
    // For ASK pools: filler sends USDC, receives shares.
    //   cost_usdc = fill_amount * price_bps / 10000
    // For BID pools: filler sends shares, receives USDC.
    //   payout_usdc = fill_amount * price_bps / 10000
    let counter_amount = pm_shared::math::safe_mul_div(
        fill_amount,
        pool.price_bps,
        pm_shared::math::BPS_DENOMINATOR,
    )?;

    let remaining_before = unfilled;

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

    if pool.is_ask {
        // ASK: filler sends USDC to proceeds_vault, receives shares from vault
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.filler_send_account.to_account_info(),
                    to: ctx.accounts.proceeds_vault.to_account_info(),
                    authority: ctx.accounts.filler.to_account_info(),
                },
            ),
            counter_amount,
        )?;

        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.vault.to_account_info(),
                    to: ctx.accounts.filler_receive_account.to_account_info(),
                    authority: ctx.accounts.pool.to_account_info(),
                },
                pool_seeds,
            ),
            fill_amount,
        )?;
    } else {
        // BID: filler sends shares to vault (not used, but pool holds them),
        // filler receives USDC from vault
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.filler_send_account.to_account_info(),
                    to: ctx.accounts.proceeds_vault.to_account_info(),
                    authority: ctx.accounts.filler.to_account_info(),
                },
            ),
            fill_amount,
        )?;

        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.vault.to_account_info(),
                    to: ctx.accounts.filler_receive_account.to_account_info(),
                    authority: ctx.accounts.pool.to_account_info(),
                },
                pool_seeds,
            ),
            counter_amount,
        )?;
    }

    // Update pool state
    let pool = &mut ctx.accounts.pool;

    // Proceeds from this fill: for asks it's USDC received, for bids it's shares received
    let proceeds_from_fill = if pool.is_ask {
        counter_amount
    } else {
        fill_amount
    };

    pool.accumulator = update_accumulator(pool.accumulator, proceeds_from_fill, remaining_before)?;

    pool.filled_amount = pm_shared::math::checked_add(pool.filled_amount, fill_amount)?;
    pool.proceeds = pm_shared::math::checked_add(pool.proceeds, proceeds_from_fill)?;

    Ok(())
}
