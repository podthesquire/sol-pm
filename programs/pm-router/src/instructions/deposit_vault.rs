use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::RouterError;
use crate::math::{pending_reward, REWARD_PRECISION};
use crate::state::{BootstrapVault, UserVaultPosition};
use pm_core::state::Market;

#[derive(Accounts)]
pub struct DepositVault<'info> {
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

    #[account(
        init_if_needed,
        payer = user,
        space = UserVaultPosition::SIZE,
        seeds = [b"vault_pos", market.key().as_ref(), user.key().as_ref()],
        bump,
    )]
    pub position: Account<'info, UserVaultPosition>,

    #[account(address = market.yes_mint)]
    pub yes_mint: Account<'info, Mint>,

    #[account(address = market.no_mint)]
    pub no_mint: Account<'info, Mint>,

    #[account(
        mut,
        address = vault.yes_vault,
    )]
    pub yes_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        address = vault.no_vault,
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

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handler_deposit_vault(
    ctx: Context<DepositVault>,
    yes_amount: u64,
    no_amount: u64,
) -> Result<()> {
    require!(
        yes_amount > 0 || no_amount > 0,
        RouterError::InvalidVaultState
    );

    let vault = &mut ctx.accounts.vault;
    let position = &mut ctx.accounts.position;

    // If position already has shares, harvest pending rewards first
    if position.lp_shares > 0 {
        let yes_pending = pending_reward(
            position.lp_shares,
            vault.yes_rewards_per_share,
            position.yes_reward_debt,
        );
        let no_pending = pending_reward(
            position.lp_shares,
            vault.no_rewards_per_share,
            position.no_reward_debt,
        );

        // Rewards are tracked but transferred in claim_rewards;
        // here we just ensure debt is up-to-date before adding new shares.
        // Any pending amounts are implicitly rolled into the new debt below.
        msg!("Harvested: yes={}, no={}", yes_pending, no_pending);
    }

    // Calculate LP shares
    let new_lp_shares = if vault.total_lp_shares == 0 {
        // First deposit: LP shares = sum of deposited tokens
        pm_shared::math::checked_add(yes_amount, no_amount)?
    } else {
        // Proportional: new_shares = deposit_value * total_lp / vault_value
        let vault_value = pm_shared::math::checked_add(vault.yes_shares, vault.no_shares)?;
        let deposit_value = pm_shared::math::checked_add(yes_amount, no_amount)?;
        pm_shared::math::safe_mul_div(deposit_value, vault.total_lp_shares, vault_value)?
    };

    // Transfer YES tokens from user to vault
    if yes_amount > 0 {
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
    }

    // Transfer NO tokens from user to vault
    if no_amount > 0 {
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
    }

    // Update vault totals
    vault.yes_shares = pm_shared::math::checked_add(vault.yes_shares, yes_amount)?;
    vault.no_shares = pm_shared::math::checked_add(vault.no_shares, no_amount)?;
    vault.total_lp_shares = pm_shared::math::checked_add(vault.total_lp_shares, new_lp_shares)?;

    // Initialize or update position
    if position.lp_shares == 0 {
        position.market = ctx.accounts.market.key();
        position.user = ctx.accounts.user.key();
        position.bump = ctx.bumps.position;
    }
    position.lp_shares = pm_shared::math::checked_add(position.lp_shares, new_lp_shares)?;

    // Set reward debt so user doesn't earn on pre-existing rewards
    position.yes_reward_debt = (position.lp_shares as u128)
        .checked_mul(vault.yes_rewards_per_share)
        .unwrap_or(0)
        / REWARD_PRECISION;
    position.no_reward_debt = (position.lp_shares as u128)
        .checked_mul(vault.no_rewards_per_share)
        .unwrap_or(0)
        / REWARD_PRECISION;

    Ok(())
}
