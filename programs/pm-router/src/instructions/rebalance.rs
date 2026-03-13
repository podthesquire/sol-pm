use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::state::BootstrapVault;
use pm_core::state::Market;

#[derive(Accounts)]
pub struct Rebalance<'info> {
    #[account(mut)]
    pub caller: Signer<'info>,

    #[account(
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        seeds::program = pm_core::ID,
        constraint = !market.resolved,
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

    /// Market collateral vault (for merge/split CPI).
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

pub fn handler_rebalance(ctx: Context<Rebalance>) -> Result<()> {
    let vault = &ctx.accounts.vault;

    // If vault has excess of both YES and NO, merge the minimum of the two
    // to recover USDC, then split to rebalance.
    let merge_amount = vault.yes_shares.min(vault.no_shares);

    if merge_amount == 0 {
        // Nothing to rebalance — vault is fully one-sided or empty
        return Ok(());
    }

    // CPI to pm_core::merge — vault merges paired YES+NO for USDC
    // This requires the vault PDA to be the authority on the token accounts
    // and to sign the merge instruction.

    let market_key = ctx.accounts.market.key();
    let bump = &[vault.bump];
    let _signer_seeds: &[&[&[u8]]] = &[&[b"bootstrap", market_key.as_ref(), bump]];

    // Build merge CPI
    let merge_ix = anchor_lang::solana_program::instruction::Instruction {
        program_id: pm_core::ID,
        accounts: vec![
            AccountMeta::new(ctx.accounts.vault.key(), true),
            AccountMeta::new(ctx.accounts.market.key(), false),
            AccountMeta::new(ctx.accounts.market_vault.key(), false),
            AccountMeta::new(ctx.accounts.yes_mint.key(), false),
            AccountMeta::new(ctx.accounts.no_mint.key(), false),
            AccountMeta::new(ctx.accounts.vault_yes.key(), false),
            AccountMeta::new(ctx.accounts.vault_no.key(), false),
            AccountMeta::new_readonly(ctx.accounts.collateral_mint.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
        ],
        data: {
            let mut data = Vec::with_capacity(16);
            data.extend_from_slice(&[0x94, 0x8d, 0xec, 0x2f, 0xae, 0x7e, 0x45, 0x6f]);
            data.extend_from_slice(&merge_amount.to_le_bytes());
            data
        },
    };

    let signer_seeds: &[&[&[u8]]] = &[&[b"bootstrap", market_key.as_ref(), bump]];

    let account_infos = vec![
        ctx.accounts.vault.to_account_info(),
        ctx.accounts.market.to_account_info(),
        ctx.accounts.market_vault.to_account_info(),
        ctx.accounts.yes_mint.to_account_info(),
        ctx.accounts.no_mint.to_account_info(),
        ctx.accounts.vault_yes.to_account_info(),
        ctx.accounts.vault_no.to_account_info(),
        ctx.accounts.collateral_mint.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
    ];

    anchor_lang::solana_program::program::invoke_signed(&merge_ix, &account_infos, signer_seeds)?;

    // Update vault state
    let vault = &mut ctx.accounts.vault;
    vault.yes_shares = pm_shared::math::checked_sub(vault.yes_shares, merge_amount)?;
    vault.no_shares = pm_shared::math::checked_sub(vault.no_shares, merge_amount)?;

    Ok(())
}
