use anchor_lang::prelude::*;

use crate::error::ResolverError;
use crate::oracle;
use crate::state::{ConditionType, OracleCondition};

#[derive(Accounts)]
pub struct ResolveMarket<'info> {
    #[account(mut)]
    pub resolver: Signer<'info>,

    /// The pm_core Market account to resolve.
    /// CHECK: Passed to pm_core via CPI; pm_core validates it.
    #[account(
        mut,
        owner = pm_core::ID,
    )]
    pub market: AccountInfo<'info>,

    #[account(
        mut,
        seeds = [b"condition", market.key().as_ref()],
        bump = condition.bump,
        constraint = !condition.resolved @ ResolverError::AlreadyResolved,
    )]
    pub condition: Account<'info, OracleCondition>,

    /// Oracle feed A (Pyth PriceUpdateV2 or Switchboard aggregator).
    /// CHECK: Validated inside oracle reading logic.
    pub oracle_feed_a: AccountInfo<'info>,

    /// Oracle feed B (for ratio conditions; ignored otherwise).
    /// CHECK: Validated inside oracle reading logic.
    pub oracle_feed_b: AccountInfo<'info>,

    /// Resolver's fee ATA (for pm_core CPI).
    /// CHECK: Passed through to pm_core resolve CPI.
    #[account(mut)]
    pub resolver_fee_ata: AccountInfo<'info>,

    /// pm_core program for CPI.
    /// CHECK: Verified by address constraint.
    #[account(address = pm_core::ID)]
    pub pm_core_program: AccountInfo<'info>,

    /// Token program for the market's collateral token.
    /// CHECK: Passed through to pm_core.
    pub token_program: AccountInfo<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler_resolve_market(
    ctx: Context<ResolveMarket>,
    authority_outcome: Option<bool>,
) -> Result<()> {
    let condition = &ctx.accounts.condition;
    let clock = Clock::get()?;

    let ct = ConditionType::from_u8(condition.condition_type)
        .ok_or(ResolverError::InvalidConditionType)?;

    let outcome = match ct {
        ConditionType::PriceFeed => {
            let pyth_price = oracle::pyth::get_price(&ctx.accounts.oracle_feed_a, 60, &clock)?;
            condition.evaluate(pyth_price.price)
        }
        ConditionType::Ratio => {
            let price_a = oracle::pyth::get_price(&ctx.accounts.oracle_feed_a, 60, &clock)?;
            let price_b = oracle::pyth::get_price(&ctx.accounts.oracle_feed_b, 60, &clock)?;

            require!(price_b.price != 0, ResolverError::InvalidOracleFeed);
            let ratio = (price_a.price as i128 * 1_000_000) / price_b.price as i128;
            let ratio_i64 =
                i64::try_from(ratio).map_err(|_| error!(ResolverError::InvalidOracleFeed))?;

            condition.evaluate(ratio_i64)
        }
        ConditionType::Authority => {
            require!(
                ctx.accounts.resolver.key() == condition.oracle_feed_a,
                ResolverError::UnauthorizedAuthority
            );
            authority_outcome.ok_or(ResolverError::InvalidOperator)?
        }
    };

    // Mark condition as resolved
    let condition = &mut ctx.accounts.condition;
    condition.resolved = true;

    // CPI to pm_core::resolve
    let ix = anchor_lang::solana_program::instruction::Instruction {
        program_id: pm_core::ID,
        accounts: vec![
            AccountMeta::new_readonly(ctx.accounts.resolver.key(), true),
            AccountMeta::new(ctx.accounts.market.key(), false),
            AccountMeta::new(ctx.accounts.resolver_fee_ata.key(), false),
            AccountMeta::new_readonly(ctx.accounts.token_program.key(), false),
            AccountMeta::new_readonly(ctx.accounts.system_program.key(), false),
        ],
        data: {
            let mut data = Vec::with_capacity(16);
            data.extend_from_slice(&[0xf6, 0x96, 0xec, 0xce, 0x6c, 0x3f, 0x3a, 0x0a]);
            data.push(outcome as u8);
            data
        },
    };

    let account_infos = vec![
        ctx.accounts.resolver.to_account_info(),
        ctx.accounts.market.to_account_info(),
        ctx.accounts.resolver_fee_ata.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
    ];

    anchor_lang::solana_program::program::invoke(&ix, &account_infos)?;

    Ok(())
}
