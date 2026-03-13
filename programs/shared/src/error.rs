use anchor_lang::prelude::*;

#[error_code]
pub enum SharedError {
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("Division by zero")]
    DivisionByZero,
    #[msg("Value exceeds maximum")]
    ExceedsMaximum,
    #[msg("Insufficient balance")]
    InsufficientBalance,
    #[msg("Invalid basis points value")]
    InvalidBps,
}
