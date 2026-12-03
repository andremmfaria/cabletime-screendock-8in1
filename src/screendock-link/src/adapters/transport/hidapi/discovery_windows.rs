//! Device discovery on Windows: matching this dock's MI_00/MI_01 HID device interfaces out of
//! the system's HID device interface list, the Windows equivalent of
//! `adapters::transport::discovery`'s sysfs walk. `device_windows::enumerate_dock_devices`
//! already parses the vendor ID, product ID and USB interface number out of each device path,
//! so [`resolve_from_devices`] only has to apply the matching rule - the same rule
//! `discovery::discover_with_ids` applies to sysfs attributes, kept as a pure function over a
//! device list so it is exercised in tests with a fixed list, without a real Windows host.
//! [`resolve_configured`] is the only piece that calls the real enumeration.

use super::types::HidDeviceInfo;
use crate::adapters::transport::types::{
    DeviceIds, DiscoveryError, MI00_INTERFACE_NUMBER, MI01_INTERFACE_NUMBER,
};

/// Device interface paths for the dock's two HID collections. Each path is opened directly by
/// [`WindowsHidOpener`](super::device_windows::WindowsHidOpener); unlike `Mi00Path`/`Mi01Path`
/// there is no device-node file on disk to check for existence ahead of opening it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockHidPaths {
    pub mi00: String,
    pub mi01: String,
}

fn parse_hex(hex: &str) -> Option<u16> {
    u16::from_str_radix(hex, 16).ok()
}

/// Applies the matching rule to an already-enumerated device list: a device's numeric vendor
/// and product ID must equal `ids`, and its parsed USB interface number selects MI_00 or
/// MI_01. `ids` is expected to already be normalized (via [`DeviceIds::from_config`] or
/// [`DeviceIds::default`]); malformed hex in it is reported the same way an unmatched vendor id
/// would be, since by the time a `DeviceIds` exists it has already passed that check once.
pub fn resolve_from_devices(
    ids: &DeviceIds,
    devices: &[HidDeviceInfo],
) -> Result<DockHidPaths, DiscoveryError> {
    let vendor = parse_hex(ids.vendor_hex()).ok_or_else(|| DiscoveryError::InvalidDeviceId {
        field: "vendor_id_hex",
        value: ids.vendor_hex().to_string(),
    })?;
    let product = parse_hex(ids.product_hex()).ok_or_else(|| DiscoveryError::InvalidDeviceId {
        field: "product_id_hex",
        value: ids.product_hex().to_string(),
    })?;

    let mut mi00: Option<String> = None;
    let mut mi01: Option<String> = None;
    for info in devices {
        if info.vendor_id != vendor || info.product_id != product {
            continue;
        }
        match info.interface_number {
            n if n == i32::from(MI00_INTERFACE_NUMBER) => mi00 = Some(info.path.clone()),
            n if n == i32::from(MI01_INTERFACE_NUMBER) => mi01 = Some(info.path.clone()),
            _ => {} // Audio, mass storage or anything else sharing the VID/PID: not our concern.
        }
    }

    match (mi00, mi01) {
        (Some(mi00), Some(mi01)) => Ok(DockHidPaths { mi00, mi01 }),
        (None, Some(_)) => Err(DiscoveryError::Mi00NotFound),
        (Some(_), None) => Err(DiscoveryError::Mi01NotFound),
        (None, None) => Err(DiscoveryError::NoDockInterfacesFound),
    }
}

/// Resolves the dock's device interface paths against the real system's HID enumeration,
/// matching the vendor/product IDs from the `[device]` config section. Not tested on its own
/// beyond [`resolve_from_devices`]'s logic, since exercising it needs a real Windows host.
#[cfg(windows)]
pub fn resolve_configured(ids: &DeviceIds) -> Result<DockHidPaths, DiscoveryError> {
    let devices = super::device_windows::enumerate_dock_devices()
        .map_err(|source| DiscoveryError::EnumerationFailed(source.to_string()))?;
    resolve_from_devices(ids, &devices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(vendor_id: u16, product_id: u16, interface_number: i32, path: &str) -> HidDeviceInfo {
        HidDeviceInfo {
            vendor_id,
            product_id,
            interface_number,
            path: path.to_string(),
        }
    }

    fn dock_devices() -> Vec<HidDeviceInfo> {
        vec![
            device(0x1de1, 0xf201, 0, r"\\?\HID#VID_1DE1&PID_F201&MI_00#1"),
            device(0x1de1, 0xf201, 1, r"\\?\HID#VID_1DE1&PID_F201&MI_01#1"),
            device(0x1de1, 0xf201, 2, r"\\?\HID#VID_1DE1&PID_F201&MI_02#1"),
            // An unrelated vendor HID device also on interface 0: must never be mistaken for
            // MI_00, proving the vendor/product cross-check actually matters.
            device(0x046d, 0xc52b, 0, r"\\?\HID#VID_046D&PID_C52B&MI_00#1"),
        ]
    }

    #[test]
    fn resolves_mi00_and_mi01_and_ignores_unrelated_vendor_device() {
        let result = resolve_from_devices(&DeviceIds::default(), &dock_devices()).unwrap();
        assert_eq!(result.mi00, r"\\?\HID#VID_1DE1&PID_F201&MI_00#1");
        assert_eq!(result.mi01, r"\\?\HID#VID_1DE1&PID_F201&MI_01#1");
    }

    #[test]
    fn reports_mi01_not_found_when_only_mi00_present() {
        let devices: Vec<_> = dock_devices()
            .into_iter()
            .filter(|d| d.interface_number != 1)
            .collect();
        let err = resolve_from_devices(&DeviceIds::default(), &devices).unwrap_err();
        assert!(matches!(err, DiscoveryError::Mi01NotFound));
    }

    #[test]
    fn reports_no_dock_interfaces_found_on_an_empty_list() {
        let err = resolve_from_devices(&DeviceIds::default(), &[]).unwrap_err();
        assert!(matches!(err, DiscoveryError::NoDockInterfacesFound));
    }

    #[test]
    fn id_override_selects_a_different_device() {
        let ids = DeviceIds::from_config(&crate::utils::config::DeviceConfig {
            vendor_id_hex: "046D".into(),
            product_id_hex: "0xc52b".into(),
        })
        .unwrap();
        // The unrelated device only has interface 0, so matching it must report a missing MI_01
        // instead of resolving the dock.
        let err = resolve_from_devices(&ids, &dock_devices()).unwrap_err();
        assert!(matches!(err, DiscoveryError::Mi01NotFound));
    }
}
