//! Détection Windows : `GetDriveTypeW` (montage réseau) + `IOCTL_STORAGE_QUERY_PROPERTY` /
//! `StorageDeviceSeekPenaltyProperty` (disque rotatif) — docs/01-risques-cas-limites.md §9.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, GetVolumePathNameW, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;
use windows_sys::Win32::System::IO::DeviceIoControl;

use super::MountKind;

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const STORAGE_DEVICE_SEEK_PENALTY_PROPERTY: u32 = 7;
const PROPERTY_STANDARD_QUERY: u32 = 0;

#[repr(C)]
struct StoragePropertyQuery {
    property_id: u32,
    query_type: u32,
    additional_parameters: [u8; 1],
}

#[repr(C)]
struct DeviceSeekPenaltyDescriptor {
    version: u32,
    size: u32,
    incurs_seek_penalty: u8,
}

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn detect_mount_kind(path: &Path) -> MountKind {
    let Some(volume_root) = volume_root_path(path) else {
        return MountKind::Unknown;
    };

    let drive_type = unsafe { GetDriveTypeW(to_wide(&volume_root).as_ptr()) };
    if drive_type == DRIVE_REMOTE {
        return MountKind::Network;
    }

    match seek_penalty(&volume_root) {
        Some(true) => MountKind::Rotational,
        Some(false) => MountKind::Ssd,
        None => MountKind::Unknown,
    }
}

fn volume_root_path(path: &Path) -> Option<String> {
    let wide_path = to_wide(&path.to_string_lossy());
    let mut buffer = [0u16; 261];
    let ok =
        unsafe { GetVolumePathNameW(wide_path.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
    if ok == 0 {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buffer[..len]))
}

fn seek_penalty(volume_root: &str) -> Option<bool> {
    let trimmed = volume_root.trim_end_matches('\\');
    let device_path = format!("\\\\.\\{trimmed}");
    let wide_device = to_wide(&device_path);

    unsafe {
        let handle: HANDLE = CreateFileW(
            wide_device.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let query = StoragePropertyQuery {
            property_id: STORAGE_DEVICE_SEEK_PENALTY_PROPERTY,
            query_type: PROPERTY_STANDARD_QUERY,
            additional_parameters: [0],
        };
        let mut descriptor = DeviceSeekPenaltyDescriptor {
            version: 0,
            size: 0,
            incurs_seek_penalty: 0,
        };
        let mut bytes_returned: u32 = 0;

        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            &query as *const _ as *const _,
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            &mut descriptor as *mut _ as *mut _,
            std::mem::size_of::<DeviceSeekPenaltyDescriptor>() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
        );

        CloseHandle(handle);

        if ok == 0 {
            None
        } else {
            Some(descriptor.incurs_seek_penalty != 0)
        }
    }
}
