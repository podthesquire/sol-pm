use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::RouterError;
use crate::math::{pending_reward, REWARD_PRECISION};
use crate::state::{BootstrapVault, UserVaultPosition};
use pm_core::state::Market;

#[derive(Accounts)]
pub struct ClaimRewards<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        seeds::program = pm_core::ID,
    )]
    pub market: Account<'info, Market>,

    #[account(
        mut,
        seeds = [b"bootstrap", market.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, BootstrapVault>,

    #[account(
        mut,
        seeds = [b"vault_pos", market.key().as_ref(), user.key().as_ref()],
        bump = position.bump,
        constraint = position.user == user.key() @ RouterError::InvalidVaultState,
        constraint = position.lp_shares > 0 @ RouterError::NoRewards,
    )]
    pub position: Account<'info, UserVaultPosition>,

    #[account(address = market.yes_mint)]
    pub yes_mint: Account<'info, Mint>,

    #[account(address = market.no_mint)]
    pub no_mint: Account<'info, Mint>,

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

pub fn handler_claim_rewards(ctx: Context<ClaimRewards>) -> Result<()> {
    let vault = &ctx.accounts.vault;
    let position = &ctx.accounts.position;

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

    require!(yes_pending > 0 || no_pending > 0, RouterError::NoRewards);

    let market_key = ctx.accounts.market.key();
    let bump = &[vault.bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"bootstrap", market_key.as_ref(), bump]];

    // Transfer YES rewards
    if yes_pending > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.vault_yes.to_account_info(),
                    to: ctx.accounts.user_yes.to_account_info(),
                    authority: ctx.accounts.vault.to_account_info(),
                },
                signer_seeds,
            ),
            yes_pending,
        )?;
    }

    // Transfer NO rewards
    if no_pending > 0 {
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.vault_no.to_account_info(),
                    to: ctx.accounts.user_no.to_account_info(),
                    authority: ctx.accounts.vault.to_account_info(),
                },
                signer_seeds,
            ),
            no_pending,
        )?;
    }

    // Update reward debt
    let position = &mut ctx.accounts.position;
    let vault = &ctx.accounts.vault;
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
