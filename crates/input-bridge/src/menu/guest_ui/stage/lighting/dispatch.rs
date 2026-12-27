//! The guest can call back into UITrigger while the stage is updating.
//! Keep the validated trigger set independent of the mutable scene borrow.
use super::{COLUMNS, Guest, Memory, TRIGGER, curves, word};
use std::cell::Cell;

type RolePairs = [[u32; 2]; COLUMNS];

#[derive(Default)]
pub(in crate::menu::guest_ui::stage) struct Dispatch {
    owned: Cell<Option<RolePairs>>,
    curves: Cell<Option<RolePairs>>,
    permitted: Cell<Option<u32>>,
}

impl Dispatch {
    pub(super) fn bind(&self, triggers: RolePairs, curves: RolePairs) {
        self.owned.set(Some(triggers));
        self.curves.set(Some(curves));
    }

    pub(in crate::menu::guest_ui::stage) fn clear(&self) {
        self.owned.set(None);
        self.curves.set(None);
    }

    pub(in crate::menu::guest_ui::stage) fn suppress(&self, object: u32) -> bool {
        if self.permitted.get() == Some(object) {
            self.permitted.set(None);
            return false;
        }
        self.owns(object)
    }

    pub(in crate::menu::guest_ui::stage) fn owns(&self, object: u32) -> bool {
        self.owned
            .get()
            .is_some_and(|set| set.iter().flatten().any(|&id| id == object))
    }

    pub(in crate::menu::guest_ui::stage) fn suppress_stop(
        &self,
        memory: &Memory<'_>,
        object: u32,
        message: u32,
    ) -> bool {
        let Some(curves) = self.curves.get() else {
            return false;
        };
        let Some(base) = object.checked_sub(curves::OBJECT_OFFSET) else {
            return false;
        };
        curves.iter().flatten().any(|&curve| curve == base)
            && is_seat_stop(memory, message) == Some(true)
    }

    pub(super) fn play(&self, guest: &impl Guest, trigger: u32) -> Option<()> {
        // Only the requested animation may pass through the synchronous
        // hook once. A nested native seat event must not start a second band.
        self.permitted.set(Some(trigger));
        let result = guest.call(TRIGGER, [trigger.into(), 0, 0, 0]);
        self.permitted.set(None);
        result.map(|_| ())
    }
}

/// The seat script resolves the curve with a command. The scene's
/// initialization addresses it by literal name and must run normally.
fn is_seat_stop(memory: &Memory<'_>, message: u32) -> Option<bool> {
    const COMMAND: u32 = 17;
    const SYMBOL: u32 = 5;
    let header = memory.read::<12>(message)?;
    if word(&header, 8)? >> 16 != 2 {
        return Some(false);
    }
    let nodes = memory.read::<16>(word(&header, 0)?)?;
    if word(&nodes, 4)? != COMMAND || word(&nodes, 12)? != SYMBOL {
        return Some(false);
    }
    Some(memory.read::<15>(word(&nodes, 8)?)? == *b"stop_animation\0")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Callback<'a>(&'a Dispatch);
    impl Guest for Callback<'_> {
        fn call(&self, _: u32, args: [u64; 4]) -> Option<u32> {
            assert!(self.0.suppress(4));
            assert!(!self.0.suppress(args[0] as u32));
            assert!(self.0.suppress(args[0] as u32));
            Some(0)
        }
        fn word(&self, _: u32) -> Option<u32> {
            None
        }
        fn initialize(&self, _: u32, _: &[u8]) -> bool {
            false
        }
    }

    #[test]
    fn reentrant_seat_events_never_inherit_the_role_animation_permission() {
        let dispatch = Dispatch::default();
        dispatch.bind([[1, 2], [3, 4], [5, 6], [7, 8]], [[0; 2]; 4]);
        assert!(!dispatch.suppress(9));
        assert!(dispatch.suppress(8));
        dispatch.play(&Callback(&dispatch), 8).unwrap();
        assert!(dispatch.suppress(8));
        dispatch.clear();
        assert!(!dispatch.suppress(8));
    }
}
