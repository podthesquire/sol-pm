use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, Mint, Token, TokenAccount, Transfer};

use crate::error::CoreError;
use crate::state::Market;

#[derive(Accounts)]
pub struct Merge<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        constraint = !market.resolved @ CoreError::MarketResolved,
    )]
    pub market: Account<'info, Market>,

    #[account(
        mut,
        address = market.collateral_vault,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,

    /// User's collateral (USDC) token account.
    #[account(
        mut,
        token::mint = market.collateral_mint,
        token::authority = user,
    )]
    pub user_collateral: Account<'info, TokenAccount>,

    #[account(
        mut,
        address = market.yes_mint,
    )]
    pub yes_mint: Account<'info, Mint>,

    #[account(
        mut,
        address = market.no_mint,
    )]
    pub no_mint: Account<'info, Mint>,

    #[account(
        mut,
        token::mint = yes_mint,
        token::authority = user,
    )]
    pub user_yes: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = no_mint,
        token::authority = user,
    )]
    pub user_no: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

pub fn handler_merge(ctx: Context<Merge>, amount: u64) -> Result<()> {
    require!(amount > 0, CoreError::ZeroAmount);

    let market = &ctx.accounts.market;
    let market_id_bytes = market.market_id.to_le_bytes();
    let bump = &[market.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"market", market_id_bytes.as_ref(), bump]];

    // Burn YES tokens from user
    token::burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.yes_mint.to_account_info(),
                from: ctx.accounts.user_yes.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    // Burn NO tokens from user
    token::burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.no_mint.to_account_info(),
                from: ctx.accounts.user_no.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
    )?;

    // Transfer USDC from vault back to user
    token::transfer(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.collateral_vault.to_account_info(),
                to: ctx.accounts.user_collateral.to_account_info(),
                authority: ctx.accounts.market.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
    )?;

    // Update market state
    let market = &mut ctx.accounts.market;
    market.collateral_locked = pm_shared::math::checked_sub(market.collateral_locked, amount)?;
    market.yes_supply = pm_shared::math::checked_sub(market.yes_supply, amount)?;
    market.no_supply = pm_shared::math::checked_sub(market.no_supply, amount)?;

    Ok(())
}
