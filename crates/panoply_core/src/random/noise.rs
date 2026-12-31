/// Permutation polynomial, 1d
pub fn permute(x: i32) -> i32 {
    // The result depends only on `x` modulo 289, and reduced first, a large `x` cannot overflow.
    let x = x.rem_euclid(289);
    ((34 * x + 1) * x).rem_euclid(289)
}

/// Permutation polynomial, 3d
pub fn permute3(x: i32, y: i32, z: i32) -> i32 {
    permute(x + permute(y + permute(z)))
}

/// Spatial noise, integer 1d
pub fn noise(x: i32) -> f32 {
    permute(x) as f32 / 289.0
}

/// Spatial noise, integer 3d
pub fn noise3(x: i32, y: i32, z: i32) -> f32 {
    permute3(x, y, z) as f32 / 289.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_coordinates_permute_as_the_polynomial_does() {
        for x in (-2_000_000_000..=2_000_000_000).step_by(1_234_567) {
            let wide = i128::from(x);
            let expected = ((34 * wide + 1) * wide).rem_euclid(289);
            assert_eq!(i128::from(permute(x)), expected, "{x}");
        }
        assert!((0. ..1.).contains(&noise3(30_000, -30_000, 13)));
    }
}
