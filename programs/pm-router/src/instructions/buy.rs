use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::RouterError;
use crate::math;
use crate::state::BootstrapVault;
use pm_core::state::Market;

#[derive(Accounts)]
pub struct Buy<'info> {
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

    /// User's USDC account (source).
    #[account(
        mut,
        token::mint = collateral_mint,
        token::authority = user,
    )]
    pub user_usdc: Account<'info, TokenAccount>,

    /// User's YES token account (destination for YES buys).
    #[account(
        mut,
        token::mint = yes_mint,
        token::authority = user,
    )]
    pub user_yes: Account<'info, TokenAccount>,

    /// User's NO token account (destination for NO buys).
    #[account(
        mut,
        token::mint = no_mint,
        token::authority = user,
    )]
    pub user_no: Account<'info, TokenAccount>,

    /// Market collateral vault (for split fallback).
    /// CHECK: Passed through to pm_core CPI.
    #[account(mut)]
    pub market_vault: AccountInfo<'info>,

    /// pm_core program for split CPI.
    /// CHECK: Verified by address.
    #[account(address = pm_core::ID)]
    pub pm_core_program: AccountInfo<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_buy(
    ctx: Context<Buy>,
    amount_in: u64,
    min_shares_out: u64,
    is_yes: bool,
) -> Result<()> {
    require!(amount_in > 0, RouterError::InvalidVaultState);

    let vault = &ctx.accounts.vault;
    let clock = Clock::get()?;

    let mut remaining = amount_in;
    let mut shares_received: u64 = 0;

    // Step 1: Try OTC vault
    let inventory = if is_yes {
        vault.yes_shares
    } else {
        vault.no_shares
    };
    if inventory > 0 {
        let imbalance_ratio = if vault.yes_shares == 0 && vault.no_shares == 0 {
            0u64
        } else {
            let total = vault.yes_shares as u128 + vault.no_shares as u128;
            let diff = if vault.yes_shares >= vault.no_shares {
                vault.yes_shares as u128 - vault.no_shares as u128
            } else {
                vault.no_shares as u128 - vault.yes_shares as u128
            };
            (diff * 10_000 / total) as u64
        };
        let time_since = clock.unix_timestamp.saturating_sub(vault.last_update) as u64;
        let spread_bps = math::compute_otc_spread(100, imbalance_ratio, time_since);

        // Price per share = (10_000 + spread_bps) / 10_000 in USDC terms
        // For a balanced market, shares are ~0.50 USDC each
        // Simplified: shares_from_vault = depletion_capped_fill
        let max_fill = math::compute_vault_depletion(remaining, inventory)?;
        if max_fill > 0 {
            // Apply spread: actual cost = max_fill * (10000 + spread) / 10000
            let cost = pm_shared::math::safe_mul_div(
                max_fill,
                10_000 + spread_bps,
                10_000 * 2, // shares are ~0.50 each
            )?;
            let actual_fill = if cost <= remaining {
                max_fill
            } else {
                pm_shared::math::safe_mul_div(remaining, 10_000 * 2, 10_000 + spread_bps)?
            };

            if actual_fill > 0 {
                let actual_cost =
                    pm_shared::math::safe_mul_div(actual_fill, 10_000 + spread_bps, 10_000 * 2)?;

                // Transfer from vault to user via PDA
                let market_key = ctx.accounts.market.key();
                let bump = &[vault.bump];
                let signer_seeds: &[&[&[u8]]] = &[&[b"bootstrap", market_key.as_ref(), bump]];

                let (vault_token_account, user_token_account) = if is_yes {
                    (
                        ctx.accounts.vault_yes.to_account_info(),
                        ctx.accounts.user_yes.to_account_info(),
                    )
                } else {
                    (
                        ctx.accounts.vault_no.to_account_info(),
                        ctx.accounts.user_no.to_account_info(),
                    )
                };

                token::transfer(
                    CpiContext::new_with_signer(
                        ctx.accounts.token_program.to_account_info(),
                        Transfer {
                            from: vault_token_account,
                            to: user_token_account,
                            authority: ctx.accounts.vault.to_account_info(),
                        },
                        signer_seeds,
                    ),
                    actual_fill,
                )?;

                shares_received = pm_shared::math::checked_add(shares_received, actual_fill)?;
                remaining = pm_shared::math::checked_sub(remaining, actual_cost)?;

                // Update vault inventory
                let vault = &mut ctx.accounts.vault;
                if is_yes {
                    vault.yes_shares = pm_shared::math::checked_sub(vault.yes_shares, actual_fill)?;
                } else {
                    vault.no_shares = pm_shared::math::checked_sub(vault.no_shares, actual_fill)?;
                }
                vault.last_update = clock.unix_timestamp;
            }
        }
    }

    // Steps 2-3: Orderbook and AMM fills would use remaining accounts + CPI
    // These are structured as optional via remaining accounts in a full implementation.

    // Step 4: Mint fallback — split remaining USDC into YES+NO via pm_core, keep wanted side
    // The unwanted side goes to the vault inventory
    if remaining > 0 {
        // CPI to pm_core::split
        let ix = anchor_lang::solana_program::instruction::Instruction {
            program_id: pm_core::ID,
            accounts: vec![
                AccountMeta::new(ctx.accounts.user.key(), true),
                AccountMeta::new(ctx.accounts.market.key(), false),
                AccountMeta::new(ctx.accounts.market_vault.key(), false),
                AccountMeta::new(ctx.accounts.yes_mint.key(), false),
                AccountMeta::new(ctx.accounts.no_mint.key(), false),
                AccountMeta::new(ctx.accounts.user_usdc.key(), false),
                AccountMeta::new(ctx.accounts.user_yes.key(), false),
                AccountMeta::new(ctx.accounts.user_no.key(), false),
                AccountMeta::new_readonly(ctx.accounts.collateral_mint.key(), false),
                AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
                AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
                AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
            ],
            data: {
                let mut data = Vec::with_capacity(16);
                data.extend_from_slice(&[0x7c, 0xbd, 0x1b, 0x2b, 0xd8, 0x28, 0x93, 0x42]);
                data.extend_from_slice(&remaining.to_le_bytes());
                data
            },
        };

        let account_infos = vec![
            ctx.accounts.user.to_account_info(),
            ctx.accounts.market.to_account_info(),
            ctx.accounts.market_vault.to_account_info(),
            ctx.accounts.yes_mint.to_account_info(),
            ctx.accounts.no_mint.to_account_info(),
            ctx.accounts.user_usdc.to_account_info(),
            ctx.accounts.user_yes.to_account_info(),
            ctx.accounts.user_no.to_account_info(),
            ctx.accounts.collateral_mint.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            ctx.accounts.system_program.to_account_info(),
        ];

        anchor_lang::solana_program::program::invoke(&ix, &account_infos)?;

        // User now has `remaining` of both YES and NO tokens.
        // They keep the wanted side; deposit unwanted side into vault.
        shares_received = pm_shared::math::checked_add(shares_received, remaining)?;

        // Transfer unwanted shares from user to vault
        let market_key = ctx.accounts.market.key();
        let bump = &[ctx.accounts.vault.bump];
        let _signer_seeds: &[&[&[u8]]] = &[&[b"bootstrap", market_key.as_ref(), bump]];

        let (user_unwanted, vault_dest) = if is_yes {
            (
                ctx.accounts.user_no.to_account_info(),
                ctx.accounts.vault_no.to_account_info(),
            )
        } else {
            (
                ctx.accounts.user_yes.to_account_info(),
                ctx.accounts.vault_yes.to_account_info(),
            )
        };

        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: user_unwanted,
                    to: vault_dest,
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            remaining,
        )?;

        // Update vault inventory with unwanted side
        let vault = &mut ctx.accounts.vault;
        if is_yes {
            vault.no_shares = pm_shared::math::checked_add(vault.no_shares, remaining)?;
        } else {
            vault.yes_shares = pm_shared::math::checked_add(vault.yes_shares, remaining)?;
        }
    }

    require!(
        shares_received >= min_shares_out,
        RouterError::SlippageExceeded
    );

    Ok(())
}
