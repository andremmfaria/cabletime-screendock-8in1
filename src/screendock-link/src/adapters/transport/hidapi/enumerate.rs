//! Enumeration filter: picks the dock's MI_00 and MI_01 paths out of a HID device list by
//! vendor and product ID and USB interface number. This is the hidapi-style equivalent of
//! `adapters::transport::discovery`, which does the same match against sysfs; it shares the
//! vendor/product ID validation, the interface number constants and the result/error shape
//! with that module rather than defining its own.

use super::types::HidDeviceInfo;
use crate::adapters::transport::types::{
    DeviceIds, DiscoveryError, MI00_INTERFACE_NUMBER, MI01_INTERFACE_NUMBER,
};

/// The dock's MI_00 and MI_01 device paths, resolved from a HID device list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidapiPaths {
    pub mi00: String,
    pub mi01: String,
}

fn parse_hex_u16(field: &'static str, value: &str) -> Result<u16, DiscoveryError> {
    u16::from_str_radix(value, 16).map_err(|_| DiscoveryError::InvalidDeviceId {
        field,
        value: value.to_string(),
    })
}

/// Walks `devices`, matching `ids`' vendor and product IDs, and sorts interface 0 into MI_00
/// and interface 1 into MI_01 - the same matching rule
/// `adapters::transport::discovery::discover_with_ids` applies to sysfs entries, applied here to
/// a HID device list instead.
pub fn select_by_ids(
    devices: &[HidDeviceInfo],
    ids: &DeviceIds,
) -> Result<HidapiPaths, DiscoveryError> {
    let vendor = parse_hex_u16("vendor_id_hex", &ids.vendor)?;
    let product = parse_hex_u16("product_id_hex", &ids.product)?;

    let mut mi00: Option<String> = None;
    let mut mi01: Option<String> = None;
    for device in devices {
        if device.vendor_id != vendor || device.product_id != product {
            // A real device elsewhere on the (simulated) host, just not this one - the VID/PID
            // cross-check is what keeps an unrelated vendor HID device from being mistaken for
            // the dock, same reasoning as the sysfs discovery module.
            continue;
        }
        match device.interface_number {
            n if n == i32::from(MI00_INTERFACE_NUMBER) => mi00 = Some(device.path.clone()),
            n if n == i32::from(MI01_INTERFACE_NUMBER) => mi01 = Some(device.path.clone()),
            _ => {} // MI_02 (Audio), MI_04 (Mass Storage) or anything else: not our concern.
        }
    }

    match (mi00, mi01) {
        (Some(mi00), Some(mi01)) => Ok(HidapiPaths { mi00, mi01 }),
        (None, Some(_)) => Err(DiscoveryError::Mi00NotFound),
        (Some(_), None) => Err(DiscoveryError::Mi01NotFound),
        (None, None) => Err(DiscoveryError::NoDockInterfacesFound),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dock_device(interface_number: i32, path: &str) -> HidDeviceInfo {
        HidDeviceInfo {
            vendor_id: 0x1de1,
            product_id: 0xf201,
            interface_number,
            path: path.to_string(),
        }
    }

    fn other_device(interface_number: i32, path: &str) -> HidDeviceInfo {
        HidDeviceInfo {
            vendor_id: 0x046d,
            product_id: 0xc52b,
            interface_number,
            path: path.to_string(),
        }
    }

    #[test]
    fn resolves_mi00_and_mi01_and_ignores_an_unrelated_vendor_device() {
        let devices = vec![
            dock_device(0, r"\\?\HID#VID_1DE1&PID_F201&MI_00#1"),
            dock_device(1, r"\\?\HID#VID_1DE1&PID_F201&MI_01#2"),
            dock_device(2, r"\\?\HID#VID_1DE1&PID_F201&MI_02#3"),
            other_device(0, r"\\?\HID#VID_046D&PID_C52B&MI_00#4"),
        ];

        let paths = select_by_ids(&devices, &DeviceIds::default()).unwrap();
        assert_eq!(paths.mi00, r"\\?\HID#VID_1DE1&PID_F201&MI_00#1");
        assert_eq!(paths.mi01, r"\\?\HID#VID_1DE1&PID_F201&MI_01#2");
    }

    #[test]
    fn reports_mi01_not_found_when_only_mi00_is_present() {
        let devices = vec![dock_device(0, r"\\?\HID#VID_1DE1&PID_F201&MI_00#1")];
        let err = select_by_ids(&devices, &DeviceIds::default()).unwrap_err();
        assert!(matches!(err, DiscoveryError::Mi01NotFound));
    }

    #[test]
    fn reports_no_dock_interfaces_found_on_an_empty_list() {
        let err = select_by_ids(&[], &DeviceIds::default()).unwrap_err();
        assert!(matches!(err, DiscoveryError::NoDockInterfacesFound));
    }

    #[test]
    fn an_unrelated_vendor_device_on_interface_zero_never_resolves_as_mi00() {
        let devices = vec![other_device(0, r"\\?\HID#VID_046D&PID_C52B&MI_00#1")];
        let err = select_by_ids(&devices, &DeviceIds::default()).unwrap_err();
        assert!(matches!(err, DiscoveryError::NoDockInterfacesFound));
    }
}
