use anchor_lang::prelude::*;
use anchor_spl::token::Mint;

use crate::error::CoreError;
use crate::state::Market;

#[derive(Accounts)]
#[instruction(market_id: u64)]
pub struct CreateMarket<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = Market::SIZE,
        seeds = [b"market", market_id.to_le_bytes().as_ref()],
        bump,
    )]
    pub market: Account<'info, Market>,

    /// The collateral mint (e.g. USDC).
    pub collateral_mint: Account<'info, Mint>,

    /// CHECK: Created and initialized as mint in handler.
    #[account(
        mut,
        seeds = [b"yes_mint", market.key().as_ref()],
        bump,
    )]
    pub yes_mint: UncheckedAccount<'info>,

    /// CHECK: Created and initialized as mint in handler.
    #[account(
        mut,
        seeds = [b"no_mint", market.key().as_ref()],
        bump,
    )]
    pub no_mint: UncheckedAccount<'info>,

    /// CHECK: Created and initialized as token account in handler.
    #[account(
        mut,
        seeds = [b"vault", market.key().as_ref()],
        bump,
    )]
    pub collateral_vault: UncheckedAccount<'info>,

    /// CHECK: SPL Token program.
    #[account(address = anchor_spl::token::ID)]
    pub token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

pub fn handler_create_market(
    ctx: Context<CreateMarket>,
    market_id: u64,
    close_time: i64,
    resolver: Pubkey,
    can_close_early: bool,
    is_parimutuel: bool,
    resolver_fee_bps: u16,
) -> Result<()> {
    let clock = Clock::get()?;
    require!(
        close_time > clock.unix_timestamp,
        CoreError::InvalidCloseTime
    );
    require!(resolver_fee_bps <= 1000, CoreError::InvalidResolverFee);

    let market_key = ctx.accounts.market.key();

    // Initialize YES mint PDA
    let yes_bump = ctx.bumps.yes_mint;
    pm_shared::token_init::create_and_init_mint(
        &ctx.accounts.authority.to_account_info(),
        &ctx.accounts.yes_mint.to_account_info(),
        &market_key,
        6,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"yes_mint", market_key.as_ref(), &[yes_bump]]],
    )?;

    // Initialize NO mint PDA
    let no_bump = ctx.bumps.no_mint;
    pm_shared::token_init::create_and_init_mint(
        &ctx.accounts.authority.to_account_info(),
        &ctx.accounts.no_mint.to_account_info(),
        &market_key,
        6,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"no_mint", market_key.as_ref(), &[no_bump]]],
    )?;

    // Initialize collateral vault token account PDA
    let vault_bump = ctx.bumps.collateral_vault;
    pm_shared::token_init::create_and_init_token_account(
        &ctx.accounts.authority.to_account_info(),
        &ctx.accounts.collateral_vault.to_account_info(),
        &ctx.accounts.collateral_mint.to_account_info(),
        &market_key,
        &ctx.accounts.token_program.to_account_info(),
        &ctx.accounts.system_program.to_account_info(),
        &[&[b"vault", market_key.as_ref(), &[vault_bump]]],
    )?;

    let market = &mut ctx.accounts.market;
    market.market_id = market_id;
    market.authority = ctx.accounts.authority.key();
    market.resolver = resolver;
    market.collateral_mint = ctx.accounts.collateral_mint.key();
    market.collateral_vault = ctx.accounts.collateral_vault.key();
    market.yes_mint = ctx.accounts.yes_mint.key();
    market.no_mint = ctx.accounts.no_mint.key();
    market.close_time = close_time;
    market.resolved = false;
    market.outcome = false;
    market.can_close_early = can_close_early;
    market.is_parimutuel = is_parimutuel;
    market.collateral_locked = 0;
    market.yes_supply = 0;
    market.no_supply = 0;
    market.resolver_fee_bps = resolver_fee_bps;
    market.payout_per_share = 0;
    market.bump = ctx.bumps.market;

    Ok(())
}
