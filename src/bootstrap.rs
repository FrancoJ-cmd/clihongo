use crate::{
    import::{
        audio,
        download::{
            download_audio_index, download_ipadic, download_jmdict, download_kanjidic2,
            download_leeds, download_tatoeba_indices, download_tatoeba_lang,
            download_tatoeba_links,
        },
        indices, ipadic, jmdict, kanas, kanjidic2, leeds,
        tatoeba::{self, load_sentences},
    },
    utils::paths::{
        audio_dir, audio_index_path, ipadic_build_dir, ipadic_source_dir, jmdict_path,
        kanjidic2_path, leeds_path, tatoeba_dir, tatoeba_indices_path,
    },
};

use std::sync::atomic::{AtomicBool, Ordering};
use std::{thread, time::Duration};

use rusqlite::Connection;

use crate::import::download;
use crate::import::progress::bytes_bar;
use crate::ui::{progress, screen};

const TICK: Duration = Duration::from_millis(80);

pub fn run(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let client = download::client()?;

    let word_count: i32 = conn.query_row("SELECT COUNT(*) FROM words", [], |row| row.get(0))?;
    let kanji_count: i32 = conn.query_row("SELECT COUNT(*) FROM kanjis", [], |row| row.get(0))?;
    let sentence_count: i32 =
        conn.query_row("SELECT COUNT(*) FROM sentences", [], |row| row.get(0))?;
    let kanas_count: i32 = conn.query_row("SELECT COUNT(*) FROM kanas", [], |row| row.get(0))?;
    let freq_count: i32 = conn.query_row(
        "SELECT COUNT(*) FROM words WHERE freq_rank IS NOT NULL",
        [],
        |row| row.get(0),
    )?;
    let indices_count: i32 =
        conn.query_row("SELECT COUNT(*) FROM sentence_words", [], |row| row.get(0))?;
    let audio_count: i32 =
        conn.query_row("SELECT COUNT(*) FROM audio_files", [], |row| row.get(0))?;

    let need_jmdict = word_count == 0;
    let need_kanji = kanji_count == 0;
    let need_sentences = sentence_count == 0;
    let need_freq = freq_count == 0;
    let need_indices = indices_count == 0;
    let need_audio = audio_count == 0;

    let jmdict_file = jmdict_path()?;
    let kanjidic2_file = kanjidic2_path()?;
    let leeds_file = leeds_path()?;
    let tatoeba_directory = tatoeba_dir()?;
    let indices_file = tatoeba_indices_path()?;
    let ipadic_source = ipadic_source_dir()?;
    let ipadic_build = ipadic_build_dir()?;
    let audio_directory = audio_dir()?;
    let audio_index = audio_index_path()?;

    let need_ipadic = !ipadic::is_built(&ipadic_build);

    let idle = !need_jmdict
        && !need_kanji
        && !need_sentences
        && !need_freq
        && !need_indices
        && !need_audio
        && !need_ipadic
        && kanas_count != 0;

    if idle {
        return Ok(());
    }

    let missing_downloads = [
        need_jmdict && !jmdict_file.exists(),
        need_kanji && !kanjidic2_file.exists(),
        need_sentences && !tatoeba_directory.join("jpn_sentences.tsv").exists(),
        need_freq && !leeds_file.exists(),
        need_indices && !indices_file.exists(),
        need_audio && !audio_index.exists(),
    ]
    .iter()
    .any(|missing| *missing);

    let missing_ipadic_source = need_ipadic && !ipadic::has_source(&ipadic_source);

    screen::init();
    let painting = AtomicBool::new(true);

    let outcome = thread::scope(|painter| {
        painter.spawn(|| {
            let mut phase = 0;
            while painting.load(Ordering::Relaxed) {
                let trackers = progress::snapshot();
                let _ = screen::draw(|frame| progress::draw(frame, &trackers, phase));
                phase += 1;
                thread::sleep(TICK);
            }
        });

        let result = assemble(
            conn,
            &client,
            Assets {
                jmdict_file: &jmdict_file,
                kanjidic2_file: &kanjidic2_file,
                leeds_file: &leeds_file,
                tatoeba_directory: &tatoeba_directory,
                indices_file: &indices_file,
                ipadic_source: &ipadic_source,
                ipadic_build: &ipadic_build,
                audio_directory: &audio_directory,
                audio_index: &audio_index,
            },
            Needs {
                jmdict: need_jmdict,
                kanji: need_kanji,
                sentences: need_sentences,
                freq: need_freq,
                indices: need_indices,
                kanas: kanas_count == 0,
                audio: need_audio,
                ipadic: need_ipadic,
                downloads: missing_downloads,
                ipadic_download: missing_ipadic_source,
            },
        );

        painting.store(false, Ordering::Relaxed);
        result
    });

    progress::clear();
    screen::restore();

    outcome
}

struct Assets<'a> {
    jmdict_file: &'a std::path::Path,
    kanjidic2_file: &'a std::path::Path,
    leeds_file: &'a std::path::Path,
    tatoeba_directory: &'a std::path::Path,
    indices_file: &'a std::path::Path,
    ipadic_source: &'a std::path::Path,
    ipadic_build: &'a std::path::Path,
    audio_directory: &'a std::path::Path,
    audio_index: &'a std::path::Path,
}

struct Needs {
    jmdict: bool,
    kanji: bool,
    sentences: bool,
    freq: bool,
    indices: bool,
    kanas: bool,
    audio: bool,
    ipadic: bool,
    downloads: bool,
    ipadic_download: bool,
}

fn assemble(
    conn: &Connection,
    client: &reqwest::blocking::Client,
    assets: Assets,
    needs: Needs,
) -> Result<(), Box<dyn std::error::Error>> {
    let Assets {
        jmdict_file,
        kanjidic2_file,
        leeds_file,
        tatoeba_directory,
        indices_file,
        ipadic_source,
        ipadic_build,
        audio_directory,
        audio_index,
    } = assets;

    let jmdict_bar = (needs.jmdict && needs.downloads).then(|| bytes_bar(None, "JMdict (dl)"));
    let kanji_bar = (needs.kanji && needs.downloads).then(|| bytes_bar(None, "KanjiDic2 (dl)"));
    let jpn_bar = (needs.sentences && needs.downloads).then(|| bytes_bar(None, "Tatoeba jpn (dl)"));
    let eng_bar = (needs.sentences && needs.downloads).then(|| bytes_bar(None, "Tatoeba eng (dl)"));
    let links_bar =
        (needs.sentences && needs.downloads).then(|| bytes_bar(None, "Tatoeba links (dl)"));
    let leeds_bar = (needs.freq && needs.downloads).then(|| bytes_bar(None, "Leeds (dl)"));
    let indices_bar =
        (needs.indices && needs.downloads).then(|| bytes_bar(None, "Tatoeba idx (dl)"));
    let ipadic_bar = needs
        .ipadic_download
        .then(|| bytes_bar(None, "IPAdic (dl)"));
    let audio_bar = (needs.audio && needs.downloads).then(|| bytes_bar(None, "Audio idx (dl)"));

    thread::scope(
        |s| -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
            let mut handles = Vec::new();
            if let Some(progress_bar) = jmdict_bar {
                handles.push(s.spawn(|| download_jmdict(jmdict_file, client, progress_bar)));
            }
            if let Some(progress_bar) = kanji_bar {
                handles.push(s.spawn(|| download_kanjidic2(kanjidic2_file, client, progress_bar)));
            }
            if let Some(progress_bar) = jpn_bar {
                handles.push(s.spawn(|| {
                    download_tatoeba_lang("jpn", tatoeba_directory, client, progress_bar)
                }));
            }
            if let Some(progress_bar) = eng_bar {
                handles.push(s.spawn(|| {
                    download_tatoeba_lang("eng", tatoeba_directory, client, progress_bar)
                }));
            }
            if let Some(progress_bar) = links_bar {
                handles.push(
                    s.spawn(|| download_tatoeba_links(tatoeba_directory, client, progress_bar)),
                );
            }
            if let Some(progress_bar) = leeds_bar {
                handles.push(s.spawn(|| download_leeds(leeds_file, client, progress_bar)));
            }
            if let Some(progress_bar) = indices_bar {
                handles.push(
                    s.spawn(|| download_tatoeba_indices(tatoeba_directory, client, progress_bar)),
                );
            }
            if let Some(progress_bar) = ipadic_bar {
                handles.push(s.spawn(|| download_ipadic(ipadic_source, client, progress_bar)));
            }
            if let Some(progress_bar) = audio_bar {
                handles
                    .push(s.spawn(|| download_audio_index(audio_directory, client, progress_bar)));
            }
            for handle in handles {
                handle.join().expect("download thread panicked")?;
            }
            Ok(())
        },
    )
    .map_err(|e| -> Box<dyn std::error::Error> { e })?;

    if needs.jmdict {
        jmdict::import(jmdict_file, conn)?;
    }
    if needs.kanji {
        kanjidic2::import(kanjidic2_file, conn)?;
    }
    if needs.sentences {
        let jpn_map = tatoeba::parse_sentences(tatoeba_directory, "jpn")?;
        let eng_map = tatoeba::parse_sentences(tatoeba_directory, "eng")?;
        let links = tatoeba::parse_links(tatoeba_directory, &jpn_map, &eng_map)?;
        load_sentences(jpn_map, eng_map, links, conn)?;
    }
    if needs.indices {
        indices::import(indices_file, conn)?;
    }
    if needs.kanas {
        kanas::import(conn)?;
    }
    if needs.freq {
        leeds::import(leeds_file, conn)?;
    }
    if needs.audio {
        audio::import(audio_index, conn)?;
    }
    if needs.ipadic {
        ipadic::build(ipadic_source, ipadic_build)?;
    }

    Ok(())
}
