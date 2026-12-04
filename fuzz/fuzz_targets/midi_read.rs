#![no_main]
use libfuzzer_sys::fuzz_target;
use guitar_tabs::format::midi;

fuzz_target!(|data: &[u8]| {
    // Only the public reader; an `Err` is fine, a panic or hang is a finding.
    let _ = midi::read(data);
});
