// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! Asks GitHub for the newest release. Nothing is downloaded or installed.
use crate::about;
use lingbao_i18n::{tr, trf};
use serde::Deserialize;
use std::{
    ffi::c_void,
    io,
    ptr::{null, null_mut},
};
use windows_sys::{Win32::Networking::WinHttp::*, core::w};

const HTTPS_SITE: &str = "https://github.com";
const TIMEOUT_MS: i32 = 10_000;
const HTTP_OK: u32 = 200;
const HTTP_NOT_FOUND: u32 = 404;
const MAX_REPLY_BYTES: usize = 512 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> io::Result<Self> {
        if raw.is_null() { Err(io::Error::last_os_error()) } else { Ok(Self(raw)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check(result: i32) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The newer version, or `None` when this one is current.
pub fn newer_version() -> io::Result<Option<String>> {
    let release = latest_release()?;
    let latest = release.as_deref().map(|tag| tag.trim_start_matches('v'));
    Ok(latest.filter(|latest| is_newer(latest, about::VERSION)).map(Into::into))
}

fn latest_release() -> io::Result<Option<String>> {
    let repository = about::REPOSITORY.trim_start_matches(HTTPS_SITE);
    let agent = wide(&format!("LingBaoControl/{}", about::VERSION));
    let path = wide(&format!("/repos{repository}/releases/latest"));
    unsafe {
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        check(WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS))?;
        let server = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        check(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        match status(&request)? {
            HTTP_OK => {}
            HTTP_NOT_FOUND => return Ok(None),
            code => return Err(io::Error::other(trf!("GitHub answered with code {}.", code))),
        }
        let release: Release = serde_json::from_slice(&body(&request)?)?;
        Ok(Some(release.tag_name))
    }
}

fn status(request: &Handle) -> io::Result<u32> {
    let (mut code, mut size) = (0u32, size_of::<u32>() as u32);
    let query = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
    check(unsafe { WinHttpQueryHeaders(request.0, query, null(), (&raw mut code).cast(), &mut size, null_mut()) })?;
    Ok(code)
}

fn body(request: &Handle) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8 * 1024];
    loop {
        let mut read = 0;
        check(unsafe { WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read) })?;
        if read == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk[..read as usize]);
        if bytes.len() > MAX_REPLY_BYTES {
            return Err(io::Error::other(tr("The reply from GitHub is too large.")));
        }
    }
}

fn is_newer(candidate: &str, current: &str) -> bool {
    let numbers = |version: &str| -> Option<[u32; 3]> {
        let parts: Vec<u32> = version.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
        parts.try_into().ok()
    };
    matches!((numbers(candidate), numbers(current)), (Some(new), Some(old)) if new > old)
}

#[test]
fn only_a_higher_plain_version_is_newer() {
    assert!(is_newer("0.1.1", "0.1.0") && is_newer("0.10.0", "0.9.9") && is_newer("1.0.0", "0.9.0"));
    for other in ["0.1.0", "0.0.9", "0.2", "0.2.0-beta", "", "next"] {
        assert!(!is_newer(other, "0.1.0"), "{other}");
    }
    assert!(about::REPOSITORY.starts_with(HTTPS_SITE));
}

#[test]
#[ignore = "needs the internet"]
fn asks_github() {
    newer_version().unwrap();
}
