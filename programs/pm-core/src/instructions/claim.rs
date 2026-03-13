use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, Mint, Token, TokenAccount, Transfer};
use pm_shared::math::{self, PRICE_SCALE};

use crate::error::CoreError;
use crate::state::Market;

#[derive(Accounts)]
pub struct Claim<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        constraint = market.resolved @ CoreError::MarketNotResolved,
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

    /// The winning outcome mint (YES if outcome=true, NO if outcome=false).
    #[account(
        mut,
        constraint = winning_mint.key() == if market.outcome { market.yes_mint } else { market.no_mint },
    )]
    pub winning_mint: Account<'info, Mint>,

    /// User's winning token account.
    #[account(
        mut,
        token::mint = winning_mint,
        token::authority = user,
    )]
    pub user_winning: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_claim(ctx: Context<Claim>) -> Result<()> {
    let winning_balance = ctx.accounts.user_winning.amount;
    require!(winning_balance > 0, CoreError::NoWinningTokens);

    let market = &ctx.accounts.market;
    let payout = math::safe_mul_div(winning_balance, market.payout_per_share, PRICE_SCALE)?;

    let market_id_bytes = market.market_id.to_le_bytes();
    let bump = &[market.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"market", market_id_bytes.as_ref(), bump]];

    // Burn winning tokens from user
    token::burn(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                mint: ctx.accounts.winning_mint.to_account_info(),
                from: ctx.accounts.user_winning.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        winning_balance,
    )?;

    // Transfer payout USDC from vault to user
    if payout > 0 {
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
            payout,
        )?;
    }

    // Update market state
    let market = &mut ctx.accounts.market;
    market.collateral_locked = math::checked_sub(market.collateral_locked, payout)?;

    if market.outcome {
        market.yes_supply = math::checked_sub(market.yes_supply, winning_balance)?;
    } else {
        market.no_supply = math::checked_sub(market.no_supply, winning_balance)?;
    }

    Ok(())
}
