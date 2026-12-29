//! One set of control identities and geometry for drawing, focus and hit testing.
use crate::{
    local_lobby::selector::{LEFT, TOP},
    menu::layout::{Bounds, Target},
};
use song_library::{Entry, Song};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Catalog,
    Checking,
    Review,
    Saving,
    Waiting,
    Installed,
    PendingCheck,
    Refreshing,
    ConfirmRestart,
    RestartFailed,
    Unavailable,
    PreparationFailed,
    ConfirmRemoval,
    Duplicate,
    Archive,
    Descriptor,
    Assets,
    TooLarge,
    Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Choice {
    #[default]
    Browse,
    Add,
    Cancel,
    Close,
    Back,
    Remove,
    ConfirmRemoval,
    Previous,
    Next,
    Restart,
    Later,
    Song(usize),
}

const BASE: u32 = 0xffa1_0000;
const ROWS: usize = 6;
impl Choice {
    pub fn id(self) -> u32 {
        BASE + match self {
            Self::Browse => 1,
            Self::Add => 2,
            Self::Cancel => 3,
            Self::Close => 4,
            Self::Back => 5,
            Self::Remove => 6,
            Self::ConfirmRemoval => 7,
            Self::Previous => 8,
            Self::Next => 9,
            Self::Restart => 10,
            Self::Later => 11,
            Self::Song(index) => 16 + index as u32,
        }
    }
    pub fn owns(component: u32) -> bool {
        component >> 16 == BASE >> 16
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Dialog {
    pub(super) status: Status,
    pub(super) choice: Choice,
    pub(super) song: Option<Arc<Song>>,
    pub(super) entries: Arc<[Entry]>,
    pub(super) first: usize,
    pub(super) refresh_required: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Control {
    pub choice: Choice,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Control {
    fn target(self) -> Target {
        let at = |x, y| {
            [
                (LEFT as usize + x) as f32 / 1920.,
                (TOP as usize + y) as f32 / 1080.,
            ]
        };
        Target {
            id: self.choice.id(),
            bounds: Bounds::between(
                at(self.x, self.y),
                at(self.x + self.width, self.y + self.height),
            ),
            anchor: [0.; 3],
            scale: [1.; 2],
            action: None,
        }
    }
}

impl Dialog {
    pub(super) fn notice(status: Status) -> Self {
        Self {
            status,
            choice: if status == Status::ConfirmRestart {
                Choice::Later
            } else {
                Choice::Close
            },
            song: None,
            entries: Arc::default(),
            first: 0,
            refresh_required: false,
        }
    }

    pub(super) fn details(song: &Song, status: Status) -> Self {
        let choice = match status {
            Status::Review => Choice::Add,
            Status::ConfirmRemoval => Choice::Cancel,
            _ => Choice::Back,
        };
        Self {
            song: Some(Arc::new(song.clone())),
            choice,
            ..Self::notice(status)
        }
    }

    pub(super) fn catalog(entries: Arc<[Entry]>, choice: Choice) -> Self {
        let (choice, first) = match choice {
            Choice::Song(i) if !entries.is_empty() => {
                let index = i.min(entries.len() - 1);
                (Choice::Song(index), index / ROWS * ROWS)
            }
            _ => (Choice::Browse, 0),
        };
        Self {
            choice,
            entries,
            first,
            ..Self::notice(Status::Catalog)
        }
    }

    pub(super) fn last(&self) -> usize {
        (self.first + ROWS).min(self.entries.len())
    }

    pub(super) fn controls(&self) -> Vec<Control> {
        let button = |choice, x| Control {
            choice,
            x,
            y: 775,
            width: 390,
            height: 72,
        };
        let pair = |left, right| vec![button(left, 426), button(right, 848)];
        match self.status {
            Status::Catalog => {
                let mut controls = pair(Choice::Browse, Choice::Back);
                for i in self.first..self.last() {
                    controls.push(Control {
                        choice: Choice::Song(i),
                        x: 206,
                        y: 249 + (i - self.first) * 83,
                        width: 1252,
                        height: 80,
                    });
                }
                for (choice, x, visible) in [
                    (Choice::Previous, 124, self.first > 0),
                    (Choice::Next, 1466, self.first + ROWS < self.entries.len()),
                ] {
                    if visible {
                        controls.push(Control {
                            choice,
                            x,
                            y: 429,
                            width: 74,
                            height: 130,
                        })
                    }
                }
                controls
            }
            Status::ConfirmRestart => pair(Choice::Restart, Choice::Later),
            Status::Review => pair(Choice::Add, Choice::Cancel),
            Status::Installed
            | Status::Unavailable
            | Status::PreparationFailed
            | Status::PendingCheck => pair(Choice::Remove, Choice::Back),
            Status::ConfirmRemoval => pair(Choice::ConfirmRemoval, Choice::Cancel),
            Status::Checking | Status::Saving | Status::Waiting | Status::Refreshing => vec![],
            _ => vec![button(Choice::Close, 637)],
        }
    }
    pub(super) fn targets(&self) -> Vec<Target> {
        self.controls().into_iter().map(Control::target).collect()
    }
    pub(super) fn resolve(&self, id: u32) -> Option<Choice> {
        self.controls()
            .into_iter()
            .find(|c| c.choice.id() == id)
            .map(|c| c.choice)
    }
    pub(super) fn page(&mut self, forward: bool) {
        if forward && self.first + ROWS < self.entries.len() {
            self.first += ROWS
        } else if !forward && self.first >= ROWS {
            self.first -= ROWS
        } else {
            return;
        }
        self.choice = Choice::Song(self.first);
    }
    pub(crate) fn scrollable_at(&self, point: [f32; 2]) -> bool {
        self.entries.len() > ROWS
            && self
                .controls()
                .into_iter()
                .any(|c| matches!(c.choice, Choice::Song(_)) && c.target().bounds.contains(point))
    }

    pub(super) fn navigate(&mut self, forward: bool, vertical: bool) {
        if self.status == Status::Catalog && !self.entries.is_empty() {
            if vertical {
                let next = match (self.choice, forward) {
                    (Choice::Song(i), true) if i + 1 < self.entries.len() => Some(i + 1),
                    (Choice::Song(i), false) if i > 0 => Some(i - 1),
                    (Choice::Song(_), _) => None,
                    (_, true) => Some(self.first),
                    (_, false) => Some((self.first + ROWS).min(self.entries.len()) - 1),
                };
                if let Some(index) = next {
                    self.first = index / ROWS * ROWS;
                    self.choice = Choice::Song(index);
                } else {
                    self.choice = Choice::Browse
                }
                return;
            }
            if matches!(
                self.choice,
                Choice::Song(_) | Choice::Next | Choice::Previous
            ) {
                self.page(forward);
                return;
            }
        }
        if let Some(control) = self.controls().get(usize::from(forward)) {
            self.choice = control.choice
        }
    }
}
