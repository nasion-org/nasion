//! Dataset manifests, the files under `manifests/` (D25, D75).

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The B1 files of the PhysioNet EEG Motor Movement/Imagery Dataset 1.0.0, as
/// the JSON bytes of the tracked manifest.
pub const EEGMMIDB: &[u8] = include_bytes!("../../../manifests/eegmmidb-1.0.0.json");

/// The files of one dataset version that the locked benches use.
#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub dataset: String,
    pub version: String,
    /// The URL that each file's path is relative to.
    pub source: String,
    pub files: Vec<File>,
}

/// One dataset file.
#[derive(Debug, Deserialize)]
pub struct File {
    pub path: String,
    pub bytes: u64,
    /// SHA-256 of the file, in lowercase hex.
    pub sha256: String,
}

/// Parses a manifest from its JSON bytes.
pub fn parse(json: &[u8]) -> Result<Manifest, serde_json::Error> {
    serde_json::from_slice(json)
}

/// Compares every file in the manifest with the file at the same path under
/// `dir`. Returns one line per file that does not match (D78).
pub fn check(manifest: &Manifest, dir: &Path) -> Vec<String> {
    manifest
        .files
        .iter()
        .filter_map(|file| {
            let problem = check_file(file, dir).err()?;
            Some(format!("{}: {problem}", file.path))
        })
        .collect()
}

fn check_file(file: &File, dir: &Path) -> Result<(), String> {
    let path = Path::new(&file.path);
    if !path
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err("bad path".into());
    }
    let path = dir.join(path);
    let failed = |error: io::Error| match error.kind() {
        ErrorKind::NotFound => "missing".to_owned(),
        _ => format!("unreadable: {error}"),
    };
    // The size comes from the metadata, so a file of the wrong size or a
    // special file is rejected without being read.
    let metadata = fs::metadata(&path).map_err(failed)?;
    if !metadata.is_file() {
        return Err("unreadable: not a regular file".into());
    }
    if metadata.len() != file.bytes {
        return Err(format!(
            "size is {} bytes, expected {}",
            metadata.len(),
            file.bytes
        ));
    }
    let data = fs::read(&path).map_err(failed)?;
    let sha256: String = Sha256::digest(&data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if sha256 != file.sha256 {
        return Err("sha256 mismatch".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::{EEGMMIDB, File, Manifest, check, parse};

    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// The problems of a manifest that expects `path` to hold "abc", in a
    /// directory where S001/a.edf holds `contents`.
    fn problems(test: &str, path: &str, contents: Option<&str>) -> Vec<String> {
        let dir = env::temp_dir().join(format!("nasion-{test}-{}", process::id()));
        fs::create_dir_all(dir.join("S001")).unwrap();
        if let Some(contents) = contents {
            fs::write(dir.join("S001/a.edf"), contents).unwrap();
        }
        let manifest = Manifest {
            dataset: String::new(),
            version: String::new(),
            source: String::new(),
            files: vec![File {
                path: path.into(),
                bytes: 3,
                sha256: ABC_SHA256.into(),
            }],
        };
        let found = check(&manifest, &dir);
        fs::remove_dir_all(&dir).unwrap();
        found
    }

    #[test]
    fn eegmmidb_manifest_holds_the_b1_files() {
        assert_eq!(parse(EEGMMIDB).unwrap().files.len(), 218);
    }

    #[test]
    fn matching_file_is_no_problem() {
        assert!(problems("match", "S001/a.edf", Some("abc")).is_empty());
    }

    #[test]
    fn missing_file_is_reported() {
        assert_eq!(
            problems("missing", "S001/a.edf", None),
            ["S001/a.edf: missing"]
        );
    }

    #[test]
    fn unreadable_file_is_reported() {
        let found = problems("unreadable", "S001", None);
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("S001: unreadable: "), "{found:?}");
    }

    #[test]
    fn path_through_a_file_is_reported_unreadable() {
        let found = problems("through", "S001/a.edf/b", Some("abc"));
        assert_eq!(found.len(), 1);
        assert!(
            found[0].starts_with("S001/a.edf/b: unreadable: "),
            "{found:?}"
        );
        assert!(!found[0].ends_with("not a regular file"), "{found:?}");
    }

    #[test]
    fn wrong_size_is_reported() {
        assert_eq!(
            problems("size", "S001/a.edf", Some("abcd")),
            ["S001/a.edf: size is 4 bytes, expected 3"]
        );
    }

    #[test]
    fn wrong_content_of_the_right_size_is_reported() {
        assert_eq!(
            problems("content", "S001/a.edf", Some("abd")),
            ["S001/a.edf: sha256 mismatch"]
        );
    }

    #[test]
    fn parent_component_is_a_bad_path() {
        // The file it leads to matches, so only the path check can report it.
        assert_eq!(
            problems("parent", "S001/../S001/a.edf", Some("abc")),
            ["S001/../S001/a.edf: bad path"]
        );
    }

    #[test]
    fn absolute_path_is_a_bad_path() {
        assert_eq!(
            problems("absolute", "/S001/a.edf", Some("abc")),
            ["/S001/a.edf: bad path"]
        );
    }
}
