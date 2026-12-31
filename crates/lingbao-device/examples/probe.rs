// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Read-only M9 Pro Max probe. A snapshot can be replayed without a HID device.
use lingbao_device::probe;
use std::{env, error::Error, fs, io::Write, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let destination = match args.as_slice() {
        [] => None,
        [option, path] if option == "--snapshot" => Some(PathBuf::from(path)),
        _ => return Err("Usage: probe [--snapshot <path>]".into()),
    };
    let snapshot = probe()?;
    if let Some(kind) = snapshot.kind {
        println!("PID {:04X}, {kind:?}", kind.pid());
    }
    if let Some(battery) = snapshot.battery {
        println!("Battery {}%, {:?}", battery.percent, battery.state);
    }
    if let Some(raw) = &snapshot.raw {
        println!(
            "03 {:02X?}\n05 [{}] {:02X?}\n07 {:02X?}\n08 {:02X?}",
            raw.descriptor, raw.selector, raw.config, raw.reference, raw.current
        );
        println!("{:#?}\n{:#?}", snapshot.config, snapshot.keys);
    }
    if let Some(error) = &snapshot.error {
        eprintln!("{error}");
    }
    if let Some(path) = destination {
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&temp)?;
        let save = (|| -> Result<(), Box<dyn Error>> {
            file.write_all(&serde_json::to_vec_pretty(&snapshot)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, &path)?;
            Ok(())
        })();
        if save.is_err() {
            let _ = fs::remove_file(&temp);
        }
        save?;
    }
    if snapshot.battery.is_none() || snapshot.raw.is_none() {
        return Err("Battery or settings could not be read. Check the connection.".into());
    }
    Ok(())
}
