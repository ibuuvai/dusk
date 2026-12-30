//! Standalone icon generator. Run from the project root.
fn main() {
    let mut bytes = vec![0u8, 0, 1, 0, 4, 0];
    let mut images = Vec::new();
    for size in [16usize, 32, 48, 64] {
        let mut dib = Vec::new();
        for val in [
            40,
            size as u32,
            size as u32 * 2,
            0x00200001,
            0,
            (size * size * 4) as u32,
            0,
            0,
            0,
            0,
        ] {
            dib.extend(val.to_le_bytes());
        }
        let mut mask = vec![0u8; size * ((size + 31) / 32) * 4];
        for y in 0..size {
            for x in 0..size {
                let mut count = 0;
                let mut color = 0;
                for v in 0..4 {
                    for u in 0..4 {
                        let a = ((x * 4 + u) as f32 + 0.5) * 8. / size as f32 - 16.;
                        let b = 16. - ((y * 4 + v) as f32 + 0.5) * 8. / size as f32;
                        let bar = |w: f32, h: f32| (a.abs() - w).max(0.).hypot(b - h) <= 1.38;
                        let c = if b < -1. && a.hypot(b + 1.) <= 12.5 {
                            0xffad89
                        } else if bar(13.7, 2.) {
                            0xffad89
                        } else if bar(9.9, 7.) {
                            0xf4848c
                        } else if bar(5.2, 12.) {
                            0xb78eda
                        } else {
                            0
                        };
                        if c != 0 {
                            count += 1;
                            color = c
                        }
                    }
                }
                if count == 0 {
                    mask[y * ((size + 31) / 32) * 4 + x / 8] |= 128 >> (x % 8)
                }
                dib.extend(((color as u32) | ((count as u32 * 255 / 16) << 24)).to_le_bytes());
            }
        }
        dib.extend(mask);
        bytes.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        bytes.extend((dib.len() as u32).to_le_bytes());
        bytes.extend((70 + images.len() as u32).to_le_bytes());
        images.extend(dib);
    }
    bytes.extend(images);
    std::fs::write("dusk.ico", bytes).unwrap()
}
