//! The editable field uses the same projected column as the pointer target.
use super::{Control, Setup};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Field {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Setup {
    pub fn field(&self) -> Option<Field> {
        if !self.view()?.editing_name() {
            return None;
        }
        let (_, bounds) = self
            .targets
            .iter()
            .find(|(control, _)| *control == Control::NameValue)?;
        Some(Field {
            x: ((bounds.center_x() - bounds.width() / 2.) * 1920.).round() as i32,
            y: ((bounds.center_y() - bounds.height() / 2.) * 1080.).round() as i32,
            width: (bounds.width() * 1920.).round() as i32,
            height: (bounds.height() * 1080.).round() as i32,
        })
    }
}

impl Field {
    pub fn svg(self, w: u32, h: u32, left: u32, top: u32) -> String {
        let Self {
            x,
            y,
            width,
            height,
        } = self;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{left} {top} {w} {h}"><rect x="{x}" y="{y}" width="{width}" height="{height}" rx="8" fill="#ffd850" fill-opacity=".15" stroke="#ffda49" stroke-width="2"/></svg>"##
        )
    }
}
