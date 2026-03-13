use anchor_lang::prelude::*;

use crate::error::ResolverError;
use crate::state::{ComparisonOperator, OracleCondition};

#[derive(Accounts)]
#[instruction(
    market_id: u64,
    close_time: i64,
    oracle_feed: Pubkey,
    threshold: i64,
    operator: u8,
    resolver_fee_bps: u16,
)]
pub struct CreatePriceMarket<'info> {
    #[account(mut)]
    pub creator: Signer<'info>,

    /// The market account to be created by pm_core CPI.
    /// CHECK: Initialized by pm_core CPI.
    #[account(mut)]
    pub market: AccountInfo<'info>,

    /// YES mint PDA (created by pm_core).
    /// CHECK: Initialized by pm_core CPI.
    #[account(mut)]
    pub yes_mint: AccountInfo<'info>,

    /// NO mint PDA (created by pm_core).
    /// CHECK: Initialized by pm_core CPI.
    #[account(mut)]
    pub no_mint: AccountInfo<'info>,

    /// Collateral vault PDA (created by pm_core).
    /// CHECK: Initialized by pm_core CPI.
    #[account(mut)]
    pub collateral_vault: AccountInfo<'info>,

    /// USDC collateral mint.
    pub collateral_mint: AccountInfo<'info>,

    /// OracleCondition PDA for this market.
    #[account(
        init,
        payer = creator,
        space = OracleCondition::SIZE,
        seeds = [b"condition", market.key().as_ref()],
        bump,
    )]
    pub condition: Account<'info, OracleCondition>,

    /// pm_core program.
    /// CHECK: Verified by address.
    #[account(address = pm_core::ID)]
    pub pm_core_program: AccountInfo<'info>,

    /// Token program for mint/vault creation.
    /// CHECK: Passed to pm_core CPI.
    pub token_program: AccountInfo<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler_create_price_market(
    ctx: Context<CreatePriceMarket>,
    market_id: u64,
    close_time: i64,
    oracle_feed: Pubkey,
    threshold: i64,
    operator: u8,
    resolver_fee_bps: u16,
) -> Result<()> {
    // Validate operator
    ComparisonOperator::from_u8(operator).ok_or(ResolverError::InvalidOperator)?;

    // CPI to pm_core::create_market
    // The resolver for this market is this program (the resolver program itself)
    // so it can later CPI resolve.
    let ix = anchor_lang::solana_program::instruction::Instruction {
        program_id: pm_core::ID,
        accounts: vec![
            AccountMeta::new(ctx.accounts.creator.key(), true),
            AccountMeta::new(ctx.accounts.market.key(), false),
            AccountMeta::new(ctx.accounts.yes_mint.key(), false),
            AccountMeta::new(ctx.accounts.no_mint.key(), false),
            AccountMeta::new(ctx.accounts.collateral_vault.key(), false),
            AccountMeta::new_readonly(ctx.accounts.collateral_mint.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
        ],
        data: {
            let mut data = Vec::with_capacity(128);
            data.extend_from_slice(&[0x67, 0xe2, 0x61, 0xeb, 0xc8, 0xbc, 0xfb, 0xfe]);
            data.extend_from_slice(&market_id.to_le_bytes());
            data.extend_from_slice(&close_time.to_le_bytes());
            data.extend_from_slice(ctx.accounts.creator.key().as_ref()); // resolver = creator
            data.push(0); // can_close_early = false
            data.push(0); // is_parimutuel = false
            data.extend_from_slice(&resolver_fee_bps.to_le_bytes());
            data
        },
    };

    let account_infos = vec![
        ctx.accounts.creator.to_account_info(),
        ctx.accounts.market.to_account_info(),
        ctx.accounts.yes_mint.to_account_info(),
        ctx.accounts.no_mint.to_account_info(),
        ctx.accounts.collateral_vault.to_account_info(),
        ctx.accounts.collateral_mint.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
    ];

    anchor_lang::solana_program::program::invoke(&ix, &account_infos)?;

    // Initialize the oracle condition
    let condition = &mut ctx.accounts.condition;
    condition.market = ctx.accounts.market.key();
    condition.condition_type = 0; // PriceFeed
    condition.oracle_feed_a = oracle_feed;
    condition.oracle_feed_b = Pubkey::default();
    condition.threshold = threshold;
    condition.operator = operator;
    condition.resolved = false;
    condition.bump = ctx.bumps.condition;

    Ok(())
}
