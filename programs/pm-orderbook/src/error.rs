use anchor_lang::prelude::*;

#[error_code]
pub enum OrderbookError {
    #[msg("Invalid price level")]
    InvalidPrice,
    #[msg("Pool is expired")]
    PoolExpired,
    #[msg("Insufficient unfilled amount")]
    InsufficientUnfilled,
    #[msg("No proceeds to claim")]
    NoProceeds,
    #[msg("Fill amount exceeds available")]
    FillExceedsAvailable,
    #[msg("Pool deadline passed")]
    DeadlinePassed,
    #[msg("Nothing to withdraw")]
    NothingToWithdraw,
    #[msg("Invalid share mint for market")]
    InvalidShareMint,
}
