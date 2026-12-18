//! Reproduce the two historical roundings of distances in GP02. These
//! operations are deliberately ordered. Do not fuse products with additions.
//! The inputs here are bounded pitch coordinates and velocities.
pub(super) fn hypot(x: f64, y: f64, android: bool) -> f64 {
    let (a, b) = if x.abs() >= y.abs() {
        (x.abs(), y.abs())
    } else {
        (y.abs(), x.abs())
    };
    if !a.is_finite() || !b.is_finite() || a > 1e150 || a < 1e-150 {
        return x.hypot(y);
    }
    if android {
        // Split the larger term into high and low words. When the operands
        // are close, use (a-b)^2 + 2ab to avoid cancellation.
        let high = |v: f64| f64::from_bits(v.to_bits() & 0xffff_ffff_0000_0000);
        if a > b * (1_u64 << 60) as f64 {
            return a + b;
        }
        let gap = a - b;
        if gap > b {
            let hi = high(a);
            return (hi * hi - (-b * b - (a - hi) * (a + hi))).sqrt();
        }
        let u = high(2.0 * a);
        let v = high(b);
        (u * v - (-gap * gap - (u * (b - v) + (2.0 * a - u) * b))).sqrt()
    } else {
        // Linux GP02 used the compensated square-root result. Express the
        // residual via the smaller difference, then apply one Newton step.
        if b <= a * (f64::EPSILON / 4.0) {
            return a + b;
        }
        let h = (a * a + b * b).sqrt();
        let residual = if h <= 2.0 * b {
            let d = h - b;
            a * (2.0 * d - a) + (d - 2.0 * (a - b)) * d
        } else {
            let d = h - a;
            2.0 * d * (a - 2.0 * b) + ((4.0 * d - b) * b + d * d)
        };
        h - residual / (2.0 * h)
    }
}
