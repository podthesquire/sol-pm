use anchor_lang::prelude::*;

#[error_code]
pub enum RouterError {
    #[msg("Slippage tolerance exceeded")]
    SlippageExceeded,
    #[msg("Vault depletion limit reached")]
    DepletionLimitReached,
    #[msg("No route available")]
    NoRouteAvailable,
    #[msg("Insufficient vault inventory")]
    InsufficientVaultInventory,
    #[msg("No rewards to claim")]
    NoRewards,
    #[msg("Invalid vault state")]
    InvalidVaultState,
    #[msg("Market is resolved")]
    MarketResolved,
}
