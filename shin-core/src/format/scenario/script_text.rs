//! Port-only (`research/docs/modkit.md`, step 4): the script as text, and mods' patches to it.
//!
//! **The listing** (`sdu scenario export-script`) has one instruction per line, its address then the instruction in RON
//! (`0009d362  Command(MSGSET((msg_id: 0, ...)))`); a place something jumps to is marked `L_<address>:` and jumps name
//! it the same way. `@script <hash>` names the script it was made from.
//!
//! **A patch** (a mod's `script.patch`) changes the game's script without containing it:
//!
//! ```text
//! @script 1a2b3c4d5e6f7a8b         the script it was made for; a patch for another (language, version) is skipped
//! @replace 00a1b2c3 00a1b2f0       the instructions from the first address up to, not including, the second ...
//! <instructions>                   ... become these (none: they are removed)
//! @insert 00a1b2c3                 these go before the instruction at that address; jumps to it reach them first
//! <instructions>
//! ```
//!
//! An instruction is written as in the listing (a leading address is ignored, so lines can be copied). Inserted code
//! jumps to the game's code by `L_<address>` and to places of its own by labels it declares as `name:` lines. Several
//! patches apply together when their changes do not overlap; the game's jumps into removed code are refused.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};
use binrw::{BinRead, BinWrite};

use super::{
    Scenario, ScenarioHeader,
    instruction_elements::{
        CodeAddress,
        code_address::{PATCH_LABELS, patch_label, with_patch_labels},
    },
    instructions::Instruction,
};
use crate::vm::command::CompiletimeCommand;

/// A patch's labels are numbered from [`PATCH_LABELS`]; each further patch's are moved up by this much
const LABELS_PER_PATCH: u32 = 0x0010_0000;

/// A short fingerprint of a script file, to tell which script a patch was made for
pub fn script_hash(bytes: &[u8]) -> String {
    // FNV-1a, 64 bits
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The script's instructions from its entry point, with their addresses, and where the code ends
fn instructions(scenario: &Scenario) -> (Vec<(u32, Instruction)>, usize) {
    let mut reader = scenario.instruction_reader(scenario.entrypoint_address());
    let mut list = Vec::new();
    let mut end = scenario.entrypoint_address().0 as usize;
    while end < scenario.raw().len() {
        let address = reader.position().0;
        let Ok(instruction) = reader.read() else {
            break;
        };
        list.push((address, instruction));
        end = reader.position().0 as usize;
    }
    (list, end)
}

/// Every address an instruction jumps to (`j`, `jc`, `gosub`, `call`, `jt`)
fn targets_mut(instruction: &mut Instruction) -> Vec<&mut CodeAddress> {
    match instruction {
        Instruction::j { target }
        | Instruction::jc { target, .. }
        | Instruction::gosub { target }
        | Instruction::call { target, .. } => vec![target],
        Instruction::jt { table, .. } => table.0.iter_mut().collect(),
        _ => Vec::new(),
    }
}

fn to_text(instruction: &Instruction) -> String {
    ron::to_string(instruction).expect("an instruction always writes as RON")
}

/// The listing of a whole script
pub fn export(scenario: &Scenario) -> String {
    let (mut list, _) = instructions(scenario);
    let targets: HashSet<u32> = list
        .iter_mut()
        .flat_map(|(_, i)| targets_mut(i).into_iter().map(|t| t.0).collect::<Vec<_>>())
        .collect();
    let mut out = format!(
        "# Open Catbox script listing: one instruction per line, its address first. A place something jumps to\n\
         # is marked L_<address>:. Copy lines into a mod's script.patch to change them (see research/docs/modkit.md).\n\
         @script {}\n",
        script_hash(scenario.raw())
    );
    for (address, instruction) in &list {
        if targets.contains(address) {
            out.push_str(&format!("L_{address:08x}:\n"));
        }
        out.push_str(&format!("{address:08x}  {}\n", to_text(instruction)));
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
enum Item {
    Label(u32),
    Instruction(Instruction),
}

#[derive(Debug, Clone, PartialEq)]
enum Change {
    Replace { from: u32, to: u32 },
    Insert { at: u32 },
}

#[derive(Debug, Clone, PartialEq)]
struct Edit {
    change: Change,
    body: Vec<Item>,
}

/// A mod's `script.patch`, read
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    script: String,
    edits: Vec<Edit>,
}

fn address(text: &str) -> Result<u32> {
    u32::from_str_radix(text.trim().trim_start_matches("L_"), 16)
        .with_context(|| format!("{text:?} is not an address"))
}

impl Patch {
    /// A patch file as read: UTF-8
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self> {
        Self::parse(std::str::from_utf8(bytes)?)
    }

    pub fn parse(text: &str) -> Result<Self> {
        // editors on Windows may start the file with a byte-order mark
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (result, _labels) = with_patch_labels(|| -> Result<Self> {
            let mut script = None;
            let mut edits: Vec<Edit> = Vec::new();
            for (number, line) in text.lines().enumerate() {
                let line = line.trim();
                let at = || format!("Line {}", number + 1);
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(rest) = line.strip_prefix('@') {
                    let mut words = rest.split_whitespace();
                    let change = match words.next() {
                        Some("script") => {
                            script = Some(words.next().with_context(at)?.to_ascii_lowercase());
                            continue;
                        }
                        Some("replace") => Change::Replace {
                            from: address(words.next().with_context(at)?).with_context(at)?,
                            to: address(words.next().with_context(at)?).with_context(at)?,
                        },
                        Some("insert") => Change::Insert {
                            at: address(words.next().with_context(at)?).with_context(at)?,
                        },
                        _ => bail!("{}: unknown directive @{rest}", at()),
                    };
                    edits.push(Edit {
                        change,
                        body: Vec::new(),
                    });
                    continue;
                }
                let Some(edit) = edits.last_mut() else {
                    bail!("{}: an instruction before any @replace or @insert", at());
                };
                if let Some(label) = line.strip_suffix(':').filter(|l| !l.contains(' ')) {
                    let id = patch_label(label).expect("patch labels are on while a patch is read");
                    edit.body.push(Item::Label(id));
                    continue;
                }
                // a line copied from the listing starts with its address
                let line = match line.split_once(char::is_whitespace) {
                    Some((first, rest))
                        if first.len() == 8 && first.chars().all(|c| c.is_ascii_hexdigit()) =>
                    {
                        rest.trim()
                    }
                    _ => line,
                };
                let instruction: Instruction =
                    ron::from_str(line).with_context(|| format!("{}: {line}", at()))?;
                edit.body.push(Item::Instruction(instruction));
            }
            Ok(Self {
                script: script
                    .context("The patch has no @script line naming the script it was made for")?,
                edits,
            })
        });
        result
    }

    /// The script this patch was made for (its [`script_hash`])
    pub fn script(&self) -> &str {
        &self.script
    }
}

/// The script with `patches` (named, top first) applied, as a new script file. Each patch must have been made for
/// this script; changes that overlap are refused.
pub fn apply(original: &[u8], patches: &[(String, Patch)]) -> Result<Vec<u8>> {
    apply_and_move(original, patches).map(|(script, _)| script)
}

/// As [`apply`], also giving where each of the original script's instructions now starts (by its old address), for
/// what names places by address, as text tables' `choice:` and `chapter:` keys
pub fn apply_and_move(
    original: &[u8],
    patches: &[(String, Patch)],
) -> Result<(Vec<u8>, HashMap<u32, u32>)> {
    let scenario = Scenario::new(original.to_vec().into())?;
    let hash = script_hash(original);
    let (list, end) = instructions(&scenario);
    let starts: HashSet<u32> = list.iter().map(|(a, _)| *a).collect();

    // the changes by place, each patch's labels moved to their own range
    let mut inserts: HashMap<u32, Vec<Item>> = HashMap::new();
    let mut replaces: HashMap<u32, (u32, Vec<Item>)> = HashMap::new();
    let mut removed: Vec<(u32, u32, &str)> = Vec::new();
    for (index, (name, patch)) in patches.iter().enumerate() {
        if patch.script != hash {
            bail!(
                "{name}'s script.patch was made for another script ({}; this one is {hash})",
                patch.script
            );
        }
        let shift = index as u32 * LABELS_PER_PATCH;
        let shifted = |mut item: Item| {
            match &mut item {
                Item::Label(id) => *id += shift,
                Item::Instruction(i) => {
                    for target in targets_mut(i) {
                        if target.0 >= PATCH_LABELS {
                            target.0 += shift;
                        }
                    }
                }
            }
            item
        };
        let check = |a: u32| {
            if starts.contains(&a) || a as usize == end {
                Ok(())
            } else {
                Err(anyhow::anyhow!(
                    "{name}: {a:08x} is not the start of an instruction"
                ))
            }
        };
        for edit in &patch.edits {
            let body: Vec<Item> = edit.body.iter().cloned().map(shifted).collect();
            match edit.change {
                Change::Insert { at } => {
                    check(at)?;
                    inserts.entry(at).or_default().extend(body);
                }
                Change::Replace { from, to } => {
                    check(from)?;
                    check(to)?;
                    if to <= from {
                        bail!("{name}: @replace {from:08x} {to:08x} is empty or backwards");
                    }
                    if let Some((a, b, other)) =
                        removed.iter().find(|(a, b, _)| from < *b && *a < to)
                    {
                        bail!("{name} and {other} both replace code between {a:08x} and {b:08x}");
                    }
                    removed.push((from, to, name));
                    replaces.insert(from, (to, body));
                }
            }
        }
    }
    for at in inserts.keys() {
        if let Some((a, b, name)) = removed.iter().find(|(a, b, _)| a < at && at < b) {
            bail!("A patch inserts at {at:08x}, inside code {name} replaces ({a:08x} to {b:08x})");
        }
    }

    // the new sequence; an original address marks where its code now starts
    let mut items: Vec<(Option<u32>, Item)> = Vec::new();
    let mut skip_until = None;
    for (address, instruction) in list {
        if skip_until.is_some_and(|to| address < to) {
            continue;
        }
        skip_until = None;
        let mut mark = Some(address);
        if let Some(body) = inserts.remove(&address) {
            for item in body {
                items.push((mark.take(), item));
            }
        }
        if let Some((to, body)) = replaces.remove(&address) {
            for item in body {
                items.push((mark.take(), item));
            }
            if let Some(mark) = mark {
                // replaced by nothing: the address now means what follows
                items.push((Some(mark), Item::Label(u32::MAX)));
            }
            skip_until = Some(to);
            continue;
        }
        items.push((mark, Item::Instruction(instruction)));
    }
    if let Some(body) = inserts.remove(&(end as u32)) {
        let mut mark = Some(end as u32);
        for item in body {
            items.push((mark.take(), item));
        }
    }

    // where everything lands (an address is 4 bytes whatever it points to, so sizes do not depend on targets)
    let code_start = scenario.entrypoint_address().0;
    let mut position = code_start;
    let mut new_address: HashMap<u32, u32> = HashMap::new();
    let mut label_address: HashMap<u32, u32> = HashMap::new();
    // each instruction's bytes, kept for the next pass unless it jumps (its targets are written anew)
    let mut written: Vec<Option<Vec<u8>>> = Vec::new();
    for (mark, item) in &mut items {
        if let Some(original) = mark {
            new_address.insert(*original, position);
        }
        match item {
            Item::Label(id) => {
                label_address.insert(*id, position);
            }
            Item::Instruction(i) => {
                let bytes = encoded(i)?;
                position += bytes.len() as u32;
                written.push(targets_mut(i).is_empty().then_some(bytes));
            }
        }
    }
    let mut written = written.into_iter();
    new_address.entry(end as u32).or_insert(position);

    // the code, with every jump pointed at its new place
    let mut code = Vec::new();
    let mut max_message = 0;
    for (mark, item) in items {
        let Item::Instruction(mut instruction) = item else {
            continue;
        };
        let kept = written.next().flatten();
        for target in targets_mut(&mut instruction) {
            let original = target.0;
            let resolved = if original >= PATCH_LABELS {
                label_address.get(&original).copied()
            } else {
                new_address.get(&original).copied()
            };
            target.0 = resolved.with_context(|| {
                let from = mark.map_or("patched code".to_string(), |m| format!("{m:08x}"));
                if original >= PATCH_LABELS {
                    format!("A jump in {from} to a label its patch does not place")
                } else {
                    format!("A jump at {from} to {original:08x}, which a patch removed")
                }
            })?;
        }
        if let Instruction::Command(CompiletimeCommand::MSGSET(msgset)) = &instruction {
            max_message = max_message.max(msgset.msg_id.0);
        }
        match kept {
            Some(bytes) => code.extend(bytes),
            None => code.extend(encoded(&instruction)?),
        }
    }

    // the header (its size and line count updated), the tables, the code, and what followed the code
    let mut header = ScenarioHeader::read(&mut std::io::Cursor::new(original))?;
    let mut out = original[..code_start as usize].to_vec();
    out.extend(code);
    out.extend(&original[end..]);
    header.size = out.len() as u32;
    header.dialogue_line_count = header.dialogue_line_count.max(max_message);
    let mut written = std::io::Cursor::new(Vec::new());
    header.write(&mut written)?;
    let written = written.into_inner();
    out[..written.len()].copy_from_slice(&written);
    Ok((out, new_address))
}

fn encoded(instruction: &Instruction) -> Result<Vec<u8>> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    instruction.write_le(&mut bytes)?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_patch() {
        let patch = Patch::parse(
            "# a test\n@script ABCDEF0123456789\n@insert 00000010\nloop:\n\
             0000aaaa  j(target: \"loop\")\n@replace 00000020 00000030\n",
        )
        .unwrap();
        assert_eq!(patch.script(), "abcdef0123456789");
        assert_eq!(patch.edits.len(), 2);
        assert_eq!(patch.edits[0].change, Change::Insert { at: 0x10 });
        // the label and the jump to it are the same number
        let Item::Label(id) = patch.edits[0].body[0] else {
            panic!("a label first")
        };
        assert_eq!(
            patch.edits[0].body[1],
            Item::Instruction(Instruction::j {
                target: CodeAddress(id)
            })
        );
        assert!(
            Patch::parse("@insert 10\nj(target: \"L_00000010\")\n").is_err(),
            "no @script"
        );
        assert!(
            Patch::parse("@script 1\nj(target: \"L_00000010\")\n").is_err(),
            "no change yet"
        );
    }

    /// On a real script (`SHIN_TEST_SCRIPT=<main.snr>`): a line inserted before the 301st, and every jump of the
    /// patched script lands on the instruction it did before (a jump to the insertion point on the new line)
    #[test]
    #[ignore]
    fn relinks_a_real_script() {
        let path = std::env::var("SHIN_TEST_SCRIPT").expect("SHIN_TEST_SCRIPT");
        let original = std::fs::read(path).unwrap();
        let scenario = Scenario::new(original.clone().into()).unwrap();
        let (before, _) = instructions(&scenario);
        let at = before
            .iter()
            .find(|(_, i)| {
                matches!(i, Instruction::Command(CompiletimeCommand::MSGSET(m)) if m.msg_id.0 == 301)
            })
            .unwrap()
            .0;
        let patch = Patch::parse(&format!(
            "@script {}\n@insert {at:08x}\nCommand(MSGSET((msg_id:90001,auto_wait:true,text:\"added\")))\n",
            script_hash(&original)
        ))
        .unwrap();
        let patched = apply(&original, &[("test".into(), patch)]).unwrap();
        let (mut after, _) = instructions(&Scenario::new(patched.into()).unwrap());
        assert_eq!(after.len(), before.len() + 1);

        let index_before: HashMap<u32, usize> = before
            .iter()
            .enumerate()
            .map(|(i, (a, _))| (*a, i))
            .collect();
        let index_after: HashMap<u32, usize> = after
            .iter()
            .enumerate()
            .map(|(i, (a, _))| (*a, i))
            .collect();
        let inserted = index_before[&at];
        let moved = |i: usize| if i < inserted { i } else { i + 1 };
        for (i, (address, instruction)) in before.clone().iter_mut().enumerate() {
            let old: Vec<u32> = targets_mut(instruction).into_iter().map(|t| t.0).collect();
            let new: Vec<u32> = targets_mut(&mut after[moved(i)].1)
                .into_iter()
                .map(|t| t.0)
                .collect();
            for (o, n) in old.iter().zip(&new) {
                let want = if index_before[o] == inserted {
                    inserted
                } else {
                    moved(index_before[o])
                };
                assert_eq!(index_after[n], want, "the jump at {address:08x}");
            }
        }
    }
}
