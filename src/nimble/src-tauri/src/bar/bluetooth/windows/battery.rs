use std::collections::HashMap;

use ::windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT,
                CM_Get_DevNode_PropertyW, CM_Get_Device_ID_List_SizeW, CM_Get_Device_ID_ListW,
                CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
            },
            Properties::{
                DEVPKEY_Device_ContainerId, DEVPROP_TYPE_BYTE, DEVPROP_TYPE_GUID, DEVPROPTYPE,
            },
        },
        Foundation::DEVPROPKEY,
    },
    core::{GUID, HSTRING, PCWSTR},
};

const BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};
const ENUMERATORS: [&str; 4] = ["BTHENUM", "BTHHFENUM", "BTHLE", "BTHLEDevice"];

pub(super) fn levels() -> HashMap<GUID, u8> {
    let mut levels = HashMap::new();
    for id in ENUMERATORS.into_iter().flat_map(device_ids) {
        if let Some((container, level)) = level(&id) {
            levels
                .entry(container)
                .and_modify(|lowest: &mut u8| *lowest = level.min(*lowest))
                .or_insert(level);
        }
    }
    levels
}

fn device_ids(enumerator: &str) -> Vec<Vec<u16>> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let enumerator = HSTRING::from(enumerator);
    let mut length = 0;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut length, &enumerator, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    let mut buffer = vec![0; length as usize];
    if unsafe { CM_Get_Device_ID_ListW(&enumerator, &mut buffer, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    split(&buffer)
}

fn split(list: &[u16]) -> Vec<Vec<u16>> {
    list.split(|unit| *unit == 0)
        .filter(|id| !id.is_empty())
        .map(|id| id.iter().copied().chain([0]).collect())
        .collect()
}

fn level(id: &[u16]) -> Option<(GUID, u8)> {
    let mut node = 0;
    let located =
        unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    if located != CR_SUCCESS {
        return None;
    }
    let [level] = property(node, &BATTERY, DEVPROP_TYPE_BYTE)?;
    let container = property(node, &DEVPKEY_Device_ContainerId, DEVPROP_TYPE_GUID)?;
    (level <= 100).then(|| (guid(container), level))
}

fn property<const N: usize>(node: u32, key: &DEVPROPKEY, kind: DEVPROPTYPE) -> Option<[u8; N]> {
    let mut value = [0; N];
    let mut found = DEVPROPTYPE::default();
    let mut size = N as u32;
    let read = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            key,
            &mut found,
            Some(value.as_mut_ptr()),
            &mut size,
            0,
        )
    };
    (read == CR_SUCCESS && found == kind && size as usize == N).then_some(value)
}

fn guid(bytes: [u8; 16]) -> GUID {
    let [a0, a1, a2, a3, b0, b1, c0, c1, rest @ ..] = bytes;
    GUID {
        data1: u32::from_le_bytes([a0, a1, a2, a3]),
        data2: u16::from_le_bytes([b0, b1]),
        data3: u16::from_le_bytes([c0, c1]),
        data4: rest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_list_windows_returns() {
        let list: Vec<u16> = "BTHENUM\\A\0BTHENUM\\B\0\0".encode_utf16().collect();
        let ids: Vec<_> = split(&list)
            .iter()
            .map(|id| String::from_utf16_lossy(id))
            .collect();
        assert_eq!(ids, ["BTHENUM\\A\0", "BTHENUM\\B\0"]);
        assert!(split(&[0]).is_empty());
    }

    #[test]
    fn reads_the_container_windows_stores_as_bytes() {
        let expected = GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5);
        let bytes = [
            0x19, 0xa3, 0x4e, 0x10, 0xe2, 0x6e, 0x01, 0x47, 0xbd, 0x47, 0x8d, 0xdb, 0xf4, 0x25,
            0xbb, 0xe5,
        ];
        assert_eq!(guid(bytes), expected);
    }
}
