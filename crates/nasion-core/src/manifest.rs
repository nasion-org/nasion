//! Dataset manifests, the files under `manifests/` (D25, D75).

use serde::Deserialize;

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

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn eegmmidb_manifest_holds_the_b1_files() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../manifests/eegmmidb-1.0.0.json"
        );
        let manifest = parse(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(manifest.files.len(), 218);
    }
}
