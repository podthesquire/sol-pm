use anchor_lang::prelude::*;

#[error_code]
pub enum CoreError {
    #[msg("Market is not expired yet")]
    MarketNotExpired,
    #[msg("Market is already resolved")]
    MarketAlreadyResolved,
    #[msg("Market is not resolved")]
    MarketNotResolved,
    #[msg("Unauthorized resolver")]
    UnauthorizedResolver,
    #[msg("Invalid resolver fee (max 10%)")]
    InvalidResolverFee,
    #[msg("No winning tokens to claim")]
    NoWinningTokens,
    #[msg("Market still has outstanding claims")]
    OutstandingClaims,
    #[msg("Close time must be in the future")]
    InvalidCloseTime,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Cannot split on resolved market")]
    MarketResolved,
}
