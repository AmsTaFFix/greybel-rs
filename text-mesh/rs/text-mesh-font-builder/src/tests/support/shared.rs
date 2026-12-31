use crate::outline::{Outline, PointKind};
use crate::raster::{FlatPath, Subdivision};

pub fn create_rectangle_path(rectangles: &[(f64, f64, f64, f64)]) -> FlatPath {
    let to_fixed = |value: f64| (value * 64.0).round() as i64;
    let mut outline = Outline::default();

    for &(left, bottom, right, top) in rectangles {
        for (x, y) in [(left, bottom), (right, bottom), (right, top), (left, top)] {
            outline.push_point(to_fixed(x), to_fixed(y), PointKind::OnCurve);
        }

        outline.close_contour();
    }

    FlatPath::new(&outline, Subdivision::Precise)
}
