use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn wrong_arguments_print_the_usage() {
    let cases: [&[&str]; 5] = [
        &[],
        &["check-data"],
        &["check-data", "a", "b"],
        &["unknown"],
        &["unknown", "a"],
    ];
    for args in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_nasion"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert_eq!(
            output.stderr, b"usage: nasion check-data <dir>\n",
            "{args:?}"
        );
    }
}

#[test]
fn check_data_reports_every_file_missing_from_an_empty_folder() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("empty");
    fs::create_dir_all(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nasion"))
        .arg("check-data")
        .arg(&dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"218 of 218 files do not match\n");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr.lines().count(), 218);
    assert!(stderr.lines().all(|line| line.ends_with(": missing")));
}
