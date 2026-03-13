use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};
use pm_shared::math::{self, PRICE_SCALE};

use crate::error::CoreError;
use crate::state::Market;

#[derive(Accounts)]
pub struct Resolve<'info> {
    #[account(mut)]
    pub resolver: Signer<'info>,

    #[account(
        mut,
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        constraint = market.resolver == resolver.key() @ CoreError::UnauthorizedResolver,
        constraint = !market.resolved @ CoreError::MarketAlreadyResolved,
    )]
    pub market: Account<'info, Market>,

    #[account(
        mut,
        address = market.collateral_vault,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,

    /// Resolver's collateral token account to receive the fee.
    #[account(
        mut,
        token::mint = market.collateral_mint,
        token::authority = resolver,
    )]
    pub resolver_collateral: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_resolve(ctx: Context<Resolve>, outcome: bool) -> Result<()> {
    let clock = Clock::get()?;
    let market = &ctx.accounts.market;

    require!(
        market.can_resolve(clock.unix_timestamp),
        CoreError::MarketNotExpired
    );

    let market_id_bytes = market.market_id.to_le_bytes();
    let bump = &[market.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"market", market_id_bytes.as_ref(), bump]];

    // Calculate and transfer resolver fee
    let fee = math::bps_mul(market.collateral_locked, market.resolver_fee_bps)?;
    let collateral_after_fee = math::checked_sub(market.collateral_locked, fee)?;

    if fee > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.collateral_vault.to_account_info(),
                    to: ctx.accounts.resolver_collateral.to_account_info(),
                    authority: ctx.accounts.market.to_account_info(),
                },
                signer_seeds,
            ),
            fee,
        )?;
    }

    // Calculate payout per share
    let market = &mut ctx.accounts.market;
    market.collateral_locked = collateral_after_fee;
    market.resolved = true;
    market.outcome = outcome;

    if market.is_parimutuel {
        let winning_supply = if outcome {
            market.yes_supply
        } else {
            market.no_supply
        };

        market.payout_per_share = if winning_supply > 0 {
            math::safe_mul_div(collateral_after_fee, PRICE_SCALE, winning_supply)?
        } else {
            PRICE_SCALE
        };
    } else {
        market.payout_per_share = PRICE_SCALE;
    }

    Ok(())
}
