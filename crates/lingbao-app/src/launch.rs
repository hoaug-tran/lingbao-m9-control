// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Command line options.
use crate::state::Page;
use lingbao_core::ThemeChoice;
use lingbao_device::Snapshot;
use lingbao_i18n::{Language, tr};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::PathBuf,
};

const DATA_FOLDER: &str = "LingBaoControl";
const DEMO_FOLDER: &str = "LingBaoControl-demo";
const MAX_PREVIEW_BYTES: u64 = 64 * 1024;

pub struct Launch {
    pub dir: PathBuf,
    /// A made-up mouse to show instead of a real one.
    pub preview: Option<Snapshot>,
    pub hidden: bool,
    /// Ask the running copy to quit, then exit. The installer uses this.
    pub quit: bool,
    pub page: Page,
    pub theme: Option<ThemeChoice>,
    pub language: Option<Language>,
}

impl Launch {
    pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Self, String> {
        let data = env::var_os("APPDATA").ok_or(tr("The Windows data folder was not found."))?;
        let mut launch = Self {
            dir: PathBuf::from(data).join(DATA_FOLDER),
            preview: None,
            hidden: false,
            quit: false,
            page: Page::Buttons,
            theme: None,
            language: None,
        };
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--tray") => launch.hidden = true,
                Some("--quit") => launch.quit = true,
                Some("--page") => launch.page = page(args.next()).ok_or(tr("Use --page <1..6>."))?,
                Some("--theme") => launch.theme = Some(theme(args.next()).ok_or(tr("Use --theme light or dark."))?),
                Some("--lang") => launch.language = Some(language(args.next()).ok_or(tr("Use --lang en, vi or zh."))?),
                Some("--preview") => {
                    let file = args.next_if(|next| !next.to_string_lossy().starts_with("--"));
                    launch.preview = Some(file.map_or_else(demo, |path| read_snapshot(&path))?);
                    launch.dir = env::temp_dir().join(DEMO_FOLDER);
                }
                _ => return Err(tr("Use --tray, --quit, --page, --theme, --lang or --preview.").into()),
            }
        }
        Ok(launch)
    }
}

fn page(value: Option<OsString>) -> Option<Page> {
    let number: usize = value?.to_str()?.parse().ok()?;
    Page::ALL.get(number.checked_sub(1)?).copied()
}

fn theme(value: Option<OsString>) -> Option<ThemeChoice> {
    match value?.to_str()? {
        "light" => Some(ThemeChoice::Light),
        "dark" => Some(ThemeChoice::Dark),
        _ => None,
    }
}

fn language(value: Option<OsString>) -> Option<Language> {
    let code = value?;
    Language::ALL.into_iter().find(|language| code == language.code())
}

fn demo() -> Result<Snapshot, String> {
    let fake = lingbao_device::FakeTransport::captured();
    let mut snapshot = Snapshot {
        kind: Some(lingbao_device::LinkKind::Wireless),
        receiver_present: true,
        battery: Some(fake.battery),
        ..Default::default()
    };
    snapshot.set_settings(fake.raw).map_err(|e| e.to_string())?;
    Ok(snapshot)
}

fn read_snapshot(path: &OsStr) -> Result<Snapshot, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_PREVIEW_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(tr("The demo file is too large.").into());
    }
    let snapshot: Snapshot = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if snapshot.battery.is_some_and(|battery| battery.percent > 100) {
        return Err(tr("The battery percentage is not valid.").into());
    }
    if let Some(config) = snapshot.config {
        config.validate().map_err(|e| e.to_string())?;
    }
    for key in snapshot.keys.iter().flatten().flatten() {
        key.validate().map_err(|e| e.to_string())?;
    }
    if let Some(raw) = &snapshot.raw {
        raw.decode().map_err(|e| e.to_string())?;
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Launch, String> {
        Launch::parse(line.split_whitespace().map(OsString::from))
    }

    #[test]
    fn reads_every_option() {
        let launch = parse("--tray --page 4 --theme dark --lang zh").unwrap();
        assert!(launch.hidden && !launch.quit && launch.preview.is_none());
        assert!(launch.page == Page::Battery && launch.theme == Some(ThemeChoice::Dark));
        assert_eq!(launch.language, Some(Language::Chinese));
        assert!(launch.dir.ends_with(DATA_FOLDER));
        let demo = parse("--preview --page 1").unwrap();
        assert!(demo.preview.is_some() && demo.dir.ends_with(DEMO_FOLDER));
        assert!(parse("--quit").unwrap().quit);
    }

    #[test]
    fn rejects_bad_values() {
        for line in [
            "--page",
            "--page 0",
            "--page 7",
            "--theme blue",
            "--lang",
            "--lang fr",
            "--preview missing.json",
            "extra",
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
}
