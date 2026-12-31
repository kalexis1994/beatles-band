//! Only mutate a complete, owned GemTrackDir. Restore each property only
//! while the same track still owns it and the value is still ours.
use super::super::projection::scalar;
use super::LAYOUT;
use super::{Memory, Property, word};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Bass,
    Guitar,
}

impl Part {
    // BandUser and its GemTrack must agree before replacing the bridge.
    fn resolve(user_part: u32, track_part: u32) -> Option<Self> {
        match (user_part, track_part) {
            (1, 1) => Some(Self::Bass),
            (2, 2) => Some(Self::Guitar),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Owner {
    pub part: Part,
    track: u32,
    user: u32,
    dir: u32,
    table: u32,
    slots: u32,
    pub manager: u32,
    pub origin: u32,
    pub camera: u32,
}

impl Owner {
    /// Follow the same BandUser -> Player link as Track::GetPlayer
    /// (0x725488). Only the owning GemPlayer can light this track.
    pub fn deploying(&self, memory: &Memory<'_>) -> Option<bool> {
        let ptr = u32::from_be_bytes(memory.read(self.user.checked_add(0x12c)?)?);
        if ptr == 0 {
            return None;
        }
        let player = memory.read::<0x10d>(ptr)?;
        if word(&player, 0)? != 0xab5954 || word(&player, 0xc0)? != self.user.checked_add(4)? {
            return None;
        }
        match player[0x10c] {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub fn read(memory: &Memory<'_>, user: u32, track: u32) -> Option<(Self, [u8; 0x31c])> {
        let header = memory.read::<0x80>(track)?;
        let dir = word(&header, 0x70)?;
        let manager = word(&header, 0x7c)?;
        let part = Part::resolve(
            u32::from_be_bytes(memory.read(user.checked_add(0x0c)?)?),
            word(&header, 0x30)?,
        )?;
        if word(&header, 0)? != 0xb0f710
            || word(&header, 12)? != track
            || word(&header, 0x28)? != user.checked_add(4)?
            || word(&header, 0x34)? != 5
        {
            return None;
        }
        let directory = memory.read::<0x31c>(dir)?;
        let links = memory.read::<8>(manager)?;
        let slots = word(&directory, 0x27c)?;
        let origin = word(&directory, 0x258)?;
        if word(&directory, 0)? != 0xad7230
            || word(&directory, 0x314)? != track
            || word(&directory, 0x318)? != track
            || word(&links, 0)? != dir
            || word(&links, 4)? != track.checked_add(0x28)?
            || word(&directory, 0x280)? != slots.checked_add(40)?
            || word(&directory, 0x284)? < slots.checked_add(40)?
            || word(&directory, 0x25c)? != origin.checked_add(0x170)?
        {
            return None;
        }
        let group = memory.read::<0x190>(origin)?;
        if word(&group, 0)? != 0xafc868 || word(&group, 0x18c)? != dir {
            return None;
        }
        Some((
            Self {
                part,
                track,
                user,
                dir,
                table: word(&directory, 4)?,
                manager,
                slots,
                origin,
                camera: word(&directory, 0x200)?,
            },
            directory,
        ))
    }
}

struct Visibility {
    widget: Option<&'static str>,
    object: u32,
    address: u32,
    initial: u8,
    kind: u32,
}

pub(super) struct Binding {
    pub owner: Owner,
    pub hits: super::hits::History,
    pub center: f32,
    streak_group: u32,
    pub width: f32,
    original: [f32; 5],
    visibility: Vec<Visibility>,
}

const WIDGETS: [&str; 14] = [
    "gem_green.wid",
    "gem_red.wid",
    "gem_yellow.wid",
    "gem_blue.wid",
    "gem_orange.wid",
    "gem_green_hopo.wid",
    "gem_red_hopo.wid",
    "gem_yellow_hopo.wid",
    "gem_blue_hopo.wid",
    "gem_orange_hopo.wid",
    "gem_miss.wid",
    "gem_miss_hopo.wid",
    "star_gem.wid",
    "star_hopo.wid",
];

impl Binding {
    pub fn read(memory: &Memory<'_>, owner: Owner, dir: &[u8]) -> Option<Self> {
        let mut visibility = Vec::new();
        let entries = memory
            .entries(dir)?
            .into_iter()
            .filter_map(|(name, object)| {
                let name = memory.read::<48>(name)?;
                Some((name, object))
            })
            .collect::<Vec<_>>();
        let mut meters = entries
            .iter()
            .filter(|(name, _)| name.starts_with(b"streak.grp\0"));
        let streak_group = meters.next()?.1.checked_sub(0x170)?;
        if meters.next().is_some() {
            return None;
        }
        let mut bind = |name: &'static str, kind: u32, offset: i32| {
            let mut matches = entries
                .iter()
                .filter(|(key, _)| key.split(|b| *b == 0).next() == Some(name.as_bytes()));
            let object = matches.next()?.1;
            if matches.next().is_some() {
                return None;
            }
            let address = object.checked_add_signed(offset)?;
            let initial = memory.read::<1>(address)?[0];
            if initial > 1 {
                return None;
            }
            visibility.push(Visibility {
                widget: (kind == 0xaef770).then_some(name),
                object,
                address,
                initial,
                kind,
            });
            Some(object)
        };
        for name in WIDGETS {
            let widget = bind(name, 0xaef770, 4 - 0x70)?.checked_sub(0x70)?;
            let drawable = memory.read::<0x70>(widget)?;
            if word(&drawable, 0)? != 0xaef690 || word(&drawable, 0x68)? != owner.dir {
                return None;
            }
        }
        for name in [
            "track_rails_guitar.mesh",
            // The low-meter warning and style effects each include a full
            // copy of the five-slot dividers. Keep the actual meter intact.
            "guitar_rails_warning_FX.mesh",
            "guitar_rails_styleFX.mesh",
        ] {
            let mesh = bind(name, 0xb04754, 4 - 0x188)?.checked_sub(0x188)?;
            if u32::from_be_bytes(memory.read(mesh)?) != 0xb04648 {
                return None;
            }
        }
        for name in ["smasher_fx_guitar.grp", "tails.grp"] {
            let group = bind(name, 0xafc9e0, 0x14 - 0x170)?.checked_sub(0x170)?;
            if u32::from_be_bytes(memory.read(group)?) != 0xafc868 {
                return None;
            }
        }
        let plate = bind("smasher_plate_guitar", 0xafb68c, 0x94 - 0x1f4)?.checked_sub(0x1f4)?;
        if u32::from_be_bytes(memory.read(owner.manager.checked_add(0x150)?)?) != plate {
            return None;
        }
        let slots = memory.read::<40>(owner.slots)?;
        let mut original = [0.; 5];
        for (i, x) in original.iter_mut().enumerate() {
            *x = scalar(&slots, i * 8)?;
        }
        let center = (original[0] + original[4]) * 0.5;
        let width = (original[4] - original[0]) * 5. / (4. * LAYOUT.lanes() as f32);
        if !width.is_finite() || width.abs() < 0.001 || !center.is_finite() {
            return None;
        }
        Some(Self {
            owner,
            hits: Default::default(),
            center,
            width,
            original,
            streak_group,
            visibility,
        })
    }

    pub fn ornament(&self, drawable: u32) -> super::Ornament {
        let name = self
            .visibility
            .iter()
            .find(|v| v.address.checked_sub(4) == Some(drawable))
            .and_then(|entry| entry.widget)
            .unwrap_or_default();
        super::Ornament {
            hopo: name.ends_with("_hopo.wid"),
            star: name.starts_with("star_"),
        }
    }

    /// The streak group is a sibling of the scrolling note group. Use
    /// the local transform so animation and scroll cannot drift apart.
    pub fn meter(&self, memory: &Memory<'_>) -> Option<super::neck::Meter> {
        let group = memory.read::<0x190>(self.streak_group)?;
        let object = self.streak_group.checked_add(0x170)?;
        if word(&group, 0)? != 0xafc868
            || word(&group, 0x170)? != 0xafc9e0
            || word(&group, 0x17c)? != object
            || word(&group, 0x18c)? != self.owner.dir
            || memory.read::<11>(word(&group, 0x188)?)? != *b"streak.grp\0"
        {
            return None;
        }
        Some(super::neck::Meter {
            offset: scalar(&group, 0xa4)?,
            scale: scalar(&group, 0x84)?.abs(),
        })
    }

    pub fn lane(&self, lane: usize) -> f32 {
        self.center + (lane as f32 - 1.) * self.width
    }

    pub fn apply(
        &self,
        memory: &Memory<'_>,
        enable: bool,
        write: &impl Fn(Property) -> bool,
    ) -> Option<()> {
        let mut edits = Vec::new();
        for entry in &self.visibility {
            let object = memory.read::<32>(entry.object)?;
            if word(&object, 0)? != entry.kind
                || word(&object, 12)? != entry.object
                || word(&object, 28)? != self.owner.dir
            {
                return None;
            }
            let current = memory.read::<1>(entry.address)?[0];
            if current > 1 {
                return None;
            }
            let wanted = if enable { 0 } else { entry.initial };
            if current != wanted && (enable || current == 0) {
                edits.push((
                    Property::new(entry.address, &[wanted]),
                    Property::new(entry.address, &[current]),
                ));
            }
        }
        let slots = memory.read::<40>(self.owner.slots)?;
        for (i, position) in LAYOUT.positions().iter().enumerate() {
            let current = scalar(&slots, i * 8)?;
            let translated = self.lane(position.lane);
            if current != translated && current != self.original[i] {
                return None;
            }
            let wanted = if enable { translated } else { self.original[i] };
            if current != wanted {
                let address = self.owner.slots.checked_add(i as u32 * 8)?;
                edits.push((
                    Property::new(address, &wanted.to_be_bytes()),
                    Property::new(address, &current.to_be_bytes()),
                ));
            }
        }
        let mut undo = Vec::new();
        for (edit, previous) in edits {
            if !write(edit) {
                for restore in undo {
                    write(restore);
                }
                return None;
            }
            undo.push(previous);
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn beatlemania_is_scoped_to_the_current_users_gem_player() {
        let owner = Owner {
            part: Part::Bass,
            user: 0x10,
            track: 0x20,
            dir: 0x40,
            table: 0,
            slots: 0,
            manager: 0,
            origin: 0,
            camera: 0,
        };
        let mut bytes = vec![0; 0x400];
        let deployed = |bytes: &[u8]| {
            owner.deploying(&Memory(&|address, out| {
                super::super::tests::read(bytes, address, out)
            }))
        };
        assert_eq!(deployed(&bytes), None);
        bytes[0x13c..0x140].copy_from_slice(&0x200u32.to_be_bytes());
        bytes[0x200..0x204].copy_from_slice(&0xab5954u32.to_be_bytes());
        bytes[0x2c0..0x2c4].copy_from_slice(&0x14u32.to_be_bytes());
        assert_eq!(deployed(&bytes), Some(false));
        bytes[0x30c] = 1;
        assert_eq!(deployed(&bytes), Some(true));
        bytes[0x30c] = 2;
        assert_eq!(deployed(&bytes), None);
        bytes[0x30c] = 1;
        bytes[0x2c3] = 0x24;
        assert_eq!(deployed(&bytes), None);
        bytes[0x2c3] = 0x14;
        bytes[0x203] = 0;
        assert_eq!(deployed(&bytes), None);
    }

    #[test]
    fn bridge_uses_the_confirmed_part_and_rejects_stale_track_ownership() {
        assert_eq!(Part::resolve(1, 1), Some(Part::Bass));
        assert_eq!(Part::resolve(2, 2), Some(Part::Guitar));
        for parts in [(1, 2), (2, 1), (0, 0), (3, 3), (4, 4)] {
            assert_eq!(Part::resolve(parts.0, parts.1), None);
        }
    }

    #[test]
    fn an_unowned_drawable_or_a_failed_write_cannot_leave_a_partially_mapped_track() {
        let bytes = RefCell::new([0u8; 256]);
        let binding = Binding {
            hits: Default::default(),
            owner: Owner {
                part: Part::Guitar,
                track: 4,
                user: 0,
                dir: 8,
                table: 12,
                slots: 128,
                manager: 16,
                origin: 20,
                camera: 24,
            },
            center: 0.,
            streak_group: 0,
            width: 3.,
            original: [-4., -2., 0., 2., 4.],
            visibility: vec![Visibility {
                widget: None,
                object: 32,
                address: 72,
                initial: 1,
                kind: 42,
            }],
        };
        for (index, x) in binding.original.iter().enumerate() {
            let start = 128 + index * 8;
            bytes.borrow_mut()[start..start + 4].copy_from_slice(&x.to_be_bytes());
        }
        bytes.borrow_mut()[72] = 1;
        for (address, value) in [(32, 42u32), (44, 32)] {
            bytes.borrow_mut()[address..address + 4].copy_from_slice(&value.to_be_bytes());
        }
        let read = |address: u32, out: &mut [u8]| {
            let start = address as usize;
            out.copy_from_slice(&bytes.borrow()[start..start + out.len()]);
            true
        };
        let memory = Memory(&read);
        assert!(
            binding
                .apply(&memory, true, &|_| panic!("owner mismatch"))
                .is_none()
        );
        bytes.borrow_mut()[60..64].copy_from_slice(&8u32.to_be_bytes());
        let baseline = *bytes.borrow();
        let write = |property: Property| {
            let (address, value) = property.bytes();
            let start = address as usize;
            bytes.borrow_mut()[start..start + value.len()].copy_from_slice(value);
            true
        };
        assert!(
            binding
                .apply(&memory, true, &|edit| edit.bytes().0 != 144 && write(edit))
                .is_none()
        );
        assert_eq!(*bytes.borrow(), baseline);
        assert!(binding.apply(&memory, true, &write).is_some());
        assert_eq!(bytes.borrow()[72], 0);
        assert_eq!(scalar(&*bytes.borrow(), 128), scalar(&*bytes.borrow(), 152));
        assert!(binding.apply(&memory, false, &write).is_some());
        assert_eq!(*bytes.borrow(), baseline);
    }
}
