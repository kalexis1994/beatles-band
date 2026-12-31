//! Use the native Controls panel, with one gesture at a time and a final review.
use super::{
    Item, Navigation,
    navigation::{GuitarControl, Notice},
    page::{Label, Role},
};
use crate::{
    Input,
    gamepads::guitar_setup::{COUNT, Feedback, Gesture, Progress, WHAMMY},
    ui_locale::Labels,
};

pub(super) fn compose(input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) -> Vec<Label> {
    let labels = &input.labels;
    let editor = &nav.guitars;
    let title = editor
        .current()
        .map_or_else(|| labels.pc_guitar_choose.to_string(), |d| d.name.clone());
    let mut page = vec![Label::new(Role::SectionTitle, title, 0., -2.25, true)];
    let review = editor.progress.is_some_and(|p| p.step == COUNT);
    let mut y = if editor.active() { 2.4 } else { -0.75 };
    if let Some(progress) = editor.progress {
        if review {
            summary(&mut page, labels, progress);
            y = 4.55;
        } else {
            let step = progress.step;
            let action = names(labels)[step];
            let prompt = match progress.feedback {
                Feedback::Release if step != WHAMMY => &labels.pc_guitar_release,
                Feedback::Duplicate => &labels.pc_guitar_duplicate,
                Feedback::Invalid => &labels.pc_guitar_invalid,
                _ => match step {
                    WHAMMY => &labels.pc_guitar_bend,
                    5 | 6 => &labels.pc_guitar_bar,
                    _ => &labels.pc_pad_capture,
                },
            };
            page.push(Label::new(
                Role::Caption,
                format!("{} / {COUNT}", step + 1),
                0.,
                -0.65,
                false,
            ));
            let role = if step < 5 {
                Role::Fret(step as u16)
            } else {
                Role::Caption
            };
            page.push(Label::new(role, action.to_owned(), 0., 1.05, true));
            page.push(Label::new(
                Role::Caption,
                prompt.to_string(),
                0.,
                2.8,
                false,
            ));
            y = 4.75;
        }
    } else if editor.active() {
        let text = if editor.removing {
            &labels.pc_guitar_remove_question
        } else {
            &labels.pc_guitar_shared
        };
        page.push(Label::new(Role::Caption, text.to_string(), 0., 0.15, false));
    } else if editor.devices.is_empty() {
        page.push(Label::new(
            Role::Caption,
            labels.pc_guitar_connect.to_string(),
            0.,
            1.6,
            false,
        ));
    }
    if let Some(notice) = editor.notice {
        let message = match notice {
            Notice::Saved => &labels.pc_display_saved,
            Notice::Failed => &labels.pc_write_failed,
            Notice::Unavailable => &labels.pc_guitar_unavailable,
            Notice::Disconnected => &labels.pc_guitar_lost,
        };
        page.push(Label::new(
            Role::Caption,
            message.to_string(),
            0.,
            if review {
                3.45
            } else if editor.active() {
                1.25
            } else {
                6.95
            },
            true,
        ));
    }
    for (item, text) in rows {
        let focused = nav.selected == Some(item);
        match item {
            Item::Tab(tab) => page.push(Label::new(
                Role::Button(item),
                text,
                super::tabs::center(tab),
                -3.85,
                focused || nav.tab == tab,
            )),
            Item::Guitar(control) => {
                let row = if control == GuitarControl::Cancel {
                    6.95
                } else {
                    y
                };
                page.push(Label::new(Role::Button(item), text, 0., row, focused));
                y += 1.08;
            }
            _ => {}
        }
    }
    page
}

fn names(labels: &Labels) -> [&str; COUNT] {
    [
        &labels.pc_green,
        &labels.pc_red,
        &labels.pc_yellow,
        &labels.pc_blue,
        &labels.pc_orange,
        &labels.pc_strum_up,
        &labels.pc_strum_down,
        &labels.pc_midi_start,
        &labels.pc_midi_select,
        &labels.pc_midi_whammy,
    ]
}

fn summary(page: &mut Vec<Label>, labels: &Labels, progress: Progress) {
    for (i, (name, gesture)) in names(labels)
        .into_iter()
        .zip(progress.assignments)
        .enumerate()
    {
        let text = match gesture {
            Some(Gesture::Button(button)) => format!("{} {button}", labels.pc_guitar_button),
            Some(Gesture::Hat(hat, _)) => format!("{} {hat}", labels.pc_guitar_hat),
            Some(Gesture::Axis { index, .. }) => format!("{} {index}", labels.pc_guitar_axis),
            None => "-".into(),
        };
        let y = -0.85 + (i % 5) as f32 * 0.86;
        // Localized strum descriptions need more room than fret names.
        let center = if i < 5 { -8.0 } else { 6.0 };
        page.push(Label::new(
            Role::Caption,
            format!("{name} - {text}"),
            center,
            y,
            false,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::navigation::Tab;
    use super::*;
    use crate::ui_locale::LocaleSource;

    #[test]
    fn five_locales_have_distinct_fret_prompts_and_a_complete_review() {
        for lang in [*b"eng\0", *b"esl\0", *b"fre\0", *b"deu\0", *b"ita\0"] {
            let mut input = Input {
                labels: Labels::new(LocaleSource {
                    language: lang,
                    ..Default::default()
                })
                .into(),
                ..Default::default()
            };
            let mut nav = Navigation::default();
            nav.focus(&mut input, Some(Item::Tab(Tab::Guitar)));
            nav.activate(&mut input);
            for step in 0..=COUNT {
                nav.guitars.progress = Some(Progress {
                    step,
                    ..Default::default()
                });
                let page = compose(&input, &nav, nav.rows(&input));
                assert!(
                    page.iter()
                        .all(|label| !label.text.is_empty() && label.text.len() < 128)
                );
                if step < 5 {
                    assert!(page.iter().any(
                        |label| matches!(label.role,Role::Fret(slot) if usize::from(slot)==step)
                            && label.text == names(&input.labels)[step]
                    ));
                }
                if step == COUNT {
                    assert_eq!(
                        page.iter()
                            .filter(|l| matches!(l.role, Role::Caption))
                            .count(),
                        COUNT
                    );
                }
            }
        }
    }
}
