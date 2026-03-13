use anchor_lang::prelude::*;
use anchor_spl::token::Mint;
use pm_core::state::Market;

use crate::error::OrderbookError;
use crate::state::OrderPool;

#[derive(Accounts)]
#[instruction(is_ask: bool, price_bps: u64, deadline: i64)]
pub struct CreatePool<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,

    #[account(
        seeds = [b"market", market.market_id.to_le_bytes().as_ref()],
        bump = market.bump,
        seeds::program = pm_core::ID,
    )]
    pub market: Account<'info, Market>,

    /// The share mint (YES or NO) this pool trades. Must belong to the market.
    pub share_mint: Account<'info, Mint>,

    /// The collateral mint (USDC) from the market.
    #[account(address = market.collateral_mint)]
    pub collateral_mint: Account<'info, Mint>,

    #[account(
        init,
        payer = creator,
        space = OrderPool::SIZE,
        seeds = [
            b"order_pool",
            market.key().as_ref(),
            &[if is_ask { 1u8 } else { 0u8 }],
            price_bps.to_le_bytes().as_ref(),
        ],
        bump,
    )]
    pub pool: Account<'info, OrderPool>,

    /// CHECK: Created and initialized as token account in handler.
    #[account(
        mut,
        seeds = [b"pool_vault", pool.key().as_ref()],
        bump,
    )]
    pub vault: UncheckedAccount<'info>,

    /// The mint for the vault: share_mint for asks, collateral_mint for bids.
    pub vault_mint: Account<'info, Mint>,

    /// CHECK: SPL Token program.
    #[account(address = anchor_spl::token::ID)]
    pub token_program: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler_create_pool(
    ctx: Context<CreatePool>,
    is_ask: bool,
    price_bps: u64,
    deadline: i64,
) -> Result<()> {
    require!(
        (1..=9999).contains(&price_bps),
        OrderbookError::InvalidPrice
    );

    let market = &ctx.accounts.market;
    let share_mint_key = ctx.accounts.share_mint.key();

    require!(
        share_mint_key == market.yes_mint || share_mint_key == market.no_mint,
        OrderbookError::InvalidShareMint
    );

    let vault_mint_key = ctx.accounts.vault_mint.key();
    if is_ask {
        require!(
            vault_mint_key == share_mint_key,
            OrderbookError::InvalidShareMint
        );
    } else {
        require!(
            vault_mint_key == market.collateral_mint,
            OrderbookError::InvalidShareMint
        );
    }

    if deadline != 0 {
        let clock = Clock::get()?;
        require!(
            deadline > clock.unix_timestamp,
            OrderbookError::DeadlinePassed
        );
    }

    // Initialize vault token account
    let pool_key = ctx.accounts.pool.key();
    let vault_bump = ctx.bumps.vault;
    pm_shared::token_init::create_and_init_token_account(
        &ctx.accounts.creator.to_account_info(),
        &ctx.accounts.vault.to_account_info(),
        &ctx.accounts.vault_mint.to_account_info(),
        &pool_key,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"pool_vault", pool_key.as_ref(), &[vault_bump]]],
    )?;

    let pool = &mut ctx.accounts.pool;
    pool.market = market.key();
    pool.is_ask = is_ask;
    pool.share_mint = share_mint_key;
    pool.price_bps = price_bps;
    pool.total_amount = 0;
    pool.filled_amount = 0;
    pool.proceeds = 0;
    pool.accumulator = 0;
    pool.deadline = deadline;
    pool.bump = ctx.bumps.pool;

    Ok(())
}
