use anchor_lang::prelude::*;
use anchor_spl::token::Mint;

use crate::error::AmmError;
use crate::state::{AmmPool, FeeConfigData, ObservationBuffer, PriceHistoryBuffer};

#[derive(Accounts)]
pub struct CreatePool<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// The pm_core Market account. Must not be resolved.
    /// CHECK: Deserialized and validated manually against pm_core::ID.
    #[account(
        owner = pm_core::ID,
    )]
    pub market: AccountInfo<'info>,

    /// YES outcome token mint (from pm_core).
    pub yes_mint: Account<'info, Mint>,

    /// NO outcome token mint (from pm_core).
    pub no_mint: Account<'info, Mint>,

    #[account(
        init,
        payer = payer,
        space = AmmPool::SIZE,
        seeds = [b"pool", market.key().as_ref()],
        bump,
    )]
    pub pool: Account<'info, AmmPool>,

    /// CHECK: Created and initialized as token account in handler.
    #[account(
        mut,
        seeds = [b"pool_yes", pool.key().as_ref()],
        bump,
    )]
    pub yes_vault: UncheckedAccount<'info>,

    /// CHECK: Created and initialized as token account in handler.
    #[account(
        mut,
        seeds = [b"pool_no", pool.key().as_ref()],
        bump,
    )]
    pub no_vault: UncheckedAccount<'info>,

    /// CHECK: Created and initialized as mint in handler.
    #[account(
        mut,
        seeds = [b"lp_mint", pool.key().as_ref()],
        bump,
    )]
    pub lp_mint: UncheckedAccount<'info>,

    #[account(
        init,
        payer = payer,
        space = ObservationBuffer::SIZE,
        seeds = [b"observations", pool.key().as_ref()],
        bump,
    )]
    pub observation_buffer: Account<'info, ObservationBuffer>,

    #[account(
        init,
        payer = payer,
        space = PriceHistoryBuffer::SIZE,
        seeds = [b"price_history", pool.key().as_ref()],
        bump,
    )]
    pub price_history_buffer: Account<'info, PriceHistoryBuffer>,

    /// CHECK: SPL Token program.
    #[account(address = anchor_spl::token::ID)]
    pub token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

pub fn handler_create_pool(ctx: Context<CreatePool>, fee_config: FeeConfigData) -> Result<()> {
    // Deserialize and validate the market account
    let market_data = ctx.accounts.market.try_borrow_data()?;
    const RESOLVED_OFFSET: usize = 8 + 8 + 32 + 32 + 32 + 32 + 32 + 32 + 8;
    require!(
        market_data.len() > RESOLVED_OFFSET,
        AmmError::MarketResolved
    );
    let resolved = market_data[RESOLVED_OFFSET] != 0;
    require!(!resolved, AmmError::MarketResolved);

    const YES_MINT_OFFSET: usize = 8 + 8 + 32 + 32 + 32 + 32;
    const NO_MINT_OFFSET: usize = YES_MINT_OFFSET + 32;
    let market_yes_mint = Pubkey::try_from(&market_data[YES_MINT_OFFSET..YES_MINT_OFFSET + 32])
        .map_err(|_| error!(AmmError::InvalidAmount))?;
    let market_no_mint = Pubkey::try_from(&market_data[NO_MINT_OFFSET..NO_MINT_OFFSET + 32])
        .map_err(|_| error!(AmmError::InvalidAmount))?;

    require!(
        ctx.accounts.yes_mint.key() == market_yes_mint,
        AmmError::InvalidAmount
    );
    require!(
        ctx.accounts.no_mint.key() == market_no_mint,
        AmmError::InvalidAmount
    );

    drop(market_data);

    fee_config.validate()?;

    let pool_key = ctx.accounts.pool.key();

    // Initialize YES vault token account
    let yes_vault_bump = ctx.bumps.yes_vault;
    pm_shared::token_init::create_and_init_token_account(
        &ctx.accounts.payer.to_account_info(),
        &ctx.accounts.yes_vault.to_account_info(),
        &ctx.accounts.yes_mint.to_account_info(),
        &pool_key,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"pool_yes", pool_key.as_ref(), &[yes_vault_bump]]],
    )?;

    // Initialize NO vault token account
    let no_vault_bump = ctx.bumps.no_vault;
    pm_shared::token_init::create_and_init_token_account(
        &ctx.accounts.payer.to_account_info(),
        &ctx.accounts.no_vault.to_account_info(),
        &ctx.accounts.no_mint.to_account_info(),
        &pool_key,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"pool_no", pool_key.as_ref(), &[no_vault_bump]]],
    )?;

    // Initialize LP mint
    let lp_mint_bump = ctx.bumps.lp_mint;
    pm_shared::token_init::create_and_init_mint(
        &ctx.accounts.payer.to_account_info(),
        &ctx.accounts.lp_mint.to_account_info(),
        &pool_key,
        6,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"lp_mint", pool_key.as_ref(), &[lp_mint_bump]]],
    )?;

    let clock = Clock::get()?;

    let pool = &mut ctx.accounts.pool;
    pool.market = ctx.accounts.market.key();
    pool.yes_mint = ctx.accounts.yes_mint.key();
    pool.no_mint = ctx.accounts.no_mint.key();
    pool.yes_vault = ctx.accounts.yes_vault.key();
    pool.no_vault = ctx.accounts.no_vault.key();
    pool.lp_mint = ctx.accounts.lp_mint.key();
    pool.yes_reserve = 0;
    pool.no_reserve = 0;
    pool.lp_supply = 0;
    pool.fee_config = fee_config;
    pool.bootstrap_time = clock.unix_timestamp;
    pool.last_observation_slot = 0;
    pool.cumulative_yes_price = 0;
    pool.cumulative_no_price = 0;
    pool.bump = ctx.bumps.pool;

    let obs_buffer = &mut ctx.accounts.observation_buffer;
    obs_buffer.pool = pool.key();
    obs_buffer.head = 0;
    obs_buffer.length = 0;

    let price_history = &mut ctx.accounts.price_history_buffer;
    price_history.pool = pool.key();
    price_history.head = 0;
    price_history.length = 0;

    Ok(())
}
