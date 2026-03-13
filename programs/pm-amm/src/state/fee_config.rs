use anchor_lang::prelude::*;

use crate::error::AmmError;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug)]
pub struct FeeConfigData {
    /// Maximum fee during bootstrap period (default: 75 bps)
    pub max_fee_bps: u16,
    /// Minimum base fee after bootstrap decay (default: 10 bps)
    pub min_fee_bps: u16,
    /// Bootstrap decay window in seconds (default: 172800 = 2 days)
    pub bootstrap_window: u32,
    /// Maximum skew-based fee component (default: 80 bps)
    pub max_skew_fee_bps: u16,
    /// Maximum allowed price impact per swap (default: 1200 bps)
    pub max_price_impact_bps: u16,
    /// Maximum volatility-based fee component (default: 50 bps)
    pub max_volatility_fee_bps: u16,
    /// Hard cap on total fee (default: 300 bps)
    pub fee_cap_bps: u16,
}

impl Default for FeeConfigData {
    fn default() -> Self {
        Self {
            max_fee_bps: 75,
            min_fee_bps: 10,
            bootstrap_window: 172_800,
            max_skew_fee_bps: 80,
            max_price_impact_bps: 1200,
            max_volatility_fee_bps: 50,
            fee_cap_bps: 300,
        }
    }
}

impl FeeConfigData {
    /// 2 + 2 + 4 + 2 + 2 + 2 + 2 = 16 bytes
    pub const SIZE: usize = 16;

    pub fn validate(&self) -> Result<()> {
        require!(
            self.min_fee_bps <= self.max_fee_bps,
            AmmError::InvalidFeeConfig
        );
        require!(
            self.max_fee_bps <= self.fee_cap_bps,
            AmmError::InvalidFeeConfig
        );
        require!(self.fee_cap_bps <= 10_000, AmmError::InvalidFeeConfig);
        require!(
            self.max_price_impact_bps <= 10_000,
            AmmError::InvalidFeeConfig
        );
        require!(self.bootstrap_window > 0, AmmError::InvalidFeeConfig);
        Ok(())
    }
}
