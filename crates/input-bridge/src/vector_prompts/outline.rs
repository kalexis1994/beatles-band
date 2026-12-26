//! Convert flat SVG paint layers into closed contours in a common 64-unit square.
use kurbo::{PathEl, Point, flatten};
use resvg::{
    tiny_skia::{Path, PathSegment},
    usvg::{self, FillRule, Node, Paint, PaintOrder},
};

pub struct Layer {
    pub rgba: [f32; 4],
    pub even_odd: bool,
    pub edges: Vec<[f32; 4]>,
}

pub fn parse(source: &str) -> Option<Vec<Layer>> {
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(source, &options).ok()?;
    let mut layers = Vec::new();
    visit(tree.root(), tree.size(), &mut layers)?;
    (!layers.is_empty()).then_some(layers)
}

fn visit(group: &usvg::Group, size: usvg::Size, layers: &mut Vec<Layer>) -> Option<()> {
    if group.clip_path().is_some()
        || group.mask().is_some()
        || !group.filters().is_empty()
        || group.opacity().get() != 1.0
    {
        return None;
    }
    for node in group.children() {
        match node {
            Node::Group(child) => visit(child, size, layers)?,
            Node::Path(path) if path.is_visible() => {
                let start = layers.len();
                let mut paint = |geometry: Path, paint: &Paint, opacity: f32, even_odd: bool| {
                    let Paint::Color(color) = paint else {
                        return None;
                    };
                    let rgba = [
                        color.red as f32 / 255.,
                        color.green as f32 / 255.,
                        color.blue as f32 / 255.,
                        opacity,
                    ];
                    let geometry = geometry.transform(path.abs_transform())?;
                    let edges = contours(&geometry, size)?;
                    if !edges.is_empty() {
                        layers.push(Layer {
                            rgba,
                            even_odd,
                            edges,
                        });
                    }
                    Some(())
                };
                if let Some(fill) = path.fill() {
                    paint(
                        path.data().clone(),
                        fill.paint(),
                        fill.opacity().get(),
                        fill.rule() == FillRule::EvenOdd,
                    )?;
                }
                if let Some(stroke) = path.stroke() {
                    if stroke.dasharray().is_some() {
                        return None;
                    }
                    let shape = path.data().stroke(&stroke.to_tiny_skia(), 2.)?;
                    paint(shape, stroke.paint(), stroke.opacity().get(), false)?;
                }
                if path.paint_order() == PaintOrder::StrokeAndFill {
                    layers[start..].reverse();
                }
            }
            Node::Path(_) => {}
            _ => return None,
        }
        if layers.len() > 32 {
            return None;
        }
    }
    Some(())
}

fn contours(path: &Path, size: usvg::Size) -> Option<Vec<[f32; 4]>> {
    let scale = 64.0 / size.width().max(size.height());
    let normalize = |p: resvg::tiny_skia::Point| {
        Point::new(
            (32. + (p.x - size.width() / 2.) * scale) as f64,
            (32. + (p.y - size.height() / 2.) * scale) as f64,
        )
    };
    if path.points().iter().any(|p| {
        let v = normalize(*p);
        !v.is_finite() || v.x.abs() > 4096. || v.y.abs() > 4096.
    }) {
        return None;
    }
    let segments = path.segments().map(|segment| match segment {
        PathSegment::MoveTo(p) => PathEl::MoveTo(normalize(p)),
        PathSegment::LineTo(p) => PathEl::LineTo(normalize(p)),
        PathSegment::QuadTo(a, b) => PathEl::QuadTo(normalize(a), normalize(b)),
        PathSegment::CubicTo(a, b, c) => PathEl::CurveTo(normalize(a), normalize(b), normalize(c)),
        PathSegment::Close => PathEl::ClosePath,
    });
    let mut edges = Vec::new();
    let mut first = Point::ZERO;
    let mut previous = first;
    let mut line = |from: Point, to: Point| {
        if from.distance(to) > 0.001 {
            edges.push([from.x as f32, from.y as f32, to.x as f32, to.y as f32]);
        }
    };
    flatten(segments, 0.15, |segment| match segment {
        PathEl::MoveTo(p) => {
            line(previous, first);
            first = p;
            previous = p;
        }
        PathEl::LineTo(p) => {
            line(previous, p);
            previous = p;
        }
        PathEl::ClosePath => {
            line(previous, first);
            previous = first;
        }
        _ => {}
    });
    line(previous, first);
    Some(edges)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closes_open_fills_and_centers_non_square_sources() {
        let layers=parse(r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16"><path d="M0 0H32V16"/></svg>"#).unwrap();
        assert_eq!(layers[0].edges.len(), 3);
        assert_eq!(layers[0].edges[2], [64., 48., 0., 16.]);
        assert!(parse("bad SVG").is_none());
    }
}
