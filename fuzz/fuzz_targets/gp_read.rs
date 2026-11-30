#![no_main]
use libfuzzer_sys::fuzz_target;
use tabslib::format::ReadFormat;

fuzz_target!(|data: &[u8]| {
    // Only the public reader; an `Err` is fine, a panic or hang is a finding.
    let _ = <tabslib::format::gp::Gp as ReadFormat>::read(data);
});
