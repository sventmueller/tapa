#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    term_claude::fuzzing::stream_json(data);
});
