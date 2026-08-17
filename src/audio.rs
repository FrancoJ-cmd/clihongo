use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use rusqlite::{Connection, OptionalExtension, params};

use crate::import::download;
use crate::utils::paths::audio_path;

static OUTPUT: OnceLock<Option<Mutex<MixerDeviceSink>>> = OnceLock::new();

fn output() -> Option<&'static Mutex<MixerDeviceSink>> {
    OUTPUT
        .get_or_init(|| DeviceSinkBuilder::open_default_sink().ok().map(Mutex::new))
        .as_ref()
}

pub fn available() -> bool {
    output().is_some()
}

pub fn usable() -> bool {
    crate::settings::audio() && available()
}

pub fn play(path: &Path) {
    let Some(stream) = output() else {
        return;
    };
    let Ok(handle) = stream.lock() else {
        return;
    };
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let Ok(decoded) = rodio::Decoder::try_from(file) else {
        return;
    };

    let player = Player::connect_new(handle.mixer());
    player.append(decoded);
    player.detach();
}

pub fn recording(conn: &Connection, sentence_id: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT audio_id FROM audio_files WHERE sentence_id = ?1 ORDER BY audio_id LIMIT 1",
        params![sentence_id],
        |row| row.get(0),
    )
    .optional()
}

pub fn ensure(conn: &Connection, sentence_id: i64) -> Option<PathBuf> {
    let audio_id = recording(conn, sentence_id).ok().flatten()?;
    let path = audio_path(audio_id).ok()?;

    if path.exists() {
        return Some(path);
    }

    let client = download::client().ok()?;
    download::download_audio(audio_id, &path, &client).ok()?;

    conn.execute(
        "UPDATE audio_files SET filename = ?2 WHERE sentence_id = ?1",
        params![sentence_id, path.file_name()?.to_string_lossy()],
    )
    .ok()?;

    Some(path)
}
