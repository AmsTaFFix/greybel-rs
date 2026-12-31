use greybel_terminal_extension::Point;

/// The triangles' outlines of shapes, in the object's own coordinates (scene pixels); the message hook's
/// `ShapeGeometry` builds the same points.
pub struct ShapeGeometry;

impl ShapeGeometry {
    #[must_use]
    pub fn create_polygon(points: &[Point]) -> Vec<[f64; 2]> {
        let mut polygon: Vec<[f64; 2]> = Vec::with_capacity(points.len());

        for point in points {
            let point = [point.x, point.y];

            if polygon.last() != Some(&point) {
                polygon.push(point);
            }
        }

        if polygon.len() > 1 && polygon.first() == polygon.last() {
            polygon.pop();
        }

        polygon
    }

    #[must_use]
    pub fn inset(polygon: &[[f64; 2]], width: f64) -> Option<Vec<[f64; 2]>> {
        let orientation = Self::compute_area(polygon).signum();
        let count = polygon.len();
        let normals: Vec<[f64; 2]> = (0..count)
            .map(|index| {
                let [x, y] = polygon[index];
                let [next_x, next_y] = polygon[(index + 1) % count];
                let [dx, dy] = [next_x - x, next_y - y];
                let length = dx.hypot(dy);

                [-dy / length * orientation, dx / length * orientation]
            })
            .collect();
        let inner: Vec<[f64; 2]> = (0..count)
            .map(|index| {
                let [before_x, before_y] = normals[(index + count - 1) % count];
                let [after_x, after_y] = normals[index];
                let factor = width / (1.0 + before_x * after_x + before_y * after_y);
                let [x, y] = polygon[index];

                [
                    x + (before_x + after_x) * factor,
                    y + (before_y + after_y) * factor,
                ]
            })
            .collect();
        let inner_area = Self::compute_area(&inner);

        (inner_area * orientation > 0.0).then_some(inner)
    }

    #[must_use]
    pub fn create_segment(start: Point, end: Point, width: f64) -> [[f64; 2]; 4] {
        let [start_x, start_y] = [start.x, start.y];
        let [end_x, end_y] = [end.x, end.y];
        let [dx, dy] = [end_x - start_x, end_y - start_y];
        let length = dx.hypot(dy);
        let half = width / 2.0;
        let [along_x, along_y] = if length > 0.0 {
            [dx / length * half, dy / length * half]
        } else {
            [half, 0.0]
        };
        let [across_x, across_y] = [-along_y, along_x];

        [
            [start_x - along_x - across_x, start_y - along_y - across_y],
            [end_x + along_x - across_x, end_y + along_y - across_y],
            [end_x + along_x + across_x, end_y + along_y + across_y],
            [start_x - along_x + across_x, start_y - along_y + across_y],
        ]
    }

    fn compute_area(polygon: &[[f64; 2]]) -> f64 {
        polygon
            .iter()
            .zip(polygon.iter().cycle().skip(1))
            .map(|([x, y], [next_x, next_y])| x * next_y - next_x * y)
            .sum()
    }
}
