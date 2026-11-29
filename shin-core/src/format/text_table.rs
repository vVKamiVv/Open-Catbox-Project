//! Port-only (`research/docs/modkit.md`, step 3): a mod's text table, `text.tsv`, which changes text the player
//! reads without touching the script. One entry per line, `key<TAB>text`; `#` starts a comment line. In the text, `\n`,
//! `\t` and `\\` stand for a line break, a tab and a backslash; the game's own markup (`@r` and the like) is kept as is.
//!
//! The keys name where the text comes from:
//!
//! | Key | Text |
//! |---|---|
//! | `msg:<number>` | a line (`MSGSET`, by its message number) |
//! | `choice:<address>`, `choice:<address>:<n>` | a choice's title, and its option `n` from 0 (`SELECT`) |
//! | `chapter:<address>` | an episode or chapter title (`SAVEINFO`) |
//! | `tip:<n>:title`, `tip:<n>:content` | tip `n` from 0 |
//! | `char:<n>:<segment>:name`, `...:description` | the Characters screen's texts, by entry and segment |
//! | `music:<n>` | music track `n`'s title |
//! | `exe:<address>` | a text the engine keeps in its executable (menus, dialogs) |
//!
//! Addresses are hexadecimal, as `sdu scenario disassemble` prints them; `sdu scenario export-text` writes a whole
//! table of the script's current texts to start from.

use std::collections::HashMap;

use anyhow::{Result, bail};

use crate::{
    format::scenario::{
        Scenario, info::CharsSpriteSegment, info::ScenarioInfoTables, instructions::Instruction,
    },
    format::text::{
        SJisString,
        string::{StringFixup, StringLengthDesc},
    },
    vm::command::{CompiletimeCommand, RuntimeCommand},
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TextTable {
    entries: HashMap<String, String>,
}

pub fn message_key(id: u32) -> String {
    format!("msg:{id}")
}

pub fn choice_key(address: u32, option: Option<usize>) -> String {
    match option {
        None => format!("choice:{address:08x}"),
        Some(n) => format!("choice:{address:08x}:{n}"),
    }
}

pub fn chapter_key(address: u32) -> String {
    format!("chapter:{address:08x}")
}

pub fn executable_key(address: u64) -> String {
    format!("exe:{address:x}")
}

impl TextTable {
    /// A table file as read: UTF-8
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self> {
        Self::parse(std::str::from_utf8(bytes)?)
    }

    pub fn parse(text: &str) -> Result<Self> {
        // editors on Windows may start the file with a byte-order mark
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut entries = HashMap::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('\t') else {
                bail!("Line {}: no tab between the key and the text", number + 1);
            };
            entries.insert(key.trim().to_ascii_lowercase(), unescape(value));
        }
        Ok(Self { entries })
    }

    /// Adds `lower`'s entries this table does not have (this one is the higher mod's)
    pub fn add_below(&mut self, lower: TextTable) {
        for (key, value) in lower.entries {
            self.entries.entry(key).or_insert(value);
        }
    }

    /// Moves the keys that name a place in the script (`choice:`, `chapter:`) to where a story patch put it (`moved`:
    /// old address to new, as `script_text::apply_and_move` gives)
    pub fn move_addresses(&mut self, moved: &HashMap<u32, u32>) {
        self.entries = std::mem::take(&mut self.entries)
            .into_iter()
            .map(|(key, text)| {
                let mut parts = key.splitn(3, ':');
                let (kind, address, rest) = (parts.next(), parts.next(), parts.next());
                let new = match (kind, address.and_then(|a| u32::from_str_radix(a, 16).ok())) {
                    (Some(kind @ ("choice" | "chapter")), Some(old)) => {
                        moved.get(&old).map(|&new| match rest {
                            Some(rest) => format!("{kind}:{new:08x}:{rest}"),
                            None => format!("{kind}:{new:08x}"),
                        })
                    }
                    _ => None,
                };
                (new.unwrap_or(key), text)
            })
            .collect();
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Puts the table's texts into a command the script runs at `address`
    pub fn apply_to_command(&self, command: &mut RuntimeCommand, address: u32) {
        if self.is_empty() {
            return;
        }
        let replace = |text: &mut String, key: String| {
            if let Some(new) = self.get(&key) {
                *text = new.to_string();
            }
        };
        match command {
            RuntimeCommand::MSGSET(msgset) => {
                replace(&mut msgset.text, message_key(msgset.msg_id.0))
            }
            RuntimeCommand::SELECT(select) => {
                replace(&mut select.choice_title, choice_key(address, None));
                for (n, option) in select.variants.iter_mut().enumerate() {
                    replace(option, choice_key(address, Some(n)));
                }
            }
            RuntimeCommand::SAVEINFO(saveinfo) => replace(&mut saveinfo.info, chapter_key(address)),
            _ => {}
        }
    }

    /// Puts the table's texts into the scenario's tables: tips, the Characters screen, music titles
    pub fn apply_to_info_tables(&self, tables: &mut ScenarioInfoTables) {
        if self.is_empty() {
            return;
        }
        fn replace<L: StringLengthDesc, F: StringFixup>(
            table: &TextTable,
            text: &mut SJisString<L, F>,
            key: String,
        ) {
            if let Some(new) = table.get(&key) {
                text.0 = new.to_string();
            }
        }
        for (n, tip) in tables.tips_info.iter_mut().enumerate() {
            replace(self, &mut tip.title, format!("tip:{n}:title"));
            replace(self, &mut tip.content, format!("tip:{n}:content"));
        }
        for (n, item) in tables.chars_sprite_info.iter_mut().enumerate() {
            for (segment, part) in item.segments.iter_mut().enumerate() {
                if let CharsSpriteSegment::Texts { name, description } = part {
                    replace(self, name, format!("char:{n}:{segment}:name"));
                    replace(self, description, format!("char:{n}:{segment}:description"));
                }
            }
        }
        for (n, bgm) in tables.bgm_info.iter_mut().enumerate() {
            replace(self, &mut bgm.display_name, format!("music:{n}"));
        }
    }
}

/// Every text of the scenario a table can change, in script order, as `(key, text)`: what `sdu scenario export-text`
/// writes
pub fn scenario_texts(scenario: &Scenario) -> Vec<(String, String)> {
    let mut texts = Vec::new();
    let tables = scenario.info_tables();
    for (n, tip) in tables.tips_info.iter().enumerate() {
        texts.push((format!("tip:{n}:title"), tip.title.0.clone()));
        texts.push((format!("tip:{n}:content"), tip.content.0.clone()));
    }
    for (n, item) in tables.chars_sprite_info.iter().enumerate() {
        for (segment, part) in item.segments.iter().enumerate() {
            if let CharsSpriteSegment::Texts { name, description } = part {
                texts.push((format!("char:{n}:{segment}:name"), name.0.clone()));
                texts.push((
                    format!("char:{n}:{segment}:description"),
                    description.0.clone(),
                ));
            }
        }
    }
    for (n, bgm) in tables.bgm_info.iter().enumerate() {
        texts.push((format!("music:{n}"), bgm.display_name.0.clone()));
    }

    let mut reader = scenario.instruction_reader(scenario.entrypoint_address());
    loop {
        let address = reader.position().0;
        let Ok(instruction) = reader.read() else {
            break;
        };
        match instruction {
            // message number 0 marks the debug lines, which are not numbered
            Instruction::Command(CompiletimeCommand::MSGSET(msgset)) if msgset.msg_id.0 != 0 => {
                texts.push((message_key(msgset.msg_id.0), msgset.text.0));
            }
            Instruction::Command(CompiletimeCommand::SELECT(select)) => {
                texts.push((choice_key(address, None), select.choice_title.0));
                for (n, option) in select.variants.0.into_iter().enumerate() {
                    texts.push((choice_key(address, Some(n)), option));
                }
            }
            Instruction::Command(CompiletimeCommand::SAVEINFO(saveinfo)) => {
                texts.push((chapter_key(address), saveinfo.info.0));
            }
            _ => {}
        }
        if reader.position().0 as usize >= scenario.raw().len() {
            break;
        }
    }
    texts
}

/// A table of `texts`, in their order
pub fn write_table(texts: &[(String, String)]) -> String {
    let mut out =
        String::from("# Open Catbox text table: key, a tab, then the text. \\n is a line break.\n");
    for (key, text) in texts {
        out.push_str(key);
        out.push('\t');
        out.push_str(&escape(text));
        out.push('\n');
    }
    out
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_merges_and_writes_back() {
        let table = TextTable::parse(
            "# a comment\n\nmsg:12\t\"Hello,\\nworld\"\nCHAPTER:00b6e7bc\tA \\\\ B\r\nmusic:3\t\n",
        )
        .unwrap();
        assert_eq!(table.get("msg:12"), Some("\"Hello,\nworld\""));
        assert_eq!(
            table.get("chapter:00b6e7bc"),
            Some("A \\ B"),
            "keys ignore case"
        );
        assert_eq!(table.get("music:3"), Some(""));
        assert!(TextTable::parse("msg:1 no tab").is_err());

        let mut top = TextTable::parse("msg:12\tmine\n").unwrap();
        top.add_below(table.clone());
        assert_eq!(top.get("msg:12"), Some("mine"));
        assert_eq!(top.get("music:3"), Some(""));

        let texts = vec![
            ("msg:12".to_string(), "a\tb\nc \\ d @r".to_string()),
            ("chapter:00000010".to_string(), "Prologue".to_string()),
        ];
        let back = TextTable::parse(&write_table(&texts)).unwrap();
        for (key, text) in &texts {
            assert_eq!(back.get(key), Some(text.as_str()));
        }

        let bom = TextTable::parse("\u{feff}msg:1\tx\n").unwrap();
        assert_eq!(bom.get("msg:1"), Some("x"), "a byte-order mark is skipped");

        // a story patch moved the code: the keys naming places follow it, the rest stay
        let mut moved =
            TextTable::parse("choice:00000010:1\ta\nchapter:00000020\tb\nmsg:16\tc\n").unwrap();
        moved.move_addresses(&HashMap::from([(0x10, 0x14), (0x20, 0x20)]));
        assert_eq!(moved.get("choice:00000014:1"), Some("a"));
        assert_eq!(moved.get("chapter:00000020"), Some("b"));
        assert_eq!(moved.get("msg:16"), Some("c"));
    }
}
