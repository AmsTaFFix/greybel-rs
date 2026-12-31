use greybel_terminal_extension::{Column, Line};

pub fn trace_reference_line(line: Line) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    let mut x = line.x0;
    let mut y = line.y0;
    let dx = (i64::from(line.x1) - i64::from(line.x0)).abs();
    let dy = (i64::from(line.y1) - i64::from(line.y0)).abs();
    let step_x = match line.x0.cmp(&line.x1) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => 0,
    };
    let step_y = match line.y0.cmp(&line.y1) {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Greater => -1,
        std::cmp::Ordering::Equal => 0,
    };

    if dx >= dy {
        let mut error = dx / 2;

        loop {
            points.push((x, y));
            if x == line.x1 {
                break;
            }

            x += step_x;
            error -= dy;
            if error < 0 {
                y += step_y;
                error += dx;
            }
        }
    } else {
        let mut error = dy / 2;

        loop {
            points.push((x, y));
            if y == line.y1 {
                break;
            }

            y += step_y;
            error -= dx;
            if error < 0 {
                x += step_x;
                error += dy;
            }
        }
    }

    points
}

/// The image rows of `column` and their source rows, stepped as Doom's `R_DrawColumn` does: the position starts at `v`
/// and grows by `dv` per row, its integer part wrapped at the source height; rows outside a 4096-high image count but
/// aren't drawn.
pub fn step_reference_column(column: Column, source_height: u32) -> Vec<(i32, i32)> {
    let mut rows = Vec::new();
    let mut position = i64::from(column.v);

    for row in 0..i64::from(column.height) {
        let y = i64::from(column.top) + row;

        if (0..4096).contains(&y) {
            let source_y = (position >> 16).rem_euclid(i64::from(source_height));

            rows.push((
                i32::try_from(y).expect("an image row"),
                i32::try_from(source_y).expect("a source row"),
            ));
        }

        position += i64::from(column.dv);
    }

    rows
}
