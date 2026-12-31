// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::alerts::HYSTERESIS;
use crate::store::{self, StoreError, valid_name};
use lingbao_i18n::Language;
use serde::{Deserialize, Serialize};
use std::path::Path;

const SETTINGS_FILE: &str = "settings.json";
const DEFAULT_LOW: u8 = 20;
const DEFAULT_FULL: u8 = 100;
pub const MAX_CELLS: usize = 32;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

/// Shell colors the mouse is sold in. The mouse does not report its own.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum MouseColor {
    #[default]
    Black,
    White,
    Red,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub low: u8,
    pub full: u8,
    pub notifications: bool,
    pub autostart: bool,
    pub theme: ThemeChoice,
    pub language: Language,
    pub mouse_color: MouseColor,
    /// Follows the Windows setting until the user picks.
    pub animations: Option<bool>,
    pub check_updates: bool,
    pub cell: String,
    pub cells: Vec<String>,
    pub cell_tests: std::collections::BTreeMap<String, u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            low: DEFAULT_LOW,
            full: DEFAULT_FULL,
            notifications: true,
            autostart: false,
            theme: ThemeChoice::System,
            language: Language::English,
            mouse_color: MouseColor::Black,
            animations: None,
            check_updates: true,
            cell: "Battery A".into(),
            cells: vec!["Battery A".into(), "Battery B".into()],
            cell_tests: Default::default(),
        }
    }
}

impl Settings {
    fn validate(&self) -> Result<(), StoreError> {
        if self.cells.len() > MAX_CELLS
            || self.cells.iter().any(|name| !valid_name(name))
            || self
                .cells
                .iter()
                .enumerate()
                .any(|(i, n)| self.cells[..i].iter().any(|s| s.eq_ignore_ascii_case(n)))
            || !valid_name(&self.cell)
        {
            return Err(StoreError::Name);
        }
        if self.low == 0 || self.full > 100 || self.low.saturating_add(HYSTERESIS) >= self.full {
            return Err(StoreError::Invalid);
        }
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Self, StoreError> {
        let path = dir.join(SETTINGS_FILE);
        let Some(bytes) = store::read(&path)? else {
            return Ok(Self::default());
        };
        let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| store::quarantine(&path))?;
        let mut value = serde_json::from_value::<Self>(json.clone()).map_err(|_| store::quarantine(&path))?;
        if json.get("cells").is_none() {
            value.cells = vec![value.cell.clone()];
        }
        value.validate().map_err(|_| store::quarantine(&path))?;
        Ok(value)
    }

    pub fn remove_unused_default_cells(&mut self, history: &crate::History) {
        if !matches!(self.cell.as_str(), "Battery A" | "Battery B") {
            self.cells.retain(|name| {
                !matches!(name.as_str(), "Battery A" | "Battery B")
                    || self.cell_tests.contains_key(name)
                    || history.readings().iter().any(|reading| &reading.cell == name)
            });
        }
        if !self.cells.contains(&self.cell) {
            self.cells.push(self.cell.clone());
        }
    }

    pub fn save(&self, dir: &Path) -> Result<(), StoreError> {
        self.validate()?;
        let json = serde_json::to_vec_pretty(self).map_err(|_| StoreError::Invalid)?;
        store::replace(&dir.join(SETTINGS_FILE), &json)
    }
}
