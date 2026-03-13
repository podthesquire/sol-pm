use anchor_lang::prelude::*;

use crate::error::ResolverError;
use crate::state::{ComparisonOperator, ConditionType, OracleCondition};

#[derive(Accounts)]
pub struct RegisterCondition<'info> {
    #[account(mut)]
    pub caller: Signer<'info>,

    /// The market this condition targets. Validated to be owned by pm_core.
    /// The caller must match the market's resolver field.
    /// CHECK: Deserialized manually; owner checked below.
    #[account(
        owner = pm_core::ID,
    )]
    pub market: AccountInfo<'info>,

    #[account(
        init,
        payer = caller,
        space = OracleCondition::SIZE,
        seeds = [b"condition", market.key().as_ref()],
        bump,
    )]
    pub condition: Account<'info, OracleCondition>,

    pub system_program: Program<'info, System>,
}

pub fn handler_register_condition(
    ctx: Context<RegisterCondition>,
    condition_type: u8,
    oracle_feed_a: Pubkey,
    oracle_feed_b: Pubkey,
    threshold: i64,
    operator: u8,
) -> Result<()> {
    // Validate enum values
    let ct = ConditionType::from_u8(condition_type).ok_or(ResolverError::InvalidConditionType)?;
    ComparisonOperator::from_u8(operator).ok_or(ResolverError::InvalidOperator)?;

    // Deserialize market to check resolver field
    let market_data = ctx.accounts.market.try_borrow_data()?;
    // Skip 8-byte discriminator + 8-byte market_id + 32-byte authority = offset 48 for resolver
    require!(market_data.len() >= 80, ResolverError::InvalidOracleFeed);
    let resolver_bytes: [u8; 32] = market_data[48..80]
        .try_into()
        .map_err(|_| error!(ResolverError::InvalidOracleFeed))?;
    let market_resolver = Pubkey::from(resolver_bytes);
    drop(market_data);

    require!(
        market_resolver == ctx.accounts.caller.key(),
        ResolverError::UnauthorizedAuthority
    );

    // Validate feed requirements per condition type
    match ct {
        ConditionType::PriceFeed => {
            require!(
                oracle_feed_b == Pubkey::default(),
                ResolverError::InvalidOracleFeed
            );
        }
        ConditionType::Ratio => {
            require!(
                oracle_feed_a != Pubkey::default() && oracle_feed_b != Pubkey::default(),
                ResolverError::InvalidOracleFeed
            );
        }
        ConditionType::Authority => {
            require!(
                oracle_feed_b == Pubkey::default(),
                ResolverError::InvalidOracleFeed
            );
        }
    }

    let condition = &mut ctx.accounts.condition;
    condition.market = ctx.accounts.market.key();
    condition.condition_type = condition_type;
    condition.oracle_feed_a = oracle_feed_a;
    condition.oracle_feed_b = oracle_feed_b;
    condition.threshold = threshold;
    condition.operator = operator;
    condition.resolved = false;
    condition.bump = ctx.bumps.condition;

    Ok(())
}
