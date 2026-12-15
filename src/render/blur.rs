#[derive(Debug, Clone, PartialEq)]
pub struct GaussianBlur {
    kernel: Vec<f32>,
}

impl GaussianBlur {
    pub fn new(sigma: f32) -> Self {
        const RADIUS_IN_SIGMAS: f32 = 4.0;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the radius is a small number of samples"
        )]
        let radius = (RADIUS_IN_SIGMAS * sigma).round() as i32;
        #[expect(clippy::cast_precision_loss, reason = "offsets are tiny")]
        let weights: Vec<f32> = (-radius..=radius)
            .map(|offset| (-((offset * offset) as f32) / (2.0 * sigma * sigma)).exp())
            .collect();
        let total: f32 = weights.iter().sum();
        Self {
            kernel: weights.into_iter().map(|weight| weight / total).collect(),
        }
    }

    pub fn apply(&self, row_major: &[f32], width: usize, height: usize) -> Vec<f32> {
        let mut horizontal = Vec::with_capacity(row_major.len());
        for y in 0..height {
            let row = &row_major[y * width..(y + 1) * width];
            horizontal.extend((0..width).map(|x| self.convolve_at(x, width, |sx| row[sx])));
        }

        let mut blurred = Vec::with_capacity(row_major.len());
        for y in 0..height {
            blurred.extend(
                (0..width).map(|x| self.convolve_at(y, height, |sy| horizontal[sy * width + x])),
            );
        }
        blurred
    }

    fn convolve_at(&self, position: usize, len: usize, sample: impl Fn(usize) -> f32) -> f32 {
        let radius = self.kernel.len() / 2;
        self.kernel
            .iter()
            .enumerate()
            .map(|(tap, weight)| weight * sample(reflect(position + tap, radius, len)))
            .sum()
    }
}

fn reflect(shifted_position: usize, radius: usize, len: usize) -> usize {
    let mut position = shifted_position.cast_signed() - radius.cast_signed();
    let len = len.cast_signed();
    loop {
        if position < 0 {
            position = -position - 1;
        } else if position >= len {
            position = 2 * len - position - 1;
        } else {
            return position.cast_unsigned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_uniform_values() {
        let blurred = GaussianBlur::new(0.8).apply(&[0.5; 12], 3, 4);
        assert!(
            blurred.iter().all(|&v| (v - 0.5).abs() < 1e-5),
            "{blurred:?}"
        );
    }

    #[test]
    fn preserves_total_ink() {
        let mut values = [0.0; 32];
        values[13] = 1.0;
        let blurred = GaussianBlur::new(0.8).apply(&values, 4, 8);
        let total: f32 = blurred.iter().sum();
        assert!((total - 1.0).abs() < 1e-5, "{total}");
    }

    #[test]
    fn spreads_ink_to_neighbours() {
        let mut values = [0.0; 9];
        values[4] = 1.0;
        let blurred = GaussianBlur::new(0.8).apply(&values, 3, 3);
        assert!(blurred[4] > blurred[1] && blurred[1] > 0.0 && blurred[1] > blurred[0]);
    }

    #[test]
    fn reflects_at_edges() {
        assert_eq!(reflect(0, 2, 4), 1);
        assert_eq!(reflect(1, 2, 4), 0);
        assert_eq!(reflect(7, 2, 4), 2);
    }
}
