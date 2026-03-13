use anchor_lang::prelude::*;

#[error_code]
pub enum ResolverError {
    #[msg("Invalid condition type")]
    InvalidConditionType,
    #[msg("Invalid comparison operator")]
    InvalidOperator,
    #[msg("Oracle price is stale")]
    StalePriceFeed,
    #[msg("Condition already resolved")]
    AlreadyResolved,
    #[msg("Unauthorized authority")]
    UnauthorizedAuthority,
    #[msg("Invalid oracle feed")]
    InvalidOracleFeed,
    #[msg("Price feed confidence too wide")]
    ConfidenceTooWide,
    #[msg("Cannot resolve before market close time")]
    TooEarlyToResolve,
}
