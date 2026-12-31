pub(crate) struct Triangle {
    points: [[f32; 2]; 3],
    area: f32,
}

impl Triangle {
    pub(crate) fn new(points: [[f32; 2]; 3]) -> Option<Self> {
        let area = Self::calculate_edge(points[0], points[1], points[2]);

        (area != 0.0 && area.is_finite()).then_some(Self { points, area })
    }

    pub(crate) fn bounds(&self, width: u32, height: u32) -> Option<([u32; 2], [u32; 2])> {
        let [a, b, c] = self.points;
        let find_minimum = |axis: usize| a[axis].min(b[axis]).min(c[axis]);
        let find_maximum = |axis: usize| a[axis].max(b[axis]).max(c[axis]);
        let clamp_coordinate = |value: f32, size: u32| value.clamp(0.0, size as f32) as u32;
        let columns = [
            clamp_coordinate(find_minimum(0) - 1.0, width),
            clamp_coordinate(find_maximum(0) + 1.0, width),
        ];
        let rows = [
            clamp_coordinate(find_minimum(1) - 1.0, height),
            clamp_coordinate(find_maximum(1) + 1.0, height),
        ];

        (columns[0] < columns[1] && rows[0] < rows[1]).then_some((columns, rows))
    }

    /// Points on a shared edge belong to one of the two triangles, as with GPU fill rules.
    pub(crate) fn cover(&self, point: [f32; 2]) -> Option<[f32; 3]> {
        let [a, b, c] = self.points;
        let edges = [(b, c), (c, a), (a, b)];
        let mut weights = [0.0; 3];

        for (index, (from, to)) in edges.into_iter().enumerate() {
            let value = Self::calculate_edge(from, to, point) / self.area;
            let direction = if self.area > 0.0 {
                [to[0] - from[0], to[1] - from[1]]
            } else {
                [from[0] - to[0], from[1] - to[1]]
            };
            let is_fill_edge = direction[1] < 0.0 || (direction[1] == 0.0 && direction[0] > 0.0);

            if value < 0.0 || (value == 0.0 && !is_fill_edge) {
                return None;
            }

            weights[index] = value;
        }

        Some(weights)
    }

    pub(crate) fn weights(&self, point: [f32; 2]) -> [f32; 3] {
        let [a, b, c] = self.points;

        [
            Self::calculate_edge(b, c, point) / self.area,
            Self::calculate_edge(c, a, point) / self.area,
            Self::calculate_edge(a, b, point) / self.area,
        ]
    }

    pub(crate) fn gradients(&self) -> [[f32; 3]; 2] {
        let [a, b, c] = self.points;
        let calculate_gradient_x = |from: [f32; 2], to: [f32; 2]| -(to[1] - from[1]) / self.area;
        let calculate_gradient_y = |from: [f32; 2], to: [f32; 2]| (to[0] - from[0]) / self.area;

        [
            [
                calculate_gradient_x(b, c),
                calculate_gradient_x(c, a),
                calculate_gradient_x(a, b),
            ],
            [
                calculate_gradient_y(b, c),
                calculate_gradient_y(c, a),
                calculate_gradient_y(a, b),
            ],
        ]
    }

    pub(crate) fn interpolate<const N: usize>(
        values: &[[f32; N]; 3],
        weights: [f32; 3],
    ) -> [f32; N] {
        std::array::from_fn(|index| {
            values[0][index] * weights[0]
                + values[1][index] * weights[1]
                + values[2][index] * weights[2]
        })
    }

    fn calculate_edge(from: [f32; 2], to: [f32; 2], point: [f32; 2]) -> f32 {
        (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
    }
}
