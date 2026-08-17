use std::{
    fs,
    path::{Path, PathBuf},
};

use lindera::dictionary::{DictionaryBuilder, Metadata};

use crate::import::progress::spinner;

const METADATA: &[u8] = include_bytes!("ipadic.json");
const CHARACTER_DEFINITION: &str = "char.def";
const ARTIFACTS: [&str; 8] = [
    "metadata.json",
    "char_def.bin",
    "unk.bin",
    "dict.da",
    "dict.vals",
    "dict.wordsidx",
    "dict.words",
    "matrix.mtx",
];

pub fn is_built(build_dir: &Path) -> bool {
    ARTIFACTS
        .iter()
        .all(|artifact| build_dir.join(artifact).exists())
}

pub fn has_source(source_dir: &Path) -> bool {
    source_root(source_dir).is_some()
}

fn source_root(source_dir: &Path) -> Option<PathBuf> {
    if source_dir.join(CHARACTER_DEFINITION).exists() {
        return Some(source_dir.to_path_buf());
    }

    fs::read_dir(source_dir)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.join(CHARACTER_DEFINITION).exists())
}

pub fn build(source_dir: &Path, build_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let progress_bar = spinner("IPAdic (build)");

    let input = source_root(source_dir)
        .ok_or_else(|| format!("no IPAdic source dictionary under {}", source_dir.display()))?;
    let staging = build_dir.with_extension("partial");

    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }

    DictionaryBuilder::new(Metadata::load(METADATA)?).build_dictionary(&input, &staging)?;

    if build_dir.exists() {
        fs::remove_dir_all(build_dir)?;
    }

    fs::rename(&staging, build_dir)?;
    progress_bar.finish();

    Ok(())
}
