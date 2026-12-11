//! Every released format version must keep importing. Add a file here for each
//! version when it is released, and never edit an existing one.
#![allow(
    clippy::expect_used,
    reason = "integration-test helpers sit outside #[test] fns, where clippy's test allowance does not reach"
)]

use std::fs;
use std::path::Path;

use zebra_data::{from_json, to_json};

fn golden_files() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut files: Vec<_> = fs::read_dir(dir)
        .expect("golden directory")
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                fs::read_to_string(e.path()).expect("readable"),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn every_golden_export_still_imports_and_survives_a_round_trip() {
    let files = golden_files();
    assert!(
        !files.is_empty(),
        "there is a golden file for the released version"
    );
    for (name, text) in files {
        let data = from_json(&text).unwrap_or_else(|e| panic!("{name} no longer imports: {e:?}"));
        let again = from_json(&to_json(&data).expect("export")).expect("re-import");
        assert_eq!(data, again, "{name} changes on a round trip");
    }
}

#[test]
fn the_first_release_golden_file_says_what_it_holds() {
    let data = from_json(&golden_files().first().expect("a golden file").1).expect("imports");
    assert_eq!(data.totals.by_kind["4x5/warning"].wins, 1);
    assert_eq!(data.difficulty.open_by_size["4x5"], 2);
    assert_eq!(data.tips.dismissed, vec!["first-board".to_string()]);
}
