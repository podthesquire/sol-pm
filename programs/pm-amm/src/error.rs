use anchor_lang::prelude::*;

#[error_code]
pub enum AmmError {
    #[msg("Pool already exists for this market")]
    PoolAlreadyExists,
    #[msg("Insufficient liquidity")]
    InsufficientLiquidity,
    #[msg("Slippage tolerance exceeded")]
    SlippageExceeded,
    #[msg("Price impact exceeds maximum")]
    PriceImpactExceeded,
    #[msg("Invalid fee configuration")]
    InvalidFeeConfig,
    #[msg("Market is resolved")]
    MarketResolved,
    #[msg("Zero liquidity")]
    ZeroLiquidity,
    #[msg("Invalid input amount")]
    InvalidAmount,
}
