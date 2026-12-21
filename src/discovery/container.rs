//! Group HID collections without storing or exporting paths or serial numbers.
use windows::{
    core::{GUID, HSTRING, PCWSTR},
    Win32::Devices::{DeviceAndDriverInstallation::*, Properties::*},
};

pub fn id(info: &hidapi::DeviceInfo) -> Option<GUID> {
    let path = HSTRING::from(info.path().to_str().ok()?);
    let mut name = [0u16; 256];
    let mut size = size_of_val(&name) as u32;
    let mut kind = DEVPROPTYPE::default();
    let mut node = 0;
    let mut guid = GUID::zeroed();
    // The configuration manager writes at most the specified number of bytes.
    // The device instance ID must be a NUL-terminated UTF-16 string.
    unsafe {
        if CM_Get_Device_Interface_PropertyW(
            &path,
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            Some(name.as_mut_ptr().cast()),
            &mut size,
            0,
        ) != CR_SUCCESS
            || kind != DEVPROP_TYPE_STRING
            || !name.contains(&0)
            || CM_Locate_DevNodeW(&mut node, PCWSTR(name.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
                != CR_SUCCESS
        {
            return None;
        }
        size = size_of::<GUID>() as u32;
        if CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_ContainerId,
            &mut kind,
            Some((&raw mut guid).cast()),
            &mut size,
            0,
        ) != CR_SUCCESS
            || kind != DEVPROP_TYPE_GUID
            || size as usize != size_of::<GUID>()
        {
            return None;
        }
    }
    (guid != GUID::zeroed()).then_some(guid)
}
