use std::sync::OnceLock;

unsafe extern "C" {
    fn vda_blue_noise_table() -> *const u8;
    static vda_gamma_lut_day: [u8; 256];
    fn vda_apply_gamma_lut_row(y8_row: *mut u8, lut256: *const u8, width_px: u32);
    fn vda_neon_blue_noise_dither_row(y8_row: *mut u8, bn_row64: *const u8, width_px: u32);
    fn vda_neon_rgb565_to_y8_hash_row(src_rgb565: *const u16, dst_y8: *mut u8, width_px: u32, out_hash: *mut u32);
}

pub fn blue_noise_table() -> &'static [u8; 4096] {
    static TABLE: OnceLock<&'static [u8; 4096]> = OnceLock::new();
    TABLE.get_or_init(|| unsafe { &*(vda_blue_noise_table() as *const [u8; 4096]) })
}

pub fn gamma_lut_day() -> &'static [u8; 256] { unsafe { &vda_gamma_lut_day } }

pub fn apply_gamma_lut_row(row: &mut [u8], lut: &[u8; 256]) {
    unsafe { vda_apply_gamma_lut_row(row.as_mut_ptr(), lut.as_ptr(), row.len() as u32) }
}

pub fn blue_noise_dither_row(row: &mut [u8], y: usize) {
    assert_eq!(row.len() & 15, 0);
    let table = blue_noise_table();
    let bn_row64 = &table[(y & 63) << 6..][..64];
    unsafe { vda_neon_blue_noise_dither_row(row.as_mut_ptr(), bn_row64.as_ptr(), row.len() as u32) }
}

pub fn rgb565_to_y8_hash_row(src: &[u16], dst: &mut [u8]) -> [u32; 4] {
    assert_eq!(src.len(), dst.len());
    assert_eq!(src.len() & 15, 0);
    let mut hash = [0u32; 4];
    unsafe { vda_neon_rgb565_to_y8_hash_row(src.as_ptr(), dst.as_mut_ptr(), src.len() as u32, hash.as_mut_ptr()) }
    hash
}

pub fn hash_y8_row(row: &[u8]) -> [u32; 4] {
    assert_eq!(row.len() & 15, 0);
    let mut h = [0u32; 4];
    for chunk in row.chunks_exact(16) {
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            let w = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
            h[i] = (h[i].rotate_left(5) ^ w).wrapping_add(0x9E37_79B9);
        }
    }
    h
}

pub fn has_high_gray_variance(row: &[u8]) -> bool {
    let count = row.iter().filter(|&&p| (32..=223).contains(&p)).count();
    count > (row.len() >> 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blue_noise_1072_is_16_gray() {
        let mut row = [0u8; 1072];
        blue_noise_dither_row(&mut row, 7);
        assert!(row.iter().all(|&v| v >> 4 == v & 15));
    }

    #[test]
    fn gamma_boundaries() {
        let lut = gamma_lut_day();
        assert_eq!(lut[0], 0);
        assert_eq!(lut[255], 255);
    }

    #[test]
    fn rgb565_hash_matches_row_hash() {
        let src: Vec<u16> = (0..32).map(|i| (i as u16) * 997).collect();
        let mut dst = vec![0u8; 32];
        let native = rgb565_to_y8_hash_row(&src, &mut dst);
        assert_ne!(native, [0; 4]);
        assert_eq!(native, rgb565_to_y8_hash_row(&src, &mut vec![0u8; 32]));
    }

    #[test]
    fn hash_y8_row_sensitive_at_left_edge_1072() {
        let white = vec![255u8; 1072];
        let mut row = white.clone();
        row[1] = 0;
        assert_ne!(hash_y8_row(&row), hash_y8_row(&white));
    }

    #[test]
    fn gray_variance_detection() {
        assert!(!has_high_gray_variance(&[0u8; 32]));
        let mut row = [0u8; 32];
        row[..2].fill(100);
        assert!(!has_high_gray_variance(&row));
        row[2] = 100;
        assert!(has_high_gray_variance(&row));
    }
}
