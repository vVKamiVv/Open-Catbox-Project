use std::fmt::{Debug, Display};

use binrw::{BinRead, BinWrite};

/// Code address - offset into the scenario file
#[derive(BinRead, BinWrite, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[brw(little)]
pub struct CodeAddress(pub u32);

impl Debug for CodeAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:08x}", self.0)
    }
}

impl Display for CodeAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// Port-only (`format::scenario::script_text`): in the text form, an address is a label, `L_` and the address in 8
/// hexadecimal digits; while a script patch is read ([`with_patch_labels`]), any other name is one of the patch's own
/// labels, numbered from [`PATCH_LABELS`] up until they are placed
pub const PATCH_LABELS: u32 = 0x8000_0000;

std::thread_local! {
    static LABELS: std::cell::RefCell<Option<std::collections::HashMap<String, u32>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `read` with a patch's own labels allowed, and returns them with their numbers
pub fn with_patch_labels<R>(read: impl FnOnce() -> R) -> (R, std::collections::HashMap<String, u32>) {
    LABELS.with(|l| *l.borrow_mut() = Some(Default::default()));
    let result = read();
    let labels = LABELS.with(|l| l.borrow_mut().take()).unwrap_or_default();
    (result, labels)
}

/// The number standing for the patch label `name` (made on first use)
pub fn patch_label(name: &str) -> Option<u32> {
    LABELS.with(|l| {
        let mut labels = l.borrow_mut();
        let labels = labels.as_mut()?;
        let next = PATCH_LABELS + labels.len() as u32;
        Some(*labels.entry(name.to_string()).or_insert(next))
    })
}

impl CodeAddress {
    pub fn label(self) -> String {
        format!("L_{:08x}", self.0)
    }
}

impl serde::Serialize for CodeAddress {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.label())
    }
}

impl<'de> serde::Deserialize<'de> for CodeAddress {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        if let Some(hex) = name.strip_prefix("L_").filter(|h| h.len() == 8) {
            if let Ok(address) = u32::from_str_radix(hex, 16) {
                return Ok(Self(address));
            }
        }
        patch_label(&name)
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown label {name:?}")))
    }
}
