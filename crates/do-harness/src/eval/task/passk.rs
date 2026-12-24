//! Unbiased pass@k estimation for repeated independent attempts.
//!
//! For a task attempted `n` times with `c` successes, the probability that at
//! least one of `k` independent attempts succeeds is estimated as
//! `1 - C(n-c,k)/C(n,k)`, the standard unbiased estimator. It is defined only
//! for `k <= n`: a suite that ran fewer attempts than `k` reports the value as
//! unavailable instead of extrapolating one, and repair cycles inside a single
//! trajectory are not attempts at all (#807).

/// Fraction of `attempts` that succeeded; `None` when nothing was attempted.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub(in crate::eval) fn rate(successes: usize, attempts: usize) -> Option<f64> {
    (attempts > 0).then(|| successes as f64 / attempts as f64)
}

/// Arithmetic mean of `values`; `None` for an empty set.
#[must_use]
pub(in crate::eval) fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = values.len() as f64;
    Some(values.iter().sum::<f64>() / count)
}

/// Sample standard deviation (Bessel-corrected); `None` below two values.
#[must_use]
pub(in crate::eval) fn sample_sd(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let average = mean(values)?;
    #[allow(clippy::cast_precision_loss)]
    let count = values.len() as f64;
    let variance = values
        .iter()
        .map(|value| (value - average).powi(2))
        .sum::<f64>()
        / (count - 1.0);
    Some(variance.sqrt())
}

/// `1 - C(n-c,k)/C(n,k)`; `None` when `k` is zero or exceeds `n`.
///
/// The combinatorial ratio is evaluated as a product of `k` factors, which is
/// the same value without a factorial that overflows on realistic trial counts.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub(in crate::eval) fn pass_at_k(n: usize, c: usize, k: usize) -> Option<f64> {
    if n == 0 || k == 0 || k > n || c > n {
        return None;
    }
    if c == 0 {
        return Some(0.0);
    }
    let failures = n - c;
    if failures < k {
        return Some(1.0);
    }
    let mut none_succeed = 1.0f64;
    for draw in 0..k {
        none_succeed *= (failures - draw) as f64 / (n - draw) as f64;
    }
    Some(1.0 - none_succeed)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::{mean, pass_at_k, rate, sample_sd};

    #[test]
    fn any_of_ten_pass_with_one_failure_is_point_one() {
        let value = pass_at_k(10, 9, 1).expect("k=1 is defined");
        assert!((value - 0.9).abs() < 1e-12, "{value}");
    }

    #[test]
    fn pass_at_k_matches_the_combinatorial_definition() {
        // n=5, c=1, k=2: 1 - C(4,2)/C(5,2) = 1 - 6/10 = 0.4.
        let value = pass_at_k(5, 1, 2).expect("k=2 of n=5");
        assert!((value - 0.4).abs() < 1e-12, "{value}");
        // n=3, c=1, k=3: every 3-draw set contains the one success.
        assert_eq!(pass_at_k(3, 1, 3), Some(1.0));
    }

    #[test]
    fn k_above_the_attempt_count_is_unavailable() {
        assert_eq!(pass_at_k(2, 1, 3), None);
        assert_eq!(pass_at_k(2, 1, 0), None);
        assert_eq!(pass_at_k(0, 0, 1), None);
    }

    #[test]
    fn no_success_excludes_the_task_with_certainty() {
        assert_eq!(pass_at_k(4, 0, 2), Some(0.0));
    }

    #[test]
    fn rates_and_means_are_unavailable_on_zero_denominators() {
        assert_eq!(rate(0, 0), None);
        assert_eq!(mean(&[]), None);
        assert_eq!(sample_sd(&[1.0]), None);
        assert_eq!(mean(&[0.5, 1.0]), Some(0.75));
    }

    #[test]
    fn sample_sd_is_bessel_corrected() {
        let sd = sample_sd(&[1.0, 3.0]).expect("two values");
        assert!((sd - 2.0_f64.sqrt()).abs() < 1e-12, "{sd}");
    }
}
