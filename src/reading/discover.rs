use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use serde_json::Value;

const REFERENCE_KEYS: [&str; 6] = ["slug", "id", "name", "key", "pageid", "title"];
const TITLE_KEYS: [&str; 6] = ["title", "name", "headline", "label", "subject", "slug"];
const SNIPPET_KEYS: [&str; 6] = [
    "description",
    "excerpt",
    "summary",
    "snippet",
    "synopsis",
    "subtitle",
];
const COUNT_KEYS: [&str; 5] = [
    "chapter_count",
    "wordcount",
    "word_count",
    "views",
    "view_count",
];
const BODY_KEYS: [&str; 6] = [
    "content",
    "body",
    "text",
    "extract",
    "description",
    "chapter_content",
];
const IMAGE_KEYS: [&str; 4] = ["url", "src", "image", "link"];
const OPEN_CHAPTER_TRIES: usize = 4;
const TLD_PARTS: [&str; 14] = [
    "com", "net", "org", "jp", "co", "or", "ne", "ac", "gr", "io", "dev", "app", "info", "moe",
];

const LIST_PATHS: [&str; 20] = [
    "/api/v2/items",
    "/api/v1/articles",
    "/api/v2/posts",
    "/api/items",
    "/api/series",
    "/api/manga",
    "/api/comics",
    "/api/posts",
    "/api/articles",
    "/api/novels",
    "/api/books",
    "/api/v1/series",
    "/api/v1/posts",
    "/api/list",
    "/manga",
    "/series",
    "/comics",
    "/posts",
    "/articles",
    "/items",
];

const ARRAY_HINTS: [&str; 7] = [
    "data", "results", "items", "series", "posts", "articles", "list",
];

const CONNECT_PATIENCE: Duration = Duration::from_secs(4);
const PROBE_PATIENCE: Duration = Duration::from_secs(6);
const WHOLE_HUNT: Duration = Duration::from_secs(20);

pub struct Found {
    pub id: String,
    pub label: String,
    pub shape: String,
    pub toml: String,
}

fn impatient(client: &Client) -> Client {
    Client::builder()
        .user_agent(crate::import::download::USER_AGENT)
        .connect_timeout(CONNECT_PATIENCE)
        .timeout(PROBE_PATIENCE)
        .build()
        .unwrap_or_else(|_| client.clone())
}

fn origin(entered: &str) -> Option<(String, String)> {
    let trimmed = entered.trim().trim_end_matches('/');
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let rest = with_scheme.split_once("://")?.1;
    let host = rest.split('/').next()?.to_string();

    if host.is_empty() || !host.contains('.') {
        return None;
    }

    Some((format!("https://{host}"), host))
}

fn capitalised(value: &str) -> String {
    let mut glyphs = value.chars();

    match glyphs.next() {
        Some(first) => first.to_uppercase().collect::<String>() + glyphs.as_str(),
        None => value.to_string(),
    }
}

fn label_from(host: &str) -> String {
    let mut parts: Vec<&str> = host
        .split('.')
        .filter(|part| !part.starts_with("www") && *part != "api")
        .collect();

    while parts.len() > 1
        && parts
            .last()
            .is_some_and(|last| TLD_PARTS.contains(last) || last.len() == 2)
    {
        parts.pop();
    }

    let Some(name) = parts.pop() else {
        return capitalised(host);
    };

    if parts.is_empty() {
        capitalised(name)
    } else {
        format!("{} ({})", capitalised(name), parts.join("."))
    }
}

fn identifier(host: &str) -> String {
    crate::reading::images::slug(host.trim_start_matches("www.")).to_lowercase()
}

fn text_at(client: &Client, url: &str) -> Option<String> {
    client
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .text()
        .ok()
        .filter(|body| !body.is_empty())
}

fn json_at(client: &Client, url: &str) -> Option<Value> {
    let payload: Value = serde_json::from_str(&text_at(client, url)?).ok()?;

    let complaining = payload
        .get("errors")
        .map(|found| !found.is_null())
        .unwrap_or(false)
        || payload
            .get("result")
            .and_then(Value::as_str)
            .is_some_and(|result| result == "error");

    (!complaining).then_some(payload)
}

const NOT_CONTENT: [&str; 4] = ["errors", "warnings", "messages", "links"];

fn objects(value: &Value) -> bool {
    matches!(value, Value::Array(items)
        if !items.is_empty() && items.iter().all(|item| item.is_object()))
}

fn find_array(value: &Value, prefix: &str, depth: usize) -> Option<String> {
    if depth == 0 {
        return None;
    }

    if objects(value) {
        return Some(prefix.to_string());
    }

    let Value::Object(fields) = value else {
        return None;
    };

    let mut best: Option<String> = None;

    for hint in ARRAY_HINTS {
        if let Some(found) = fields.get(hint)
            && objects(found)
        {
            return Some(join(prefix, hint));
        }
    }

    for (name, found) in fields {
        if objects(found) && !NOT_CONTENT.contains(&name.as_str()) {
            best.get_or_insert_with(|| join(prefix, name));
        }
    }

    if best.is_some() {
        return best;
    }

    for (name, found) in fields {
        if let Some(deeper) = find_array(found, &join(prefix, name), depth - 1) {
            return Some(deeper);
        }
    }

    None
}

fn at_path<'a>(payload: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(payload);
    }

    payload.pointer(&format!("/{}", path.replace('.', "/")))
}

fn first_of<'a>(payload: &'a Value, path: &str) -> Option<&'a Value> {
    at_path(payload, path)?.as_array()?.first()
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}.{name}")
    }
}

const NESTS: [&str; 3] = ["attributes", "fields", "properties"];

fn pick_key(item: &Value, wanted: &[&str]) -> Option<String> {
    if let Some(direct) = pick_within(item, wanted) {
        return Some(direct);
    }

    NESTS.iter().find_map(|nest| {
        let inner = item.get(*nest)?;
        pick_within(inner, wanted).map(|found| format!("{nest}.{found}"))
    })
}

fn pick_within(item: &Value, wanted: &[&str]) -> Option<String> {
    let fields = item.as_object()?;

    for name in wanted {
        match fields.get(*name) {
            Some(Value::String(found)) if !found.trim().is_empty() => {
                return Some((*name).to_string());
            }
            Some(Value::Number(_)) => return Some((*name).to_string()),
            Some(Value::Object(nested)) => {
                if let Some(Value::String(found)) = nested.get("rendered")
                    && !found.trim().is_empty()
                {
                    return Some(format!("{name}.rendered"));
                }

                if nested.values().next().is_some_and(Value::is_string) {
                    return Some(format!("{name}.*"));
                }
            }
            _ => {}
        }
    }

    None
}

fn looks_like_image(value: &str) -> bool {
    let stem = value.split(['?', '#']).next().unwrap_or(value);

    crate::reading::images::KNOWN.iter().any(|extension| {
        stem.to_ascii_lowercase()
            .ends_with(&format!(".{extension}"))
    })
}

fn mediawiki(client: &Client, base: &str, host: &str) -> Option<Found> {
    for root in ["/w/api.php", "/api.php"] {
        let probe = format!("{base}{root}?action=query&meta=siteinfo&format=json&formatversion=2");
        let Some(payload) = json_at(client, &probe) else {
            continue;
        };

        if payload.pointer("/query/general").is_none() {
            continue;
        }

        let id = identifier(host);
        let label = label_from(host);
        let toml = format!(
            r#"id = "{id}"
label = "{label}"
kind = "article"
lang = "ja"
description = "Discovered automatically — a MediaWiki wiki at {host}."

[suggest]
url = "{base}{root}?action=query&list=random&rnnamespace=0&rnlimit={{limit}}&format=json&formatversion=2"
items = "query.random"
reference = "title"
title = "title"

[search]
url = "{base}{root}?action=query&list=search&srsearch={{query}}&srlimit={{limit}}&format=json&formatversion=2"
items = "query.search"
reference = "title"
title = "title"
words = "wordcount"

[fetch]
url = "{base}{root}?action=query&prop=extracts&explaintext=1&titles={{reference}}&format=json&formatversion=2&redirects=1"
title = "query.pages.0.title"
body = "query.pages.0.extract"
"#
        );

        return Some(Found {
            id,
            label,
            shape: "MediaWiki".to_string(),
            toml,
        });
    }

    None
}

const WORTH_READING: [&str; 7] = [
    "manga", "comic", "novel", "book", "story", "chapter", "webtoon",
];
const LONG_FORM: [&str; 5] = ["manga", "comic", "novel", "book", "webtoon"];

fn wordpress_types(client: &Client, base: &str) -> Vec<String> {
    let Some(Value::Object(types)) = json_at(client, &format!("{base}/wp-json/wp/v2/types")) else {
        return vec!["posts".to_string()];
    };

    let mut wanted: Vec<String> = types
        .iter()
        .filter(|(name, _)| WORTH_READING.iter().any(|kind| name.contains(kind)))
        .map(|(name, entry)| {
            entry
                .get("rest_base")
                .and_then(Value::as_str)
                .unwrap_or(name)
                .to_string()
        })
        .collect();

    wanted.sort_by_key(|name| {
        WORTH_READING
            .iter()
            .position(|kind| name.contains(kind))
            .unwrap_or(usize::MAX)
    });

    wanted.push("posts".to_string());
    wanted
}

fn wordpress(client: &Client, base: &str, host: &str) -> Option<Found> {
    let kinds = wordpress_types(client, base);

    let kind = kinds.into_iter().find(|kind| {
        let Some(payload) = json_at(client, &format!("{base}/wp-json/wp/v2/{kind}?per_page=1"))
        else {
            return false;
        };

        objects(&payload)
            && payload
                .as_array()
                .and_then(|items| items.first())
                .is_some_and(|item| pick_key(item, &["title"]).is_some())
    })?;

    let id = identifier(host);
    let label = label_from(host);
    let long_form = LONG_FORM.iter().any(|known| kind.contains(known));
    let document = if long_form { "book" } else { "article" };

    let toml = format!(
        r#"id = "{id}"
label = "{label}"
kind = "{document}"
lang = "ja"
description = "Discovered automatically — a WordPress site at {host}, reading its \"{kind}\"."

[suggest]
url = "{base}/wp-json/wp/v2/{kind}?per_page={{limit}}"
items = ""
reference = "id"
title = "title.rendered"
snippet = "excerpt.rendered"

[search]
url = "{base}/wp-json/wp/v2/{kind}?search={{query}}&per_page={{limit}}"
items = ""
reference = "id"
title = "title.rendered"
snippet = "excerpt.rendered"

[fetch]
url = "{base}/wp-json/wp/v2/{kind}/{{reference}}"
title = "title.rendered"
body = "content.rendered"
"#
    );

    Some(Found {
        id,
        label,
        shape: format!("WordPress ({kind})"),
        toml,
    })
}

fn api_hosts(page: &str, host: &str, base: &str) -> Vec<String> {
    let mut found = vec![
        format!("https://api.{}", host.trim_start_matches("www.")),
        base.to_string(),
    ];

    let mut at = 0;
    while let Some(start) = page[at..].find("https://") {
        let from = at + start;
        let end = page[from..]
            .find(|glyph: char| {
                glyph == '"' || glyph == '\'' || glyph == '<' || glyph == ' ' || glyph == '\\'
            })
            .map(|offset| from + offset)
            .unwrap_or(page.len());

        let candidate = &page[from..end];

        if (candidate.contains("/api") || candidate.contains("//api."))
            && let Some((base, _)) = origin(candidate)
            && !found.contains(&base)
        {
            found.push(base);
        }

        at = end.max(from + 8);
    }

    found.truncate(3);
    found
}

fn image_array(value: &Value, prefix: &str, depth: usize) -> Option<(String, Option<String>)> {
    match value {
        Value::Array(items) => {
            let first = items.first()?;

            if let Value::String(link) = first {
                return looks_like_image(link).then(|| (prefix.to_string(), None));
            }

            let key = IMAGE_KEYS.iter().find(|name| {
                first
                    .get(**name)
                    .and_then(Value::as_str)
                    .is_some_and(looks_like_image)
            })?;

            Some((prefix.to_string(), Some((*key).to_string())))
        }
        Value::Object(fields) if depth > 0 => fields
            .iter()
            .find_map(|(name, found)| image_array(found, &join(prefix, name), depth - 1)),
        _ => None,
    }
}

fn locked(item: &Value) -> bool {
    ["is_premium", "is_locked", "premium", "locked", "paid"]
        .iter()
        .any(|flag| item.get(*flag).and_then(Value::as_bool).unwrap_or(false))
}

fn serial_probe(
    client: &Client,
    base: &str,
    list: &str,
    reference: &str,
) -> Option<(String, String)> {
    let chapters_url = format!("{base}{list}/{reference}/chapters");
    let payload = json_at(client, &chapters_url)?;
    let items = find_array(&payload, "", 3)?;

    let all = at_path(&payload, &items)?.as_array()?;

    let sample = all.first()?;
    let chapter_ref = pick_key(sample, &REFERENCE_KEYS)?;

    let reachable: Vec<&Value> = all
        .iter()
        .rev()
        .filter(|item| !locked(item))
        .chain(all.iter().rev())
        .take(OPEN_CHAPTER_TRIES)
        .collect();

    let (page_items, image_key) = reachable.iter().find_map(|chapter| {
        let name = chapter.get(&chapter_ref)?.as_str()?;
        let pages = json_at(client, &format!("{base}{list}/{reference}/chapters/{name}"))?;

        image_array(&pages, "", 5)
    })?;

    let number = pick_key(sample, &["number", "chapter", "index"]);

    let chapters_block = format!(
        r#"
[chapters]
url = "{base}{list}/{{reference}}/chapters"
items = "{items}"
reference = "{chapter_ref}"{}
newest_first = true
"#,
        number
            .map(|key| format!("\nnumber = \"{key}\""))
            .unwrap_or_default()
    );

    let pages_block = format!(
        r#"
[pages]
url = "{base}{list}/{{reference}}/chapters/{{chapter}}"
items = "{page_items}"{}
"#,
        image_key
            .map(|key| format!("\nimage = \"{key}\""))
            .unwrap_or_default()
    );

    Some((chapters_block, pages_block))
}

fn json_api(client: &Client, base: &str, host: &str, page: &str, until: Instant) -> Option<Found> {
    for api in api_hosts(page, host, base) {
        for list in LIST_PATHS {
            if Instant::now() >= until {
                return None;
            }

            let probe = format!("{api}{list}");
            let Some(payload) = json_at(client, &probe) else {
                continue;
            };

            let Some(items) = find_array(&payload, "", 3) else {
                continue;
            };

            let Some(sample) = first_of(&payload, &items) else {
                continue;
            };

            let Some(reference) = pick_key(sample, &REFERENCE_KEYS) else {
                continue;
            };
            let Some(title) = pick_key(sample, &TITLE_KEYS) else {
                continue;
            };

            let snippet = pick_key(sample, &SNIPPET_KEYS);
            let words = pick_key(sample, &COUNT_KEYS);
            let example = sample.get(&reference).and_then(Value::as_str);

            let serial = example.and_then(|found| serial_probe(client, &api, list, found));

            let body = if serial.is_none() {
                pick_key(sample, &BODY_KEYS)
            } else {
                None
            };

            let id = identifier(host);
            let label = label_from(host);
            let kind = if serial.is_some() { "manga" } else { "article" };

            let mut toml = format!(
                r#"id = "{id}"
label = "{label}"
kind = "{kind}"
lang = "ja"
description = "Discovered automatically — a JSON API at {api}."
referer = "{base}/"

[suggest]
url = "{api}{list}"
items = "{items}"
reference = "{reference}"
title = "{title}"{}{}
"#,
                snippet
                    .as_ref()
                    .map(|key| format!("\nsnippet = \"{key}\""))
                    .unwrap_or_default(),
                words
                    .as_ref()
                    .map(|key| format!("\nwords = \"{key}\""))
                    .unwrap_or_default(),
            );

            if json_at(client, &format!("{api}/api/search?q=a")).is_some() {
                toml.push_str(&format!(
                    r#"
[search]
url = "{api}/api/search?q={{query}}"
items = "{items}"
reference = "{reference}"
title = "{title}"{}
"#,
                    snippet
                        .as_ref()
                        .map(|key| format!("\nsnippet = \"{key}\""))
                        .unwrap_or_default()
                ));
            }

            match serial {
                Some((chapters, pages)) => {
                    toml.push_str(&chapters);
                    toml.push_str(&pages);
                }
                None => {
                    let body = body.unwrap_or_else(|| "description".to_string());
                    toml.push_str(&format!(
                        r#"
[fetch]
url = "{api}{list}/{{reference}}"
title = "{title}"
body = "{body}"
"#
                    ));
                }
            }

            return Some(Found {
                id,
                label,
                shape: format!("JSON API at {api}"),
                toml,
            });
        }
    }

    None
}

fn feed_links(page: &str, base: &str) -> Vec<String> {
    let lowered = page.to_lowercase();
    let mut found = Vec::new();
    let mut at = 0;

    while let Some(start) = lowered[at..].find("<link") {
        let from = at + start;
        let end = lowered[from..]
            .find('>')
            .map(|offset| from + offset)
            .unwrap_or(lowered.len());

        let tag = &page[from..end];
        let tag_lower = &lowered[from..end];

        if (tag_lower.contains("application/rss+xml") || tag_lower.contains("application/atom+xml"))
            && let Some(href) = attribute_value(tag, "href")
        {
            found.push(if href.starts_with("http") {
                href
            } else if let Some(rest) = href.strip_prefix("//") {
                format!("https://{rest}")
            } else {
                format!("{base}/{}", href.trim_start_matches('/'))
            });
        }

        at = end.max(from + 5);
    }

    found
}

fn attribute_value(tag: &str, name: &str) -> Option<String> {
    let lowered = tag.to_lowercase();
    let mut at = 0;

    while let Some(start) = lowered[at..].find(name) {
        let from = at + start;
        let after = &tag[from + name.len()..];
        let trimmed = after.trim_start();

        if let Some(rest) = trimmed.strip_prefix('=') {
            let rest = rest.trim_start();
            let quote = rest.chars().next()?;

            if quote == '"' || quote == '\'' {
                return rest[1..].split(quote).next().map(str::to_string);
            }
        }

        at = from + name.len();
    }

    None
}

fn as_feed(body: &str) -> bool {
    let head = body.trim_start();

    (head.starts_with("<?xml") || head.starts_with("<rss") || head.starts_with("<feed"))
        && (body.contains("<item") || body.contains("<entry"))
}

fn feed_descriptor(host: &str, url: &str) -> Found {
    let id = identifier(host);
    let label = label_from(host);
    let toml = format!(
        r#"id = "{id}"
label = "{label}"
kind = "article"
lang = "ja"
description = "Discovered automatically — a feed at {url}."
caveat = "Feeds usually carry summaries rather than whole articles."

[feed]
url = "{url}"
"#
    );

    Found {
        id,
        label,
        shape: "RSS/Atom feed".to_string(),
        toml,
    }
}

fn direct_feed(client: &Client, entered: &str, host: &str) -> Option<Found> {
    let url = if entered.contains("://") {
        entered.trim().to_string()
    } else {
        format!("https://{}", entered.trim())
    };

    if !url.trim_end_matches('/').contains('/') {
        return None;
    }

    let body = text_at(client, &url)?;
    as_feed(&body).then(|| feed_descriptor(host, &url))
}

fn rss(client: &Client, base: &str, host: &str, page: &str, until: Instant) -> Option<Found> {
    let mut tries = feed_links(page, base);

    for path in [
        "/feed",
        "/rss",
        "/index.xml",
        "/feed.xml",
        "/atom.xml",
        "/rss.xml",
        "/feed/rss2",
        "/news/rss_2.0/",
    ] {
        tries.push(format!("{base}{path}"));
    }

    tries.truncate(12);

    tries
        .iter()
        .take_while(|_| Instant::now() < until)
        .find(|candidate| text_at(client, candidate).is_some_and(|body| as_feed(&body)))
        .map(|candidate| feed_descriptor(host, candidate))
}

pub fn probe(client: &Client, entered: &str) -> std::result::Result<Found, Vec<String>> {
    let Some((base, host)) = origin(entered) else {
        return Err(vec![crate::i18n::t("reading.discover.bad_url")]);
    };

    let client = &impatient(client);
    let deadline = Instant::now() + WHOLE_HUNT;

    let mut tried = Vec::new();

    if let Some(found) = direct_feed(client, entered, &host) {
        return Ok(found);
    }

    if let Some(found) = mediawiki(client, &base, &host) {
        return Ok(found);
    }
    tried.push("MediaWiki".to_string());

    if let Some(found) = wordpress(client, &base, &host) {
        return Ok(found);
    }
    tried.push("WordPress".to_string());

    let page = text_at(client, &base).unwrap_or_default();

    if let Some(found) = json_api(client, &base, &host, &page, deadline) {
        return Ok(found);
    }
    tried.push("JSON API".to_string());

    if let Some(found) = rss(client, &base, &host, &page, deadline + WHOLE_HUNT) {
        return Ok(found);
    }
    tried.push("RSS/Atom".to_string());

    Err(tried)
}
