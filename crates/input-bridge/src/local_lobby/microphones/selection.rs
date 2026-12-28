//! Preview slots belong to the vocal section, never to a controller.
//! Use the host identity for actions so hot-plug cannot retarget a click.
use band_lobby::Direction;
use microphone_input::{Endpoint, EndpointId};

pub(crate) const LIMIT: usize = 3;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct Selection {
    pub(crate) registered: Vec<EndpointId>,
    available: Vec<Endpoint>,
    preferred: Option<EndpointId>,
    pub(crate) slots: Vec<Endpoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Add(EndpointId),
    Switch(EndpointId, Direction, EndpointId),
    Remove(EndpointId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Focus {
    Column,
    Device(EndpointId),
    Remove(EndpointId),
    Add,
}

impl Selection {
    pub(crate) fn update(&mut self, devices: impl Iterator<Item = Endpoint>) {
        self.available = devices.filter(|e| e.channels > 0).collect();
        self.available.sort_by_key(|e| e.id);
        self.available.dedup_by_key(|e| e.id);
        for slot in &mut self.slots {
            if let Some(live) = self.available.iter().find(|e| e.id == slot.id) {
                slot.clone_from(live);
            }
        }
    }

    pub(crate) fn prefer(&mut self, id: Option<u64>) {
        self.preferred = id.map(EndpointId);
    }

    pub(crate) fn available(&self) -> &[Endpoint] {
        &self.available
    }

    pub(crate) fn connected(&self, id: EndpointId) -> bool {
        self.available.iter().any(|e| e.id == id)
    }

    pub(crate) fn started(&self) -> bool {
        self.primary()
            .is_some_and(|id| self.registered.contains(&id))
    }

    pub(crate) fn primary(&self) -> Option<EndpointId> {
        self.slots
            .iter()
            .map(|e| e.id)
            .find(|&id| self.connected(id))
    }

    fn free(&self) -> impl DoubleEndedIterator<Item = &Endpoint> {
        self.available
            .iter()
            .filter(|e| !self.slots.iter().any(|s| s.id == e.id))
    }

    pub(crate) fn add(&self) -> Option<Command> {
        if self.slots.len() >= LIMIT {
            return None;
        }
        self.free()
            .find(|e| Some(e.id) == self.preferred)
            .or_else(|| self.free().next())
            .map(|e| Command::Add(e.id))
    }

    pub(crate) fn switch(&self, id: EndpointId, direction: Direction) -> Option<Command> {
        let next = match direction {
            Direction::Left => self
                .free()
                .rev()
                .find(|e| e.id < id)
                .or_else(|| self.free().next_back()),
            Direction::Right => self
                .free()
                .find(|e| e.id > id)
                .or_else(|| self.free().next()),
        }?;
        Some(Command::Switch(id, direction, next.id))
    }

    pub(crate) fn apply(&mut self, action: Command) -> bool {
        let slot = |id| self.slots.iter().position(|s| s.id == id);
        match action {
            Command::Remove(id) => {
                let Some(index) = slot(id) else {
                    return false;
                };
                self.slots.remove(index);
            }
            Command::Add(id) | Command::Switch(_, _, id) => {
                let Some(next) = self.free().find(|e| e.id == id).cloned() else {
                    return false;
                };
                if let Command::Switch(previous, _, _) = action {
                    let Some(index) = slot(previous) else {
                        return false;
                    };
                    self.slots[index] = next;
                } else if self.slots.len() < LIMIT {
                    self.slots.push(next);
                } else {
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn first(&self) -> Focus {
        if self.add().is_some() {
            return Focus::Add;
        }
        self.slots
            .first()
            .map_or(Focus::Column, |e| Focus::Device(e.id))
    }

    pub(crate) fn next(&self, current: Focus, down: bool) -> Focus {
        let items: Vec<_> = self
            .slots
            .iter()
            .flat_map(|e| [Focus::Device(e.id), Focus::Remove(e.id)])
            .chain(self.add().map(|_| Focus::Add))
            .collect();
        let Some(index) = items.iter().position(|item| *item == current) else {
            return self.first();
        };
        let step = if down { 1 } else { items.len() - 1 };
        items[(index + step) % items.len()]
    }
}
