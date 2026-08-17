use directories::ProjectDirs;
use std::path::PathBuf;

type R<T> = Result<T, Box<dyn std::error::Error>>;

fn data_dir() -> R<PathBuf> {
    let proj_dirs =
        ProjectDirs::from("", "", "clihongo").ok_or("could not determine data directory")?;
    Ok(proj_dirs.data_dir().to_path_buf())
}

pub fn init() -> R<()> {
    std::fs::create_dir_all(jmdict_dir()?)?;
    std::fs::create_dir_all(kanjidic2_dir()?)?;
    std::fs::create_dir_all(tatoeba_dir()?)?;
    std::fs::create_dir_all(leeds_dir()?)?;
    std::fs::create_dir_all(ipadic_source_dir()?)?;
    std::fs::create_dir_all(audio_dir()?)?;
    std::fs::create_dir_all(exams_dir()?)?;
    std::fs::create_dir_all(sources_dir()?)?;
    std::fs::create_dir_all(images_dir()?)?;

    Ok(())
}

pub fn db_path() -> R<PathBuf> {
    Ok(data_dir()?.join("clihongo.db"))
}

pub fn jmdict_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("JMdict"))
}

pub fn jmdict_path() -> R<PathBuf> {
    Ok(jmdict_dir()?.join("JMdict_e"))
}

pub fn kanjidic2_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("KanjiDic2"))
}

pub fn kanjidic2_path() -> R<PathBuf> {
    Ok(kanjidic2_dir()?.join("kanjidic2.xml"))
}

pub fn tatoeba_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("Tatoeba"))
}

pub fn tatoeba_indices_path() -> R<PathBuf> {
    Ok(tatoeba_dir()?.join("jpn_indices.csv"))
}

pub fn leeds_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("Leeds"))
}

pub fn leeds_path() -> R<PathBuf> {
    Ok(leeds_dir()?.join("internet-jp-forms.num"))
}

pub fn ipadic_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("IPAdic"))
}

pub fn ipadic_source_dir() -> R<PathBuf> {
    Ok(ipadic_dir()?.join("source"))
}

pub fn ipadic_build_dir() -> R<PathBuf> {
    Ok(ipadic_dir()?.join("dictionary"))
}

pub fn audio_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("audio"))
}

pub fn audio_index_path() -> R<PathBuf> {
    Ok(audio_dir()?.join("sentences_with_audio.csv"))
}

pub fn audio_path(audio_id: i64) -> R<PathBuf> {
    Ok(audio_dir()?.join(format!("{audio_id}.mp3")))
}

pub fn translations_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("i18n"))
}

pub fn exams_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("exams"))
}

pub fn sources_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("sources"))
}

pub fn images_dir() -> R<PathBuf> {
    Ok(data_dir()?.join("images"))
}
