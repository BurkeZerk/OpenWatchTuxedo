use eframe::egui::*;
fn noise(mut x: u32) -> f32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}
fn mix(a: [f32; 3], b: [f32; 3], v: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * v.clamp(0., 1.))
}
fn ridge(x: f32, seed: u32) -> f32 {
    let mut r = 0.;
    for (i, scale) in [95., 42., 18., 8., 4., 2., 1.].iter().enumerate() {
        let n = x / scale;
        let base = n as u32 + seed + 371 * i as u32;
        r += scale * (noise(base) * (1. - n.fract()) + noise(base + 1) * n.fract() - 0.5);
    }
    r
}
// Original sunset scene, sampled at two pixels per point. The left edge
// continues the background so the control area can expand independently.
pub fn horizon(ctx: &Context) -> TextureHandle {
    let mut buf = Vec::with_capacity(1200 * 500 * 3);
    let dark = [24., 26., 33.];
    let peaks: Vec<_> = (0..1200)
        .map(|i| {
            let x = i as f32 / 2.;
            [
                147. + ridge(x, 9) * 0.65,
                178. + ridge(x, 75) - 0.45 * (x - 450.).max(0.),
                214. + ridge(x, 17) - 0.28 * (x - 445.).max(0.),
                246. + ridge(x, 234) * 0.55 - 0.32 * (x - 475.).max(0.),
            ]
        })
        .collect();
    for j in 0..500 {
        let y = j as f32 / 2.;
        for (i, heights) in peaks.iter().enumerate() {
            let x = i as f32 / 2.;
            let dx = x - 396.;
            let dy = y - 127.;
            let d = (dx * dx + dy * dy).sqrt();
            let rand = noise((j * 1200 + i) as u32);
            let mut c = mix([28., 29., 44.], [145., 77., 69.], (y / 168.).powi(2));
            c = mix(c, [255., 151., 57.], (1. - d / 256.).max(0.).powi(2) * 1.25);
            if rand > 0.998 && y < 115. {
                c = mix(c, [255., 235., 186.], 0.8);
            }
            if d < 83. && (dy < 3. || (dy - 3.) % 8. > dy * 0.055) {
                c = mix([255., 235., 145.], [255., 106., 32.], (dy + 83.) / 161.);
            }
            if ((d - 100.).abs() < 0.32 || (d - 146.).abs() < 0.31) && y < 160. {
                c = mix(c, [255., 211., 148.], 0.45);
            }
            for (layer, h) in heights.iter().enumerate() {
                if y > *h {
                    let col = [
                        [154., 81., 59.],
                        [88., 52., 54.],
                        [49., 37., 47.],
                        [26., 27., 36.],
                    ][layer];
                    c = mix(col, [25., 24., 37.], (y - h) / 120.);
                    c = mix(
                        c,
                        [248., 126., 46.],
                        (1. - dx.abs() / 210.).max(0.) * (3 - layer) as f32 * 0.15,
                    );
                    if y - h < 1. && dx.abs() < 155. {
                        c = mix(c, [255., 179., 87.], 0.35);
                    }
                }
            }
            let t = ((x - 30.) / 290.).clamp(0., 1.);
            c = mix(dark, c, t * t * (3. - 2. * t));
            buf.extend(c.map(|v| (v + (rand - 0.5) * 8. * t) as u8));
        }
    }
    ctx.load_texture(
        "Dusk",
        ColorImage::from_rgb([1200, 500], &buf),
        TextureOptions::LINEAR,
    )
}
