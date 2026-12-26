//! Every released format version must keep importing and match the published
//! JSON Schema (`docs/data-format.schema.json`). Add a file under
//! `tests/golden/` for each version when it is released, and never edit an
//! existing one.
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
    assert_eq!(data.tips.dismissed, vec!["first-board".to_string()]);
}

#[cfg(not(target_arch = "wasm32"))]
mod schema_validation {
    use std::fs;
    use std::path::Path;

    use regex::Regex;
    use serde_json::{Map, Number, Value};
    use zebra_core::play::Failure;
    use zebra_data::{
        record, record_details, record_time, to_json, GameResult, Lang, PlayerData, FORMAT,
        SECTION_VERSION,
    };

    use super::golden_files;

    fn load_schema() -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/data-format.schema.json");
        let text = fs::read_to_string(&path).expect("docs/data-format.schema.json readable");
        serde_json::from_str(&text).expect("docs/data-format.schema.json is valid JSON")
    }

    fn resolve_ref<'a>(root: &'a Value, reference: &str) -> Result<&'a Value, String> {
        let pointer = reference
            .strip_prefix('#')
            .ok_or_else(|| format!("unsupported external $ref: {reference}"))?;
        root.pointer(pointer)
            .ok_or_else(|| format!("dangling $ref: {reference}"))
    }

    fn number_to_i128(n: &Number) -> Option<i128> {
        n.as_i64()
            .map(i128::from)
            .or_else(|| n.as_u64().map(i128::from))
    }

    fn matches_type(value: &Value, expected: &str) -> bool {
        match expected {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "null" => value.is_null(),
            "integer" => value.as_number().is_some_and(|n| n.is_i64() || n.is_u64()),
            "number" => value.is_number(),
            _ => false,
        }
    }

    fn validate_object(
        root: &Value,
        schema: &Map<String, Value>,
        obj: &Map<String, Value>,
        path: &str,
        errors: &mut Vec<String>,
    ) {
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for key_val in required {
                if let Some(key) = key_val.as_str() {
                    if !obj.contains_key(key) {
                        errors.push(format!("{path}: missing required property `{key}`"));
                    }
                }
            }
        }

        let props = schema.get("properties").and_then(Value::as_object);
        let pattern_props = schema.get("patternProperties").and_then(Value::as_object);
        let mut compiled_patterns: Vec<(Regex, &Value)> = Vec::new();
        if let Some(map) = pattern_props {
            for (pat, sub) in map {
                match Regex::new(pat) {
                    Ok(re) => compiled_patterns.push((re, sub)),
                    Err(e) => {
                        errors.push(format!(
                            "{path}: invalid patternProperties regex {pat:?}: {e}"
                        ));
                    }
                }
            }
        }
        let allow_additional = schema
            .get("additionalProperties")
            .and_then(Value::as_bool)
            .unwrap_or(true);

        for (key, val) in obj {
            let child_path = format!("{path}/{key}");
            let mut matched = false;
            if let Some(sub) = props.and_then(|p| p.get(key)) {
                matched = true;
                validate_value(root, sub, val, &child_path, errors);
            }
            for (re, sub) in &compiled_patterns {
                if re.is_match(key) {
                    matched = true;
                    validate_value(root, sub, val, &child_path, errors);
                }
            }
            if !matched && !allow_additional {
                errors.push(format!("{child_path}: additional property is not allowed"));
            }
        }
    }

    fn validate_array(
        root: &Value,
        schema: &Map<String, Value>,
        items_val: &[Value],
        path: &str,
        errors: &mut Vec<String>,
    ) {
        if let Some(item_schema) = schema.get("items") {
            for (idx, item) in items_val.iter().enumerate() {
                validate_value(root, item_schema, item, &format!("{path}/{idx}"), errors);
            }
        }
        if schema.get("uniqueItems").and_then(Value::as_bool) == Some(true) {
            for (i, a) in items_val.iter().enumerate() {
                if items_val.iter().skip(i + 1).any(|b| a == b) {
                    errors.push(format!("{path}/{i}: duplicate item {a}"));
                }
            }
        }
    }

    fn validate_string(
        schema: &Map<String, Value>,
        text: &str,
        path: &str,
        errors: &mut Vec<String>,
    ) {
        if let Some(min_len) = schema.get("minLength").and_then(Value::as_u64) {
            let actual = text.chars().count() as u64;
            if actual < min_len {
                errors.push(format!(
                    "{path}: length {actual} is below minLength {min_len}"
                ));
            }
        }
        if let Some(pat) = schema.get("pattern").and_then(Value::as_str) {
            match Regex::new(pat) {
                Ok(re) => {
                    if !re.is_match(text) {
                        errors.push(format!("{path}: string {text:?} does not match {pat:?}"));
                    }
                }
                Err(e) => {
                    errors.push(format!("{path}: invalid pattern regex {pat:?}: {e}"));
                }
            }
        }
    }

    fn validate_number(
        schema: &Map<String, Value>,
        num: &Number,
        path: &str,
        errors: &mut Vec<String>,
    ) {
        let Some(actual) = number_to_i128(num) else {
            errors.push(format!("{path}: non-integer number {num} is not supported"));
            return;
        };
        if let Some(min) = schema
            .get("minimum")
            .and_then(Value::as_number)
            .and_then(number_to_i128)
        {
            if actual < min {
                errors.push(format!("{path}: {actual} is below minimum {min}"));
            }
        }
        if let Some(max) = schema
            .get("maximum")
            .and_then(Value::as_number)
            .and_then(number_to_i128)
        {
            if actual > max {
                errors.push(format!("{path}: {actual} exceeds maximum {max}"));
            }
        }
    }

    fn validate_value(
        root: &Value,
        schema_val: &Value,
        instance: &Value,
        path: &str,
        errors: &mut Vec<String>,
    ) {
        let Some(schema) = schema_val.as_object() else {
            errors.push(format!("{path}: schema node must be an object"));
            return;
        };
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            match resolve_ref(root, reference) {
                Ok(target) => validate_value(root, target, instance, path, errors),
                Err(msg) => errors.push(format!("{path}: {msg}")),
            }
            return;
        }
        // One type, or a list of the types allowed.
        let expected_types: Vec<&str> = match schema.get("type") {
            Some(Value::Array(types)) => types.iter().filter_map(Value::as_str).collect(),
            Some(single) => single.as_str().into_iter().collect(),
            None => Vec::new(),
        };
        if !expected_types.is_empty() && !expected_types.iter().any(|t| matches_type(instance, t)) {
            errors.push(format!(
                "{path}: expected type {expected_types:?}, got {instance}"
            ));
            return;
        }
        if let Some(expected) = schema.get("const") {
            if instance != expected {
                errors.push(format!("{path}: expected const {expected}, got {instance}"));
            }
        }
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
            if !allowed.contains(instance) {
                errors.push(format!("{path}: value {instance} is not in enum"));
            }
        }
        match instance {
            Value::Object(obj) => validate_object(root, schema, obj, path, errors),
            Value::Array(arr) => validate_array(root, schema, arr, path, errors),
            Value::String(text) => validate_string(schema, text, path, errors),
            Value::Number(num) => validate_number(schema, num, path, errors),
            Value::Null | Value::Bool(_) => {}
        }
    }

    fn validate_against_schema(schema: &Value, instance: &Value) -> Vec<String> {
        let mut errors = Vec::new();
        validate_value(schema, schema, instance, "#", &mut errors);
        errors
    }

    #[test]
    fn every_golden_export_matches_the_published_json_schema() {
        let schema = load_schema();
        let files = golden_files();
        assert!(!files.is_empty(), "golden files must exist");
        for (name, text) in files {
            let value: Value = serde_json::from_str(&text)
                .unwrap_or_else(|e| panic!("{name} is not valid JSON: {e}"));
            let errors = validate_against_schema(&schema, &value);
            assert!(
                errors.is_empty(),
                "{name} failed schema validation:\n{}",
                errors.join("\n")
            );
        }
    }

    #[test]
    fn fresh_exports_with_and_without_times_match_the_json_schema() {
        let schema = load_schema();

        let default_json = to_json(&PlayerData::default()).expect("default export");
        let default_val: Value = serde_json::from_str(&default_json).expect("valid JSON");
        assert_eq!(
            validate_against_schema(&schema, &default_val),
            Vec::<String>::new(),
            "default export failed schema validation"
        );

        let mut without_difficulty = default_val;
        if let Some(sections) = without_difficulty
            .pointer_mut("/sections")
            .and_then(Value::as_object_mut)
        {
            sections.remove("difficulty");
        }
        assert_eq!(
            validate_against_schema(&schema, &without_difficulty),
            Vec::<String>::new(),
            "export without retired difficulty section failed schema validation"
        );

        let mut populated = record(
            &PlayerData::default(),
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: true },
        )
        .expect("record");
        populated.settings.language = Some(Lang::French);
        populated.tips.dismissed.push("first-board".to_string());
        populated.times.enabled = true;
        populated = record_time(&populated, 4, 5, 2, Failure::WarningOnly, 123).expect("time");
        populated = record_details(
            &populated,
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: true },
            0,
            Some(123),
        )
        .expect("details");
        populated.stats.results = false;

        let populated_json = to_json(&populated).expect("populated export");
        let populated_val: Value = serde_json::from_str(&populated_json).expect("valid JSON");
        assert_eq!(
            validate_against_schema(&schema, &populated_val),
            Vec::<String>::new(),
            "populated export failed schema validation"
        );
    }

    #[test]
    fn schema_definitions_stay_in_sync_with_code_constants() {
        let schema = load_schema();

        assert_eq!(
            schema.pointer("/properties/format/const"),
            Some(&Value::String(FORMAT.to_string())),
            "schema format const drifted from FORMAT"
        );

        for section in [
            "settings",
            "difficulty",
            "tile_sets",
            "totals",
            "tips",
            "times",
            "details",
            "stats",
        ] {
            let ptr = format!("/properties/sections/properties/{section}/properties/version/const");
            assert_eq!(
                schema.pointer(&ptr),
                Some(&Value::from(SECTION_VERSION)),
                "schema version const for `{section}` drifted from SECTION_VERSION"
            );
        }

        let schema_tile_sets: Vec<&str> = schema
            .pointer("/$defs/tileSetId/enum")
            .and_then(Value::as_array)
            .expect("tileSetId enum")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(
            schema_tile_sets.contains(&"emoji"),
            "schema tileSetId enum must keep legacy 'emoji' for v1 golden exports"
        );
        for &id in zebra_core::tiles::builtin_ids() {
            assert!(
                schema_tile_sets.contains(&id),
                "schema tileSetId enum is missing built-in tile set `{id}`"
            );
        }
        assert_eq!(
            schema_tile_sets.len(),
            zebra_core::tiles::builtin_ids().len() + 1,
            "schema tileSetId enum has unexpected extra entries"
        );

        let schema_langs: Vec<Option<&str>> = schema
            .pointer("/$defs/settingsData/properties/language/enum")
            .and_then(Value::as_array)
            .expect("language enum")
            .iter()
            .map(Value::as_str)
            .collect();
        assert!(
            schema_langs.contains(&None),
            "language enum must allow null"
        );
        for lang in Lang::ALL {
            let encoded = serde_json::to_value(lang).expect("serialize lang");
            let token = encoded.as_str().expect("lang string");
            assert!(
                schema_langs.contains(&Some(token)),
                "schema language enum is missing `{token}`"
            );
        }

        for failure in Failure::ALL {
            let totals_key = format!("4x5/{}", failure.token());
            let times_key = format!("4x5/2/{}", failure.token());
            let totals_pat = schema
                .pointer("/$defs/totalsData/properties/by_kind/patternProperties")
                .and_then(Value::as_object)
                .and_then(|m| m.keys().next())
                .expect("totals pattern");
            let times_pat = schema
                .pointer("/$defs/timesData/properties/by_kind/patternProperties")
                .and_then(Value::as_object)
                .and_then(|m| m.keys().next())
                .expect("times pattern");
            assert!(
                Regex::new(totals_pat)
                    .expect("totals regex")
                    .is_match(&totals_key),
                "totals pattern does not match `{totals_key}`"
            );
            assert!(
                Regex::new(times_pat)
                    .expect("times regex")
                    .is_match(&times_key),
                "times pattern does not match `{times_key}`"
            );
        }
    }

    #[test]
    fn schema_rejects_malformed_and_out_of_range_documents() {
        let schema = load_schema();
        let valid: Value = serde_json::from_str(&to_json(&PlayerData::default()).expect("export"))
            .expect("valid JSON");

        // Wrong format
        let mut wrong_format = valid.clone();
        if let Some(obj) = wrong_format.as_object_mut() {
            obj.insert("format".to_string(), Value::String("other".to_string()));
        }
        assert!(!validate_against_schema(&schema, &wrong_format).is_empty());

        // Unknown top-level field
        let mut extra_field = valid.clone();
        if let Some(obj) = extra_field.as_object_mut() {
            obj.insert("extra".to_string(), Value::Bool(true));
        }
        assert!(!validate_against_schema(&schema, &extra_field).is_empty());

        // Out-of-range volume
        let mut bad_volume = valid.clone();
        if let Some(vol) = bad_volume.pointer_mut("/sections/settings/data/volume") {
            *vol = Value::from(101);
        }
        assert!(!validate_against_schema(&schema, &bad_volume).is_empty());

        // Non-canonical board size key
        let mut bad_size = valid.clone();
        if let Some(map) = bad_size
            .pointer_mut("/sections/difficulty/data/open_by_size")
            .and_then(Value::as_object_mut)
        {
            map.insert("04x5".to_string(), Value::from(1));
        }
        assert!(!validate_against_schema(&schema, &bad_size).is_empty());

        // Unknown tile set
        let mut bad_tile_set = valid.clone();
        if let Some(arr) = bad_tile_set
            .pointer_mut("/sections/tile_sets/data/enabled")
            .and_then(Value::as_array_mut)
        {
            arr.push(Value::String("not-a-set".to_string()));
        }
        assert!(!validate_against_schema(&schema, &bad_tile_set).is_empty());

        // Duplicate tile set
        let mut dup_tile_set = valid.clone();
        if let Some(arr) = dup_tile_set
            .pointer_mut("/sections/tile_sets/data/enabled")
            .and_then(Value::as_array_mut)
        {
            arr.push(Value::String("shapes".to_string()));
        }
        assert!(!validate_against_schema(&schema, &dup_tile_set).is_empty());

        // Unknown section version
        let mut bad_version = valid.clone();
        if let Some(ver) = bad_version.pointer_mut("/sections/tips/version") {
            *ver = Value::from(2);
        }
        assert!(!validate_against_schema(&schema, &bad_version).is_empty());

        // Tip id containing whitespace
        let mut bad_tip = valid;
        if let Some(arr) = bad_tip
            .pointer_mut("/sections/tips/data/dismissed")
            .and_then(Value::as_array_mut)
        {
            arr.push(Value::String("has space".to_string()));
        }
        assert!(!validate_against_schema(&schema, &bad_tip).is_empty());
    }
}
