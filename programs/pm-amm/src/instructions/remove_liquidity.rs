use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, Mint, Token, TokenAccount, Transfer};

use crate::error::AmmError;
use crate::state::AmmPool;

#[derive(Accounts)]
pub struct RemoveLiquidity<'info> {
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

    #[account(mut, address = pool.lp_mint)]
    pub lp_mint: Account<'info, Mint>,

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

    /// User's LP token account.
    #[account(
        mut,
        token::mint = lp_mint,
        token::authority = user,
    )]
    pub user_lp: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

pub fn handler_remove_liquidity(
    ctx: Context<RemoveLiquidity>,
    lp_amount: u64,
    min_yes: u64,
    min_no: u64,
) -> Result<()> {
    require!(lp_amount > 0, AmmError::InvalidAmount);
    require!(ctx.accounts.pool.lp_supply > 0, AmmError::ZeroLiquidity);

    let pool = &ctx.accounts.pool;

    // Calculate proportional share
    let yes_out = pm_shared::math::safe_mul_div(lp_amount, pool.yes_reserve, pool.lp_supply)?;
    let no_out = pm_shared::math::safe_mul_div(lp_amount, pool.no_reserve, pool.lp_supply)?;

    require!(yes_out >= min_yes, AmmError::SlippageExceeded);
    require!(no_out >= min_no, AmmError::SlippageExceeded);

    // Burn LP tokens from user
    token::burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.lp_mint.to_account_info(),
                from: ctx.accounts.user_lp.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        lp_amount,
    )?;

    // Transfer YES tokens from vault to user (PDA signed)
    let market_key = ctx.accounts.pool.market;
    let bump = &[ctx.accounts.pool.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"pool", market_key.as_ref(), bump]];

    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.yes_vault.to_account_info(),
                to: ctx.accounts.user_yes.to_account_info(),
                authority: ctx.accounts.pool.to_account_info(),
            },
            signer_seeds,
        ),
        yes_out,
    )?;

    // Transfer NO tokens from vault to user (PDA signed)
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.no_vault.to_account_info(),
                to: ctx.accounts.user_no.to_account_info(),
                authority: ctx.accounts.pool.to_account_info(),
            },
            signer_seeds,
        ),
        no_out,
    )?;

    // Update pool state
    let pool = &mut ctx.accounts.pool;
    pool.yes_reserve = pm_shared::math::checked_sub(pool.yes_reserve, yes_out)?;
    pool.no_reserve = pm_shared::math::checked_sub(pool.no_reserve, no_out)?;
    pool.lp_supply = pm_shared::math::checked_sub(pool.lp_supply, lp_amount)?;

    Ok(())
}
