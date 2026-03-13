use anchor_lang::prelude::*;

pub const OBSERVATION_BUFFER_LEN: usize = 256;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default)]
pub struct Observation {
    pub slot: u64,
    pub timestamp: i64,
    pub cumulative_yes_price: u128,
}

impl Observation {
    /// 8 + 8 + 16 = 32 bytes
    pub const SIZE: usize = 32;
}

#[account]
pub struct ObservationBuffer {
    pub pool: Pubkey,
    pub head: u16,
    pub length: u16,
    pub entries: [Observation; OBSERVATION_BUFFER_LEN],
}

impl ObservationBuffer {
    // 8 (discriminator) + 32 (pool) + 2 (head) + 2 (length) + 256 * 32 (entries)
    pub const SIZE: usize = 8 + 32 + 2 + 2 + OBSERVATION_BUFFER_LEN * Observation::SIZE;

    pub fn push(&mut self, obs: Observation) {
        self.entries[self.head as usize] = obs;
        self.head = (self.head + 1) % OBSERVATION_BUFFER_LEN as u16;
        if self.length < OBSERVATION_BUFFER_LEN as u16 {
            self.length += 1;
        }
    }

    pub fn latest(&self) -> Option<&Observation> {
        if self.length == 0 {
            return None;
        }
        let idx = if self.head == 0 {
            OBSERVATION_BUFFER_LEN - 1
        } else {
            (self.head - 1) as usize
        };
        Some(&self.entries[idx])
    }

    pub fn get(&self, index: u16) -> &Observation {
        &self.entries[index as usize]
    }
}
