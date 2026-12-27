//! BLES00532. SystemLanguage (0x55db30) returns an interned symbol.
//! Locale::Localize (0x5b8168) uses parallel symbol and UTF-8 value tables.
//! Resolve only our labels, once per table, without interning new guest strings.
use super::{Memory, word};
use crate::ui_locale::{Labels, LocaleSource};

pub(crate) const LOCALE: u32 = 0x00cf_bb18;
pub(crate) const LANGUAGE: u32 = 0x00cb_66a0;

pub(super) fn language(memory: &Memory<'_>) -> Option<[u8; 4]> {
    memory.read(u32::from_be_bytes(memory.read(LANGUAGE)?))
}

fn source(memory: &Memory<'_>) -> Option<LocaleSource> {
    let language = language(memory)?;
    let table = memory.read::<12>(LOCALE)?;
    let count = word(&table, 0)?;
    if !(1..=16384).contains(&count) {
        return None;
    }
    Some(LocaleSource {
        language,
        count,
        symbols: word(&table, 4)?,
        values: word(&table, 8)?,
    })
}

fn string(bytes: &[u8]) -> Option<&str> {
    let end = bytes.iter().position(|b| *b == 0)?;
    std::str::from_utf8(&bytes[..end]).ok()
}

pub(in crate::menu) fn refresh(memory: &Memory<'_>, previous: LocaleSource) -> Option<Labels> {
    let table = source(memory)?;
    if table == previous {
        return None;
    }
    let mut labels = Labels::new(table);
    let mut resolved = 0;
    for index in 0..table.count {
        let offset = index * 4;
        let key = u32::from_be_bytes(memory.read(table.symbols.checked_add(offset)?)?);
        let Some(bytes) = memory.read::<32>(key) else {
            continue;
        };
        let Some(name) = string(&bytes) else { continue };
        resolved += usize::from(labels.resolve(name, || {
            let address = u32::from_be_bytes(memory.read(table.values.checked_add(offset)?)?);
            Some(string(&memory.read::<96>(address)?)?.to_owned())
        }));
    }
    // A language change can replace the whole table while this copy is made.
    if source(memory)? != table {
        return None;
    }
    if crate::local_lobby::trace_enabled() {
        eprintln!(
            "[locale] language={} native_labels={resolved}",
            string(&table.language).unwrap_or("unknown")
        );
    }
    Some(labels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_strings_override_fallbacks_and_invalid_values_stay_out() {
        let mut bytes = [0u8; 512];
        bytes[4..8].copy_from_slice(b"fre\0");
        bytes[8..12].copy_from_slice(&32u32.to_be_bytes());
        bytes[12..16].copy_from_slice(&64u32.to_be_bytes());
        bytes[16..20].copy_from_slice(&100u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&200u32.to_be_bytes());
        bytes[32..38].copy_from_slice(b"guitar");
        bytes[64..68].copy_from_slice(b"bass");
        bytes[100..108].copy_from_slice(b"A & B <C");
        bytes[200..296].fill(0xff);
        let copy = |address, out: &mut [u8]| {
            match address {
                LANGUAGE => out.copy_from_slice(&4u32.to_be_bytes()),
                LOCALE => out.copy_from_slice(&[0, 0, 0, 2, 0, 0, 0, 8, 0, 0, 0, 16]),
                _ => out.copy_from_slice(&bytes[address as usize..][..out.len()]),
            }
            true
        };
        let labels = refresh(&Memory(&copy), LocaleSource::default()).unwrap();
        assert_eq!(labels.guitar, "A & B <C");
        assert_eq!(labels.bass, "BASSE");
        assert_eq!(labels.pc_keyboard, "CLAVIER");
        assert!(refresh(&Memory(&copy), labels.source).is_none());
    }

    #[test]
    fn missing_or_oversized_table_is_not_followed() {
        for count in [0u32, 16385, u32::MAX] {
            let copy = |address, out: &mut [u8]| {
                match address {
                    LANGUAGE => out.copy_from_slice(&4u32.to_be_bytes()),
                    4 => out.copy_from_slice(b"ita\0"),
                    LOCALE => out[..4].copy_from_slice(&count.to_be_bytes()),
                    _ => return false,
                }
                true
            };
            assert!(refresh(&Memory(&copy), LocaleSource::default()).is_none());
        }
    }
}
