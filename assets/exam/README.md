# Writing an exam for clihongo

An exam is a **folder**, not a file. Copy this one, edit `exam.toml`, and you have your own. Everything is plain text you can read, diff and hand to someone else, and nothing about it touches the network.

---

## Where an exam lives

To install one, open **Exams** and press `a`. That opens a folder browser starting at Home, Desktop, Downloads and Documents, with folders holding an `exam.toml` marked so you can spot them. Pick yours and clihongo copies it into place, then offers to delete the original.

You can also just put the folder where clihongo keeps them:

| platform | path |
| --- | --- |
| **Linux** | `~/.local/share/clihongo/exams/` |
| **macOS** | `~/Library/Application Support/clihongo/exams/` |
| **Windows** | `%APPDATA%\clihongo\data\exams\` (note the `data`) |

The file browser is only a convenience, so if you would rather move folders around yourself, nothing stops you.

```
my-exam/
  exam.toml
  audio/          only if there are listening questions
  passages/       only if a passage is too long to sit in the TOML
```

Zip the folder and hand it to someone. That is the whole distribution method: nothing is uploaded anywhere, nothing needs an account, and attempt history is kept in the local database rather than in the folder, so an exam stays shareable no matter how many times you sit it.

---

## The shape

Three levels, in this order:

| level | what it is |
| --- | --- |
| `[exam]` | the whole thing, written once |
| `[[paper]]` | a sitting with its own clock (試験科目). The JLPT has two or three |
| `[[paper.part]]` | a もんだい: one set of instructions covering the questions under it |
| `[[paper.part.question]]` | one question |

Indentation is decorative. TOML attaches each `[[paper.part]]` to the `[[paper]]` above it, and each `[[paper.part.question]]` to the `[[paper.part]]` above it, purely by the order they appear in the file. Indent them if it helps you read, or don't.

```toml
[exam]
id = "example"
title = "clihongo example exam"
level = "N5"
author = "you"
description = "A short N5-shaped exam. Not a JLPT paper."

[[paper]]
id = "vocabulary"
title = "言語知識（文字・語彙）"
minutes = 6
```

`minutes` is the clock for that paper in exam mode, and is ignored in study mode. `level`, `author` and `description` are optional and are only ever shown to the person picking the exam.

---

## Writing a question

The plain case needs three fields:

```toml
[[paper.part.question]]
text = "わたしの へやは [広い]です。"
options = ["ひるい", "ひろい", "こうい", "からい"]
answer = 2
explanation = "広い is ひろい. こう is the on'yomi of 校/高, not 広 in this word."
```

`answer` is **1-based**, so it matches the 1・2・3・4 printed on a real answer key and you can copy a key straight across without counting from zero.

`explanation` is optional and is shown after the question is answered. It is the main thing clihongo gives you that a paper exam does not, so it is worth writing even when the answer looks obvious.

<details>
<summary><b>Every field a question can carry</b></summary>

| field | what it does |
| --- | --- |
| `text` | the question as printed. Optional for listening questions where nothing is printed |
| `options` | the choices, in order |
| `answer` | which one is right, counting from 1 |
| `explanation` | shown after answering. Optional but worth writing |
| `audio` | a recording, relative to the exam folder |
| `script` | what the recording says, shown only after answering |
| `spoken_options` | how many choices are spoken rather than printed |
| `plays` | replay cap for this question, overriding the part's |
| `image` | stored for a future graphical version, not displayed today |
| `prompt` | the task, for writing questions |
| `min_chars`, `max_chars` | the length window for a writing answer |
| `checklist` | things to self-check, shown alongside a writing answer |

</details>

### Marking up the text

- `[広い]` underlines a span, for questions that ask about one word.
- `私{わたし}` adds a reading, shown as 私（わたし）. The reading attaches to the kanji immediately before it, so `わたし{...}` is an error rather than a silent no-op.
- Write `＿` and `★` literally for 文の組み立て questions. They are ordinary characters and clihongo does nothing special with them:

  ```toml
  text = "わたしは ＿ ＿ ★ ＿ ならいました。"
  options = ["に", "日本語", "せんせい", "を"]
  answer = 2
  ```

- A literal bracket is escaped with a backslash: `\[`, `\]`, `\{`, `\}`. An unmatched one is caught when the exam loads and told to you by name, so you will not discover it mid-test.

### Passages shared by several questions

Put the passage on the **part**, not the question. Every question under that part sees it.

```toml
[[paper.part]]
number = 3
instructions = "つぎの ぶんしょうを 読んで、しつもんに こたえて ください。"
passage = """
わたしは 山田です。…
"""
```

For anything long, use `passage_file = "passages/3.txt"` instead and keep the prose out of your TOML. Paths are relative to the exam folder and use forward slashes on every platform, Windows included.

### Listening

```toml
[[paper.part]]
number = 1
instructions = "はなしを きいて、いちばん いい ものを ひとつ えらんで ください。"
plays = 1

  [[paper.part.question]]
  audio = "audio/1-1.mp3"
  script = "男：あしたは 何時に 来ますか。女：九時に 行きます。"
  options = ["七時", "八時", "九時", "十時"]
  answer = 3
```

`plays` caps how many times a recording can be played in exam mode. It **defaults to 1**, which is what the JLPT does, so leaving it out gives you the strict behaviour rather than the lenient one. Set `0` for unlimited. A `plays` on a question overrides the one on its part, which is how you let a single hard question be replayed without loosening the whole paper. You choose *when* to play; the cap only limits how often. Study mode ignores it completely.

> [!WARNING]
> **Audio must be `.mp3`, `.wav`, `.ogg`, `.oga` or `.flac`.** Anything else is refused when the exam loads, rather than playing silence in the middle of a timed test. If your recorder produces `.m4a` or `.opus`, convert it first: `ffmpeg -i in.m4a out.mp3` does the job.

`script` is optional and shown only after answering, so it costs the test-taker nothing and helps them enormously afterwards.

For 即時応答 questions, where nothing is printed and the choices are spoken, say how many choices there are and leave `options` out:

```toml
[[paper.part.question]]
audio = "audio/4-2.mp3"
spoken_options = 3
answer = 2
```

**Pictures.** A terminal cannot show them. If a question depends on an image, describe the choices in words in `options` instead, along the lines of `"カレンダーの 7月"`. You may still record `image = "images/4-2.png"`; it is stored for a future graphical version and is not displayed today.

### Writing tasks

Not part of the JLPT, which is entirely multiple choice. This is a clihongo extension, meant for teachers and for anyone who wants something to show a person who can actually read it.

```toml
[[paper.part]]
number = 1
kind = "writing"
instructions = "つぎの テーマで 文を 書いて ください。"

  [[paper.part.question]]
  prompt = "あなたの すきな きせつに ついて 書いて ください。"
  min_chars = 80
  max_chars = 200
  checklist = ["りゆうを 「〜から」で 書きましたか。"]
```

clihongo saves what you wrote and shows it back with a character count, the checklist, and which of the words you used you had already learned. It does **not** grade it, because no tool honestly can. The answer is kept like any other response and can be revisited later, which is the point: show it to a teacher, post it somewhere for feedback, or talk it through with an AI chatbot.

---

## Things that will bite you

**Filenames are case-sensitive on Linux and not on macOS or Windows.** `Audio/1.mp3` and `audio/1.mp3` are the same file on your machine and two different files on somebody else's. clihongo finds the file either way, then refuses to load the exam and tells you the real spelling, precisely so the problem surfaces on your machine instead of theirs.

**Save as UTF-8, not Shift-JIS.** A byte-order mark is fine and gets stripped, and CRLF line endings are fine too, so Notepad will not ruin your day.

> [!CAUTION]
> **`answer` counts from 1.** An off-by-one here is completely silent: you get a working exam that marks the wrong option correct. It is worth checking a few by hand against your key before you share it.

**Explanations are not translated.** The app's own text follows the user's language setting, but everything you write is shown exactly as you wrote it. Write your explanations in the language your students actually read.

**Problems stop the whole exam, not just one question.** Anything wrong (a missing audio file, an unclosed bracket, a format clihongo cannot play) is collected and shown as a list, and nothing loads until it is fixed. That is deliberate: a half-loaded exam wastes a sitting, and you would rather find out before.

---

## Editing from inside the app

From the Exams list, with an exam highlighted:

- `e` opens its `exam.toml` in your editor (`$VISUAL`, then `$EDITOR`, then whatever your system opens `.toml` with). clihongo re-checks the file when you come back and tells you if you broke it.
- `m` opens a file browser to copy an audio file or an image into the exam, then prints the exact relative path to paste into `exam.toml`, so you never have to work out what the path should be.
- `a` imports a whole exam folder from anywhere on your computer.
