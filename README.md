[![Crates.io](https://img.shields.io/crates/v/embedded-stats-f32.svg)](https://crates.io/crates/embedded-stats-f32)
[![Docs.rs](https://docs.rs/embedded-stats-f32/badge.svg)](https://docs.rs/embedded-stats-f32)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20or%20Apache--2.0-blue.svg)](https://opensource.org/licenses/MIT)

# embedded-stats-f32
> `no_std` `f32` statistics: mean, variance, standard deviation, and streaming mean. No external dependencies, no `unsafe`, and guaranteed rejection of `NaN` and `±inf` for improved numerical robustness and edge-case handling. Validated on a Waveshare RP2350B with 1,082 iterations on a counter/timer ranging from 0 to 1,082.

---

### 🧠 New streaming features

Streaming calculations:

- `running_variance()` → running variance (Welford)
- `running_std_dev()` → running standard deviation

These methods use the internal state (`mean`, `m2`, `count`) to provide:
- O(1) memory usage
- stable incremental calculations
- compatibility with real-time sensors

---

### ⚙️ Robustness

- strict validation of internal state
- protection against corruption from `NaN` / `±inf`
- consistency between batch and streaming calculations
- improved numerical stability for long sequences

---

### 🧪 Example

```rust
use embedded_stats_f32::{StreamingStats, StatsError};

let data = [2.0_f32, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];

let mut acc = StreamingStats::new();

for x in data {
    acc.update(x).unwrap();
}

let mean = acc.mean().unwrap();
let var  = acc.running_variance().unwrap();
let std  = acc.running_std_dev().unwrap();
```

# Version 0.2.0 update: NaN/inf protection

Version 0.1.0 was **unsafe for embedded production use**: a `NaN` or `±inf`
entering the accumulator silently corrupted all subsequent measurements,
without reporting an error.

Version 0.2.0 introduced:
- `StatsError::NonFiniteValue`: a new, explicit error variant
- `ensure_finite()`: a single central guard called for every input
- `kahan_sum_checked()`: fails fast on the first non-finite value
- `StreamingStats::update()`: a new `-> Result<(), StatsError>` signature;
  internal state remains **unchanged** when an input is rejected, keeping `count` and `mean` consistent
- A defensive `check_state()` guard in `mean()` to protect against corrupted state

**Migrating from 0.1.0:**
```rust
// Before (0.1.0): silent and unsafe
acc.update(x);

// After (0.2.0): explicit and safe
acc.update(x)?;
```

---

## Features

- `#![no_std]`: works without the standard library
- `#![forbid(unsafe_code)]`: 100% safe Rust
- No `libm`, no `std`
- **Fail-fast** rejection of `NaN` and `±inf`; no silent contamination
- **Kahan** compensated summation for `mean` and `variance`
- Streaming mean using **Welford's** algorithm (O(1) memory)
- Standard deviation via [`embedded-f32-sqrt`](https://crates.io/crates/embedded-f32-sqrt) (Newton–Raphson, software arithmetic)

---

## Available functions

| Function / Type | Description |
|---|---|
| `mean(&[f32])` | Arithmetic mean (Kahan) |
| `variance(&[f32])` | Population variance (divisor N) |
| `std_dev(&[f32])` | Standard deviation (= √variance) |
| `StreamingStats` | Welford running mean, O(1) |

---

## Installation

```toml
[dependencies]
embedded-stats-f32 = "0.4"
```

---

## Usage

```rust
use embedded_stats_f32::{mean, variance, std_dev, StreamingStats, StatsError};

let data = [2.0_f32, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];

// Mean
let m = mean(&data).unwrap();
// → 5.0

// Population variance
let v = variance(&data).unwrap();
// → 4.0

// Standard deviation
let s = std_dev(&data).unwrap();
// → 2.0

// Streaming mean: O(1) memory, no array to store
let mut acc = StreamingStats::new();
for &x in &data { acc.update(x).unwrap(); }
let ms = acc.mean().unwrap();
// → 5.0

// NaN rejected; internal state is preserved
assert_eq!(acc.update(f32::NAN), Err(StatsError::NonFiniteValue));
assert_eq!(acc.count(), 8); // unchanged

// Empty slice → StatsError::EmptySlice
assert_eq!(mean(&[] as &[f32]), Err(StatsError::EmptySlice));

// Infinite value → StatsError::NonFiniteValue
assert_eq!(mean(&[f32::INFINITY]), Err(StatsError::NonFiniteValue));
```

---

## Errors

All functions return `Result<f32, StatsError>`.

| Variant | Cause |
|---|---|
| `StatsError::EmptySlice` | Empty slice or uninitialized accumulator |
| `StatsError::NonFiniteValue` | `NaN` or `±inf` in the input data or result |

---

## Algorithms

### Kahan (`mean`, `variance`)

Reduces accumulated rounding error from O(Nε) to O(ε), with fail-fast validation:

```
ensure_finite(x)?   ← immediately reject NaN/inf
y    = x - comp
t    = sum + y
comp = (t - sum) - y
sum  = t
```

### Welford (`StreamingStats`)

O(1) incremental update, stable for millions of data points:

```
ensure_finite(x)?                          ← state is preserved if rejected
mean_n = mean_{n-1} + (x_n − mean_{n-1}) / n
```

### Standard deviation

Delegated to [`embedded-f32-sqrt`](https://crates.io/crates/embedded-f32-sqrt):
IEEE 754 initial estimate followed by 5 Newton–Raphson iterations.
Relative error < 1 `f32` ULP, using pure software arithmetic.

---

## Compatibility

| Target | Status |
|---|---|
| `thumbv6m-none-eabi` (RP2040, Cortex-M0+) | ✅ |
| `thumbv8m.main-none-eabihf` (RP2350, Cortex-M33) | ✅ |
| `thumbv7em-none-eabihf` (STM32, Cortex-M4F) | ✅ |
| Any `no_std` target | ✅ |

`.cargo/config.toml` for Pico (RP2040):

```toml
[build]
target = "thumbv6m-none-eabi"
```

For Pico 2 (RP2350):

```toml
[build]
target = "thumbv8m.main-none-eabihf"
```

---

## 🛡️ License

Licensed under either of:

    MIT license (http://opensource.org/licenses/MIT)

    Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0)

at your option.

## 🦅 About

Developed by Jorge Andre Castro.