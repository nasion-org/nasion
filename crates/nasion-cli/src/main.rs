//! The `nasion` command line tool.
//!
//! `nasion check-data <dir>` checks a data folder against the built-in
//! manifest (D78). Exit codes: 0 every file matches, 1 some file does not or
//! the command failed, 2 wrong arguments.

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use nasion_core::manifest;

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [command, dir] if command == "check-data" => check_data(Path::new(dir)),
        _ => {
            writeln!(io::stderr(), "usage: nasion check-data <dir>")?;
            Ok(ExitCode::from(2))
        }
    }
}

fn check_data(dir: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let manifest = manifest::parse(manifest::EEGMMIDB)?;
    let problems = manifest::check(&manifest, dir);
    for problem in &problems {
        writeln!(io::stderr(), "{problem}")?;
    }
    let total = manifest.files.len();
    if problems.is_empty() {
        writeln!(io::stdout(), "{total} files match")?;
        return Ok(ExitCode::SUCCESS);
    }
    let count = problems.len();
    writeln!(io::stdout(), "{count} of {total} files do not match")?;
    Ok(ExitCode::FAILURE)
}
