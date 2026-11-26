// Copyright (C) 2026 Jorge Andre Castro
//! # embedded-stats-f32
//! [`StreamingStats`] provides streaming mean, variance, and standard deviation (Welford)
//!
//! `f32` statistics for `no_std` embedded systems.
//!
//! No dependencies, no `unsafe`, and no FPU required.
//!
//! Provides:
//! - [`mean`]           arithmetic mean of a slice
//! - [`variance`]       population variance (uncorrected)
//! - [`std_dev`]        standard deviation (= √variance)
//! - [`StreamingStats`]  running mean (Welford), O(1) memory
//!
//! All functions reject non-finite values (`NaN`, `±inf`)
//! with [`StatsError::NonFiniteValue`].
//!
//! ## Quick example
//!
//! ```rust
//! use embedded_stats_f32::{mean, variance, std_dev, StreamingStats};
//!
//! let data = [2.0_f32, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
//!
//! assert!((mean(&data).unwrap()     - 5.0).abs() < 1e-5);
//! assert!((variance(&data).unwrap() - 4.0).abs() < 1e-4);
//! assert!((std_dev(&data).unwrap()  - 2.0).abs() < 1e-4);
//!
//! let mut s = StreamingStats::new();
//! for &x in &data { s.update(x).unwrap(); }
//! assert!((s.mean().unwrap() - 5.0).abs() < 1e-5);
//! ```

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use embedded_f32_sqrt::sqrt;

/// Errors for empty input and non-finite values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsError {
    /// The slice or accumulator is empty, so the calculation cannot be performed.
    EmptySlice,
    /// A `NaN` or infinite value was found in the data.
    NonFiniteValue,
}

// Central guard

/// Checks that an `f32` value is finite (not `NaN` or `±inf`).
///
/// A single validation point avoids duplicating this logic in each function.
#[inline]
fn ensure_finite(x: f32) -> Result<f32, StatsError> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(StatsError::NonFiniteValue)
    }
}

// Mean

/// Computes the arithmetic mean of an `f32` slice.
///
/// Uses Kahan compensated summation to minimize rounding error
/// for large slices.
///
/// # Errors
///
/// - [`StatsError::EmptySlice`]      the slice is empty
/// - [`StatsError::NonFiniteValue`] the data contains `NaN` or `±inf`
///
/// # Examples
///
/// ```rust
/// use embedded_stats_f32::{mean, StatsError};
///
/// assert!((mean(&[1.0, 2.0, 3.0]).unwrap() - 2.0).abs() < 1e-6);
/// assert_eq!(mean(&[] as &[f32]),            Err(StatsError::EmptySlice));
/// assert_eq!(mean(&[f32::NAN]),              Err(StatsError::NonFiniteValue));
/// assert_eq!(mean(&[f32::INFINITY]),         Err(StatsError::NonFiniteValue));
/// ```
pub fn mean(data: &[f32]) -> Result<f32, StatsError> {
    if data.is_empty() {
        return Err(StatsError::EmptySlice);
    }
    let sum = kahan_sum_checked(data)?;
    Ok(sum / data.len() as f32)
}

// Variance

/// Computes the population variance (uncorrected, divisor N) of an `f32` slice.
///
/// # Errors
///
/// - [`StatsError::EmptySlice`]     the slice is empty
/// - [`StatsError::NonFiniteValue`] the data or result contains `NaN` or `±inf`
///
/// # Examples
///
/// ```rust
/// use embedded_stats_f32::{variance, StatsError};
///
/// let data = [2.0_f32, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
/// assert!((variance(&data).unwrap() - 4.0).abs() < 1e-4);
/// assert_eq!(variance(&[f32::NAN]), Err(StatsError::NonFiniteValue));
/// ```
pub fn variance(data: &[f32]) -> Result<f32, StatsError> {
    if data.is_empty() {
        return Err(StatsError::EmptySlice);
    }

    let m = kahan_sum_checked(data)? / data.len() as f32;

    let mut sum  = 0.0_f32;
    let mut comp = 0.0_f32;

    for &x in data {
        let x = ensure_finite(x)?;
        let d = x - m;
        let y = d * d - comp;
        let t = sum + y;
        comp  = (t - sum) - y;
        sum   = t;
    }

    let result = sum / data.len() as f32;
    ensure_finite(result)
}

// Standard deviation
/// Computes the population standard deviation (= √variance) of an `f32` slice.
///
/// Uses [`embedded_f32_sqrt::sqrt`] (Newton–Raphson; no FPU required).
///
/// # Errors
///
/// - [`StatsError::EmptySlice`]      the slice is empty
/// - [`StatsError::NonFiniteValue`]  the data or result contains `NaN` or `±inf`
///
/// # Examples
///
/// ```rust
/// use embedded_stats_f32::{std_dev, StatsError};
///
/// let data = [2.0_f32, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
/// assert!((std_dev(&data).unwrap() - 2.0).abs() < 1e-4);
/// assert_eq!(std_dev(&[f32::NAN]), Err(StatsError::NonFiniteValue));
/// ```
pub fn std_dev(data: &[f32]) -> Result<f32, StatsError> {
    let v = variance(data)?;

    // Defensive clamp.
    let v = if v < 0.0 { 0.0 } else { v };
    // Floating-point errors can make the variance slightly negative.
    let s = sqrt(v).map_err(|_| StatsError::NonFiniteValue)?;
    ensure_finite(s)
}

// Streaming mean (Welford)

/// Streaming mean accumulator with O(1) memory usage.
///
/// Implements Welford's incremental update:
/// ```text
/// mean_n = mean_{n-1} + (x_n − mean_{n-1}) / n
/// ```
/// Numerically stable, even for millions of data points.
/// Rejects non-finite values without corrupting the internal state.
///
/// # Examples
///
/// ```rust
/// use embedded_stats_f32::{StreamingStats, StatsError};
///
/// let mut s = StreamingStats::new();
/// for x in [1.0_f32, 2.0, 3.0, 4.0, 5.0] { s.update(x).unwrap(); }
///
/// assert!((s.mean().unwrap() - 3.0).abs() < 1e-6);
/// assert_eq!(s.count(), 5);
///
/// // NaN is rejected; the internal state is preserved.
/// assert_eq!(s.update(f32::NAN), Err(StatsError::NonFiniteValue));
/// assert_eq!(s.count(), 5);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct StreamingStats {
    count: u32,
    mean:  f32,
    m2:    f32,
}

impl StreamingStats {
    /// Creates an empty accumulator.
    #[inline]
    pub const fn new() -> Self {
        Self { count: 0, mean: 0.0 , m2: 0.0 }
    }

    /// Adds a new observation.
    ///
    /// Returns [`StatsError::NonFiniteValue`] if `x` is `NaN` or `±inf`.
    /// On error, the internal state remains **unchanged**.
    #[inline]
    pub fn update(&mut self, x: f32) -> Result<(), StatsError> {
       let x = ensure_finite(x)?;

       self.count += 1;

       let delta  = x - self.mean;
       self.mean += delta / self.count as f32;
       let delta2 = x - self.mean;

       self.m2 += delta * delta2;

       Ok(())
    }    

    /// Returns the current mean.
    ///
    /// # Errors
    ///
    /// - [`StatsError::EmptySlice`]: no observations have been added
    /// - [`StatsError::NonFiniteValue`]: the internal state is corrupted (theoretically
    ///   impossible via [`update`](StreamingStats::update); this is a defensive check)
    #[inline]
    pub fn mean(&self) -> Result<f32, StatsError> {
        if self.count == 0 {
            return Err(StatsError::EmptySlice);
        }
        self.check_state()?;
        Ok(self.mean)
    }

    /// Returns the number of observations added.
    #[inline]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// Resets the accumulator.
    #[inline]
    pub fn reset(&mut self) {
        self.count = 0;
        self.mean  = 0.0;
        // Reset m2 to avoid inconsistencies if the accumulator is reused.
        self.m2    = 0.0;
    }

    /// Defensive check that verifies the internal state is consistent.
    #[inline]
   fn check_state(&self) -> Result<(), StatsError> {
    if self.mean.is_finite() && self.m2.is_finite() {
        Ok(())
    } else {
        Err(StatsError::NonFiniteValue)
    }
   }
  /// Computes the streaming population variance (divisor N).
  #[inline]
  pub fn running_variance(&self) -> Result<f32, StatsError> {
    if self.count == 0 {
        return Err(StatsError::EmptySlice);
    }

    self.check_state()?;

    let v = self.m2 / self.count as f32;
    let v = if v < 0.0 { 0.0 } else { v };

    ensure_finite(v)
  }

/// Computes the streaming standard deviation (= √variance).
#[inline]
pub fn running_std_dev(&self) -> Result<f32, StatsError> {
    let v = self.running_variance()?;
    let s = sqrt(v).map_err(|_| StatsError::NonFiniteValue)?;
    ensure_finite(s)
}


}

impl Default for StreamingStats {
    fn default() -> Self {
        Self::new()
    }
}

// Internal utility

/// Kahan compensated summation with fail-fast validation for `NaN`/`inf`.
///
/// Reduces rounding error from O(Nε) to O(ε).
/// Returns [`StatsError::NonFiniteValue`] on the first non-finite value.
#[inline]
fn kahan_sum_checked(data: &[f32]) -> Result<f32, StatsError> {
    let mut sum  = 0.0_f32;
    let mut comp = 0.0_f32;

    for &x in data {
        let x = ensure_finite(x)?;
        let y = x - comp;
        let t = sum + y;
        comp  = (t - sum) - y;
        sum   = t;
    }

    Ok(sum)
}


// Tests

#[cfg(test)]
mod tests {
    use super::*;

    // Wikipedia reference dataset (variance = 4.0, std = 2.0, mean = 5.0).
    const DATA: [f32; 8] = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];

    // Mean

    #[test]
    fn test_mean_reference() {
        let m = mean(&DATA).unwrap();
        assert!((m - 5.0).abs() < 1e-5, "mean = {m}");
    }

    #[test]
    fn test_mean_single() {
        assert!((mean(&[42.0_f32]).unwrap() - 42.0).abs() < 1e-6);
    }

    #[test]
    fn test_mean_empty() {
        assert_eq!(mean(&[] as &[f32]), Err(StatsError::EmptySlice));
    }

    #[test]
    fn test_mean_nan() {
        assert_eq!(mean(&[1.0, f32::NAN, 3.0]), Err(StatsError::NonFiniteValue));
    }

    #[test]
    fn test_mean_inf() {
        assert_eq!(mean(&[1.0, f32::INFINITY]), Err(StatsError::NonFiniteValue));
    }

    #[test]
    fn test_mean_neg_inf() {
        assert_eq!(mean(&[f32::NEG_INFINITY]), Err(StatsError::NonFiniteValue));
    }

    // Variance

    #[test]
    fn test_variance_reference() {
        let v = variance(&DATA).unwrap();
        assert!((v - 4.0).abs() < 1e-4, "variance = {v}");
    }

    #[test]
    fn test_variance_constant() {
        let v = variance(&[3.0_f32; 100]).unwrap();
        assert!(v.abs() < 1e-5, "variance constante = {v}");
    }

    #[test]
    fn test_variance_empty() {
        assert_eq!(variance(&[] as &[f32]), Err(StatsError::EmptySlice));
    }

    #[test]
    fn test_variance_nan() {
        assert_eq!(variance(&[1.0, f32::NAN]), Err(StatsError::NonFiniteValue));
    }

    #[test]
    fn test_variance_inf() {
        assert_eq!(variance(&[f32::INFINITY, 1.0]), Err(StatsError::NonFiniteValue));
    }

    // Standard deviation

    #[test]
    fn test_std_dev_reference() {
        let s = std_dev(&DATA).unwrap();
        assert!((s - 2.0).abs() < 1e-4, "std_dev = {s}");
    }

    #[test]
    fn test_std_dev_empty() {
        assert_eq!(std_dev(&[] as &[f32]), Err(StatsError::EmptySlice));
    }

    #[test]
    fn test_std_dev_nan() {
        assert_eq!(std_dev(&[f32::NAN]), Err(StatsError::NonFiniteValue));
    }

    // StreamingStats

    #[test]
    fn test_streaming_mean_reference() {
        let mut acc = StreamingStats::new();
        for &x in &DATA { acc.update(x).unwrap(); }
        let m = acc.mean().unwrap();
        assert!((m - 5.0).abs() < 1e-5, "streaming mean = {m}");
        assert_eq!(acc.count(), 8);
    }

    #[test]
    fn test_streaming_mean_empty() {
        assert_eq!(StreamingStats::new().mean(), Err(StatsError::EmptySlice));
    }

    #[test]
    fn test_streaming_nan_rejected_state_preserved() {
        let mut acc = StreamingStats::new();
        acc.update(1.0).unwrap();
        acc.update(2.0).unwrap();
        // NaN is rejected.
        assert_eq!(acc.update(f32::NAN), Err(StatsError::NonFiniteValue));
        // Count and mean remain unchanged.
        assert_eq!(acc.count(), 2);
        assert!((acc.mean().unwrap() - 1.5).abs() < 1e-6);
    }

    #[test]
    fn test_streaming_inf_rejected() {
        let mut acc = StreamingStats::new();
        acc.update(5.0).unwrap();
        assert_eq!(acc.update(f32::INFINITY), Err(StatsError::NonFiniteValue));
        assert_eq!(acc.count(), 1);
    }

    #[test]
    fn test_streaming_reset() {
        let mut acc = StreamingStats::new();
        for &x in &DATA { acc.update(x).unwrap(); }
        acc.reset();
        assert_eq!(acc.count(), 0);
        assert_eq!(acc.mean(), Err(StatsError::EmptySlice));
    }

    #[test]
    fn test_streaming_matches_batch() {
        let mut acc = StreamingStats::new();
        for &x in &DATA { acc.update(x).unwrap(); }
        let batch  = mean(&DATA).unwrap();
        let stream = acc.mean().unwrap();
        assert!((batch - stream).abs() < 1e-5, "batch={batch} stream={stream}");
    }


    #[test]
    fn test_streaming_variance_matches_batch() {
      let mut acc = StreamingStats::new();
      for &x in &DATA {
        acc.update(x).unwrap();
    }

      let batch  = variance(&DATA).unwrap();
      let stream = acc.running_variance().unwrap();

    assert!((batch - stream).abs() < 1e-4,
        "batch={batch}, stream={stream}");
   }

   #[test]
   fn test_streaming_std_dev_matches_batch() {
    let mut acc = StreamingStats::new();
    for &x in &DATA {
        acc.update(x).unwrap();
    }

    let batch  = std_dev(&DATA).unwrap();
    let stream = acc.running_std_dev().unwrap();

    assert!((batch - stream).abs() < 1e-4,
        "batch={batch}, stream={stream}");
   }

  #[test]
  fn test_streaming_large_stability() {
    let mut acc = StreamingStats::new();

    for i in 0..1_000 {
        acc.update(i as f32).unwrap();
    }

    let mean = acc.mean().unwrap();

    // Expected mean ≈ 499.5.
    assert!((mean - 499.5).abs() < 1e-2);
  }


  #[test]
  fn test_nan_does_not_corrupt_state() {
    let mut acc = StreamingStats::new();

    acc.update(10.0).unwrap();
    acc.update(20.0).unwrap();

    let before = acc.mean().unwrap();

    assert_eq!(acc.update(f32::NAN), Err(StatsError::NonFiniteValue));

    let after = acc.mean().unwrap();

    assert!((before - after).abs() < 1e-6);
    assert_eq!(acc.count(), 2);
  }


  #[test]
  fn test_count_monotonic() {
    let mut acc = StreamingStats::new();

    for i in 1..100 {
        acc.update(i as f32).unwrap();
        assert_eq!(acc.count(), i);
    }
  }



  #[test]
  fn test_constant_values_zero_variance() {
    let mut acc = StreamingStats::new();

    for _ in 0..100 {
        acc.update(5.0).unwrap();
    }

    let v = acc.running_variance().unwrap();
    assert!(v.abs() < 1e-6);
   }


  #[test]
  fn test_inf_inputs_rejected() {
    let mut acc = StreamingStats::new();

    assert_eq!(acc.update(f32::INFINITY), Err(StatsError::NonFiniteValue));
    assert_eq!(acc.update(f32::NEG_INFINITY), Err(StatsError::NonFiniteValue));

    assert_eq!(acc.count(), 0);
   }


  #[test]
  fn test_streaming_long_run_stability() {
    let mut acc = StreamingStats::new();

    let mut sum = 0.0;
    for i in 1..10_000 {
        let x = (i as f32).sin() * 100.0;
        acc.update(x).unwrap();
        sum += x;
    }

    let mean_manual = sum / 10_000.0;
    let mean_stream = acc.mean().unwrap();

    assert!((mean_manual - mean_stream).abs() < 1e-3);
  }
}