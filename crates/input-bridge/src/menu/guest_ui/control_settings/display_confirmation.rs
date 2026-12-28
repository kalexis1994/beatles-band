//! Use the same authored panel and button pitch as the settings editor.
use super::{
    Item, Navigation,
    page::{Label, Role},
};
use crate::{display::Decision, ui_locale::Labels};

pub(super) fn compose(
    labels: &Labels,
    nav: &Navigation,
    seconds: u8,
    rows: Vec<(Item, String)>,
) -> Vec<Label> {
    let [width, height] = nav.output.resolution.size();
    let mode = if nav.output.fullscreen {
        &labels.pc_fullscreen
    } else {
        &labels.pc_window
    };
    let range = if nav.output.hdr { "HDR" } else { "SDR" };
    let mut page = vec![
        Label::new(
            Role::Heading,
            labels.pc_keep_question.to_string(),
            0.,
            -2.95,
            false,
        ),
        Label::new(
            Role::Heading,
            format!("{width} X {height}  -  {mode}  -  {range}"),
            0.,
            -1.35,
            false,
        ),
        Label::new(
            Role::Countdown(seconds),
            labels.pc_revert_timer.replace("{n}", &seconds.to_string()),
            0.,
            0.85,
            false,
        ),
    ];
    for (item, text) in rows {
        let row = match item {
            Item::Decision(Decision::Keep) => 3.95,
            Item::Decision(Decision::Revert) => 5.5,
            _ => continue,
        };
        page.push(Label::new(
            Role::Button(item),
            text,
            0.,
            row,
            nav.selected == Some(item),
        ));
    }
    page
}
