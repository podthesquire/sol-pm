use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum ConditionType {
    PriceFeed = 0,
    Ratio = 1,
    Authority = 2,
}

impl ConditionType {
    pub fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::PriceFeed),
            1 => Some(Self::Ratio),
            2 => Some(Self::Authority),
            _ => None,
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum ComparisonOperator {
    Lt = 0,
    Gt = 1,
    Lte = 2,
    Gte = 3,
    Eq = 4,
    Neq = 5,
}

impl ComparisonOperator {
    pub fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::Lt),
            1 => Some(Self::Gt),
            2 => Some(Self::Lte),
            3 => Some(Self::Gte),
            4 => Some(Self::Eq),
            5 => Some(Self::Neq),
            _ => None,
        }
    }
}

#[account]
pub struct OracleCondition {
    pub market: Pubkey,
    pub condition_type: u8,
    pub oracle_feed_a: Pubkey,
    pub oracle_feed_b: Pubkey,
    pub threshold: i64,
    pub operator: u8,
    pub resolved: bool,
    pub bump: u8,
}

impl OracleCondition {
    // 8 (discriminator)
    // + 32 (market)
    // + 1 (condition_type)
    // + 32 (oracle_feed_a)
    // + 32 (oracle_feed_b)
    // + 8 (threshold)
    // + 1 (operator)
    // + 1 (resolved)
    // + 1 (bump)
    pub const SIZE: usize = 8 + 32 + 1 + 32 + 32 + 8 + 1 + 1 + 1;

    /// Evaluate the condition against a current value.
    pub fn evaluate(&self, current_value: i64) -> bool {
        match ComparisonOperator::from_u8(self.operator) {
            Some(ComparisonOperator::Lt) => current_value < self.threshold,
            Some(ComparisonOperator::Gt) => current_value > self.threshold,
            Some(ComparisonOperator::Lte) => current_value <= self.threshold,
            Some(ComparisonOperator::Gte) => current_value >= self.threshold,
            Some(ComparisonOperator::Eq) => current_value == self.threshold,
            Some(ComparisonOperator::Neq) => current_value != self.threshold,
            None => false,
        }
    }
}
