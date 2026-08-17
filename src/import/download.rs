use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

use bzip2::bufread::BzDecoder;
use flate2::bufread::GzDecoder;
use std::sync::Arc;

use crate::ui::progress::Tracker;

type DlResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

pub const USER_AGENT: &str = concat!(
    "clihongo/",
    env!("CARGO_PKG_VERSION"),
    " (offline Japanese learning CLI; https://github.com/clihongo/clihongo)"
);

pub fn client() -> reqwest::Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(300))
        .build()
}

fn start(progress_bar: &Tracker, response: &reqwest::blocking::Response) {
    if let Some(len) = response.content_length() {
        progress_bar.set_total(len);
    }
}

pub fn download_jmdict(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "http://ftp.edrdg.org/pub/Nihongo/JMdict_e.gz";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let mut decoder = GzDecoder::new(bytes_stream);
    let mut output_file = File::create(path)?;
    io::copy(&mut decoder, &mut output_file)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_kanjidic2(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "http://ftp.edrdg.org/pub/Nihongo/kanjidic2.xml.gz";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let mut decoder = GzDecoder::new(bytes_stream);
    let mut output_file = File::create(path)?;
    io::copy(&mut decoder, &mut output_file)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_tatoeba_lang(
    lang_code: &str,
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = format!(
        "https://downloads.tatoeba.org/exports/per_language/{lang_code}/{lang_code}_sentences.tsv.bz2"
    );
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let mut decoder = BzDecoder::new(bytes_stream);
    let mut output_file = File::create(path.join(format!("{lang_code}_sentences.tsv")))?;
    io::copy(&mut decoder, &mut output_file)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_tatoeba_links(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "https://downloads.tatoeba.org/exports/links.tar.bz2";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let decoder = BzDecoder::new(bytes_stream);
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(path)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_tatoeba_indices(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "https://downloads.tatoeba.org/exports/jpn_indices.tar.bz2";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let decoder = BzDecoder::new(bytes_stream);
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(path)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_ipadic(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "https://lindera.dev/mecab-ipadic-2.7.0-20250920.tar.gz";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let decoder = GzDecoder::new(bytes_stream);
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(path)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_leeds(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "https://web.archive.org/web/20230101000000id_/http://corpus.leeds.ac.uk/frqc/internet-jp-forms.num";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let mut bytes_stream = BufReader::new(progress_bar.wrap(response));
    let mut output_file = File::create(path)?;
    io::copy(&mut bytes_stream, &mut output_file)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_audio_index(
    path: &Path,
    client: &reqwest::blocking::Client,
    progress_bar: Arc<Tracker>,
) -> DlResult {
    let url = "https://downloads.tatoeba.org/exports/sentences_with_audio.tar.bz2";
    let response = client.get(url).send()?.error_for_status()?;
    start(&progress_bar, &response);
    let bytes_stream = BufReader::new(progress_bar.wrap(response));
    let decoder = BzDecoder::new(bytes_stream);
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(path)?;
    progress_bar.finish();
    Ok(())
}

pub fn download_audio(
    audio_id: i64,
    path: &Path,
    client: &reqwest::blocking::Client,
) -> Result<(), Box<dyn std::error::Error>> {
    let url = format!("https://tatoeba.org/en/audio/download/{audio_id}");
    let response = client.get(url).send()?.error_for_status()?;

    let audio = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("audio/"));

    if !audio {
        return Err(format!("recording {audio_id} is not downloadable").into());
    }

    let bytes = response.bytes()?;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let partial = path.with_extension("partial");
    std::fs::write(&partial, &bytes)?;
    std::fs::rename(&partial, path)?;

    Ok(())
}
