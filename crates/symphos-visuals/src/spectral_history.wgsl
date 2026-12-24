// 96 packed bands and 24 rows shared by the Studio spectral surfaces.
fn level(row: u32, k: u32) -> f32 {
    let word = f.history[row][k / 16u][(k / 4u) % 4u];
    return f32((word >> (8u * (k % 4u))) & 255u) / 255.;
}
fn band(row: u32, x: f32) -> f32 {
    let k = min(u32(x), 95u);
    return mix(level(row, k), level(row, min(k + 1u, 95u)), smoothstep(0., 1., fract(x)));
}
fn historyAt(x: f32, h: f32, phase:f32) -> f32 {
    // Row zero always follows the source. Row one moves away from the
    // rim during a hop. Interpolate between hops, including the first.
    let age = h * 22.;
    let y = min(23., max(0., age - phase) + min(1., age / max(0.001, phase)));
    let row = u32(y);
    return mix(band(row, x), band(min(row + 1u, 23u), x), fract(y));
}
fn spectrum(x: f32, h: f32) -> f32 {
    if f.motion.z < 0.5 { return band(0u, x); }
    return historyAt(x, h, f.motion.w);
}
