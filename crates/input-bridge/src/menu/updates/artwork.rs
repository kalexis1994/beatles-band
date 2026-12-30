//! The update page uses the same blue stage as the song library.
use super::{BACK, CHECK, DOWNLOAD, Phase, RESTART, Updates, View};
use crate::{
    local_lobby::selector::{HEIGHT, LEFT, TOP, WIDTH, panel_text as text},
    menu::{
        guest_ui::song_manager::artwork::frame,
        layout::{Bounds, Target},
    },
    ui_locale::Labels,
};
use desktop_updates::{CURRENT, Offer};

const PAPER: &str = "#fff2cd";
const GOLD: &str = "#ffda55";
const SEA: &str = "#7be2d9";
const INK: &str = "#071d43";

// Keep the artwork in its original coordinate system and scale the entire
// notification, including the pointer target, around its top-right anchor.
const TOAST_ART_WIDTH: usize = 566;
const TOAST_ART_HEIGHT: usize = 124;
const TOAST_SCALE: f32 = 0.85;

pub(super) struct Control {
    id: u32,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}
impl Control {
    pub(super) fn target(&self) -> Target {
        let at = |x: usize, y: usize| {
            [
                (x + LEFT as usize) as f32 / 1920.,
                (y + TOP as usize) as f32 / 1080.,
            ]
        };
        Target {
            id: self.id,
            bounds: Bounds::between(
                at(self.x, self.y),
                at(self.x + self.width, self.y + self.height),
            ),
            action: None,
            anchor: [0.; 3],
            scale: [1.; 2],
        }
    }
    fn button(&self, selected: u32, labels: &Labels) -> String {
        let (fill, ink) = if selected == self.id {
            (GOLD, INK)
        } else {
            (INK, PAPER)
        };
        let label = match self.id {
            CHECK => &labels.pc_check_updates,
            DOWNLOAD => &labels.pc_update_now,
            RESTART => &labels.pc_restart_update,
            _ => &labels.pc_midi_back,
        };
        let mut svg = format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="39" fill="{fill}" stroke="{ink}" stroke-width="3"/>"#,
            self.x, self.y, self.width, self.height
        );
        svg += &text(
            self.x + self.width / 2,
            self.y + 49,
            29.min((self.width - 48) / label.chars().count().max(1)),
            ink,
            label,
        );
        svg
    }
}
pub(super) fn toast(step: u8) -> Control {
    let scaled = |units: usize| (units as f32 * TOAST_SCALE).round() as usize;
    let width = scaled(TOAST_ART_WIDTH);
    Control {
        id: 0xffa2_0005,
        x: WIDTH as usize - width - 16 + scaled((12 - step as usize) * 23),
        y: 18,
        width,
        height: scaled(TOAST_ART_HEIGHT),
    }
}

fn buttons(primary: Option<u32>) -> impl Iterator<Item = Control> {
    primary
        .map(|id| Control {
            id,
            x: 334,
            y: 659,
            width: 613,
            height: 80,
        })
        .into_iter()
        .chain([Control {
            id: BACK,
            x: if primary.is_some() { 980 } else { 657 },
            y: 659,
            width: 350,
            height: 80,
        }])
}
impl Updates {
    pub(super) fn controls(&self) -> impl Iterator<Item = Control> + use<> {
        buttons(self.primary())
    }
}

fn record(x: usize, y: usize, scale: f32) -> String {
    format!(
        r##"<g transform="translate({x} {y}) scale({scale})">
    <circle r="100" fill="#08122c" stroke="#efac49" stroke-width="5"/>
    <g fill="none" stroke="#2b4164" stroke-width="3"><circle r="87"/><circle r="77"/><circle r="67"/></g>
    <path d="M-94 -18A96 96 0 0 1-51 -81L51 81A96 96 0 0 1 94 18Z" fill="#7bd8dc" opacity=".18"/>
    <circle r="52" fill="#ee602e"/><circle r="45" fill="#ffcc48"/>
    <path d="M-8 -28H8V3H25L0 30L-25 3H-8Z" fill="#09234a"/></g>"##
    )
}
fn notification(labels: &Labels, step: u8, version: &str, hover: bool, ready: bool) -> String {
    let control = toast(step);
    let (x, y, w, h) = (control.x, control.y, TOAST_ART_WIDTH, TOAST_ART_HEIGHT);
    let edge = if hover { GOLD } else { SEA };
    let title = if ready {
        &labels.pc_ready_update
    } else {
        &labels.pc_new_version
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">
    <g transform="translate({x} {y}) scale({TOAST_SCALE})" opacity="{}"><rect width="{w}" height="{h}" rx="60" fill="#0a2552" stroke="#061535" stroke-width="16"/>
    <rect width="{w}" height="{h}" rx="60" fill="#0c3260" stroke="{edge}" stroke-width="5"/>
    <path d="M125 65H510" stroke="{edge}" opacity=".45" stroke-width="2"/>"##,
        step as f32 / 12.
    );
    svg += &record(63, 62, 0.49);
    svg += &text(
        325,
        49,
        23.min(435 / title.chars().count().max(1)),
        GOLD,
        title,
    );
    let caption = format!("v{version}   •   {}", labels.pc_view_update);
    svg += &text(
        309,
        99,
        21.min(415 / caption.chars().count().max(1)),
        PAPER,
        &caption,
    );
    svg += &format!(r#"<path id="view-update-arrow" d="M495 81L509 91L495 101Z" fill="{edge}"/>"#);
    svg + "</g></svg>"
}
fn page(
    labels: &Labels,
    phase: Phase,
    offer: Option<&Offer>,
    selected: u32,
    primary: Option<u32>,
) -> String {
    let mut svg = frame(&labels.pc_updates);
    svg += &record(453, 421, 1.36);
    svg += &text(1003, 302, 25, SEA, &labels.pc_installed_version);
    svg += &text(1003, 381, 72, PAPER, &format!("v{CURRENT}"));
    svg += r##"<path d="M682 415H1324" stroke="#4f9da8" stroke-width="3"/>"##;
    let status = match phase {
        Phase::Current => &labels.pc_up_to_date,
        Phase::Available => &labels.pc_new_version,
        Phase::Ready => &labels.pc_ready_update,
        Phase::Idle | Phase::Checking => &labels.pc_checking_updates,
        Phase::Downloading => &labels.pc_downloading,
        Phase::Restarting => &labels.pc_preparing_update,
        Phase::Failed => &labels.pc_update_error,
    };
    svg += &text(
        1003,
        482,
        33.min(830 / status.chars().count().max(1)),
        GOLD,
        status,
    );
    if let Some(offer) = offer.filter(|_| {
        matches!(
            phase,
            Phase::Available | Phase::Ready | Phase::Downloading | Phase::Restarting
        )
    }) {
        svg += &text(
            1003,
            538,
            34,
            PAPER,
            &format!(
                "v{}    •    {:.1} MB",
                offer.version,
                offer.bytes as f64 / 1_000_000.
            ),
        );
        let hint = if offer.installed {
            &labels.pc_restart_hint
        } else {
            &labels.pc_use_installer
        };
        svg += &text(832, 611, 25, SEA, hint);
    }
    for control in buttons(primary) {
        svg += &control.button(selected, labels)
    }
    svg + "</g></svg>"
}
impl View {
    pub(crate) fn svg(&self, labels: &Labels) -> String {
        match self {
            Self::Toast {
                step,
                version,
                hover,
                ready,
            } => notification(labels, *step, version, *hover, *ready),
            Self::Page {
                phase,
                offer,
                selected,
                primary,
            } => page(labels, *phase, offer.as_ref(), *selected, *primary),
        }
    }
}
