# Reading sources

Every `.toml` file in this folder is a **source**: a place clihongo can list and fetch Japanese
text from. Drop one in and it appears on the Sources screen the next time you open Reading.

**You probably don't need to write one.** On the Sources screen press `a`, paste a site address,
and clihongo will work out how to read it — it recognises MediaWiki wikis, WordPress sites, JSON
APIs (including manga APIs with chapters and page images), and RSS/Atom feeds, writes the
descriptor for you, and tests it against the live site before saving. This file is for the cases
that need a hand: a site whose interface clihongo can't guess, or one that needs CSS selectors.

The rest of this guide describes the format the `a` key generates. Press `t` to load a
hand-written descriptor, and `x` to remove one you added.

You can also add a descriptor from inside the app: on the Sources screen press `a`, pick the file,
and clihongo will run a real request against it before saving. A source that cannot answer is
refused with the reason, so you never end up with a dead entry in the list.

## What ships in this folder

**Six sources are switched on out of the box.** Every one of them reads content that is openly
licensed — public domain or Creative Commons — so clihongo can ship them without asking anything of
you. They appear on the Sources screen the first time you open Reading.

| File | What it reads | Licence of the content |
| --- | --- | --- |
| `aozora.toml` | 青空文庫 — Natsume Sōseki, with real furigana | Public domain |
| `peppercarrot.toml` | **ペッパー＆キャロット** — a webcomic, in Japanese | CC BY 4.0 |
| `ja-wikisource.toml` | Public-domain literature, documents, law | CC BY-SA |
| `ja-wikibooks.toml` | Free textbooks and study guides | CC BY-SA |
| `ja-wikivoyage.toml` | Travel guides in plain modern Japanese | CC BY-SA |
| `ja-wikinews.toml` | ~4,000 archived news articles (dormant since ~2015) | CC BY |

**Wikivoyage is the one to start with** if you just want something readable: travel guides use the
most useful register in the set — places, transport, food, everyday phrasing — where Wikisource is
pre-war literary and Wikibooks drifts into legal and technical vocabulary. **Pepper&Carrot** is the
comic: a genuinely free webcomic by David Revoy with a complete Japanese translation, no account, no
referer header, no Cloudflare.

ja.wikipedia and 小説家になろう are built into the app and need no file.

### And three that ship switched off

These end in `.example`, which means **clihongo ignores them** — only files ending in `.toml` are
read. Rename one to switch it on:

```
mv rawkuma.toml.example rawkuma.toml
```

| File | What it is | Why it is off |
| --- | --- | --- |
| `wikipedia-example.toml.example` | ja.wikipedia as a JSON-tier worked example | Wikipedia is already built in — this would just duplicate it |
| `asura.toml.example` | The JSON `[chapters]` + `[pages]` example | Not licensed to redistribute what it hosts |
| `rawkuma.toml.example` | The mixed JSON/HTML manga example | Not licensed to redistribute what it hosts |

The last two are here because they are the clearest worked examples of the manga blocks against
real sites. clihongo does not decide what you read — it is a client, like a browser, and which
sites you point it at is your choice and your responsibility. Turning one on is that choice, made
deliberately.

**Deleting a source you don't want makes it stay deleted.** clihongo records what it has already
delivered in a `.delivered` file beside these, so it will not put back something you removed — but
a source added in a later version still arrives.

## What a source can be

A descriptor can read a site in four ways, and a file picks exactly one:

| Blocks | For | Example beside this file |
| --- | --- | --- |
| `[suggest]` / `[search]` + `[fetch]` | a **JSON API** serving text | `wikipedia-example.toml.example` |
| `[suggest]` / `[search]` + `[chapters]` + `[pages]` | **manga** — series, chapters, page images, from JSON or HTML or both | `asura.toml.example`, `rawkuma.toml.example` |
| `[index]` + `[scrape]` | **server-rendered HTML**, read with CSS selectors | `aozora.toml` |
| `[index]` + `[pages]` | a **flat comic** — episodes with no chapter layer | `peppercarrot.toml` |
| `[feed]` | an **RSS or Atom feed** | — |

What it still cannot do is **log in**, or read a site that builds its pages in the browser and
exposes no interface behind them. For the second case it is worth opening your browser's network
tab: most such sites do call a JSON API, and that address is what you should paste into `a`.

## The shape of a descriptor

```toml
id = "my-source"
label = "My Source"
kind = "article"
lang = "ja"
description = "One line shown under the name on the Sources screen."
caveat = "Optional. A warning shown before you read from it."

[search]
url = "https://example.org/api/search?q={query}&n={limit}"
items = "results"
reference = "id"
title = "headline"
snippet = "summary"
words = "length"

[fetch]
url = "https://example.org/api/article/{reference}"
title = "article.title"
author = "article.byline"
body = "article.text"
license = "article.rights"
```

### The header

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | yes | Short, unique, filename-safe. Two sources with the same `id` collide. |
| `label` | yes | The name shown in the list. |
| `kind` | no | `article` (default), `book`, or `manga`. Only changes the icon and wording. |
| `lang` | no | Defaults to `ja`. Use the real language — furigana and lookup depend on it. |
| `description` | no | One line. Keep it short; it is rendered on one row. |
| `caveat` | no | Shown before reading. Use it for licence terms or content warnings. |

### `[search]` and `[suggest]`

Both produce a list of things to read. `[search]` takes what the user typed; `[suggest]` takes
nothing and is what the screen shows when it first opens — a front page, a random pick, today's
articles. **At least one of the two is required.**

`url` is a template. Three placeholders are filled in, each percent-encoded for you:

- `{query}` — what the user typed (`[search]` only)
- `{limit}` — how many results to return
- `{reference}` — `[fetch]` only, see below

The remaining fields are **paths into the JSON response**, written with dots. `query.search` means
"the `search` key inside the `query` key". A number is an array index, so `query.pages.0.extract`
reaches into the first element. There is no wildcard and no filtering — if the API buries what you
need somewhere a dotted path cannot reach, the source cannot use it.

| Field | Required | Points at |
| --- | --- | --- |
| `items` | yes | The **array** of results, relative to the whole response. |
| `reference` | yes | The identifier, relative to one item. This is what `{reference}` becomes. |
| `title` | yes | The display name, relative to one item. |
| `snippet` | no | A one-line preview, relative to one item. |
| `words` | no | A word count, relative to one item. Shown as the length estimate. |

An item missing its `reference` or `title` is dropped rather than shown broken.

### `[fetch]`

Fetches one document. `url` is a template whose `{reference}` is the `reference` you pulled out of
the search result.

Exactly one of `body` or `paragraphs` is required:

- **`body`** — a path to one long string. clihongo splits it into paragraphs itself: blank lines
  separate blocks, and lines inside a block are joined. Markdown-style `#` headings are recognised.
- **`paragraphs`** — a path to an array of strings, one paragraph each. Use this when the API has
  already done the splitting; it is more faithful than letting clihongo guess.

If both are present, `paragraphs` wins.

`title`, `author` and `license` are optional paths into the same response. Without `title` the
reference itself is used as the name.

## Manga: `[chapters]` and `[pages]`

Manga is one level deeper than an article — a series holds chapters, a chapter holds page images.
`[search]` finds the **series**; the two extra blocks walk down from there.

```toml
kind = "manga"
referer = "https://example.org/"   # some image CDNs refuse requests without one

[chapters]
url = "https://api.example.org/api/series/{reference}/chapters"
items = "data"
reference = "slug"
number = "number"            # optional; used to name chapters that have no title
newest_first = true          # the API returns newest first, so flip it

[pages]
url = "https://api.example.org/api/series/{reference}/chapters/{chapter}"
items = "data.chapter.pages"
image = "url"                # omit if the array holds plain URL strings
```

`{chapter}` is the `reference` taken from a chapter. Page images are downloaded into
`images/<source>/<series>/<chapter>/` and decoded before being kept, so a CDN that returns an error
page instead of an image is rejected rather than shown as a broken page. Removing the series from
your library deletes its cached images.

Two things real sites do that are worth knowing. Chapter `reference`s are often **not** readable —
Asura's are mostly UUIDs — which is why `number` exists. And **locked chapters return no pages at
all**, so if you are testing a descriptor by hand, use a free chapter.

### When the pages are in HTML, not JSON

Plenty of sites list chapters through an API but put the page images in the markup. Both blocks
take a **CSS selector** instead of a JSON path, and the two styles mix freely in one file:

| Block | JSON route | HTML route |
| --- | --- | --- |
| `[chapters]` | `items` + `reference` | `links` — a selector for the `<a>` elements |
| `[pages]` | `items` (+ `image`) | `images` — a selector for the `<img>` elements |

```toml
[chapters]
url = "https://example.org/wp-json/wp/v2/chapter?search={reference}&per_page=100"
items = ""
reference = "slug"
title = "title.rendered"
newest_first = true

[pages]
url = "https://example.org/{chapter}/"
images = "section[data-image-data] img"
title = "h1"                 # optional; names the chapter from the page itself
charset = "utf-8"            # optional, same rules as [scrape]
```

`images` reads `src`, and falls back to `data-src`, `data-original`, `data-lazy-src`, `data-url`
and `srcset` — lazy loading is near-universal on comic sites, and a selector that only understood
`src` would come back empty on most of them. Relative paths are resolved against the page.

**Anchor the selector on the reader, not on `img`.** A bare `img` selector will happily collect the
site logo, the advert banner and every thumbnail in the sidebar, and clihongo will dutifully
download them as pages.

### Comics with no chapters

Some works are flat — a listing of episodes, and each episode is the pages. Pair `[index]` with
`[pages]` and leave `[chapters]` out entirely:

```toml
[index]
url = "https://www.peppercarrot.com/ja/webcomics/peppercarrot.html"
items = "a[href*='/ja/webcomic/ep']"

[pages]
url = "{reference}"          # the index hands over absolute links
images = "div.webcomic-page img"
```

`{reference}` and `{chapter}` pass an absolute URL through **unencoded** — every other placeholder,
`{query}` included, is still percent-encoded. That is what lets `url = "{reference}"` work when the
listing already knows the full address.

## HTML: `[index]` and `[scrape]`

For sites that render their pages on the server. `[index]` scrapes a listing page for links,
`[scrape]` reads one of those links.

```toml
[index]
url = "https://www.aozora.gr.jp/index_pages/person148.html"
items = "ol li a"            # a CSS selector for the <a> elements
charset = "shift_jis"        # optional

[scrape]
url = "{reference}"          # the index gives absolute links, so pass them straight through
body = "div.main_text"
title = "h1.title"
author = "h2.author"
follow = "a[href*='files/']" # optional: if `body` matches nothing, click this link first
charset = "shift_jis"
```

Three things this does for you:

- **`body` behaves differently depending on how many elements it matches.** One element is treated
  as a *container*: its text is split into paragraphs on `<br>` and block boundaries. Several
  elements are treated as the paragraphs themselves, and any `<h1>`…`<h6>` among them stays a
  heading. Aozora needs the first (its text sits loose inside one `div`), a blog needs the second.
- **`<ruby>` becomes furigana.** `<ruby><rb>吾輩</rb><rt>わがはい</rt></ruby>` yields the text
  `吾輩` and a parallel reading `わがはい`, line for line with the paragraphs. This is real
  furigana from the source rather than a guess, and it only exists in the HTML tier.
- **Encoding is worked out for you.** Japanese sites are often Shift_JIS or EUC-JP and frequently
  send no charset in the header, so the `<meta>` tag is read and, failing that, Shift_JIS then
  EUC-JP are tried. Set `charset` explicitly to override.

`follow` covers sites that put the text one click from the listing — Aozora's index links to a
card page, and the card page links to the text.

## Feeds: `[feed]`

```toml
[feed]
url = "https://gigazine.net/news/rss_2.0/"
```

That is the whole block, and it cannot be combined with the others. RSS and Atom are both handled.
Where a feed carries `content:encoded` you get the whole article; most carry only a summary, which
is why a discovered feed source is labelled with a caveat saying so.

## Writing one

1. Call the API in a browser or with `curl` and look at the JSON.
2. Write the paths down by walking the keys to what you want.
3. Save the file here as `<something>.toml`, or add it with `a` on the Sources screen.

The smoke test on `a` is the fastest feedback loop: it runs `[suggest]` if you wrote one, otherwise
searches for 日本, and tells you exactly what went wrong — a bad URL, a path that is not a list, a
response that is not JSON.

## Errors you will probably hit

- **`"..." is not a list in the response`** — `items` points at an object or a string. Most APIs
  wrap their results a level or two deep.
- **`"..." holds no text`** — `body` points at something that is not a string, often because the
  API needs a flag to return plain text rather than HTML.
- **`that document came back empty`** — the paths were right but the document had nothing in it.
- **unknown field** — a typo, or a field this format does not have. The message names it and the
  line.
