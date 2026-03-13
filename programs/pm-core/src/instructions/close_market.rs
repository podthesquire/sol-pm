use anchor_lang::prelude::*;
use anchor_spl::token::{self, CloseAccount, Mint, Token, TokenAccount};

use crate::error::CoreError;
use crate::state::Market;

/// 30 days in seconds.
const CLOSE_GRACE_PERIOD: i64 = 30 * 24 * 60 * 60;

#[derive(Accounts)]
pub struct CloseMarket<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        has_one = authority,
        constraint = market.resolved @ CoreError::MarketNotResolved,
        close = authority,
    )]
    pub market: Account<'info, Market>,

    #[account(
        mut,
        address = market.collateral_vault,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,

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

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_close_market(ctx: Context<CloseMarket>) -> Result<()> {
    let clock = Clock::get()?;
    let market = &ctx.accounts.market;

    // Allow close if all claims are paid out, or grace period has passed
    let grace_expired = clock.unix_timestamp >= market.close_time + CLOSE_GRACE_PERIOD;
    require!(
        market.collateral_locked == 0 || grace_expired,
        CoreError::OutstandingClaims
    );

    let market_id_bytes = market.market_id.to_le_bytes();
    let bump = &[market.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"market", market_id_bytes.as_ref(), bump]];

    // Close the collateral vault if empty or grace period passed
    if ctx.accounts.collateral_vault.amount == 0 {
        token::close_account(CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            CloseAccount {
                account: ctx.accounts.collateral_vault.to_account_info(),
                destination: ctx.accounts.authority.to_account_info(),
                authority: ctx.accounts.market.to_account_info(),
            },
            signer_seeds,
        ))?;
    }

    // Close YES mint if supply is 0
    if ctx.accounts.yes_mint.supply == 0 {
        token::close_account(CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            CloseAccount {
                account: ctx.accounts.yes_mint.to_account_info(),
                destination: ctx.accounts.authority.to_account_info(),
                authority: ctx.accounts.market.to_account_info(),
            },
            signer_seeds,
        ))?;
    }

    // Close NO mint if supply is 0
    if ctx.accounts.no_mint.supply == 0 {
        token::close_account(CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            CloseAccount {
                account: ctx.accounts.no_mint.to_account_info(),
                destination: ctx.accounts.authority.to_account_info(),
                authority: ctx.accounts.market.to_account_info(),
            },
            signer_seeds,
        ))?;
    }

    // Market account itself is closed via the `close = authority` constraint.

    Ok(())
}
