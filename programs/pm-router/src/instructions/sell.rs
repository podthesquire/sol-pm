use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::RouterError;
use crate::math;
use crate::state::BootstrapVault;
use pm_core::state::Market;

#[derive(Accounts)]
pub struct Sell<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        seeds::program = pm_core::ID,
        constraint = !market.resolved @ RouterError::MarketResolved,
    )]
    pub market: Account<'info, Market>,

    #[account(
        mut,
        seeds = [b"bootstrap", market.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, BootstrapVault>,

    #[account(address = market.yes_mint)]
    pub yes_mint: Account<'info, Mint>,

    #[account(address = market.no_mint)]
    pub no_mint: Account<'info, Mint>,

    #[account(address = market.collateral_mint)]
    pub collateral_mint: Account<'info, Mint>,

    /// Vault's YES token account.
    #[account(
        mut,
        address = vault.yes_vault,
    )]
    pub vault_yes: Account<'info, TokenAccount>,

    /// Vault's NO token account.
    #[account(
        mut,
        address = vault.no_vault,
    )]
    pub vault_no: Account<'info, TokenAccount>,

    /// User's USDC account (destination).
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = user,
    )]
    pub user_usdc: Account<'info, TokenAccount>,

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

    /// Market collateral vault (for merge fallback).
    /// CHECK: Passed through to pm_core CPI.
    #[account(mut)]
    pub market_vault: AccountInfo<'info>,

    /// pm_core program.
    /// CHECK: Verified by address.
    #[account(address = pm_core::ID)]
    pub pm_core_program: AccountInfo<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_sell(
    ctx: Context<Sell>,
    shares_in: u64,
    min_usdc_out: u64,
    is_yes: bool,
) -> Result<()> {
    require!(shares_in > 0, RouterError::InvalidVaultState);

    let vault = &ctx.accounts.vault;
    let clock = Clock::get()?;

    let mut _remaining_shares = shares_in;
    let mut usdc_received: u64 = 0;

    // Step 1: Try OTC vault — sell shares to vault for USDC equivalent
    // The vault needs the complementary side to merge
    let complementary = if is_yes {
        vault.no_shares
    } else {
        vault.yes_shares
    };
    if complementary > 0 {
        let imbalance_ratio = {
            let total = vault.yes_shares as u128 + vault.no_shares as u128;
            if total == 0 {
                0u64
            } else {
                let diff = if vault.yes_shares >= vault.no_shares {
                    vault.yes_shares as u128 - vault.no_shares as u128
                } else {
                    vault.no_shares as u128 - vault.yes_shares as u128
                };
                (diff * 10_000 / total) as u64
            }
        };
        let time_since = clock.unix_timestamp.saturating_sub(vault.last_update) as u64;
        let spread_bps = math::compute_otc_spread(100, imbalance_ratio, time_since);

        let max_fill = math::compute_vault_depletion(_remaining_shares, complementary)?;
        if max_fill > 0 {
            // Sell shares to vault at discounted price
            let usdc_per_share = pm_shared::math::safe_mul_div(
                10_000u64.saturating_sub(spread_bps),
                1,
                20, // ~0.50 per share baseline, so 10000/20 = 500 = 0.50 USDC
            )?;
            let payout = pm_shared::math::safe_mul_div(max_fill, usdc_per_share, 1_000)?;

            if payout > 0 {
                // Transfer shares from user to vault
                let (user_share_account, vault_dest) = if is_yes {
                    (
                        ctx.accounts.user_yes.to_account_info(),
                        ctx.accounts.vault_yes.to_account_info(),
                    )
                } else {
                    (
                        ctx.accounts.user_no.to_account_info(),
                        ctx.accounts.vault_no.to_account_info(),
                    )
                };

                token::transfer(
                    CpiContext::new(
                        ctx.accounts.token_program.to_account_info(),
                        Transfer {
                            from: user_share_account,
                            to: vault_dest,
                            authority: ctx.accounts.user.to_account_info(),
                        },
                    ),
                    max_fill,
                )?;

                let vault = &mut ctx.accounts.vault;
                if is_yes {
                    vault.yes_shares = pm_shared::math::checked_add(vault.yes_shares, max_fill)?;
                } else {
                    vault.no_shares = pm_shared::math::checked_add(vault.no_shares, max_fill)?;
                }
                vault.last_update = clock.unix_timestamp;

                _remaining_shares = pm_shared::math::checked_sub(_remaining_shares, max_fill)?;
                usdc_received = pm_shared::math::checked_add(usdc_received, payout)?;
            }
        }
    }

    // Steps 2-3: Orderbook and AMM fills via remaining accounts (not implemented in this pass)

    // Step 4: Merge fallback — if vault has enough of the complementary side,
    // pair them and merge via pm_core to get USDC
    // For simplicity: user deposits their shares, vault pairs with complementary,
    // merges, and sends USDC to user.
    // This requires the vault to have complementary shares available.

    // Note: Full merge fallback requires CPI to pm_core::merge, which needs
    // the vault to hold both sides. In practice, the sell routing would
    // be orchestrated client-side with the right account setup.

    require!(usdc_received >= min_usdc_out, RouterError::SlippageExceeded);

    Ok(())
}
