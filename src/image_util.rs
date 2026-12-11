use std::io::Cursor;

use jpeg_decoder::{Decoder as JpegDecoder, PixelFormat};

use crate::LoadedImage;

fn ppm_token(bytes: &[u8], cursor: &mut usize) -> Option<Vec<u8>> {
    while *cursor < bytes.len() {
        match bytes[*cursor] {
            b'#' => {
                while *cursor < bytes.len() && bytes[*cursor] != b'\n' && bytes[*cursor] != b'\r' {
                    *cursor += 1;
                }
            }
            byte if byte.is_ascii_whitespace() => *cursor += 1,
            _ => break,
        }
    }
    let start = *cursor;
    while *cursor < bytes.len() && !bytes[*cursor].is_ascii_whitespace() {
        *cursor += 1;
    }
    if start == *cursor {
        return None;
    }
    Some(bytes[start..*cursor].to_vec())
}

pub fn decode_ppm(bytes: &[u8]) -> Option<LoadedImage> {
    let ascii = bytes.get(1) == Some(&b'3');
    let mut cursor = 2usize;
    let width: usize = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    let height: usize = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    let max_value: u16 = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    if width == 0 || height == 0 || max_value == 0 {
        return None;
    }
    let expected = width.checked_mul(height)?;
    if ascii {
        let mut pixels = Vec::with_capacity(expected);
        for _ in 0..expected {
            let mut color = [0u8; 4];
            for channel in color.iter_mut().take(3) {
                let token = ppm_token(bytes, &mut cursor)?;
                let value: u32 = String::from_utf8_lossy(&token).parse().ok()?;
                *channel = ((value.min(max_value as u32) * 255) / max_value as u32) as u8;
            }
            color[3] = 255;
            pixels.push(color);
        }
        return Some(LoadedImage {
            width,
            height,
            pixels,
        });
    }
    if cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    let count = expected.checked_mul(3)?;
    if bytes.len() < cursor + count {
        return None;
    }
    let mut pixels = Vec::with_capacity(expected);
    for pixel in bytes[cursor..cursor + count].as_chunks::<3>().0 {
        pixels.push([
            ((pixel[0] as u32 * 255) / max_value as u32) as u8,
            ((pixel[1] as u32 * 255) / max_value as u32) as u8,
            ((pixel[2] as u32 * 255) / max_value as u32) as u8,
            255,
        ]);
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_pgm(bytes: &[u8]) -> Option<LoadedImage> {
    let ascii = bytes.get(1) == Some(&b'2');
    let mut cursor = 2usize;
    let width: usize = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    let height: usize = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    let max_value: u16 = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    if width == 0 || height == 0 || max_value == 0 {
        return None;
    }
    let expected = width.checked_mul(height)?;
    let mut pixels = Vec::with_capacity(expected);
    if ascii {
        for _ in 0..expected {
            let token = ppm_token(bytes, &mut cursor)?;
            let value: u32 = String::from_utf8_lossy(&token).parse().ok()?;
            let gray = ((value.min(max_value as u32) * 255) / max_value as u32) as u8;
            pixels.push([gray, gray, gray, 255]);
        }
    } else {
        if cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let data = bytes.get(cursor..cursor.checked_add(expected)?)?;
        for value in data {
            let gray = ((*value as u32 * 255) / max_value as u32) as u8;
            pixels.push([gray, gray, gray, 255]);
        }
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_pbm(bytes: &[u8]) -> Option<LoadedImage> {
    let ascii = bytes.get(1) == Some(&b'1');
    let mut cursor = 2usize;
    let width: usize = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    let height: usize = String::from_utf8_lossy(&ppm_token(bytes, &mut cursor)?)
        .parse()
        .ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let expected = width.checked_mul(height)?;
    let mut pixels = Vec::with_capacity(expected);
    if ascii {
        for _ in 0..expected {
            let token = ppm_token(bytes, &mut cursor)?;
            let gray = match token.as_slice() {
                b"0" => 255,
                b"1" => 0,
                _ => return None,
            };
            pixels.push([gray, gray, gray, 255]);
        }
    } else {
        if cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let row_bytes = width.div_ceil(8);
        let needed = row_bytes.checked_mul(height)?;
        let data = bytes.get(cursor..cursor.checked_add(needed)?)?;
        for y in 0..height {
            for x in 0..width {
                let byte = data[y * row_bytes + x / 8];
                let bit = (byte >> (7 - (x % 8))) & 1;
                let gray = if bit == 1 { 0 } else { 255 };
                pixels.push([gray, gray, gray, 255]);
            }
        }
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_bmp(bytes: &[u8]) -> Option<LoadedImage> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return None;
    }
    let offset = u32::from_le_bytes(bytes[10..14].try_into().ok()?) as usize;
    let header = u32::from_le_bytes(bytes[14..18].try_into().ok()?) as usize;
    if header < 40 || bytes.len() < 54 {
        return None;
    }
    let width = i32::from_le_bytes(bytes[18..22].try_into().ok()?);
    let raw_height = i32::from_le_bytes(bytes[22..26].try_into().ok()?);
    let bpp = u16::from_le_bytes(bytes[28..30].try_into().ok()?);
    let compressed = u32::from_le_bytes(bytes[30..34].try_into().ok()?);
    if width <= 0 || raw_height == 0 || compressed != 0 || !(bpp == 24 || bpp == 32) {
        return None;
    }
    let width = width as usize;
    let top_down = raw_height < 0;
    let height = raw_height.unsigned_abs() as usize;
    let stride = (width * bpp as usize).div_ceil(32) * 4;
    if bytes.len() < offset + stride * height {
        return None;
    }
    let mut pixels = vec![[0u8; 4]; width.checked_mul(height)?];
    for row in 0..height {
        let source_row = if top_down { row } else { height - 1 - row };
        for column in 0..width {
            let index = offset + source_row * stride + column * bpp as usize / 8;
            let blue = bytes[index];
            let green = bytes[index + 1];
            let red = bytes[index + 2];
            let alpha = if bpp == 32 { bytes[index + 3] } else { 255 };
            pixels[row * width + column] = [red, green, blue, alpha];
        }
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_tga(bytes: &[u8]) -> Option<LoadedImage> {
    if bytes.len() < 18 {
        return None;
    }
    let id_len = bytes[0] as usize;
    let color_map_type = bytes[1];
    let image_type = bytes[2];
    let width = u16::from_le_bytes([bytes[12], bytes[13]]) as usize;
    let height = u16::from_le_bytes([bytes[14], bytes[15]]) as usize;
    let pixel_depth = bytes[16];
    let descriptor = bytes[17];
    if width == 0 || height == 0 || color_map_type != 0 {
        return None;
    }
    let channels = match pixel_depth {
        24 => 3usize,
        32 => 4usize,
        _ => return None,
    };
    let rle = matches!(image_type, 10);
    if !matches!(image_type, 2 | 10) {
        return None;
    }
    let mut cursor = 18usize + id_len;
    let pixel_count = width.checked_mul(height)?;
    let mut pixels = Vec::with_capacity(pixel_count);
    let origin_top = descriptor & 0x20 != 0;
    if rle {
        while pixels.len() < pixel_count {
            let header = *bytes.get(cursor)?;
            cursor += 1;
            let count = ((header & 0x7f) as usize) + 1;
            if header & 0x80 != 0 {
                let src = bytes.get(cursor..cursor.checked_add(channels)?)?;
                cursor += channels;
                let color = if channels == 3 {
                    [src[2], src[1], src[0], 255]
                } else {
                    [src[2], src[1], src[0], src[3]]
                };
                for _ in 0..count {
                    if pixels.len() >= pixel_count {
                        break;
                    }
                    pixels.push(color);
                }
            } else {
                for _ in 0..count {
                    let src = bytes.get(cursor..cursor.checked_add(channels)?)?;
                    cursor += channels;
                    if pixels.len() >= pixel_count {
                        break;
                    }
                    pixels.push(if channels == 3 {
                        [src[2], src[1], src[0], 255]
                    } else {
                        [src[2], src[1], src[0], src[3]]
                    });
                }
            }
        }
    } else {
        let needed = pixel_count.checked_mul(channels)?;
        let data = bytes.get(cursor..cursor.checked_add(needed)?)?;
        for chunk in data.chunks_exact(channels) {
            pixels.push(if channels == 3 {
                [chunk[2], chunk[1], chunk[0], 255]
            } else {
                [chunk[2], chunk[1], chunk[0], chunk[3]]
            });
        }
    }
    if pixels.len() != pixel_count {
        return None;
    }
    if !origin_top {
        let mut flipped = vec![[0u8; 4]; pixel_count];
        for y in 0..height {
            let src = &pixels[y * width..(y + 1) * width];
            let dst_y = height - 1 - y;
            flipped[dst_y * width..(dst_y + 1) * width].copy_from_slice(src);
        }
        pixels = flipped;
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_qoi(bytes: &[u8]) -> Option<LoadedImage> {
    if bytes.len() < 22 || &bytes[0..4] != b"qoif" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[4..8].try_into().ok()?) as usize;
    let height = u32::from_be_bytes(bytes[8..12].try_into().ok()?) as usize;
    let channels = bytes[12];
    if width == 0 || height == 0 || !(channels == 3 || channels == 4) {
        return None;
    }
    let mut cursor = 14usize;
    let pixel_count = width.checked_mul(height)?;
    let mut pixels = Vec::with_capacity(pixel_count);
    let mut prev = [0u8, 0u8, 0u8, 255u8];
    let mut index = [[0u8; 4]; 64];
    let mut run: usize = 0;
    while pixels.len() < pixel_count {
        if run > 0 {
            pixels.push(prev);
            run -= 1;
            continue;
        }
        let tag = *bytes.get(cursor)?;
        cursor += 1;
        if tag == 0b1111_1110 {
            let rgb = bytes.get(cursor..cursor + 3)?;
            cursor += 3;
            prev = [rgb[0], rgb[1], rgb[2], prev[3]];
        } else if tag == 0b1111_1111 {
            let rgba = bytes.get(cursor..cursor + 4)?;
            cursor += 4;
            prev = [rgba[0], rgba[1], rgba[2], rgba[3]];
        } else {
            match tag & 0b11_000000 {
                0b00_000000 => {
                    prev = index[(tag & 0x3f) as usize];
                    pixels.push(prev);
                    continue;
                }
                0b01_000000 => {
                    let dr = ((tag >> 4) & 0x03) as i8 - 2;
                    let dg = ((tag >> 2) & 0x03) as i8 - 2;
                    let db = (tag & 0x03) as i8 - 2;
                    prev = [
                        prev[0].wrapping_add_signed(dr),
                        prev[1].wrapping_add_signed(dg),
                        prev[2].wrapping_add_signed(db),
                        prev[3],
                    ];
                }
                0b10_000000 => {
                    let b2 = *bytes.get(cursor)?;
                    cursor += 1;
                    let dg = (tag & 0x3f) as i8 - 32;
                    let dr = dg - 8 + ((b2 >> 4) & 0x0f) as i8;
                    let db = dg - 8 + (b2 & 0x0f) as i8;
                    prev = [
                        prev[0].wrapping_add_signed(dr),
                        prev[1].wrapping_add_signed(dg),
                        prev[2].wrapping_add_signed(db),
                        prev[3],
                    ];
                }
                0b11_000000 => {
                    run = (tag & 0x3f) as usize;
                    pixels.push(prev);
                    let slot = (prev[0] as usize * 3
                        + prev[1] as usize * 5
                        + prev[2] as usize * 7
                        + prev[3] as usize * 11)
                        % 64;
                    index[slot] = prev;
                    continue;
                }
                _ => return None,
            }
        }
        pixels.push(prev);
        let slot = (prev[0] as usize * 3
            + prev[1] as usize * 5
            + prev[2] as usize * 7
            + prev[3] as usize * 11)
            % 64;
        index[slot] = prev;
    }
    if pixels.len() != pixel_count {
        return None;
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn decode_jpeg(bytes: &[u8]) -> Option<LoadedImage> {
    let mut decoder = JpegDecoder::new(Cursor::new(bytes));
    let data = decoder.decode().ok()?;
    let info = decoder.info()?;
    let width = info.width as usize;
    let height = info.height as usize;
    let pixels: Vec<[u8; 4]> = match info.pixel_format {
        PixelFormat::RGB24 => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        PixelFormat::L8 => data.into_iter().map(|v| [v, v, v, 255]).collect(),
        PixelFormat::CMYK32 => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                let c = p[0] as f32 / 255.0;
                let m = p[1] as f32 / 255.0;
                let y = p[2] as f32 / 255.0;
                let k = p[3] as f32 / 255.0;
                [
                    ((1.0 - c) * (1.0 - k) * 255.0) as u8,
                    ((1.0 - m) * (1.0 - k) * 255.0) as u8,
                    ((1.0 - y) * (1.0 - k) * 255.0) as u8,
                    255,
                ]
            })
            .collect(),
        _ => return None,
    };
    if pixels.len() != width.checked_mul(height)? {
        return None;
    }
    Some(LoadedImage {
        width,
        height,
        pixels,
    })
}

pub fn encode_ppm(image: &LoadedImage) -> Vec<u8> {
    let mut out = format!("P6\n{} {}\n255\n", image.width, image.height).into_bytes();
    for pixel in &image.pixels {
        out.extend_from_slice(&[pixel[0], pixel[1], pixel[2]]);
    }
    out
}

pub fn encode_bmp(image: &LoadedImage) -> Vec<u8> {
    let row_stride = (image.width * 3).div_ceil(4) * 4;
    let pixel_data = row_stride * image.height;
    let file_size = 54 + pixel_data;
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(image.width as i32).to_le_bytes());
    out.extend_from_slice(&(image.height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_data as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..image.height).rev() {
        for x in 0..image.width {
            let p = image.pixels[y * image.width + x];
            out.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        out.resize(out.len() + row_stride - image.width * 3, 0);
    }
    out
}

pub fn encode_qoi(image: &LoadedImage) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(image.pixels.len() + 32);
    out.extend_from_slice(b"qoif");
    out.extend_from_slice(&(image.width as u32).to_be_bytes());
    out.extend_from_slice(&(image.height as u32).to_be_bytes());
    out.push(4);
    out.push(0);
    let mut prev = [0u8, 0u8, 0u8, 255u8];
    let mut index = [[0u8; 4]; 64];
    let mut run: usize = 0;
    let total = image.width.checked_mul(image.height)?;
    for (i, px) in image.pixels.iter().take(total).enumerate() {
        let cur = *px;
        if cur == prev {
            run += 1;
            if run == 62 || i + 1 == total {
                out.push(0b11_000000 | ((run - 1) as u8));
                run = 0;
            }
            continue;
        }
        if run > 0 {
            out.push(0b11_000000 | ((run - 1) as u8));
            run = 0;
        }
        let slot = (cur[0] as usize * 3
            + cur[1] as usize * 5
            + cur[2] as usize * 7
            + cur[3] as usize * 11)
            % 64;
        if index[slot] == cur {
            out.push(slot as u8);
            prev = cur;
            continue;
        }
        if cur[3] == prev[3] {
            let dr = cur[0] as i16 - prev[0] as i16;
            let dg = cur[1] as i16 - prev[1] as i16;
            let db = cur[2] as i16 - prev[2] as i16;
            if (-2..=1).contains(&dr) && (-2..=1).contains(&dg) && (-2..=1).contains(&db) {
                out.push(
                    0b01_000000
                        | (((dr + 2) as u8) << 4)
                        | (((dg + 2) as u8) << 2)
                        | ((db + 2) as u8),
                );
                index[slot] = cur;
                prev = cur;
                continue;
            }
            let dr_dg = dr - dg;
            let db_dg = db - dg;
            if (-32..=31).contains(&dg) && (-8..=7).contains(&dr_dg) && (-8..=7).contains(&db_dg) {
                out.push(0b10_000000 | ((dg + 32) as u8));
                out.push((((dr_dg + 8) as u8) << 4) | ((db_dg + 8) as u8));
                index[slot] = cur;
                prev = cur;
                continue;
            }
            out.push(0b1111_1110);
            out.extend_from_slice(&[cur[0], cur[1], cur[2]]);
        } else {
            out.push(0b1111_1111);
            out.extend_from_slice(&cur);
        }
        index[slot] = cur;
        prev = cur;
    }
    out.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_pbm_ascii_and_binary() {
        let ascii = decode_pbm(b"P1\n2 2\n0 1 1 0\n").expect("ascii pbm");
        assert_eq!(ascii.width, 2);
        assert_eq!(ascii.height, 2);
        assert_eq!(
            ascii.pixels,
            vec![
                [255, 255, 255, 255],
                [0, 0, 0, 255],
                [0, 0, 0, 255],
                [255, 255, 255, 255]
            ]
        );
        let binary = decode_pbm(&[b'P', b'4', b'\n', b'2', b' ', b'2', b'\n', 0x80, 0x40])
            .expect("binary pbm");
        assert_eq!(
            binary.pixels,
            vec![
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                [255, 255, 255, 255],
                [0, 0, 0, 255]
            ]
        );
    }

    #[test]
    fn decode_tga_24_bit_top_down() {
        let mut tga = vec![0u8; 18];
        tga[2] = 2;
        tga[12..14].copy_from_slice(&2u16.to_le_bytes());
        tga[14..16].copy_from_slice(&2u16.to_le_bytes());
        tga[16] = 24;
        tga[17] = 0x20;
        tga.extend_from_slice(&[3, 2, 1, 6, 5, 4, 9, 8, 7, 12, 11, 10]);
        let image = decode_tga(&tga).expect("tga");
        assert_eq!(
            image.pixels,
            vec![
                [1, 2, 3, 255],
                [4, 5, 6, 255],
                [7, 8, 9, 255],
                [10, 11, 12, 255]
            ]
        );
    }

    #[test]
    fn qoi_roundtrip_preserves_pixels() {
        let image = LoadedImage {
            width: 4,
            height: 4,
            pixels: (0..16)
                .map(|i| [(i * 13) as u8, (i * 7) as u8, (i * 3) as u8, 255])
                .collect(),
        };
        let encoded = encode_qoi(&image).expect("encode");
        let decoded = decode_qoi(&encoded).expect("decode");
        assert_eq!(decoded.width, image.width);
        assert_eq!(decoded.height, image.height);
        assert_eq!(decoded.pixels, image.pixels);
    }
}
