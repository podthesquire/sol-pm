use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::AmmError;
use crate::math;
use crate::state::{AmmPool, Observation, ObservationBuffer, PriceHistoryBuffer};

#[derive(Accounts)]
pub struct Swap<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"pool", pool.market.as_ref()],
        bump = pool.bump,
    )]
    pub pool: Account<'info, AmmPool>,

    #[account(address = pool.yes_mint)]
    pub yes_mint: Account<'info, Mint>,

    #[account(address = pool.no_mint)]
    pub no_mint: Account<'info, Mint>,

    #[account(
        mut,
        address = pool.yes_vault,
    )]
    pub yes_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        address = pool.no_vault,
    )]
    pub no_vault: Account<'info, TokenAccount>,

    /// User's YES token account.
    #[account(
        mut,
        token::mint = yes_mint,
        token::authority = user,
    )]
    pub user_yes: Account<'info, TokenAccount>,

    /// User's NO token account.
    #[account(
        mut,
        token::mint = no_mint,
        token::authority = user,
    )]
    pub user_no: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"observations", pool.key().as_ref()],
        bump,
    )]
    pub observation_buffer: Account<'info, ObservationBuffer>,

    #[account(
        mut,
        seeds = [b"price_history", pool.key().as_ref()],
        bump,
    )]
    pub price_history_buffer: Account<'info, PriceHistoryBuffer>,

    pub token_program: Program<'info, Token>,
}

/// Swap with exact input amount.
pub fn handler_exact_in(
    ctx: Context<Swap>,
    amount_in: u64,
    minimum_amount_out: u64,
    is_yes_to_no: bool,
) -> Result<()> {
    require!(amount_in > 0, AmmError::InvalidAmount);

    let pool = &ctx.accounts.pool;
    require!(
        pool.yes_reserve > 0 && pool.no_reserve > 0,
        AmmError::ZeroLiquidity
    );

    let (reserve_in, reserve_out) = if is_yes_to_no {
        (pool.yes_reserve, pool.no_reserve)
    } else {
        (pool.no_reserve, pool.yes_reserve)
    };

    let clock = Clock::get()?;

    let fee_bps = math::compute_dynamic_fee(
        pool,
        is_yes_to_no,
        amount_in,
        clock.unix_timestamp,
        &ctx.accounts.price_history_buffer,
    )?;

    let impact = math::compute_price_impact_bps(amount_in, reserve_in, reserve_out)?;
    require!(
        impact <= pool.fee_config.max_price_impact_bps,
        AmmError::PriceImpactExceeded
    );

    let (amount_out, _fee_amount) =
        math::compute_swap_output(amount_in, reserve_in, reserve_out, fee_bps)?;
    require!(amount_out >= minimum_amount_out, AmmError::SlippageExceeded);

    // Execute transfers and update state
    do_swap_transfers(&ctx, is_yes_to_no, amount_in, amount_out)?;
    update_pool_state(ctx, is_yes_to_no, amount_in, amount_out, &clock)?;

    Ok(())
}

/// Swap for exact output amount.
pub fn handler_exact_out(
    ctx: Context<Swap>,
    amount_out: u64,
    maximum_amount_in: u64,
    is_yes_to_no: bool,
) -> Result<()> {
    require!(amount_out > 0, AmmError::InvalidAmount);

    let pool = &ctx.accounts.pool;
    require!(
        pool.yes_reserve > 0 && pool.no_reserve > 0,
        AmmError::ZeroLiquidity
    );

    let (reserve_in, reserve_out) = if is_yes_to_no {
        (pool.yes_reserve, pool.no_reserve)
    } else {
        (pool.no_reserve, pool.yes_reserve)
    };

    require!(amount_out < reserve_out, AmmError::InsufficientLiquidity);

    let clock = Clock::get()?;

    let fee_bps = math::compute_dynamic_fee(
        pool,
        is_yes_to_no,
        amount_out,
        clock.unix_timestamp,
        &ctx.accounts.price_history_buffer,
    )?;

    let (amount_in, _fee_amount) =
        math::compute_swap_input(amount_out, reserve_in, reserve_out, fee_bps)?;
    require!(amount_in <= maximum_amount_in, AmmError::SlippageExceeded);

    let impact = math::compute_price_impact_bps(amount_in, reserve_in, reserve_out)?;
    require!(
        impact <= pool.fee_config.max_price_impact_bps,
        AmmError::PriceImpactExceeded
    );

    do_swap_transfers(&ctx, is_yes_to_no, amount_in, amount_out)?;
    update_pool_state(ctx, is_yes_to_no, amount_in, amount_out, &clock)?;

    Ok(())
}

/// Transfer tokens between user and pool vaults.
fn do_swap_transfers(
    ctx: &Context<Swap>,
    is_yes_to_no: bool,
    amount_in: u64,
    amount_out: u64,
) -> Result<()> {
    let (user_in_account, vault_in, user_out_account, vault_out) = if is_yes_to_no {
        (
            ctx.accounts.user_yes.to_account_info(),
            ctx.accounts.yes_vault.to_account_info(),
            ctx.accounts.user_no.to_account_info(),
            ctx.accounts.no_vault.to_account_info(),
        )
    } else {
        (
            ctx.accounts.user_no.to_account_info(),
            ctx.accounts.no_vault.to_account_info(),
            ctx.accounts.user_yes.to_account_info(),
            ctx.accounts.yes_vault.to_account_info(),
        )
    };

    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: user_in_account,
                to: vault_in,
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount_in,
    )?;

    let market_key = ctx.accounts.pool.market;
    let bump = &[ctx.accounts.pool.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"pool", market_key.as_ref(), bump]];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: vault_out,
                to: user_out_account,
                authority: ctx.accounts.pool.to_account_info(),
            },
            signer_seeds,
        ),
        amount_out,
    )?;

    Ok(())
}

/// Update pool reserves, TWAP, and history after swap.
fn update_pool_state(
    ctx: Context<Swap>,
    is_yes_to_no: bool,
    amount_in: u64,
    amount_out: u64,
    clock: &Clock,
) -> Result<()> {
    let pool = &mut ctx.accounts.pool;
    if is_yes_to_no {
        pool.yes_reserve = pm_shared::math::checked_add(pool.yes_reserve, amount_in)?;
        pool.no_reserve = pm_shared::math::checked_sub(pool.no_reserve, amount_out)?;
    } else {
        pool.no_reserve = pm_shared::math::checked_add(pool.no_reserve, amount_in)?;
        pool.yes_reserve = pm_shared::math::checked_sub(pool.yes_reserve, amount_out)?;
    }

    math::update_twap(pool, clock.slot);

    let obs = Observation {
        slot: clock.slot,
        timestamp: clock.unix_timestamp,
        cumulative_yes_price: pool.cumulative_yes_price,
    };
    let yes_price = pool.yes_price_bps();

    ctx.accounts.observation_buffer.push(obs);
    ctx.accounts.price_history_buffer.push(yes_price);

    Ok(())
}
