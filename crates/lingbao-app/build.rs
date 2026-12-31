// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    let part = |name: &str| std::env::var(format!("CARGO_PKG_VERSION_{name}")).expect("Cargo sets the version");
    let numbers = format!("VERSION_NUMBERS={},{},{},0", part("MAJOR"), part("MINOR"), part("PATCH"));
    let text = format!("VERSION_TEXT=\"{}\"", env!("CARGO_PKG_VERSION"));
    embed_resource::compile("app.rc", [numbers, text])
        .manifest_required()
        .expect("the icon and version information must compile");
}
