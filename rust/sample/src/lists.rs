//! Lists of whole numbers.

/// The list in reverse order, by swapping from both ends.
#[allow(clippy::manual_swap, reason = "the same steps as java/sample's")]
pub fn reversed(xs: &[i32]) -> Vec<i32> {
    let mut out = xs.to_vec();
    let mut i = 0;
    let mut j = out.len();
    while i + 1 < j {
        j -= 1;
        let tmp = out[i];
        out[i] = out[j];
        out[j] = tmp;
        i += 1;
    }
    out
}

/// The list sorted, by insertion.
pub fn sorted(xs: &[i32]) -> Vec<i32> {
    let mut out = Vec::with_capacity(xs.len());
    for &x in xs {
        let mut at = out.len();
        while at > 0 && out[at - 1] > x {
            at -= 1;
        }
        out.insert(at, x);
    }
    out
}
