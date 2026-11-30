//! Bytes that give a Windows shortcut (`.lnk`) an AppUserModelID, so toasts
//! from Claw Control show "Claw Control" as sender.
//!
//! Windows only honours a custom AppUserModelID for an unpackaged app if a
//! shortcut carries it in the property `System.AppUserModel.ID` (seen on the
//! Claw: v0.2.0 set the id without a shortcut and every toast was dropped).
//! `mslnk` writes the shortcut but cannot add properties, so this builds the
//! extra-data blocks to append after what it writes. Pure, tested here.
//!
//! Sources (Microsoft Open Specifications):
//! - [MS-SHLLINK] 2.5 ExtraData, 2.5.7 PropertyStoreDataBlock (signature
//!   `0xA0000009`), and the TerminalBlock (four zero bytes) that ends the file.
//! - [MS-PROPSTORE] 2.2 Serialized Property Storage, version `0x53505331`
//!   ("1SPS"), integer-name property values.
//! - [MS-OLEPS] 2.15 TypedPropertyValue, `VT_LPWSTR` = `0x001F`, and 2.7
//!   UnicodeString (character count with the terminating null, UTF-16LE,
//!   padded to a multiple of 4 bytes).
//! - `System.AppUserModel.ID` is PKEY {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3},
//!   property id 5 (propkey.h).

/// Signature of a PropertyStoreDataBlock.
const PROPERTY_STORE_SIGNATURE: u32 = 0xA000_0009;
/// "1SPS": version of a serialized property storage.
const STORAGE_VERSION: u32 = 0x5350_5331;
/// Format id of the `System.AppUserModel.*` properties, as its 16 bytes on
/// disk (a GUID: first three fields little-endian, the last 8 bytes as is).
const APP_USER_MODEL_FMTID: [u8; 16] = [
    0x55, 0x28, 0x4C, 0x9F, // 9F4C2855
    0x79, 0x9F, // 9F79
    0x39, 0x4B, // 4B39
    0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3,
];
/// Property id of `System.AppUserModel.ID` within that format.
const APP_USER_MODEL_ID_PID: u32 = 5;
/// `VT_LPWSTR`: a UTF-16 string.
const VT_LPWSTR: u16 = 0x001F;

/// The ExtraData to append to a shortcut written by `mslnk`: one
/// PropertyStoreDataBlock carrying `System.AppUserModel.ID = app_id`, then
/// the TerminalBlock that ends the file.
pub fn app_id_extra_data(app_id: &str) -> Vec<u8> {
    let value = serialized_string_value(APP_USER_MODEL_ID_PID, app_id);

    // Serialized Property Storage: size, version, format id, values, then an
    // empty value (size 0) that ends the list.
    let storage_size = 4 + 4 + 16 + value.len() + 4;
    let mut storage = Vec::with_capacity(storage_size);
    storage.extend_from_slice(&u32_le(storage_size));
    storage.extend_from_slice(&STORAGE_VERSION.to_le_bytes());
    storage.extend_from_slice(&APP_USER_MODEL_FMTID);
    storage.extend_from_slice(&value);
    storage.extend_from_slice(&0u32.to_le_bytes());

    // Property store: the storages, then an empty storage (size 0).
    let store_len = storage.len() + 4;

    // PropertyStoreDataBlock: size, signature, store.
    let block_size = 4 + 4 + store_len;
    let mut out = Vec::with_capacity(block_size + 4);
    out.extend_from_slice(&u32_le(block_size));
    out.extend_from_slice(&PROPERTY_STORE_SIGNATURE.to_le_bytes());
    out.extend_from_slice(&storage);
    out.extend_from_slice(&0u32.to_le_bytes());

    // TerminalBlock.
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

/// One integer-name serialized property value holding a `VT_LPWSTR` string.
fn serialized_string_value(pid: u32, text: &str) -> Vec<u8> {
    // UnicodeString: character count including the null, then UTF-16LE,
    // then zero padding to a multiple of 4 bytes.
    let mut chars: Vec<u16> = text.encode_utf16().collect();
    chars.push(0);
    let mut string = u32_le(chars.len()).to_vec();
    for c in &chars {
        string.extend_from_slice(&c.to_le_bytes());
    }
    while !string.len().is_multiple_of(4) {
        string.push(0);
    }

    // Value: size, id, reserved byte, then TypedPropertyValue (type,
    // padding, the string).
    let size = 4 + 4 + 1 + 2 + 2 + string.len();
    let mut v = Vec::with_capacity(size);
    v.extend_from_slice(&u32_le(size));
    v.extend_from_slice(&pid.to_le_bytes());
    v.push(0);
    v.extend_from_slice(&VT_LPWSTR.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&string);
    v
}

/// A length as 4 little-endian bytes. The data here is a few hundred bytes,
/// so it always fits.
fn u32_le(n: usize) -> [u8; 4] {
    u32::try_from(n).expect("tiny length").to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn exact_bytes_for_a_short_id() {
        // "AB": 3 UTF-16 chars with the null = 6 bytes; with the 4-byte count
        // that is 10, padded to 12. Value = 13 + 12 = 25. Storage = 4 + 4 + 16
        // + 25 + 4 = 53. Block = 4 + 4 + 53 + 4 = 65.
        let expected: Vec<u8> = [
            &[65, 0, 0, 0][..],              // block size
            &[0x09, 0, 0, 0xA0],             // PropertyStoreDataBlock signature
            &[53, 0, 0, 0],                  // storage size
            &[0x31, 0x53, 0x50, 0x53],       // "1SPS"
            &APP_USER_MODEL_FMTID,           // format id
            &[25, 0, 0, 0],                  // value size
            &[5, 0, 0, 0],                   // property id 5
            &[0],                            // reserved
            &[0x1F, 0, 0, 0],                // VT_LPWSTR, padding
            &[3, 0, 0, 0],                   // 3 characters incl. null
            &[b'A', 0, b'B', 0, 0, 0, 0, 0], // "AB\0" + 2 padding bytes
            &[0, 0, 0, 0],                   // end of values
            &[0, 0, 0, 0],                   // end of storages
            &[0, 0, 0, 0],                   // TerminalBlock
        ]
        .concat();
        assert_eq!(app_id_extra_data("AB"), expected);
    }

    #[test]
    fn sizes_are_consistent() {
        let b = app_id_extra_data("ClawControl.Tray");
        let block = u32_at(&b, 0) as usize;
        let storage = u32_at(&b, 8) as usize;
        let value = u32_at(&b, 32) as usize;
        assert_eq!(u32_at(&b, 4), 0xA000_0009);
        // block = size + signature + storage + empty storage
        assert_eq!(block, 4 + 4 + storage + 4);
        // storage = size + version + fmtid + value + empty value
        assert_eq!(storage, 4 + 4 + 16 + value + 4);
        // whole thing = block + TerminalBlock, ending in zeros
        assert_eq!(b.len(), block + 4);
        assert_eq!(b[b.len() - 12..], [0; 12]);
        // value: 4+4+1+2+2 + (4 + 17 chars * 2 = 38, padded to 40)
        assert_eq!(value, 13 + 40);
        assert_eq!(value % 4, 1, "13-byte header + padded string");
    }

    #[test]
    fn string_is_utf16_with_null_and_padding() {
        let b = app_id_extra_data("ClawControl.Tray");
        let count = u32_at(&b, 32 + 13) as usize;
        assert_eq!(count, "ClawControl.Tray".len() + 1);
        let text: Vec<u16> = b[32 + 17..32 + 17 + count * 2]
            .chunks(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(
            String::from_utf16(&text[..count - 1]).unwrap(),
            "ClawControl.Tray"
        );
        assert_eq!(text[count - 1], 0);
    }
}
