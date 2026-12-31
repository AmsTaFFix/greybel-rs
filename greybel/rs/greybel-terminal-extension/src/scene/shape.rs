use crate::{CommandError, ObjectContent, Point, ShapeArea};

impl ObjectContent {
    pub const CIRCLE_POINT_COUNT: usize = 32;
    const CIRCLE_VECTORS: [(i32, i32); Self::CIRCLE_POINT_COUNT] = [
        (65536, 0),
        (64277, 12785),
        (60547, 25080),
        (54491, 36410),
        (46341, 46341),
        (36410, 54491),
        (25080, 60547),
        (12785, 64277),
        (0, 65536),
        (-12785, 64277),
        (-25080, 60547),
        (-36410, 54491),
        (-46341, 46341),
        (-54491, 36410),
        (-60547, 25080),
        (-64277, 12785),
        (-65536, 0),
        (-64277, -12785),
        (-60547, -25080),
        (-54491, -36410),
        (-46341, -46341),
        (-36410, -54491),
        (-25080, -60547),
        (-12785, -64277),
        (0, -65536),
        (12785, -64277),
        (25080, -60547),
        (36410, -54491),
        (46341, -46341),
        (54491, -36410),
        (60547, -25080),
        (64277, -12785),
    ];

    pub(crate) fn create_rectangle(area: ShapeArea) -> Vec<Point> {
        let right = area.x + area.width;
        let bottom = area.y + area.height;

        vec![
            Point {
                x: area.x,
                y: area.y,
            },
            Point {
                x: right,
                y: area.y,
            },
            Point {
                x: right,
                y: bottom,
            },
            Point {
                x: area.x,
                y: bottom,
            },
        ]
    }

    pub(crate) fn create_circle(center: Point, radius: f64) -> Vec<Point> {
        Self::CIRCLE_VECTORS
            .iter()
            .map(|&(x, y)| Point {
                x: center.x + radius * (f64::from(x) / 65536.0),
                y: center.y + radius * (f64::from(y) / 65536.0),
            })
            .collect()
    }

    pub(crate) fn check_convexity(points: &[Point]) -> Result<(), CommandError> {
        let edges: Vec<(f64, f64)> = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(from, to)| (to.x - from.x, to.y - from.y))
            .filter(|&edge| edge != (0.0, 0.0))
            .collect();
        let mut direction = 0.0_f64;

        if edges.len() < 3 {
            return Err(CommandError::Convexity);
        }

        for (index, &(x, y)) in edges.iter().enumerate() {
            let (next_x, next_y) = edges[(index + 1) % edges.len()];
            let cross = x * next_y - y * next_x;

            if cross == 0.0 && x * next_x + y * next_y < 0.0 {
                return Err(CommandError::Convexity);
            }

            if cross != 0.0 {
                if direction != 0.0 && (direction > 0.0) != (cross > 0.0) {
                    return Err(CommandError::Convexity);
                }

                direction = cross;
            }
        }

        let sign_changes = |component: fn(&(f64, f64)) -> f64| {
            let signs: Vec<bool> = edges
                .iter()
                .map(component)
                .filter(|&value| value != 0.0)
                .map(|value| value > 0.0)
                .collect();

            signs
                .iter()
                .zip(signs.iter().cycle().skip(1))
                .filter(|(sign, next)| sign != next)
                .count()
        };

        if direction == 0.0 || sign_changes(|edge| edge.0) > 2 || sign_changes(|edge| edge.1) > 2 {
            return Err(CommandError::Convexity);
        }

        Ok(())
    }
}
