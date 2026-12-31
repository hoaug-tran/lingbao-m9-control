// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

use lingbao_device::{VENDOR_ID, WIRED_PID, WIRELESS_PID, vendor_running};
use lingbao_i18n::tr;
use std::ptr::null_mut;
use windows_sys::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::{DEVPROPKEY, ERROR_SUCCESS, LocalFree},
        System::Power::{PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex},
    },
    core::{GUID, w},
};

const MAX_LIST_UNITS: u32 = 1 << 20;
const MAX_PROPERTY_BYTES: u32 = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HungDevice {
    Receiver,
    Wired,
}
impl HungDevice {
    pub fn title(self) -> &'static str {
        match self {
            Self::Receiver => tr("The receiver is frozen"),
            Self::Wired => tr("The mouse is frozen"),
        }
    }
    pub fn advice(self) -> &'static str {
        match self {
            Self::Receiver => tr("Unplug the receiver and plug it in again."),
            Self::Wired => tr("Unplug the cable and plug it in again."),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct SystemInfo {
    pub vendor_running: Option<bool>,
    pub suspend_ac: Option<bool>,
    pub suspend_dc: Option<bool>,
    pub hub: Option<bool>,
    pub hung: Option<HungDevice>,
}

impl SystemInfo {
    pub fn read() -> Self {
        let (suspend_ac, suspend_dc) = suspend_settings();
        let nodes = usb_nodes();
        Self {
            vendor_running: vendor_running().ok(),
            suspend_ac,
            suspend_dc,
            hub: nodes.as_ref().and_then(|nodes| receiver_hub(nodes)),
            hung: nodes.as_ref().and_then(|nodes| hung_device(nodes)),
        }
    }
}

fn suspend_settings() -> (Option<bool>, Option<bool>) {
    // powercfg /qh SCHEME_CURRENT: USB settings, USB selective suspend setting.
    const USB: GUID = GUID::from_u128(0x2a737441_1930_4402_8d77_b2bebba308a3);
    const SUSPEND: GUID = GUID::from_u128(0x48e6b7a6_50f5_4782_a5d4_53bb8f07e226);
    let mut scheme = null_mut();
    let (mut ac, mut dc) = (0, 0);
    let decode = |status, value| (status == ERROR_SUCCESS && value <= 1).then_some(value == 1);
    unsafe {
        if PowerGetActiveScheme(null_mut(), &mut scheme) != ERROR_SUCCESS || scheme.is_null() {
            return (None, None);
        }
        let ac_status = PowerReadACValueIndex(null_mut(), scheme, &USB, &SUSPEND, &mut ac);
        let dc_status = PowerReadDCValueIndex(null_mut(), scheme, &USB, &SUSPEND, &mut dc);
        LocalFree(scheme.cast());
        (decode(ac_status, ac), decode(dc_status, dc))
    }
}

struct UsbNode {
    id: String,
    parent: Option<String>,
    address: Option<u32>,
    last_arrival: Option<u64>,
    paths: Option<Vec<String>>,
    present: bool,
    problem: Option<u32>,
}

fn device_kind(id: &str) -> Option<HungDevice> {
    // The physical USB node is distinct from its composite interface nodes.
    if id.starts_with(&format!("USB\\VID_{VENDOR_ID:04X}&PID_{WIRELESS_PID:04X}\\")) {
        Some(HungDevice::Receiver)
    } else if id.starts_with(&format!("USB\\VID_{VENDOR_ID:04X}&PID_{WIRED_PID:04X}\\")) {
        Some(HungDevice::Wired)
    } else {
        None
    }
}

fn hung_device(nodes: &[UsbNode]) -> Option<HungDevice> {
    if nodes.iter().any(|n| n.present && device_kind(&n.id) == Some(HungDevice::Receiver)) {
        return None;
    }
    let mut found = None;
    let mut ambiguous = false;
    for failed in nodes
        .iter()
        .filter(|n| n.present && n.id.starts_with("USB\\VID_0000&PID_0002\\") && n.problem == Some(CM_PROB_FAILED_POST_START))
    {
        let (Some(parent), Some(address)) = (&failed.parent, failed.address) else {
            continue;
        };
        for remembered in nodes.iter().filter(|n| !n.present) {
            let Some(kind) = device_kind(&remembered.id) else { continue };
            if remembered.parent.as_ref() == Some(parent) && remembered.address == Some(address) {
                match found {
                    None => found = Some((kind, remembered.last_arrival)),
                    Some((_, previous)) if remembered.last_arrival > previous => {
                        found = Some((kind, remembered.last_arrival));
                        ambiguous = false;
                    }
                    Some((previous_kind, previous)) if previous == remembered.last_arrival && previous_kind != kind => ambiguous = true,
                    _ => {}
                }
            }
        }
    }
    found.filter(|_| !ambiguous).map(|(kind, _)| kind)
}

fn receiver_hub(nodes: &[UsbNode]) -> Option<bool> {
    let mut receivers = nodes.iter().filter(|n| n.present && device_kind(&n.id) == Some(HungDevice::Receiver));
    let receiver = receivers.next()?;
    if receivers.next().is_some() {
        return None;
    }
    let paths = receiver.paths.as_ref()?;
    if paths.iter().any(|path| path.starts_with("ACPI(")) {
        return Some(false);
    }
    let parent = receiver.parent.as_ref()?;
    if parent.starts_with("USB\\ROOT_HUB") {
        Some(false)
    } else if parent.starts_with("USB\\VID_") {
        Some(true)
    } else {
        None
    }
}

fn usb_ids(present: bool) -> Option<Vec<Vec<u16>>> {
    let filter = CM_GETIDLIST_FILTER_ENUMERATOR | if present { CM_GETIDLIST_FILTER_PRESENT } else { 0 };
    let mut len = 0;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, w!("USB"), filter) } != CR_SUCCESS || !(1..=MAX_LIST_UNITS).contains(&len) {
        return None;
    }
    let mut ids = vec![0u16; len as usize];
    if unsafe { CM_Get_Device_ID_ListW(w!("USB"), ids.as_mut_ptr(), len, filter) } != CR_SUCCESS {
        return None;
    }
    Some(
        ids.split_inclusive(|&c| c == 0)
            .filter(|id| id.len() > 1 && id.last() == Some(&0))
            .map(Vec::from)
            .collect(),
    )
}

fn property(node: u32, key: &DEVPROPKEY, expected_type: u32) -> Option<Vec<u8>> {
    let (mut kind, mut len) = (0, 0);
    if unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, null_mut(), &mut len, 0) } != CR_BUFFER_SMALL || !(1..=MAX_PROPERTY_BYTES).contains(&len) {
        return None;
    }
    let mut bytes = vec![0u8; len as usize];
    if unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, bytes.as_mut_ptr(), &mut len, 0) } != CR_SUCCESS
        || kind != expected_type
        || len as usize > bytes.len()
    {
        return None;
    }
    bytes.truncate(len as usize);
    Some(bytes)
}

fn strings(bytes: Vec<u8>) -> Option<Vec<String>> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    if units.last() != Some(&0) {
        return None;
    }
    units
        .split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf16(s).ok().map(|s| s.to_ascii_uppercase()))
        .collect()
}

fn usb_nodes() -> Option<Vec<UsbNode>> {
    let present = usb_ids(true)?;
    Some(
        usb_ids(false)?
            .into_iter()
            .filter_map(|id| {
                let mut node = 0;
                if unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_PHANTOM) } != CR_SUCCESS {
                    return None;
                }
                let is_present = present.contains(&id);
                let (mut status, mut problem) = (0, 0);
                let problem = (is_present && unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) } == CR_SUCCESS).then_some(problem);
                let parent = property(node, &DEVPKEY_Device_Parent, DEVPROP_TYPE_STRING)
                    .and_then(strings)
                    .and_then(|mut strings| (strings.len() == 1).then(|| strings.remove(0)));
                let address = property(node, &DEVPKEY_Device_Address, DEVPROP_TYPE_UINT32)
                    .and_then(|bytes| bytes.try_into().ok())
                    .map(u32::from_le_bytes);
                let last_arrival = property(node, &DEVPKEY_Device_LastArrivalDate, DEVPROP_TYPE_FILETIME)
                    .and_then(|bytes| bytes.try_into().ok())
                    .map(u64::from_le_bytes);
                let paths = property(node, &DEVPKEY_Device_LocationPaths, DEVPROP_TYPE_STRING_LIST).and_then(strings);
                Some(UsbNode {
                    id: String::from_utf16_lossy(&id[..id.len() - 1]).to_ascii_uppercase(),
                    parent,
                    address,
                    last_arrival,
                    paths,
                    present: is_present,
                    problem,
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(id: &str, present: bool) -> UsbNode {
        UsbNode {
            id: id.into(),
            parent: Some("USB\\VID_1234&PID_5678\\HUB".into()),
            address: Some(2),
            last_arrival: None,
            paths: Some(vec!["PCIROOT(0)#USBROOT(0)#USB(2)".into()]),
            present,
            problem: present.then_some(CM_PROB_FAILED_POST_START),
        }
    }
    #[test]
    fn hung_requires_exact_failed_port_and_absent_receiver() {
        let mut nodes = vec![node("USB\\VID_320F&PID_22A0\\OLD", false), node("USB\\VID_0000&PID_0002\\FAILED", true)];
        assert_eq!(hung_device(&nodes), Some(HungDevice::Receiver));
        nodes[1].address = Some(3);
        assert_eq!(hung_device(&nodes), None);
        nodes[1].address = Some(2);
        nodes[1].parent = Some("OTHER_HUB".into());
        assert_eq!(hung_device(&nodes), None);
        nodes[1].parent = nodes[0].parent.clone();
        nodes[1].problem = Some(10);
        assert_eq!(hung_device(&nodes), None);
        nodes[1].problem = Some(CM_PROB_FAILED_POST_START);
        nodes[0].present = true;
        assert_eq!(hung_device(&nodes), None);
        nodes[0] = node("USB\\VID_320F&PID_2299\\OLD", false);
        assert_eq!(hung_device(&nodes), Some(HungDevice::Wired));
        nodes.push(node("USB\\VID_320F&PID_22A0\\OLDER", false));
        assert_eq!(hung_device(&nodes), None);
        nodes[0].last_arrival = Some(2);
        nodes[2].last_arrival = Some(1);
        assert_eq!(hung_device(&nodes), Some(HungDevice::Wired));
        nodes[2].last_arrival = Some(3);
        assert_eq!(hung_device(&nodes), Some(HungDevice::Receiver));
        nodes.pop();
        nodes[0].address = None;
        assert_eq!(hung_device(&nodes), None);
    }
    #[test]
    fn acpi_child_port_is_not_external_hub() {
        let mut nodes = vec![node("USB\\VID_320F&PID_22A0\\CURRENT", true)];
        assert_eq!(receiver_hub(&nodes), Some(true));
        nodes[0].paths.as_mut().unwrap().push("ACPI(_SB_)#ACPI(USB0)#USB(2)".into());
        assert_eq!(receiver_hub(&nodes), Some(false));
        nodes[0].paths = None;
        assert_eq!(receiver_hub(&nodes), None);
    }
}
