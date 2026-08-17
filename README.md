<div align="center">

<img src="assets/logo.svg" alt="clihongo" width="180">

# CLIhongo

**A free, open-source CLI tool to learn Japanese at your own pace.**

No subscriptions, no accounts, no internet required after setup. Frequency-ordered vocabulary, interactive reading, real listening exercises, and full practice exam support. All powered by free, openly licensed data sources.

[![release](https://img.shields.io/github/actions/workflow/status/FrancoJ-cmd/clihongo/release.yml?label=build&style=flat-square)](../../actions)
[![downloads](https://img.shields.io/github/downloads/FrancoJ-cmd/clihongo/total?style=flat-square)](../../releases)
[![latest](https://img.shields.io/github/v/release/FrancoJ-cmd/clihongo?style=flat-square)](../../releases/latest)
[![license](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
![platforms](https://img.shields.io/badge/linux%20%C2%B7%20macos%20%C2%B7%20windows-informational?style=flat-square)

[Install](#getting-started) · [Features](#features) · [Data sources](#data-sources) · [Writing an exam](assets/exam/README.md) · [Adding a source](assets/sources/README.md)

</div>

---

## Before you start

I am not a teacher and I am not fluent, which is exactly why it works the way it does. ***clihongo is an algorithmically assembled Japanese course: open dictionaries, a frequency list, and a review loop, with no human deciding what you learn next.***

Everything it shows you comes from open, cited data: JMdict, KANJIDIC2, Tatoeba, a frequency list built from real Japanese text. None of it is my opinion about the language. What I wrote is the part around it: the scheduling, the screens, the order things arrive in.

### Why it exists

I kept bouncing off the usual tools: gamified apps, streak guilt, lesson trees that decide for you what to do and when. And I have a thing for terminals.

So I built the one I wanted. Offline after the first run, no account, no subscription, no telemetry, light enough to open between two other apps. One Rust binary, running on a machine with nothing else installed on it.

I found the open dictionaries and corpora that hold Japanese words, kanji and example sentences with English glosses, put them in a local database, and built the features the data could actually support, rather than making up some low quality workaround just to pad the list.

### What it is not

**Not a textbook, and not a substitute for study.** The one-time intro slides (kana, the number system, more over time) exist to get you moving, not to explain the language. When something like counters or number-reading rules doesn't click, look it up properly: a class, a textbook, a grammar guide. That's expected, not a gap in the tool.

What it is genuinely good at is repetition, drilling kana, kanji and words until they're automatic. That works whether you're studying alone or backing up a class with practice on the side. Understanding tends to follow the repetition, not the other way around.

**It can be wrong.** Everything is assembled automatically, with nobody checking each entry by hand, and Japanese resists that: homophones, words normally written in kana, particles that collide with rare kanji. So now and then a word turns up in an odd frequency position or with a reading you didn't expect. That's a data-matching artifact, not something you misunderstood. Check anything surprising against a source you trust, and if clihongo is the one that's wrong, open an issue :) That is how it gets fixed.

**It is ordered by real-world frequency, not JLPT level.** The goal is functional Japanese for living / visiting / working in Japan. Exam practice is a feature here, not the organising principle.

---

## Features

### Learning new material

New items arrive through **Learn new**, not out of nowhere. Each one gets a study screen before it ever becomes a card:

- Kanji show their readings, meanings, stroke count, school grade and JLPT band.

- Words show their reading, senses and frequency rank.

- Sentences show a word-by-word breakdown.

Press `[h]` on any of these and a side panel explains what every field actually means, so "grade 3" or "on reading" is never just a number you're expected to already understand.

Two guided decks run once, at the start:

- **kana tables**: Hiragana and katakana, including dakuten, the small-tsu doubling rule, long vowels, the yōon combos and the extended katakana used for foreign sounds.

- **number system**: The ten digits, place values grouped in fours rather than threes, the sound changes at 300/600/800, and counters.

You choose how many new items you're offered each day. The app tracks what you've unlocked and won't run ahead of what you can still review.

### Review (SRS)

Spaced repetition using the SM-2 algorithm, the same one Anki uses. Vocabulary is drawn in frequency order, so you learn the most useful words first. Cards come in nine shapes:

| card | you answer by |
| --- | --- |
| word to meaning | picking |
| meaning to word | picking |
| kanji to meaning | picking |
| sentence to translation | picking |
| word to reading | typing romaji |
| kana to romaji | typing romaji |
| audio to meaning | picking |
| audio to which sentence | picking |
| audio to what you heard | typing romaji |

Progress lives in a local SQLite database. Due dates, intervals and ease factors persist between sessions, and review is the only thing that ever writes them.

### Reading

Read real Japanese documents: articles, novels, and manga. The text is tokenised with a morphological analyser (`lindera`, equivalent to MeCab), so clihongo knows where words end even though Japanese doesn't use spaces. Move the cursor word by word, select a range if you want a phrase, and press Enter to look it up in the dictionary without leaving the page.

While reading you can **bookmark** a paragraph, **highlight** a passage, or attach a **note** to either. Notes are listed on their own screen and jump you back to the exact paragraph they came from. There is an optional post-it mode that keeps them visible in the margin as you read.

Nine sources work on first run:

| source | what's there |
| --- | --- |
| Wikipedia (ja) | the week's most-read pages, or search any topic |
| 小説家になろう | Japan's largest web-novel site |
| 青空文庫 | public-domain literature, with furigana |
| Pepper&Carrot | a CC-licensed webcomic, fully translated into Japanese |
| Wikisource, Wikibooks, Wikivoyage, Wikinews (ja) | the rest of the Wikimedia family |
| your own files | any `.txt` or `.md` on your disk, or a whole folder of them |

**And you can add your own.** Paste a site's address and clihongo probes it for an API or a feed and writes the descriptor for you; or write the descriptor by hand, a small `.toml` saying where the list lives and which part of the page is the text. Descriptors are plain files you can trade with other people. Manga sources get a chapter list and an in-terminal page viewer with scrolling and prefetch. `assets/sources/README.md` documents the format, with worked examples.

What you read is your business. clihongo ships only sources that are free to redistribute, and nothing you add is reported anywhere.

### Listening

Real human recordings from the Tatoeba audio pack, read aloud by volunteers. Listen and pick the meaning, pick which sentence it was, or type back what you heard. Listening only draws on sentences you have already learned, so it is ear training on material you know rather than a wall of noise.

### Dictionary

Look up any word, from a review card or straight from the middle of something you're reading:

- kana reading and romaji
- meanings, split by sense and field
- for kanji: on and kun readings, meanings, stroke count, school grade
- frequency rank, so you can tell a core word from a rare one

### Practice exams

Load a practice exam and sit in one of two modes:

- **Study**: untimed, tells you the answer straight away, replay audio freely.

- **Exam**: timed per paper, no feedback until the end, audio replay capped the way the real test caps it.

Papers, parts and instructions follow the structure of a real JLPT sitting, including reading passages, images and listening questions.

There is also a **writing** section, closer to CAE-style English exams than to the JLPT, which has none. Your answer is saved like any other response and can be revisited later: useful to show a teacher, post to a community for feedback, or talk through with an AI chatbot.

After each attempt you get a score per paper, an overall figure, and a list of words you had already learned that appeared in questions you missed. Every attempt is kept, so the exam list shows you at a glance which exams you have never sat, which you sat longest ago, and how your scores have moved.

> [!IMPORTANT]
> **On exam content:** real JLPT past papers are copyrighted by the Japan Foundation and JEES
> and cannot be bundled or redistributed. clihongo defines an open format and ships one
> hand-written example exam; you add your own, or use community-made packs. The official site
> (jlpt.jp) publishes free sample questions that are a useful format reference.

### Stats

How many items you've learned, how many reviews you've answered, your accuracy, how many cards have reached mastery, your current streak, and a list of recent sessions.

### Settings, and making it yours

Four colour themes. Romaji on slides on or off, for when the crutch stops helping. Field help on or off. New items per day. Audio off entirely, on a train for example. And **kana input**, which lets you type Japanese with no IME installed on the machine at all.

Every single string in the interface lives in `i18n/en.toml`, so the app can be translated by dropping one `.toml` file into `~/.local/share/clihongo/i18n/`. Missing keys fall back to English one line at a time, so a half-finished translation still works. Translations are very welcome upstream.

---

## Data Sources

All sources are free and openly licensed. The tool downloads and imports them on first run.

| Data                      | Source                                                                          | License                 |
| ------------------------- | ------------------------------------------------------------------------------- | ----------------------- |
| Vocabulary & definitions  | [JMdict](https://www.edrdg.org/wiki/index.php/JMdict-EDICT_Dictionary_Project)  | CC BY-SA 3.0            |
| Kanji readings & meanings | [KANJIDIC2](https://www.edrdg.org/wiki/index.php/KANJIDIC_Project)              | CC BY-SA 3.0            |
| Word frequency ordering   | [Leeds Japanese Frequency List](http://corpus.leeds.ac.uk/frqc/internet-jp.num) | Free for non-commercial |
| Example sentences         | [Tatoeba](https://tatoeba.org/en/downloads)                                     | CC BY 2.0               |
| Sentence audio            | [Tatoeba audio pack](https://tatoeba.org/en/downloads)                          | CC BY 4.0               |
| Morphological analysis    | [IPAdic](https://github.com/lindera/lindera) via `lindera`                      | NAIST (BSD-style)       |

Reading sources are separate and licensed individually: Wikimedia (CC BY-SA), 青空文庫 (public domain), Pepper&Carrot (CC BY 4.0), 小説家になろう (published free by its authors).

No API keys. No accounts. No usage limits.

---

## Exams

An exam is a **folder** holding an `exam.toml`, plus `audio/` and `passages/` subfolders if it needs them:

```
my-exam/
  exam.toml
  audio/          only if there are listening questions
  passages/       only if a passage is too long to sit in the TOML
```

To install one, open **Exams** and press `a`. That opens a folder browser starting at Home, Desktop, Downloads and Documents, with folders containing an `exam.toml` marked. Pick yours and clihongo copies it into place. You can also drop the folder straight into `~/.local/share/clihongo/exams/` yourself. Zipping the folder and handing it to someone is the whole distribution story; nothing is uploaded anywhere.

The file has three nested levels:

```toml
[exam]
id = "example"
title = "clihongo example exam"
level = "N5"

[[paper]]                       # one sitting with its own clock (試験科目)
id = "vocabulary"
title = "言語知識（文字・語彙）"
minutes = 6

  [[paper.part]]                # one もんだい: instructions covering the questions below
  number = 1
  instructions = "＿＿の ことばは ひらがなで どう かきますか。"

    [[paper.part.question]]
    text = "わたしの へやは [広い]です。"
    options = ["ひるい", "ひろい", "こうい", "からい"]
    answer = 2                  # 1-based, so it matches a printed answer key
    explanation = "広い is ひろい. こう is the on'yomi of 校/高, not 広 in this word."
```

Questions can also carry `audio`, `script`, `image`, a `plays` cap, or `kind = "writing"` with `prompt`, `min_chars`, `max_chars` and a `checklist`.
**[`assets/exam/README.md`](assets/exam/README.md) documents every field with worked examples, and [`assets/exam/exam.toml`](assets/exam/exam.toml) is a complete working exam you can copy.**

Attempt history is kept in the local database, not in the exam folder, so an exam stays shareable.

---

## Getting Started

Grab the file for your platform from **[Releases](../../releases/latest)**, unpack it, run it. No toolchain, no installer, no account.

<!-- demo GIF goes here: assets/demo.gif -->

<details>
<summary><b>Linux</b></summary>

```sh
tar -xzf clihongo-linux-x86_64.tar.gz
./clihongo
```

> [!IMPORTANT]
> Audio needs ALSA. Any desktop install already has it. On a minimal system or WSL, install `libasound2` (Debian/Ubuntu) or `alsa-lib` (Fedora/Arch) first, or the binary will not start at all.

</details>

<details>
<summary><b>macOS</b> (Intel and Apple Silicon in one file)</summary>

```sh
tar -xzf clihongo-macos-universal.tar.gz
xattr -dr com.apple.quarantine ./clihongo
./clihongo
```

> [!IMPORTANT]
> The `xattr` line is required. clihongo is not signed with an Apple Developer certificate (they cost $99/year), so macOS quarantines it and refuses to run it until you clear the flag.

</details>

<details>
<summary><b>Windows</b></summary>

Unzip and run `clihongo.exe`.

> [!WARNING]
> Use **Windows Terminal**, not the old console host, which mis-measures Japanese character widths and will draw the layout wrong.

SmartScreen may warn that the app is unrecognised, for the same signing reason as macOS. Choose "More info" then "Run anyway".

</details>

<details>
<summary><b>From source</b></summary>

```sh
cargo install --git https://github.com/FrancoJ-cmd/clihongo
```

Needs a Rust toolchain, plus `libasound2-dev` on Linux.

</details>

The first launch downloads and imports the data sources, and only ever fetches what is actually missing. Everything after that happens inside the app, from a menu:

```
Learn new
Review
Listen
Read
Exams
Stats
Settings
Quit
```

---

## Platform support & limitations

clihongo targets **Linux, macOS and Windows** from one binary. It is a terminal app for people studying at their own machine, not something meant to run on a headless server, so the limitations below are stated rather than worked around.

### Audio

Listening playback needs a sound device.

| platform | requirement |
| --- | --- |
| **Linux** | the binary links `libasound.so.2`, install `libasound2` (Debian/Ubuntu) or `alsa-lib` (Fedora/Arch). Present on any normal desktop install; missing in minimal containers and bare server images. |
| **macOS** | CoreAudio, always present |
| **Windows** | WASAPI, always present |

If no output device is found, clihongo does not fail. Audio degrades to silence and listening cards are **filtered out of the review queue** rather than served unanswerable. The same happens if you switch `Audio` off in Settings (useful on a train XD).

### Terminal

The interface uses Unicode box drawing and East-Asian character widths.

> [!WARNING]
> **On Windows, use Windows Terminal.** The legacy `conhost` console mis-measures CJK width and the layout will look wrong. This is a console limitation, not something the app can correct.

Any terminal with a font that covers Japanese will do elsewhere. A monospaced font with proper full-width glyphs (Noto Sans Mono CJK, Cascadia Code plus a CJK fallback, Menlo) looks best.

### Files you can edit yourself

Translations (`~/.local/share/clihongo/i18n/*.toml`), source descriptors and exam folders are meant to be written by hand and shared between people on different systems. Any translation is welcome upstream. They are read forgivingly:

- A **UTF-8 byte order mark** (added silently by Notepad and some editors) is stripped.
- **CRLF** and lone-CR line endings are normalised.
- Asset paths inside an exam use **forward slashes**, relative to the exam folder.

Two things that cannot be papered over. **File names are case-sensitive on Linux** but not on macOS or Windows by default, so `audio/Q1.mp3` referenced as `audio/q1.mp3` will work for its author and fail for half the people they send it to. And files must be **UTF-8**, not Shift-JIS.

### Disk

First run downloads, imports, and **keeps** the source files, so plan for roughly 1 GB before you read or listen to anything.

<details>
<summary>Where the gigabyte goes</summary>

| what | size |
| --- | --- |
| Tatoeba (sentences, links, word index) | 569 MB |
| IPAdic (morphological analyser) | 63 MB downloaded, 56 MB once built |
| JMdict | 61 MB |
| KANJIDIC2 | 15 MB |
| Leeds frequency list | under 1 MB |
| **the database built from all of it** | **~180 MB** |
| sentence audio | fetched per sentence, 10 to 60 KB each, grows as you listen |
| manga pages | cached per page you open, grows as you read |

`links.csv` alone is 434 MB of that Tatoeba figure: it maps every sentence in the corpus to every translation in every language, and clihongo needs a few thousand of those rows. Deleting the source folders after the first run is safe, since the database is what the app actually reads. They are only kept so that re-importing one piece doesn't re-download 700 MB. The two growing caches live in `audio/` and `images/` and can be deleted at any time; anything you still need is fetched again.

</details>

### Content limits

- **Listening** covers ~3,500 sentences, the ones volunteers recorded for Tatoeba. Real human voices, correct pitch accent, but a small corpus. I deliberately do **not** fill the gap with synthetic speech: free TTS gets Japanese pitch accent wrong often enough to not make the cut. Treat listening here as ear training before you go and consume real content.

- **Word-by-word breakdowns** come from Tatoeba's word index, which covers about two thirds of sentences. For the rest the breakdown is derived by morphological analysis, which is good but not perfect.

- **Frequency data** covers ~13% of the dictionary, so ordering is best-effort past the common core.

- **JLPT exams are not bundled.** The official samples are free to download from jlpt.jp but may not be redistributed, so clihongo ships a hand-written example instead and reads exam folders you provide.

- **Manga word lookup is not supported.** Pages are images, and there is no OCR.

---

## License

MIT
