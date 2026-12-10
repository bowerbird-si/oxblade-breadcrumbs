//! Fuzz target: arbitrary domain and URI patterns (two lines) into `parameter_names`. It must
//! not panic, and every name is non-empty.
#![no_main]

use libfuzzer_sys::fuzz_target;
use oxblade_breadcrumbs::parameter_names;

fuzz_target!(|bytes: &[u8]| {
    let Ok(input) = std::str::from_utf8(bytes) else {
        return;
    };
    let (domain, uri) = input.split_once('\n').unwrap_or(("", input));
    let domain = (domain != "-").then_some(domain);
    for name in parameter_names(domain, uri) {
        assert!(!name.is_empty(), "{input:?}");
    }
});
