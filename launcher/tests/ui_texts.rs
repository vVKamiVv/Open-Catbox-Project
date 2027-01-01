//! The launcher's texts (`ui/i18n.js`) against what uses them: every key the page and the scripts name has its English
//! and Chinese, none is left over, both hold the same `{holes}`, the page's own English is the table's, and the Rust
//! messages with a Chinese text are still worded so.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::LazyLock,
};

static PAGE: LazyLock<String> = LazyLock::new(|| lf(include_str!("../ui/index.html")));
static TEXTS: LazyLock<String> = LazyLock::new(|| lf(include_str!("../ui/i18n.js")));
static APP: LazyLock<String> = LazyLock::new(|| lf(include_str!("../ui/app.js")));
static MUSIC: LazyLock<String> = LazyLock::new(|| lf(include_str!("../ui/music.js")));

/// A source with the line ends the repository has: git on Windows may check it out with CRLF
fn lf(source: &str) -> String {
    source.replace("\r\n", "\n")
}

/// The lines between the one that is `first` and the next that is `last`, without their comma; comments left out
fn block(first: &'static str, last: &'static str) -> impl Iterator<Item = &'static str> {
    assert!(TEXTS.lines().any(|line| line == first), "{first}");
    TEXTS
        .lines()
        .skip_while(move |line| *line != first)
        .skip(1)
        .take_while(move |line| *line != last)
        .map(|line| line.trim().trim_end_matches(','))
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
}

/// `TEXTS`: key to [English, Chinese]
fn texts() -> BTreeMap<String, [String; 2]> {
    let mut texts = BTreeMap::new();
    for line in block("const TEXTS = {", "};") {
        let (key, pair) = line
            .split_once(": ")
            .unwrap_or_else(|| panic!("not one entry a line: {line}"));
        let key: String = serde_json::from_str(key).unwrap_or_else(|e| panic!("{e}: {line}"));
        let pair: [String; 2] =
            serde_json::from_str(pair).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert!(texts.insert(key, pair).is_none(), "twice: {line}");
    }
    assert!(texts.len() > 300, "{}", texts.len());
    texts
}

/// `FROM_RUST`: the [English, Chinese] of what the Rust side says
fn rust_texts() -> Vec<[String; 2]> {
    let texts: Vec<_> = block("const FROM_RUST = [", "];")
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}")))
        .collect();
    assert!(texts.len() > 100, "{}", texts.len());
    texts
}

/// The names in `{}`
fn holes(text: &str) -> BTreeSet<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|rest| Some(rest.split_once('}')?.0))
        .collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The strings in `"` of a script, line by line, without the comments after code
fn quoted(script: &str) -> impl Iterator<Item = &str> {
    script
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .map(|line| line.split_once(" // ").map_or(line, |(code, _)| code))
        .flat_map(|line| line.split('"').skip(1).step_by(2))
}

/// The strings of `script` that are keys: `"play.start"`, and not a file's name (`"THIRD-PARTY-NOTICES.txt"`)
fn keys(script: &str) -> BTreeSet<&str> {
    quoted(script)
        .filter(|text| {
            text.split_once('.').is_some_and(|(group, name)| {
                !group.is_empty()
                    && group.bytes().all(|b| b.is_ascii_lowercase())
                    && !name.is_empty()
                    && name.bytes().all(|b| b.is_ascii_alphanumeric())
            })
        })
        .collect()
}

/// The values of `attribute` in the page
fn marked(attribute: &str) -> Vec<&'static str> {
    PAGE.split(&format!(" {attribute}=\""))
        .skip(1)
        .map(|rest| rest.split_once('"').unwrap().0)
        .collect()
}

/// The page's own text of the element whose start tag holds `mark`, its child elements as `{1}`, `{2}`…
fn page_text(mark: &str) -> Vec<String> {
    let void = ["br", "input", "img"];
    let mut texts = Vec::new();
    for (at, _) in PAGE.match_indices(mark) {
        let mut rest = PAGE[at..].split_once('>').unwrap().1;
        let (mut text, mut depth, mut children) = (String::new(), 0, 0);
        loop {
            let (before, tag) = rest.split_once('<').unwrap();
            if depth == 0 {
                text.push_str(before);
            }
            let (tag, after) = tag.split_once('>').unwrap();
            rest = after;
            if tag.starts_with('/') {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                continue;
            }
            if depth == 0 {
                children += 1;
                text.push_str(&format!("{{{children}}}"));
            }
            if !void.contains(&tag.split_whitespace().next().unwrap()) {
                depth += 1;
            }
        }
        texts.push(one_line(&text.replace("&amp;", "&")));
    }
    texts
}

#[test]
fn every_text_has_its_english_and_chinese() {
    for (key, [english, chinese]) in &texts() {
        assert!(!english.is_empty() && !chinese.is_empty(), "{key}");
        assert_eq!(holes(english), holes(chinese), "{key}");
    }
    for [english, chinese] in &rust_texts() {
        assert!(!chinese.is_empty(), "{english}");
        assert_eq!(holes(english), holes(chinese), "{english}");
    }
}

#[test]
fn every_key_used_is_there_and_every_one_there_is_used() {
    let texts = texts();
    let mut used = BTreeSet::new();
    for attribute in [
        "data-i18n",
        "data-i18n-html",
        "data-i18n-title",
        "data-i18n-placeholder",
        "data-i18n-aria",
    ] {
        used.extend(marked(attribute).into_iter().map(|key| ("index.html", key)));
    }
    for (name, script) in [
        ("i18n.js", &*TEXTS),
        ("app.js", &*APP),
        ("music.js", &*MUSIC),
    ] {
        // the table itself names every key
        let script = script
            .rsplit_once("\nlet uiLanguage")
            .map_or(script.as_str(), |(_, code)| code);
        used.extend(keys(script).into_iter().map(|key| (name, key)));
        // a key put together from parts would pass unseen
        assert!(
            !script.contains(" t(`") && !script.contains("(t(`"),
            "{name}"
        );
    }
    assert!(used.len() > 300, "{}", used.len());
    for (file, key) in &used {
        assert!(
            texts.contains_key(*key),
            "{file} uses {key}, which i18n.js does not have"
        );
    }
    let used: BTreeSet<&str> = used.into_iter().map(|(_, key)| key).collect();
    for key in texts.keys() {
        assert!(used.contains(key.as_str()), "nothing uses {key}");
    }
}

/// The page's English shows only without i18n.js, so an edit there alone would change nothing
#[test]
fn the_pages_own_english_is_the_tables() {
    let texts = texts();
    for (attribute, plain) in [("data-i18n", true), ("data-i18n-html", false)] {
        for key in marked(attribute).into_iter().collect::<BTreeSet<_>>() {
            for text in page_text(&format!(" {attribute}=\"{key}\"")) {
                assert_eq!(text, texts[key][0], "{key}");
                assert_eq!(
                    text.contains("{1}"),
                    !plain,
                    "{key}: data-i18n-html is for a text around child elements"
                );
            }
        }
    }
    for (attribute, translated) in [
        ("title", "data-i18n-title"),
        ("placeholder", "data-i18n-placeholder"),
        ("aria-label", "data-i18n-aria"),
    ] {
        let all = marked(attribute).len();
        assert_eq!(
            all,
            marked(translated).len(),
            "each {attribute} has its {translated}"
        );
        for tag in PAGE
            .split('<')
            .filter(|tag| tag.contains(&format!(" {translated}=\"")))
        {
            let value = |name: &str| {
                tag.split_once(&format!(" {name}=\""))
                    .unwrap()
                    .1
                    .split_once('"')
                    .unwrap()
                    .0
            };
            assert_eq!(value(attribute), texts[value(translated)][0], "{tag}");
        }
    }
}

/// Words in the scripts that are not keys would stay English
#[test]
fn no_text_of_the_scripts_is_left_out() {
    let names = [
        "Catbox English",
        "Catbox X",
        "Umineko no Naku Koro ni Saku",
        "Enter",
        "Escape",
        // the episodes' names, English in every language
        "Legend",
        "Turn",
        "Banquet",
        "Alliance",
        "End",
        "Dawn",
        "Requiem",
        "Twilight",
    ];
    for (file, script) in [("app.js", &*APP), ("music.js", &*MUSIC)] {
        for text in quoted(script) {
            let word = text.len() > 1
                && text.as_bytes()[0].is_ascii_uppercase()
                && text.as_bytes()[1].is_ascii_lowercase();
            assert!(
                !word || names.contains(&text),
                "{file}: {text:?} is not in i18n.js"
            );
        }
    }
}

/// Text in the page that is not marked would stay English
#[test]
fn no_text_of_the_page_is_left_unmarked() {
    // names, and what is the same in every language
    let same = [
        "Open Catbox",
        "Open",
        "Catbox",
        "OpenCatbox",
        "English",
        "简体中文",
        "prod.keys",
        "title.keys",
        "OpenGL ES",
        "Vulkan",
        "Open Catbox Project",
        "TruEKami",
        "shin",
        "Catbox English",
        "Catbox X",
        "うみねこのなく頃に咲",
        "猫箱",
        "▼",
        "Enter ↵",
        "0:00",
        "1",
        "·",
        "&#9654;",
    ];
    let body = PAGE.split_once("<body>").unwrap().1;
    let mut in_marked = Vec::new(); // the open elements, and whether their text is marked
    for part in body.split('<').skip(1) {
        let Some((tag, text)) = part.split_once('>') else {
            continue;
        };
        if tag.starts_with("!--") {
            continue;
        }
        let name = tag.split_whitespace().next().unwrap();
        if name.starts_with('/') {
            in_marked.pop();
        } else if !["br", "input", "path", "img"].contains(&name) {
            in_marked.push(tag.contains(" data-i18n=\"") || tag.contains(" data-i18n-html=\""));
        }
        let text = one_line(text);
        assert!(
            text.is_empty() || in_marked.last() == Some(&true) || same.contains(&text.as_str()),
            "not marked with data-i18n: {text:?} after <{tag}>"
        );
    }
}

/// A text with every `{hole}`, whatever is in it, as `{}`
fn shape(text: &str) -> String {
    let mut pieces = text.split('{');
    let mut shape = pieces.next().unwrap().to_string();
    for piece in pieces {
        shape.push_str("{}");
        shape.push_str(piece.split_once('}').map_or(piece, |(_, after)| after));
    }
    shape
}

/// The `"…"` strings of a Rust source, as the program has them, without those in comments
fn rust_strings(source: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find(['"', '/', '\'']) {
        let (before, token) = rest.split_at(at);
        rest = &token[1..];
        if token.starts_with("//") {
            rest = token.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(after) = token.strip_prefix("'\"'") {
            rest = after; // the character, not a string's start
        } else if token.starts_with('"') {
            let name = before.trim_end_matches('#');
            if name.ends_with('r') {
                // r"…" or r#"…"#: as written, up to as many # as before it
                let end = format!("\"{}", &before[name.len()..]);
                let (text, after) = rest.split_once(&end).unwrap();
                strings.push(text.to_string());
                rest = after;
                continue;
            }
            let mut text = String::new();
            let mut chars = rest.chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next().unwrap() {
                        // it goes on after the next line's indent
                        '\n' => chars = chars.as_str().trim_start().chars(),
                        'n' => text.push('\n'),
                        escaped => text.push(escaped),
                    },
                    c => text.push(c),
                }
            }
            strings.push(text);
            rest = chars.as_str();
        }
    }
    strings
}

/// The strings of a Rust source's program, its tests left out
fn program_strings(source: &str) -> Vec<String> {
    let source = lf(source);
    rust_strings(source.split("\n#[cfg(test)]\n").next().unwrap())
}

#[test]
fn a_windows_checkout_reads_the_same() {
    let source = r##"
// "not this"
fn f() -> String { g("One, \
        two \"three\"", '"', r#"4 "5" \6"#) }

#[cfg(test)]
mod tests { const T: &str = "nor this"; }
"##;
    let strings = ["One, two \"three\"", "4 \"5\" \\6"];
    assert_eq!(program_strings(source), strings);
    assert_eq!(program_strings(&source.replace('\n', "\r\n")), strings);
}

/// Each English of `FROM_RUST` is one whole string of the Rust side, but for what its holes are called there
#[test]
fn the_rust_messages_are_still_worded_so() {
    fn read(dir: &Path, all: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, all);
                continue;
            }
            let source = std::fs::read_to_string(path).unwrap();
            all.extend(program_strings(&source).iter().map(|text| shape(text)));
        }
    }
    let mut said = BTreeSet::new();
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut said,
    );
    for [english, _] in &rust_texts() {
        assert!(
            said.contains(&shape(english)),
            "no Rust message is {english:?}"
        );
    }
}

/// Only the holes for the Rust side's own words are translated: a mod named "Installing" keeps its name
#[test]
fn what_the_player_named_is_not_translated() {
    let list = TEXTS
        .lines()
        .find_map(|line| line.strip_prefix("const OWN_WORDS = "))
        .unwrap();
    let own: Vec<String> = serde_json::from_str(list.trim_end_matches(';')).unwrap();
    let texts = rust_texts();
    let used: BTreeSet<&str> = texts
        .iter()
        .flat_map(|[english, _]| holes(english))
        .collect();
    for name in &own {
        assert!(used.contains(name.as_str()), "no message has {{{name}}}");
    }
    for name in ["name", "path", "file", "id", "repo", "size"] {
        assert!(
            used.contains(name) && !own.iter().any(|own| own == name),
            "{name}"
        );
    }
}
