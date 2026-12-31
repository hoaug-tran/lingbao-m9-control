// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use crate::store::{self, StoreError, valid_name};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs;
use std::path::{Path, PathBuf};

const PROFILE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile<T> {
    version: u32,
    name: String,
    data: T,
}

impl<T> Profile<T> {
    fn encode(&self) -> Result<Vec<u8>, StoreError>
    where
        T: Serialize,
    {
        serde_json::to_vec_pretty(self).map_err(|_| StoreError::Invalid)
    }

    fn read(path: &Path) -> Result<Self, StoreError>
    where
        T: DeserializeOwned,
    {
        let bytes = store::read(path)?.ok_or(StoreError::Missing)?;
        let profile: Self = serde_json::from_slice(&bytes).map_err(|_| StoreError::Invalid)?;
        if profile.version != PROFILE_VERSION {
            return Err(StoreError::Version);
        }
        if !valid_name(&profile.name) {
            return Err(StoreError::Name);
        }
        Ok(profile)
    }
}

#[derive(Clone, Debug)]
pub struct ProfileStore {
    dir: PathBuf,
}

impl ProfileStore {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Self {
            dir: dir.as_ref().join("profiles"),
        }
    }

    fn path(&self, name: &str) -> Result<PathBuf, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::Name);
        }
        Ok(self.dir.join(format!("{name}.json")))
    }

    pub fn list(&self) -> Result<Vec<String>, StoreError> {
        let entries = match fs::read_dir(&self.dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            result => result?,
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && let Some(name) = entry.file_name().to_str().and_then(|s| s.strip_suffix(".json"))
                && valid_name(name)
            {
                names.push(name.to_owned());
            }
        }
        names.sort_by_cached_key(|name| name.to_lowercase());
        Ok(names)
    }

    pub fn save(&self, name: &str, data: &impl Serialize) -> Result<(), StoreError> {
        let profile = Profile {
            version: PROFILE_VERSION,
            name: name.into(),
            data,
        };
        store::create(&self.path(name)?, &profile.encode()?)
    }

    pub fn update(&self, name: &str, data: &impl Serialize) -> Result<(), StoreError> {
        self.load::<serde_json::Value>(name)?;
        let profile = Profile {
            version: PROFILE_VERSION,
            name: name.into(),
            data,
        };
        store::replace(&self.path(name)?, &profile.encode()?)
    }

    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Result<T, StoreError> {
        let path = self.path(name)?;
        match Profile::read(&path) {
            Ok(profile) if profile.name == name => Ok(profile.data),
            Ok(_) | Err(StoreError::Name | StoreError::Invalid) => Err(store::quarantine(&path)),
            Err(error) => Err(error),
        }
    }

    pub fn delete(&self, name: &str) -> Result<(), StoreError> {
        self.load::<serde_json::Value>(name)?;
        fs::remove_file(self.path(name)?)?;
        Ok(())
    }
    pub fn rename(&self, name: &str, next: &str) -> Result<(), StoreError> {
        let data = self.load::<serde_json::Value>(name)?;
        self.save(next, &data)?;
        // Keep both copies if removal fails; never risk deleting the only good copy.
        fs::remove_file(self.path(name)?)?;
        Ok(())
    }

    pub fn import<T: DeserializeOwned + Serialize>(&self, file: &Path) -> Result<String, StoreError> {
        // Never quarantine a file selected outside our store.
        let profile = Profile::<T>::read(file)?;
        self.save(&profile.name, &profile.data)?;
        Ok(profile.name)
    }

    pub fn export<T: DeserializeOwned + Serialize>(&self, name: &str, file: &Path) -> Result<(), StoreError> {
        let profile = Profile {
            version: PROFILE_VERSION,
            name: name.into(),
            data: self.load::<T>(name)?,
        };
        store::create(file, &profile.encode()?)
    }
}
