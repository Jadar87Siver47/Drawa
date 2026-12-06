use crate::LoadedImage;

pub struct GifFrame {
    pub image: LoadedImage,
    pub delay_ms: u16,
}

fn read_subblocks(bytes: &[u8], cursor: &mut usize) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    loop {
        let length = *bytes.get(*cursor)? as usize;
        *cursor += 1;
        if length == 0 {
            return Some(output);
        }
        let end = cursor.checked_add(length)?;
        output.extend_from_slice(bytes.get(*cursor..end)?);
        *cursor = end;
    }
}

fn read_color_table(bytes: &[u8], packed: u8) -> Option<Vec<[u8; 3]>> {
    if packed & 0x80 == 0 {
        return Some(Vec::new());
    }
    let length = 3usize << ((packed & 0x07) + 1);
    let data = bytes.get(..length)?;
    let (chunks, _) = data.as_chunks::<3>();
    Some(
        chunks
            .iter()
            .map(|chunk| [chunk[0], chunk[1], chunk[2]])
            .collect(),
    )
}

fn read_bits(data: &[u8], bit_position: usize, length: usize) -> Option<u16> {
    let mut value = 0u16;
    for offset in 0..length {
        let position = bit_position.checked_add(offset)?;
        let byte = *data.get(position / 8)?;
        if byte & (1 << (position % 8)) != 0 {
            value |= 1 << offset;
        }
    }
    Some(value)
}

fn lzw_decode(min_code_size: u8, data: &[u8], expected: usize) -> Option<Vec<u8>> {
    if !(2..=11).contains(&min_code_size) || expected == 0 {
        return None;
    }
    let clear = 1usize << min_code_size;
    let end = clear + 1;
    let mut code_size = min_code_size as usize + 1;
    let mut next_code = end + 1;
    let mut dictionary: Vec<Vec<u8>> = (0..next_code)
        .map(|index| {
            if index < clear {
                vec![index as u8]
            } else {
                Vec::new()
            }
        })
        .collect();
    let mut output = Vec::with_capacity(expected);
    let mut bit_position = 0usize;
    let mut previous: Option<Vec<u8>> = None;
    while output.len() < expected {
        let code = read_bits(data, bit_position, code_size)? as usize;
        bit_position += code_size;
        if code == clear {
            code_size = min_code_size as usize + 1;
            next_code = end + 1;
            dictionary = (0..next_code)
                .map(|index| {
                    if index < clear {
                        vec![index as u8]
                    } else {
                        Vec::new()
                    }
                })
                .collect();
            previous = None;
            continue;
        }
        if code == end {
            break;
        }
        let entry = if code < dictionary.len() && !dictionary[code].is_empty() {
            dictionary[code].clone()
        } else if code == dictionary.len() && previous.is_some() {
            let first = previous.as_ref()?[0];
            let mut entry = previous.clone()?;
            entry.push(first);
            entry
        } else {
            return None;
        };
        output.extend_from_slice(&entry);
        if let Some(mut value) = previous
            && dictionary.len() < 4096
        {
            value.push(entry[0]);
            dictionary.push(value);
            if dictionary.len() == (1usize << code_size) && code_size < 12 {
                code_size += 1;
            }
        }
        previous = Some(entry);
    }
    output.truncate(expected);
    if output.len() == expected {
        Some(output)
    } else {
        None
    }
}

fn interlaced_rows(height: usize) -> Option<Vec<usize>> {
    let mut rows = vec![0usize; height];
    let mut position = 0usize;
    for (start, step) in [(0usize, 8usize), (4, 8), (2, 4), (1, 2)] {
        let mut y = start;
        while y < height {
            rows[position] = y;
            position += 1;
            y += step;
        }
    }
    (position == height).then_some(rows)
}

pub fn decode(bytes: &[u8]) -> Option<Vec<GifFrame>> {
    let header = bytes.get(..6)?;
    if header != b"GIF87a" && header != b"GIF89a" {
        return None;
    }
    let canvas_width = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let canvas_height = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    let width = canvas_width;
    let height = canvas_height;
    if width == 0 || height == 0 {
        return None;
    }
    let packed = bytes[10];
    let global_table = read_color_table(bytes.get(13..)?, packed)?;
    let mut cursor = 13usize
        + if packed & 0x80 == 0 {
            0
        } else {
            3usize << ((packed & 0x07) + 1)
        };
    let mut canvas = vec![[0u8; 4]; width.checked_mul(height)?];
    let mut frames = Vec::new();
    let mut pending_disposal = 0u8;
    let mut previous_rect: Option<(usize, usize, usize, usize)> = None;
    let mut previous_pixels: Vec<[u8; 4]> = Vec::new();
    let mut control: Option<(u8, u16, Option<u8>)> = None;
    loop {
        let marker = *bytes.get(cursor)?;
        cursor += 1;
        match marker {
            0x21 => {
                let label = *bytes.get(cursor)?;
                cursor += 1;
                if label == 0xf9 {
                    let length = *bytes.get(cursor)? as usize;
                    cursor += 1;
                    let block = bytes.get(cursor..cursor.checked_add(length)?)?;
                    cursor += length;
                    if *bytes.get(cursor)? != 0 {
                        return None;
                    }
                    cursor += 1;
                    if length < 4 {
                        return None;
                    }
                    let disposal = (block[0] >> 2) & 0x07;
                    let delay = u16::from_le_bytes([block[1], block[2]]);
                    let transparent = (block[0] & 0x01 != 0).then_some(block[3]);
                    control = Some((disposal, delay, transparent));
                } else if label == 0xff {
                    let length = *bytes.get(cursor)? as usize;
                    cursor = cursor.checked_add(1)?.checked_add(length)?;
                    read_subblocks(bytes, &mut cursor)?;
                } else {
                    read_subblocks(bytes, &mut cursor)?;
                }
            }
            0x2c => {
                let left =
                    u16::from_le_bytes([*bytes.get(cursor)?, *bytes.get(cursor + 1)?]) as usize;
                let top =
                    u16::from_le_bytes([*bytes.get(cursor + 2)?, *bytes.get(cursor + 3)?]) as usize;
                let frame_width =
                    u16::from_le_bytes([*bytes.get(cursor + 4)?, *bytes.get(cursor + 5)?]) as usize;
                let frame_height =
                    u16::from_le_bytes([*bytes.get(cursor + 6)?, *bytes.get(cursor + 7)?]) as usize;
                let local_packed = *bytes.get(cursor + 8)?;
                cursor += 9;
                let table = if local_packed & 0x80 != 0 {
                    read_color_table(bytes.get(cursor..)?, local_packed)?
                } else {
                    global_table.clone()
                };
                if local_packed & 0x80 != 0 {
                    cursor += 3usize << ((local_packed & 0x07) + 1);
                }
                let min_code_size = *bytes.get(cursor)?;
                cursor += 1;
                let data = read_subblocks(bytes, &mut cursor)?;
                let indices =
                    lzw_decode(min_code_size, &data, frame_width.checked_mul(frame_height)?)?;
                let (disposal, delay, transparent) = control.take().unwrap_or((0, 100, None));
                if let Some((left, top, width, height)) = previous_rect {
                    if pending_disposal == 2 {
                        for y in top..top + height {
                            for x in left..left + width {
                                let index = y.checked_mul(canvas_width)? + x;
                                if let Some(pixel) = canvas.get_mut(index) {
                                    *pixel = [0, 0, 0, 0];
                                }
                            }
                        }
                    } else if pending_disposal == 3 {
                        for y in 0..height {
                            for x in 0..width {
                                let index = (top + y).checked_mul(canvas_width)? + left + x;
                                let source = y.checked_mul(width)? + x;
                                if let (Some(pixel), Some(source)) =
                                    (canvas.get_mut(index), previous_pixels.get(source))
                                {
                                    *pixel = *source;
                                }
                            }
                        }
                    }
                }
                if left >= canvas_width || top >= canvas_height {
                    continue;
                }
                let draw_width = frame_width.min(canvas_width - left);
                let draw_height = frame_height.min(canvas_height - top);
                let rows = if local_packed & 0x40 != 0 {
                    interlaced_rows(frame_height)?
                } else {
                    (0..frame_height).collect()
                };
                previous_pixels.clear();
                if disposal == 3 {
                    previous_pixels = Vec::with_capacity(draw_width * draw_height);
                    for y in 0..draw_height {
                        for x in 0..draw_width {
                            let index = (top + y).checked_mul(canvas_width)? + left + x;
                            previous_pixels.push(canvas[index]);
                        }
                    }
                }
                for (y, source_row) in rows.iter().take(draw_height).enumerate() {
                    let source_row = *source_row * frame_width;
                    for x in 0..draw_width {
                        let index = indices[source_row + x] as usize;
                        if transparent == Some(index as u8) {
                            continue;
                        }
                        let Some(color) = table.get(index) else {
                            continue;
                        };
                        let target = (top + y).checked_mul(canvas_width)? + left + x;
                        canvas[target] = [color[0], color[1], color[2], 255];
                    }
                }
                frames.push(GifFrame {
                    image: LoadedImage {
                        width: canvas_width,
                        height: canvas_height,
                        pixels: canvas.clone(),
                    },
                    delay_ms: if delay == 0 { 100 } else { delay * 10 },
                });
                previous_rect = Some((left, top, draw_width, draw_height));
                pending_disposal = disposal;
            }
            0x3b => break,
            _ => return None,
        }
    }
    if frames.is_empty() {
        None
    } else {
        Some(frames)
    }
}
