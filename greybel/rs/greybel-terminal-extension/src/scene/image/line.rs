use super::SceneImage;
use crate::Line;

impl SceneImage {
    pub(crate) fn draw_lines(&mut self, lines: &[Line]) {
        for line in lines {
            self.draw_line(*line);
        }

        self.colors = None;
    }

    fn draw_line(&mut self, line: Line) {
        let dx = (i64::from(line.x1) - i64::from(line.x0)).abs();
        let dy = (i64::from(line.y1) - i64::from(line.y0)).abs();

        if dx == 0 && dy == 0 {
            self.write(line.x0, line.y0, line.color);

            return;
        }

        let direction_x = Self::compute_direction(line.x0, line.x1);
        let direction_y = Self::compute_direction(line.y0, line.y1);
        let is_horizontal = dx >= dy;
        let (major_start, minor_start, major_direction, minor_direction, major_delta, minor_delta) =
            if is_horizontal {
                (line.x0, line.y0, direction_x, direction_y, dx, dy)
            } else {
                (line.y0, line.x0, direction_y, direction_x, dy, dx)
            };
        let (major_limit, minor_limit) = if is_horizontal {
            (i64::from(self.width), i64::from(self.height))
        } else {
            (i64::from(self.height), i64::from(self.width))
        };
        let Some((first, last)) =
            Self::clip_major_range(major_start, major_direction, major_delta, major_limit)
        else {
            return;
        };
        let Some((first, last)) = Self::clip_minor_range(
            first,
            last,
            minor_start,
            minor_direction,
            minor_limit,
            major_delta,
            minor_delta,
        ) else {
            return;
        };
        let initial_error = major_delta / 2;
        let (minor_count, mut error) =
            Self::advance_bresenham(first, major_delta, minor_delta, initial_error);
        let mut major = i32::try_from(i64::from(major_start) + i64::from(major_direction) * first)
            .unwrap_or_default();
        let mut minor =
            i32::try_from(i64::from(minor_start) + i64::from(minor_direction) * minor_count)
                .unwrap_or_default();

        for _ in first..=last {
            if is_horizontal {
                self.write(major, minor, line.color);
            } else {
                self.write(minor, major, line.color);
            }

            major += major_direction;
            error -= minor_delta;
            if error < 0 {
                minor += minor_direction;
                error += major_delta;
            }
        }
    }

    const fn compute_direction(from: i32, to: i32) -> i32 {
        if from < to {
            1
        } else if from > to {
            -1
        } else {
            0
        }
    }

    fn clip_major_range(start: i32, direction: i32, delta: i64, limit: i64) -> Option<(i64, i64)> {
        let start = i64::from(start);
        let (first, last) = match direction.cmp(&0) {
            std::cmp::Ordering::Greater => ((-start).max(0), (limit - 1 - start).min(delta)),
            std::cmp::Ordering::Less => ((start - limit + 1).max(0), start.min(delta)),
            std::cmp::Ordering::Equal => {
                if start < 0 || start >= limit {
                    return None;
                }

                (0, 0)
            }
        };

        (first <= last).then_some((first, last))
    }

    fn clip_minor_range(
        mut first: i64,
        mut last: i64,
        start: i32,
        direction: i32,
        limit: i64,
        major_delta: i64,
        minor_delta: i64,
    ) -> Option<(i64, i64)> {
        if direction == 0 {
            return (start >= 0 && i64::from(start) < limit).then_some((first, last));
        }

        let initial_error = major_delta / 2;
        let coordinate_at = |iteration| {
            let (count, _) =
                Self::advance_bresenham(iteration, major_delta, minor_delta, initial_error);
            let coordinate = i64::from(start) + i64::from(direction) * count;

            if direction < 0 {
                -coordinate
            } else {
                coordinate
            }
        };
        let (first_target, end_target) = if direction < 0 {
            (1 - limit, 1)
        } else {
            (0, limit)
        };

        first = Self::partition_point(first, last, first_target, &coordinate_at);
        if first > last {
            return None;
        }

        last = Self::partition_point(first, last, end_target, &coordinate_at) - 1;

        (first <= last).then_some((first, last))
    }

    fn partition_point(
        mut first: i64,
        last: i64,
        target: i64,
        coordinate: &impl Fn(i64) -> i64,
    ) -> i64 {
        let mut end = last + 1;

        while first < end {
            let middle = first + (end - first) / 2;

            if coordinate(middle) >= target {
                end = middle;
            } else {
                first = middle + 1;
            }
        }

        first
    }

    fn advance_bresenham(
        iteration: i64,
        major_delta: i64,
        minor_delta: i64,
        initial_error: i64,
    ) -> (i64, i64) {
        let (quotient, remainder) = Self::divide_product(iteration, minor_delta, major_delta);
        let extra = i64::from(remainder > initial_error);
        let count = quotient + extra;
        let error = initial_error + extra * major_delta - remainder;

        (count, error)
    }

    /// Avoids overflowing `value * factor`.
    fn divide_product(value: i64, factor: i64, divisor: i64) -> (i64, i64) {
        let mut quotient = 0;
        let mut addend_quotient = value / divisor;
        let mut addend = value % divisor;
        let mut bits = factor;
        let mut remainder = 0;

        while bits != 0 {
            if bits & 1 != 0 {
                quotient += addend_quotient;
                remainder += addend;
                if remainder >= divisor {
                    remainder -= divisor;
                    quotient += 1;
                }
            }

            bits >>= 1;
            if bits != 0 {
                addend_quotient *= 2;
                addend *= 2;
                if addend >= divisor {
                    addend -= divisor;
                    addend_quotient += 1;
                }
            }
        }

        (quotient, remainder)
    }
}
