use std::ffi::c_ulong;

use crate::LoadedImage;

const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

unsafe extern "C" {
    fn uncompress(
        dest: *mut u8,
        dest_len: *mut c_ulong,
        source: *const u8,
        source_len: c_ulong,
    ) -> i32;
    fn compressBound(source_len: c_ulong) -> c_ulong;
    fn compress(
        dest: *mut u8,
        dest_len: *mut c_ulong,
        source: *const u8,
        source_len: c_ulong,
    ) -> i32;
    fn crc32(crc: c_ulong, buf: *const u8, len: u32) -> c_ulong;
}

fn sample_raw(row: &[u8], x: usize, channel: usize, channels: usize, bit_depth: u8) -> Option<u16> {
    match bit_depth {
        16 => {
            let index = (x * channels + channel) * 2;
            let bytes = row.get(index..index + 2)?;
            Some(u16::from_be_bytes([bytes[0], bytes[1]]))
        }
        8 => row.get(x * channels + channel).copied().map(u16::from),
        depth if depth == 1 || depth == 2 || depth == 4 => {
            if channel != 0 {
                return None;
            }
            let index = x * depth as usize;
            let byte = *row.get(index / 8)?;
            let shift = 8 - depth as usize - index % 8;
            Some(((byte >> shift) & ((1u8 << depth) - 1)) as u16)
        }
        _ => None,
    }
}

fn sample_u8(value: u16, bit_depth: u8) -> u8 {
    match bit_depth {
        16 => (value >> 8) as u8,
        8 => value as u8,
        depth => {
            let max = (1u32 << depth) - 1;
            ((value as u32 * 255 + max / 2) / max) as u8
        }
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

pub fn decode(bytes: &[u8]) -> Option<LoadedImage> {
    if bytes.len() < 8 || bytes[..8] != SIGNATURE {
        return None;
    }
    let mut cursor = 8usize;
    let mut width = 0usize;
    let mut height = 0usize;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut palette = Vec::new();
    let mut transparency = Vec::new();
    let mut compressed = Vec::new();
    let mut parsed_header = false;
    let mut saw_iend = false;
    while cursor + 12 <= bytes.len() {
        let length = u32::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        let kind = &bytes[cursor + 4..cursor + 8];
        let data_start = cursor + 8;
        let data_end = data_start.checked_add(length)?;
        if data_end + 4 > bytes.len() {
            return None;
        }
        let data = &bytes[data_start..data_end];
        let expected_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        let actual_crc = unsafe {
            crc32(
                0,
                bytes[cursor + 4..].as_ptr(),
                (data_end - cursor - 4) as u32,
            )
        } as u32;
        if actual_crc != expected_crc {
            return None;
        }
        match kind {
            b"IHDR" => {
                if parsed_header || data.len() != 13 {
                    return None;
                }
                width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
                bit_depth = data[8];
                color_type = data[9];
                parsed_header = true;
                if width == 0
                    || height == 0
                    || width > 16384
                    || height > 16384
                    || data[10] != 0
                    || data[11] != 0
                    || data[12] != 0
                {
                    return None;
                }
            }
            b"PLTE" => palette = data.to_vec(),
            b"tRNS" => transparency = data.to_vec(),
            b"IDAT" => compressed.extend_from_slice(data),
            b"IEND" => {
                saw_iend = true;
                break;
            }
            _ => {}
        }
        cursor = data_end + 4;
    }
    if !parsed_header || !saw_iend || compressed.is_empty() {
        return None;
    }
    let channels = match color_type {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    if !matches!(bit_depth, 1 | 2 | 4 | 8 | 16)
        || (color_type != 0 && color_type != 3 && bit_depth != 8 && bit_depth != 16)
        || (color_type == 3 && bit_depth == 16)
    {
        return None;
    }
    let stride = width
        .checked_mul(channels)?
        .checked_mul(bit_depth as usize)?
        .checked_add(7)?
        / 8;
    let raw_len = height.checked_mul(stride.checked_add(1)?)?;
    let mut raw = vec![0u8; raw_len];
    let mut dest_len = raw_len as c_ulong;
    let status = unsafe {
        uncompress(
            raw.as_mut_ptr(),
            &mut dest_len,
            compressed.as_ptr(),
            compressed.len() as c_ulong,
        )
    };
    if status != 0 {
        return None;
    }
    let expected = width.checked_mul(height)?;
    let bpp = channels.checked_mul(bit_depth as usize)?.div_ceil(8).max(1);
    let mut previous = vec![0u8; stride];
    let mut scanlines = Vec::with_capacity(height * stride);
    for row in raw.chunks_exact(stride + 1) {
        let filter = row[0];
        let mut current = vec![0u8; stride];
        for index in 0..stride {
            let value = row[index + 1];
            let left = if index >= bpp {
                current[index - bpp]
            } else {
                0
            };
            let above = previous[index];
            let upper_left = if index >= bpp {
                previous[index - bpp]
            } else {
                0
            };
            current[index] = match filter {
                0 => value,
                1 => value.wrapping_add(left),
                2 => value.wrapping_add(above),
                3 => value.wrapping_add(((left as u16 + above as u16) / 2) as u8),
                4 => value.wrapping_add(paeth(left, above, upper_left)),
                _ => return None,
            };
        }
        scanlines.extend_from_slice(&current);
        previous = current;
    }
    let gray_key = if color_type == 0 && transparency.len() >= 2 {
        Some(u16::from_be_bytes([transparency[0], transparency[1]]))
    } else {
        None
    };
    let rgb_key = if color_type == 2 && transparency.len() >= 6 {
        Some([
            u16::from_be_bytes([transparency[0], transparency[1]]),
            u16::from_be_bytes([transparency[2], transparency[3]]),
            u16::from_be_bytes([transparency[4], transparency[5]]),
        ])
    } else {
        None
    };
    let mut pixels = Vec::with_capacity(expected);
    for y in 0..height {
        let row = &scanlines[y * stride..(y + 1) * stride];
        for x in 0..width {
            let pixel = match color_type {
                0 => {
                    let raw_value = sample_raw(row, x, 0, channels, bit_depth)?;
                    let value = sample_u8(raw_value, bit_depth);
                    let alpha = if gray_key == Some(raw_value) { 0 } else { 255 };
                    [value, value, value, alpha]
                }
                2 => {
                    let red = sample_raw(row, x, 0, channels, bit_depth)?;
                    let green = sample_raw(row, x, 1, channels, bit_depth)?;
                    let blue = sample_raw(row, x, 2, channels, bit_depth)?;
                    let alpha = if rgb_key == Some([red, green, blue]) {
                        0
                    } else {
                        255
                    };
                    [
                        sample_u8(red, bit_depth),
                        sample_u8(green, bit_depth),
                        sample_u8(blue, bit_depth),
                        alpha,
                    ]
                }
                3 => {
                    let index = sample_raw(row, x, 0, channels, bit_depth)? as usize;
                    let base = index.checked_mul(3)?;
                    let color = palette.get(base..base + 3)?;
                    let alpha = transparency.get(index).copied().unwrap_or(255);
                    [color[0], color[1], color[2], alpha]
                }
                4 => {
                    let value = sample_raw(row, x, 0, channels, bit_depth)?;
                    let alpha = sample_raw(row, x, 1, channels, bit_depth)?;
                    let gray = sample_u8(value, bit_depth);
                    [gray, gray, gray, sample_u8(alpha, bit_depth)]
                }
                6 => {
                    let red = sample_raw(row, x, 0, channels, bit_depth)?;
                    let green = sample_raw(row, x, 1, channels, bit_depth)?;
                    let blue = sample_raw(row, x, 2, channels, bit_depth)?;
                    let alpha = sample_raw(row, x, 3, channels, bit_depth)?;
                    [
                        sample_u8(red, bit_depth),
                        sample_u8(green, bit_depth),
                        sample_u8(blue, bit_depth),
                        sample_u8(alpha, bit_depth),
                    ]
                }
                _ => return None,
            };
            pixels.push(pixel);
        }
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    let crc = unsafe { crc32(0, crc_input.as_ptr(), crc_input.len() as u32) } as u32;
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

pub fn encode(image: &LoadedImage) -> Option<Vec<u8>> {
    let mut raw = Vec::with_capacity(image.height * (1 + image.width * 4));
    for y in 0..image.height {
        raw.push(0);
        for x in 0..image.width {
            let px = image.pixels.get(y.checked_mul(image.width)? + x)?;
            raw.extend_from_slice(px);
        }
    }
    let bound = unsafe { compressBound(raw.len() as c_ulong) } as usize;
    let mut compressed = vec![0u8; bound];
    let mut dest_len = bound as c_ulong;
    let status = unsafe {
        compress(
            compressed.as_mut_ptr(),
            &mut dest_len,
            raw.as_ptr(),
            raw.len() as c_ulong,
        )
    };
    if status != 0 {
        return None;
    }
    compressed.truncate(dest_len as usize);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(image.width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(image.height as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;

    let mut out = Vec::new();
    out.extend_from_slice(&SIGNATURE);
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &compressed));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_rejects_corrupt_chunk_crc() {
        let image = LoadedImage {
            width: 2,
            height: 2,
            pixels: vec![[255, 0, 0, 255]; 4],
        };
        let mut bytes = encode(&image).expect("encode png");
        assert_eq!(decode(&bytes).expect("decode png").pixels, image.pixels);
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert!(decode(&bytes).is_none());
    }

    #[test]
    fn decode_rejects_bad_zlib_and_truncated_chunks() {
        let image = LoadedImage {
            width: 2,
            height: 2,
            pixels: vec![[10, 20, 30, 255]; 4],
        };
        let mut bytes = encode(&image).expect("encode png");
        assert_eq!(decode(&bytes).expect("decode png").pixels, image.pixels);
        assert!(decode(&bytes[..bytes.len() - 1]).is_none());
        assert!(decode(b"not a png").is_none());
        let idat_pos = bytes.windows(4).position(|w| w == b"IDAT").unwrap();
        let data_start = idat_pos + 4;
        bytes[data_start] ^= 0xFF;
        let data_end = data_start + 7;
        let crc = unsafe {
            crc32(
                0,
                bytes[idat_pos..data_end].as_ptr(),
                (data_end - idat_pos) as u32,
            )
        } as u32;
        bytes[data_end..data_end + 4].copy_from_slice(&crc.to_be_bytes());
        assert!(decode(&bytes).is_none());
    }
}
