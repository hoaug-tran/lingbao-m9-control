// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_NAME_CHARS: usize = 48;
const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
const LOG_FILE: &str = "app.log";
const CRASH_FILE: &str = "crash.log";
const MAX_EVENTS: usize = 512;
const MAX_MESSAGE_CHARS: usize = 512;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}", lingbao_i18n::trf!("Could not read or save data. Check permissions and free disk space. {}", .0))]
    Io(#[from] io::Error),
    #[error("{}", lingbao_i18n::trf!("The damaged file was set aside at {}. Check your backup before saving again.", .0.display()))]
    Corrupt(PathBuf),
    #[error("{}", lingbao_i18n::tr("The file is too large. Choose a smaller one, or back up and move the old file."))]
    TooLarge,
    #[error("{}", lingbao_i18n::tr("The data is not valid. Check the format and the values."))]
    Invalid,
    #[error("{}", lingbao_i18n::trf!("That name will not work. Start with a letter or number, use at most {} characters, and avoid system names and special characters.", MAX_NAME_CHARS))]
    Name,
    #[error("{}", lingbao_i18n::tr("That name is taken. Choose another one or update the saved profile."))]
    Exists,
    #[error("{}", lingbao_i18n::tr("File not found. Choose the profile again or check the path."))]
    Missing,
    #[error("{}", lingbao_i18n::tr("This profile version is not supported. Update the app."))]
    Version,
}

/// Names are both Windows file stems and unquoted, spreadsheet-safe CSV fields.
pub fn valid_name(name: &str) -> bool {
    if !name.starts_with(char::is_alphanumeric)
        || name.ends_with([' ', '.'])
        || name.chars().count() > MAX_NAME_CHARS
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.' | '(' | ')' | '\u{0300}'..='\u{036f}'))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !matches!(
            stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")),
            Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        )
}

pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
    let file = match File::open(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(StoreError::TooLarge);
    }
    Ok(Some(bytes))
}

fn sibling(path: &Path, extension: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    path.with_added_extension(format!("{}-{}.{extension}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

// std::fs::rename replaces existing files. Imports and exports must never do that.
#[cfg(windows)]
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let from = wide(from);
    let to = wide(to);
    if from[..from.len() - 1].contains(&0) || to[..to.len() - 1].contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: both buffers are NUL-terminated UTF-16, live until this synchronous call returns.
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?;
    fs::remove_file(from)
}

pub(crate) fn quarantine(path: &Path) -> StoreError {
    let aside = sibling(path, "corrupt");
    match move_new(path, &aside) {
        Ok(()) => StoreError::Corrupt(aside),
        Err(e) => StoreError::Io(e),
    }
}

pub(crate) fn replace(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_atomic(path, bytes, |from, to| fs::rename(from, to))
}

pub(crate) fn create(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_atomic(path, bytes, move_new)
}

fn write_atomic(path: &Path, bytes: &[u8], publish: fn(&Path, &Path) -> io::Result<()>) -> Result<(), StoreError> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(StoreError::TooLarge);
    }
    fs::create_dir_all(path.parent().ok_or(StoreError::Invalid)?)?;
    let temp = sibling(path, "tmp");
    let mut file = File::create_new(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        publish(&temp, path)
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(if error.kind() == io::ErrorKind::AlreadyExists {
            StoreError::Exists
        } else {
            error.into()
        });
    }
    Ok(())
}

/// Keeps the last crash only.
pub fn save_crash(dir: &Path, report: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(CRASH_FILE);
    fs::write(&path, report)?;
    Ok(path)
}

/// Newest first. One Unix timestamp, tab and single-line message per record.
pub fn recent_log(dir: &Path) -> Result<Vec<String>, StoreError> {
    let path = dir.join(LOG_FILE);
    let Some(bytes) = read(&path)? else {
        return Ok(Vec::new());
    };
    let log = std::str::from_utf8(&bytes).map_err(|_| quarantine(&path))?;
    let mut entries = Vec::new();
    for line in log.lines().rev().take(MAX_EVENTS) {
        let Some((at, message)) = line.split_once('\t') else {
            return Err(quarantine(&path));
        };
        if at.parse::<u64>().is_err() || message.chars().count() > MAX_MESSAGE_CHARS || message.contains(char::is_control) {
            return Err(quarantine(&path));
        }
        entries.push(line.to_owned());
    }
    Ok(entries)
}

pub fn log_event(dir: &Path, at: u64, message: &str) -> Result<(), StoreError> {
    let (mut entries, warning) = match recent_log(dir) {
        Ok(entries) => (entries, None),
        Err(error @ StoreError::Corrupt(_)) => (Vec::new(), Some(error)),
        Err(error) => return Err(error),
    };
    entries.truncate(MAX_EVENTS - 1);
    entries.reverse();
    let message = message
        .chars()
        .take(MAX_MESSAGE_CHARS)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>();
    entries.push(format!("{at}\t{message}"));
    replace(&dir.join(LOG_FILE), entries.join("\n").as_bytes())?;
    warning.map_or(Ok(()), Err)
}
