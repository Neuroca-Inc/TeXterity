#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use tutor_content::{ContentLimits, load_custom_pack};

fuzz_target!(|source: &str| {
    let Ok(directory) = tempfile::tempdir() else {
        return;
    };
    let lessons = directory.path().join("lessons");
    if std::fs::create_dir(&lessons).is_err() {
        return;
    }
    if std::fs::write(lessons.join("fuzz.toml"), source.as_bytes()).is_err() {
        return;
    }
    let _ = load_custom_pack(directory.path(), ContentLimits::default());
});
