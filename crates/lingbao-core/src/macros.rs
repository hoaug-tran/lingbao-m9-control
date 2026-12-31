// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::store::{self, StoreError};
use lingbao_protocol::{MAX_EVENTS, MacroEvent};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_LIBRARY_MACROS: usize = u8::MAX as usize;
const CONFLICT_NAME_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequence {
    pub name: String,
    pub events: Vec<MacroEvent>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MacroLibrary {
    pub sequences: Vec<Sequence>,
    pub uploaded: Vec<Sequence>,
    pub upload_pending: bool,
}

impl MacroLibrary {
    fn validate(&self) -> Result<(), StoreError> {
        for list in [&self.sequences, &self.uploaded] {
            if list.len() > MAX_LIBRARY_MACROS {
                return Err(StoreError::Invalid);
            }
            for (i, seq) in list.iter().enumerate() {
                if !store::valid_name(&seq.name) || seq.events.len() > MAX_EVENTS || list[..i].iter().any(|s| s.name.eq_ignore_ascii_case(&seq.name)) {
                    return Err(StoreError::Invalid);
                }
                for event in &seq.events {
                    event.validate().map_err(|_| StoreError::Invalid)?;
                }
            }
        }
        Ok(())
    }
    pub fn load(dir: &Path) -> Result<Self, StoreError> {
        let path = dir.join("macros.json");
        let Some(bytes) = store::read(&path)? else {
            return Ok(Self::default());
        };
        let mut library: Self = serde_json::from_slice(&bytes).map_err(|_| store::quarantine(&path))?;
        library.validate().map_err(|_| store::quarantine(&path))?;
        if library.upload_pending {
            library.uploaded.clear();
        }
        for seq in library.uploaded.clone() {
            if !library.sequences.iter().any(|s| s.name.eq_ignore_ascii_case(&seq.name)) {
                library.merge(&seq)?;
            }
        }
        Ok(library)
    }
    pub fn save(&self, dir: &Path) -> Result<(), StoreError> {
        self.validate()?;
        store::replace(&dir.join("macros.json"), &serde_json::to_vec_pretty(self).map_err(|_| StoreError::Invalid)?)
    }
    pub fn merge(&mut self, seq: &Sequence) -> Result<usize, StoreError> {
        if let Some(i) = self
            .sequences
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&seq.name) && s.events == seq.events)
        {
            return Ok(i);
        }
        if self.sequences.len() >= MAX_LIBRARY_MACROS {
            return Err(StoreError::TooLarge);
        }
        let mut copy = seq.clone();
        let mut suffix = 2;
        while self.sequences.iter().any(|s| s.name.eq_ignore_ascii_case(&copy.name)) {
            copy.name = format!("{} ({suffix})", seq.name.chars().take(CONFLICT_NAME_CHARS).collect::<String>());
            suffix += 1;
        }
        self.sequences.push(copy);
        Ok(self.sequences.len() - 1)
    }
}
