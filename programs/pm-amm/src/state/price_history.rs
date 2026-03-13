use anchor_lang::prelude::*;

pub const PRICE_HISTORY_LEN: usize = 16;

#[account]
pub struct PriceHistoryBuffer {
    pub pool: Pubkey,
    pub head: u8,
    pub length: u8,
    pub entries: [u64; PRICE_HISTORY_LEN],
}

impl PriceHistoryBuffer {
    // 8 (discriminator) + 32 (pool) + 1 (head) + 1 (length) + 16 * 8 (entries)
    pub const SIZE: usize = 8 + 32 + 1 + 1 + PRICE_HISTORY_LEN * 8;

    pub fn push(&mut self, price_bps: u64) {
        self.entries[self.head as usize] = price_bps;
        self.head = ((self.head as usize + 1) % PRICE_HISTORY_LEN) as u8;
        if (self.length as usize) < PRICE_HISTORY_LEN {
            self.length += 1;
        }
    }

    /// Standard deviation of recent prices in bps.
    pub fn volatility(&self) -> u64 {
        if self.length < 2 {
            return 0;
        }

        let n = self.length as u64;

        // Compute mean
        let mut sum: u64 = 0;
        for i in 0..self.length as usize {
            sum = sum.saturating_add(self.entries[i]);
        }
        let mean = sum / n;

        // Compute variance (sum of squared deviations / n)
        let mut variance_sum: u128 = 0;
        for i in 0..self.length as usize {
            let diff = if self.entries[i] >= mean {
                (self.entries[i] - mean) as u128
            } else {
                (mean - self.entries[i]) as u128
            };
            variance_sum += diff * diff;
        }
        let variance = variance_sum / n as u128;

        // Integer square root of variance
        if variance == 0 {
            return 0;
        }
        let mut x = variance;
        let mut y = x.div_ceil(2);
        while y < x {
            x = y;
            y = (x + variance / x) / 2;
        }
        x as u64
    }
}
