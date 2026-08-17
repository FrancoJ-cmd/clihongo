use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn translations() -> Vec<PathBuf> {
    let directory: PathBuf = [env!("CARGO_MANIFEST_DIR"), "i18n"].iter().collect();

    fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .collect()
}

fn leaves(prefix: &str, value: &toml::Value, into: &mut BTreeSet<String>) {
    match value {
        toml::Value::Table(table) => {
            for (key, nested) in table {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                leaves(&path, nested, into);
            }
        }
        _ => {
            into.insert(prefix.to_string());
        }
    }
}

fn keys(path: &Path) -> BTreeSet<String> {
    let raw = fs::read_to_string(path).expect("read translation");
    let parsed: toml::Value = toml::from_str(&raw)
        .unwrap_or_else(|error| panic!("{} does not parse: {error}", path.display()));

    let mut found = BTreeSet::new();
    leaves("", &parsed, &mut found);

    found
}

#[test]
fn every_translation_parses() {
    let files = translations();
    assert!(!files.is_empty(), "no translations found");

    for path in files {
        let found = keys(&path);
        assert!(
            !found.is_empty(),
            "{} parsed but holds no strings",
            path.display()
        );
    }
}

#[test]
fn every_translation_covers_the_same_keys_as_english() {
    let english: PathBuf = [env!("CARGO_MANIFEST_DIR"), "i18n", "en.toml"]
        .iter()
        .collect();
    let expected = keys(&english);

    for path in translations() {
        if path == english {
            continue;
        }

        let found = keys(&path);
        let missing: Vec<&String> = expected.difference(&found).collect();

        assert!(
            missing.is_empty(),
            "{} is missing {} keys, first few: {:?}",
            path.display(),
            missing.len(),
            &missing[..missing.len().min(5)]
        );
    }
}

#[test]
fn every_key_the_code_asks_for_exists() {
    let expected = keys(
        &[env!("CARGO_MANIFEST_DIR"), "i18n", "en.toml"]
            .iter()
            .collect::<PathBuf>(),
    );

    let source: PathBuf = [env!("CARGO_MANIFEST_DIR"), "src"].iter().collect();
    let mut asked = BTreeSet::new();
    collect_keys(&source, &mut asked);

    assert!(!asked.is_empty(), "no translation calls found in src/");

    let missing: Vec<&String> = asked
        .iter()
        .filter(|key| {
            !expected.contains(*key)
                && !expected.contains(&format!("{key}.one"))
                && !expected.contains(&format!("{key}.other"))
        })
        .collect();

    assert!(
        missing.is_empty(),
        "{} keys are used in code but absent from en.toml: {:?}",
        missing.len(),
        missing
    );
}

fn collect_keys(directory: &Path, into: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };

    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();

        if path.is_dir() {
            collect_keys(&path, into);
            continue;
        }

        if path.extension().is_some_and(|extension| extension == "rs") {
            let raw = fs::read_to_string(&path).unwrap_or_default();
            for call in ["t(\"", "tf(\"", "tn(\""] {
                let mut cursor = 0;

                while let Some(at) = raw[cursor..].find(call) {
                    let start = cursor + at;
                    cursor = start + call.len();

                    let preceding = raw[..start].chars().next_back();
                    if preceding
                        .is_some_and(|character| character.is_alphanumeric() || character == '_')
                    {
                        continue;
                    }

                    if let Some(end) = raw[cursor..].find('"') {
                        let key = &raw[cursor..cursor + end];
                        let plain = key.chars().all(|character| {
                            character.is_ascii_lowercase()
                                || character == '.'
                                || character == '_'
                                || character.is_ascii_digit()
                        });

                        if !key.is_empty() && plain {
                            into.insert(key.to_string());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_catalogue_written_by_a_windows_editor_still_loads() {
    let plain = "[menu]\nread = \"Read\"\n";
    let windows = format!("\u{feff}{}", plain.replace('\n', "\r\n"));
    let old_mac = plain.replace('\n', "\r");

    for (label, raw) in [("bom + crlf", windows), ("lone cr", old_mac)] {
        let cleaned = clihongo::i18n::portable(raw);

        assert!(
            !cleaned.starts_with('\u{feff}'),
            "{label}: byte order mark survived"
        );
        assert!(!cleaned.contains('\r'), "{label}: carriage return survived");

        let parsed: toml::Value = toml::from_str(&cleaned)
            .unwrap_or_else(|error| panic!("{label} does not parse: {error}"));

        assert_eq!(parsed["menu"]["read"].as_str(), Some("Read"));
    }
}
