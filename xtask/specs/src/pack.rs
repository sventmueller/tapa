//! The file `ide-suggest` reads, as its `spec` module describes it: a sorted index of the names, then each spec's JSON
//! packed on its own with LZFSE through Apple's Compression framework, so a lookup unpacks only the spec it needs.

use std::ffi::{c_int, c_void};

/// The first bytes of the file; the last one counts the format's versions.
const MAGIC: &[u8; 8] = b"FIGSPEC\x01";

/// `COMPRESSION_LZFSE` of `<compression.h>`.
const LZFSE: c_int = 0x801;

/// The bytes of a record of the index: where the name starts and how long it is, where the packed JSON starts, how
/// long it is and how long it is unpacked, each a `u32` little-endian.
const RECORD: usize = 20;

#[link(name = "compression")]
unsafe extern "C" {
    fn compression_encode_buffer(
        dst: *mut u8,
        dst_size: usize,
        src: *const u8,
        src_size: usize,
        scratch: *mut c_void,
        algorithm: c_int,
    ) -> usize;
}

/// `specs`, sorted by name, as the file; a spec that packing would not make smaller stays as it is, which the reader
/// sees by its packed length equal to its own.
pub(crate) fn pack(specs: &[(String, String)]) -> Result<Vec<u8>, String> {
    let names: usize = specs.iter().map(|(name, _)| name.len()).sum();
    let mut name_at = MAGIC.len() + 4 + specs.len() * RECORD;
    let mut data_at = name_at + names;
    let mut index = Vec::with_capacity(specs.len() * RECORD);
    let mut data = Vec::new();
    for (name, json) in specs {
        let packed = encode(json.as_bytes()).unwrap_or_else(|| json.as_bytes().to_vec());
        for number in [name_at, name.len(), data_at, packed.len(), json.len()] {
            index.extend(u32::try_from(number).map_err(|_| format!("{name}: the specs outgrow 4 GB"))?.to_le_bytes());
        }
        name_at += name.len();
        data_at += packed.len();
        data.extend(packed);
    }
    let count = u32::try_from(specs.len()).map_err(|_| "too many specs".to_string())?;
    let mut file = MAGIC.to_vec();
    file.extend(count.to_le_bytes());
    file.extend(index);
    specs.iter().for_each(|(name, _)| file.extend(name.as_bytes()));
    file.extend(data);
    Ok(file)
}

/// `bytes` in LZFSE, or `None` where that is not smaller.
fn encode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut stream = vec![0; bytes.len()];
    // SAFETY: Both buffers are valid for the lengths given; without a scratch buffer the library allocates its own.
    let written = unsafe {
        compression_encode_buffer(
            stream.as_mut_ptr(),
            stream.len(),
            bytes.as_ptr(),
            bytes.len(),
            std::ptr::null_mut(),
            LZFSE,
        )
    };
    // The encoder answers 0 when the stream does not fit, here when it would not be smaller.
    (written != 0 && written < bytes.len()).then(|| {
        stream.truncate(written);
        stream
    })
}
