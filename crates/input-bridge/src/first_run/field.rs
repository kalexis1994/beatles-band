//! The editable field uses the same projected column as the pointer target.
use super::{Control, Setup};
use crate::display_art::Arrows;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Field {
    language: Option<Arrows>,
    editing: Option<Highlight>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Highlight {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Setup {
    pub fn field(&self) -> Option<Field> {
        // The form remains drawn when focus returns to the native instrument
        // row, even though the text editor no longer consumes controller input.
        let view = self.candidate().filter(|_| self.visible)?;
        let language = self.language_arrows(matches!(
            view.selection(),
            Control::Previous | Control::Next | Control::LanguageValue | Control::Language
        ));
        let editing = view.editing_name().then(|| self.highlight()).flatten();
        (language.is_some() || editing.is_some()).then_some(Field { language, editing })
    }

    fn language_arrows(&self, focused: bool) -> Option<Arrows> {
        let find = |id| {
            self.targets
                .iter()
                .find(|(action, _)| *action == id)
                .map(|(_, bounds)| bounds)
        };
        let left = find(Control::Previous)?;
        let right = find(Control::Next)?;
        Some(Arrows {
            ends: [left, right].map(|b| (b.center_x() * 1920.).round() as i16),
            y: (left.center_y() * 1080.).round() as i16,
            height: (left.height() * 1080. * 0.65).round() as i16,
            focused,
        })
    }

    fn highlight(&self) -> Option<Highlight> {
        let (_, bounds) = self
            .targets
            .iter()
            .find(|(control, _)| *control == Control::NameValue)?;
        Some(Highlight {
            x: ((bounds.center_x() - bounds.width() / 2.) * 1920.).round() as i32,
            y: ((bounds.center_y() - bounds.height() / 2.) * 1080.).round() as i32,
            width: (bounds.width() * 1920.).round() as i32,
            height: (bounds.height() * 1080.).round() as i32,
        })
    }
}

impl Field {
    pub fn svg(self, w: u32, h: u32, left: u32, top: u32) -> String {
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{left} {top} {w} {h}">"#
        );
        if let Some(arrows) = self.language {
            arrows.draw(&mut svg);
        }
        if let Some(Highlight {
            x,
            y,
            width,
            height,
        }) = self.editing
        {
            let _ = write!(
                svg,
                r##"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="8" fill="#ffd850" fill-opacity=".15" stroke="#ffda49" stroke-width="2"/>"##
            );
        }
        svg.push_str("</svg>");
        svg
    }
}
