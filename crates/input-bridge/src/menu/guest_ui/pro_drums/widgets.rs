//! TrackWidget batches instances by material. Bind through the Gem's own
//! widget references, never through a mesh transform or instance order.
use super::super::stage::Property;
use super::{Head, Memory, word};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Finish {
    Color(usize),
    Phrase,
    Miss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Widget {
    address: u32,
    directory: u32,
    pub finish: Finish,
}

impl Widget {
    fn read(memory: &Memory<'_>, address: u32, directory: u32) -> Option<(Self, u8)> {
        let bytes = memory.read::<0x90>(address)?;
        let object = address.checked_add(0x70)?;
        if word(&bytes, 0)? != 0xaef690
            || word(&bytes, 0x68)? != directory
            || word(&bytes, 0x70)? != 0xaef770
            || word(&bytes, 0x7c)? != object
            || word(&bytes, 0x8c)? != directory
            || bytes[4] > 1
        {
            return None;
        }
        let name = memory.read::<20>(word(&bytes, 0x88)?)?;
        let finish = match name.split(|c| *c == 0).next()? {
            b"drum_yellow.wid" => Finish::Color(0),
            b"drum_blue.wid" => Finish::Color(1),
            b"drum_green.wid" => Finish::Color(2),
            b"drum_star.wid" => Finish::Phrase,
            b"drum_miss.wid" => Finish::Miss,
            _ => return None,
        };
        Some((
            Self {
                address,
                directory,
                finish,
            },
            bytes[4],
        ))
    }
}

/// A kick can share a gem with colored pads. Its widget, the smashers,
/// fill prompts and particle emitters are never acquired by the replacement.
pub(super) fn linked(
    memory: &Memory<'_>,
    directory: u32,
    gem: &[u8],
) -> Option<[Option<Widget>; 4]> {
    let count = word(gem, 0x18)? as usize;
    if !(1..=5).contains(&count) {
        return None;
    }
    let mut pending = [0u32; 5];
    pending[0] = word(gem, 0xc)?;
    let mut len = 1usize;
    let mut seen = [0u32; 5];
    let mut lanes = [None; 4];
    let mask = u16::from_be_bytes([gem[0x30], gem[0x31]]);
    for index in 0..count {
        len = len.checked_sub(1)?;
        let node = pending[len];
        if seen[..index].contains(&node) {
            return None;
        }
        seen[index] = node;
        let link = memory.read::<20>(node)?;
        for off in [8, 12] {
            let child = word(&link, off)?;
            if child != 0 {
                *pending.get_mut(len)? = child;
                len += 1;
            }
        }
        let Some((widget, _)) = Widget::read(memory, word(&link, 16)?, directory) else {
            continue;
        };
        for (pad, item) in lanes.iter_mut().enumerate() {
            if mask & (2 << pad) == 0 {
                continue;
            }
            if let Finish::Color(lane) = widget.finish
                && pad != lane + 1
            {
                continue;
            }
            if item.replace(widget).is_some() {
                return None;
            }
        }
    }
    (len == 0).then_some(lanes)
}

#[derive(Default)]
pub(super) struct Visibility {
    hidden: Vec<Widget>,
}

impl Visibility {
    /// Own just the batches that currently contain cymbals. Restore only
    /// the exact widgets we hid, while the same directory still owns them.
    pub fn sync(
        &mut self,
        memory: &Memory<'_>,
        heads: &mut Vec<Head>,
        write: &impl Fn(Property) -> bool,
    ) {
        let mut wanted = Vec::new();
        for head in heads.iter().filter(|h| h.cymbal) {
            if !wanted.contains(&head.widget) {
                wanted.push(head.widget);
            }
        }
        self.hidden.retain(|&widget| {
            let Some((live, 0)) = Widget::read(memory, widget.address, widget.directory) else {
                return false;
            };
            live == widget
                && (wanted.contains(&widget) || !write(Property::new(widget.address + 4, &[1])))
        });
        for widget in wanted {
            if self.hidden.contains(&widget) {
                continue;
            }
            if Widget::read(memory, widget.address, widget.directory) == Some((widget, 1))
                && write(Property::new(widget.address + 4, &[0]))
            {
                self.hidden.push(widget);
            }
        }
        heads.retain(|h| self.hidden.contains(&h.widget));
    }

    pub fn active(&self) -> bool {
        !self.hidden.is_empty()
    }
}
