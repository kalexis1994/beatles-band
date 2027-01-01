//! A single channel-ten kit for the duration of one diagnostic drum track.
//! All contacts in a chord share a timestamp and a single controller poll.
use super::{Assignment, Bank, Column, Context, Instant, Player, Profile, Trigger, decode};
use crate::drum_surface::{DrumSurface, Targets};

const NOTES: [u8; 8] = [38, 48, 45, 43, 36, 42, 51, 49];

pub(crate) struct Kit {
    profile: Profile,
    player: Player,
}

impl Default for Kit {
    fn default() -> Self {
        let mut profile = Profile {
            per_channel: true,
            ..Default::default()
        };
        profile.channels[9] = Assignment::Drums;
        for (row, note) in NOTES.into_iter().enumerate() {
            profile
                .bindings
                .learn(Bank::Drums, row, Column::Primary, Trigger::Note(note));
        }
        let mut player = Player::default();
        player.set_context(Context::PlayingDrums, false);
        Self { profile, player }
    }
}

impl Kit {
    pub(crate) fn poll(
        &mut self,
        surfaces: impl IntoIterator<Item = DrumSurface>,
        targets: Targets,
        at: Instant,
    ) -> u16 {
        for surface in surfaces {
            let Some(row) = DrumSurface::ALL.iter().position(|s| *s == surface) else {
                continue;
            };
            if let Some((channel, event)) = decode(&[0x99, NOTES[row], 96]) {
                self.player.apply(&self.profile, channel, event, at);
            }
        }
        self.player.report_for(targets).buttons
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DrumSurface::*;
    use std::time::Duration;

    #[test]
    fn alternating_toms_and_cymbals_keep_their_own_lane_with_kick_and_snare() {
        let mut kit = Kit::default();
        let start = Instant::now();
        for (lane, pair) in DrumSurface::PAIRED.into_iter().enumerate() {
            for index in 0..64 {
                let strike = pair[index % 2];
                let mut targets = Targets::default();
                targets.0[lane] = Some(strike);
                let at = start + Duration::from_millis((64 * lane + index) as u64 * 50);
                let buttons = kit.poll([Kick, RedPad, strike], targets, at);
                assert_eq!(
                    buttons,
                    Kick.button() as u16 | RedPad.button() as u16 | strike.button() as u16
                );
                assert_eq!(kit.poll([], targets, at + Duration::from_millis(16)), 0);
                assert_eq!(
                    kit.poll(
                        [pair[1 - index % 2]],
                        targets,
                        at + Duration::from_millis(33)
                    ),
                    0
                );
            }
        }
    }

    #[test]
    fn two_hits_on_the_same_color_have_a_release_between_reports() {
        let mut kit = Kit::default();
        let start = Instant::now();
        let tom = Targets([Some(YellowTom), None, None]);
        let cymbal = Targets([Some(YellowCymbal), None, None]);
        let yellow = YellowTom.button() as u16;
        assert_eq!(kit.poll([YellowTom], tom, start), yellow);
        assert_eq!(
            kit.poll([YellowCymbal], cymbal, start + Duration::from_millis(16)),
            0
        );
        assert_eq!(
            kit.poll([], cymbal, start + Duration::from_millis(33)),
            yellow
        );
        assert_eq!(kit.poll([], cymbal, start + Duration::from_millis(50)), 0);
    }
}
