//! Lazy per-witness expand flags. Angular `showFullWitness[vindex]?.[windex]`.
//!
//! Mempool `b7630df3e15896c9cc47d8b0f5031fbd63107411`, merged
//! `36a563f26b83bad3b99728adee976a57a674fcf2`: opening tx details does not
//! pre-build a nested object per input. Toggle uses `entry(vin).or_default()`.
//! Web / Native paint "Show all".

use std::collections::HashMap;

/// Per-input map of witness-index expand flags. Missing keys stay collapsed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShowFullWitness {
    flags: HashMap<usize, HashMap<usize, bool>>,
}

impl ShowFullWitness {
    pub fn new() -> Self {
        Self::default()
    }

    /// Template `showFullWitness[vindex]?.[windex]`. Missing is collapsed.
    pub fn is_full(&self, vin_index: usize, witness_index: usize) -> bool {
        self.flags
            .get(&vin_index)
            .and_then(|inner| inner.get(&witness_index))
            .copied()
            .unwrap_or(false)
    }

    /// Angular `toggleShowFullWitness`: `this.showFullWitness[vinIndex] ??= {}`.
    pub fn toggle(&mut self, vin_index: usize, witness_index: usize) {
        let inner = self.flags.entry(vin_index).or_default();
        let flag = inner.entry(witness_index).or_insert(false);
        *flag = !*flag;
    }

    /// Closing details resets the map. Opening does not pre-fill it.
    pub fn clear(&mut self) {
        self.flags.clear();
    }

    /// How many vin maps exist. Opening details must leave this at zero.
    pub fn allocated_vins(&self) -> usize {
        self.flags.len()
    }

    pub fn is_empty(&self) -> bool {
        self.flags.is_empty()
    }
}
