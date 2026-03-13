use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, MintTo, Token, TokenAccount, Transfer};

use crate::error::AmmError;
use crate::math;
use crate::state::AmmPool;

#[derive(Accounts)]
pub struct AddLiquidity<'info> {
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

pub fn handler_add_liquidity(
    ctx: Context<AddLiquidity>,
    yes_amount: u64,
    no_amount: u64,
    min_lp_tokens: u64,
) -> Result<()> {
    require!(yes_amount > 0 && no_amount > 0, AmmError::InvalidAmount);

    let pool = &ctx.accounts.pool;
    let lp_tokens: u64;

    if pool.lp_supply == 0 {
        // First deposit: LP tokens = sqrt(yes_amount * no_amount)
        let product = (yes_amount as u128)
            .checked_mul(no_amount as u128)
            .ok_or_else(|| error!(AmmError::InvalidAmount))?;
        lp_tokens = math::sqrt(product);
        require!(lp_tokens > 0, AmmError::ZeroLiquidity);
    } else {
        // Subsequent deposits: proportional
        let lp_from_yes =
            pm_shared::math::safe_mul_div(yes_amount, pool.lp_supply, pool.yes_reserve)?;
        let lp_from_no = pm_shared::math::safe_mul_div(no_amount, pool.lp_supply, pool.no_reserve)?;
        lp_tokens = lp_from_yes.min(lp_from_no);
        require!(lp_tokens > 0, AmmError::ZeroLiquidity);
    }

    require!(lp_tokens >= min_lp_tokens, AmmError::SlippageExceeded);

    // Transfer YES tokens from user to vault
    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_yes.to_account_info(),
                to: ctx.accounts.yes_vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        yes_amount,
    )?;

    // Transfer NO tokens from user to vault
    token::transfer(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.user_no.to_account_info(),
                to: ctx.accounts.no_vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        no_amount,
    )?;

    // Mint LP tokens to user (pool PDA is authority)
    let market_key = ctx.accounts.pool.market;
    let bump = &[ctx.accounts.pool.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"pool", market_key.as_ref(), bump]];

    token::mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.lp_mint.to_account_info(),
                to: ctx.accounts.user_lp.to_account_info(),
                authority: ctx.accounts.pool.to_account_info(),
            },
            signer_seeds,
        ),
        lp_tokens,
    )?;

    // Update pool state
    let pool = &mut ctx.accounts.pool;
    pool.yes_reserve = pm_shared::math::checked_add(pool.yes_reserve, yes_amount)?;
    pool.no_reserve = pm_shared::math::checked_add(pool.no_reserve, no_amount)?;
    pool.lp_supply = pm_shared::math::checked_add(pool.lp_supply, lp_tokens)?;

    Ok(())
}
