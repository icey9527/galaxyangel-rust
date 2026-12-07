use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use fmt_hub::{FilenameScope, HubArchive};

struct Fixture {
    dir: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "fmt-hub-native-lookup-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self { dir }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn lookup_matches_all_three_original_dlls_on_a_synthetic_archive() {
    // This is the same index used with the originals' CIpfRead exports.
    let fixture = Fixture::new();
    let mut index = b"IPF ".to_vec();
    for word in [
        3u32,
        0x3282_9922,
        0,
        5,
        0x3282_9922,
        5,
        6,
        0x4F5D_9F7D,
        11,
        8,
    ] {
        index.extend_from_slice(&word.to_le_bytes());
    }
    fs::write(fixture.dir.join("gadat000.pak"), index).unwrap();
    fs::write(fixture.dir.join("gadat000.p00"), b"firstsecondjapanese").unwrap();

    let archive = HubArchive::open_lazy(&fixture.dir, 0).unwrap();
    let read = |query: &[u8], scope| {
        archive
            .find_by_cp932_path(query, scope)
            .map(|entry| archive.read_all(entry).unwrap())
    };

    for scope in [FilenameScope::FullPath, FilenameScope::Basename] {
        assert_eq!(
            read(b"ga_base.tbl", scope).as_deref(),
            Some(b"first".as_slice())
        );
        assert_eq!(
            read(b"\x83\x5C.TBL", scope).as_deref(),
            Some(b"japanese".as_slice())
        );
        assert_eq!(read(b"missing.tbl", scope), None);
    }

    for (query, expected) in [
        (b"folder/ga_base.tbl".as_slice(), b"first".as_slice()),
        (b"folder/\x83\x5C.TBL".as_slice(), b"japanese".as_slice()),
    ] {
        assert_eq!(read(query, FilenameScope::FullPath), None);
        assert_eq!(
            read(query, FilenameScope::Basename).as_deref(),
            Some(expected)
        );
    }
}
