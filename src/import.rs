use std::cell::RefCell;
use std::rc::Rc;

use ab_glyph::FontVec;
use mlua::{Error, FromLua, Function, Lua, MultiValue, Table, Value, Variadic};

use crate::{
    AudioKind, BitmapFont, Draw, SoundHandle, TtfFont, asset_name_from_path, import_bool,
    import_int, import_named, import_palette, import_values, load_image, number_f64, parse_midi,
    parse_notes, parse_sprite, register_image_sprite_data, runtime, sync_tilemap_bodies, tile_rows,
};

struct FileImport {
    name: String,
    path: String,
    opts: Option<Table>,
}

fn required_string(lua: &Lua, value: &Value, method: &str, label: &str) -> mlua::Result<String> {
    let text = String::from_lua(value.clone(), lua)
        .map_err(|_| Error::RuntimeError(format!("{method}: {label} must be a string")))?;
    if text.is_empty() {
        return runtime(format!("{method}: {label} must not be empty"));
    }
    Ok(text)
}

fn usage<T>(method: &str) -> mlua::Result<T> {
    runtime(format!(
        "{method} expects path, [opts] or name, path, [opts]"
    ))
}

fn path_only(lua: &Lua, method: &str, value: &Value) -> mlua::Result<FileImport> {
    let path = required_string(lua, value, method, "path")?;
    let name = asset_name_from_path(&path).ok_or_else(|| {
        Error::RuntimeError(format!(
            "{method}: cannot derive asset name from '{}'",
            path
        ))
    })?;
    Ok(FileImport {
        name,
        path,
        opts: None,
    })
}

fn parse_file_args(lua: &Lua, method: &str, args: Vec<Value>) -> mlua::Result<FileImport> {
    match args.as_slice() {
        [path] => path_only(lua, method, path),
        [first, second] => {
            if second.is_nil() {
                path_only(lua, method, first)
            } else if let Some(opts) = second.as_table() {
                let mut import = path_only(lua, method, first)?;
                import.opts = Some(opts.clone());
                Ok(import)
            } else if second.as_string().is_some() {
                Ok(FileImport {
                    name: required_string(lua, first, method, "name")?,
                    path: required_string(lua, second, method, "path")?,
                    opts: None,
                })
            } else {
                usage(method)
            }
        }
        [name, path, opts] => {
            let opts = match opts {
                Value::Nil => None,
                Value::Table(table) => Some(table.clone()),
                _ => return usage(method),
            };
            Ok(FileImport {
                name: required_string(lua, name, method, "name")?,
                path: required_string(lua, path, method, "path")?,
                opts,
            })
        }
        _ => usage(method),
    }
}

fn positive_int(
    value: Option<Value>,
    default: i64,
    method: &str,
    label: &str,
) -> mlua::Result<i64> {
    let Some(value) = value else {
        return Ok(default);
    };
    let number = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{method}: {label} must be a number")))?;
    if !number.is_finite() || number <= 0.0 {
        return runtime(format!("{method}: {label} must be positive"));
    }
    Ok(number as i64)
}

fn import_image(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    args: Vec<Value>,
) -> mlua::Result<MultiValue> {
    let method = "draw.import.image";
    let import = parse_file_args(lua, method, args)?;
    let values = import_values(import.opts.as_ref())?;
    let named = |key: &str, index: usize| {
        import_named(import.opts.as_ref(), key).or_else(|| values.get(index).cloned())
    };
    let image = load_image(&import.path)
        .ok_or_else(|| Error::RuntimeError(format!("{method}: cannot load '{}'", import.path)))?;
    let max_colors = named("maxcolors", 0)
        .and_then(|value| number_f64(&value))
        .unwrap_or(256.0);
    if !max_colors.is_finite() || max_colors < 1.0 {
        return runtime(format!("{method}: maxcolors must be positive"));
    }
    let alpha = import_bool(named("alpha", 1).as_ref(), true);
    let palette_colors = {
        let draw = state.borrow();
        import_palette(&draw, named("palette", 2).as_ref())?
    };
    let mut draw = state.borrow_mut();
    let Some((index, _, _)) = register_image_sprite_data(
        &mut draw,
        &import.name,
        &image,
        max_colors as usize,
        alpha,
        Some(&palette_colors),
    ) else {
        return runtime(format!("{method}: too many sprites"));
    };
    Ok(MultiValue::from_vec(vec![Value::Integer(index as i64)]))
}

fn import_sprite(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    args: Vec<Value>,
) -> mlua::Result<MultiValue> {
    let method = "draw.import.sprite";
    if !(2..=3).contains(&args.len()) {
        return runtime(format!(
            "{method} expects name, rows, [palette] or name, {{rows=..., palette=...}}"
        ));
    }
    let name = required_string(lua, &args[0], method, "name")?;
    let (rows, palette, opts) = if let Some(table) = args[1].as_table() {
        if import_named(Some(table), "rows").is_some() {
            (
                import_named(Some(table), "rows").unwrap_or(Value::Nil),
                import_named(Some(table), "palette").or_else(|| args.get(2).cloned()),
                Some(table.clone()),
            )
        } else {
            (args[1].clone(), args.get(2).cloned(), None)
        }
    } else {
        (args[1].clone(), args.get(2).cloned(), None)
    };
    let values = import_values(opts.as_ref())?;
    let palette = palette
        .or_else(|| import_named(opts.as_ref(), "palette").or_else(|| values.get(2).cloned()));
    let parsed = {
        let draw = state.borrow();
        parse_sprite(&draw, rows, palette)?
    };
    let mut draw = state.borrow_mut();
    let index = match draw.sprite_order.iter().position(|old| old == &name) {
        Some(index) => index,
        None => {
            draw.sprite_order.push(name.clone());
            draw.sprite_order.len() - 1
        }
    };
    draw.sprites.insert(name, parsed);
    Ok(MultiValue::from_vec(vec![Value::Integer(index as i64)]))
}

fn import_font(lua: &Lua, state: &Rc<RefCell<Draw>>, args: Vec<Value>) -> mlua::Result<MultiValue> {
    let method = "draw.import.font";
    let import = parse_file_args(lua, method, args)?;
    let values = import_values(import.opts.as_ref())?;
    let named = |key: &str, index: usize| {
        import_named(import.opts.as_ref(), key).or_else(|| values.get(index).cloned())
    };
    let image = load_image(&import.path)
        .ok_or_else(|| Error::RuntimeError(format!("{method}: cannot load '{}'", import.path)))?;
    let palette_colors = {
        let draw = state.borrow();
        import_palette(&draw, named("palette", 4).as_ref())?
    };
    let cell_width = positive_int(named("cellw", 0), 8, method, "cellw")? as usize;
    let cell_height = positive_int(named("cellh", 1), 8, method, "cellh")? as usize;
    let first = import_int(named("first", 2).as_ref(), 32).clamp(0, 255) as u8;
    let scale = positive_int(named("scale", 3), 1, method, "scale")? as usize;
    let mut draw = state.borrow_mut();
    let Some((index, _, _)) = register_image_sprite_data(
        &mut draw,
        &import.name,
        &image,
        256,
        true,
        Some(&palette_colors),
    ) else {
        return runtime(format!("{method}: too many sprites"));
    };
    if !draw.bitmap_fonts.contains_key(&import.name) {
        draw.bitmap_order.push(import.name.clone());
    }
    draw.bitmap_fonts.insert(
        import.name.clone(),
        BitmapFont {
            sprite: import.name,
            cell_width,
            cell_height,
            first,
            scale,
        },
    );
    Ok(MultiValue::from_vec(vec![Value::Integer(index as i64)]))
}

fn import_ttf(lua: &Lua, state: &Rc<RefCell<Draw>>, args: Vec<Value>) -> mlua::Result<MultiValue> {
    let method = "draw.import.ttf";
    let import = parse_file_args(lua, method, args)?;
    let values = import_values(import.opts.as_ref())?;
    let named = |key: &str, index: usize| {
        import_named(import.opts.as_ref(), key).or_else(|| values.get(index).cloned())
    };
    let size = named("ptsize", 0)
        .or_else(|| named("size", 0))
        .and_then(|value| number_f64(&value))
        .unwrap_or(24.0);
    if !size.is_finite() || size <= 0.0 {
        return runtime(format!("{method}: font size must be positive"));
    }
    let bytes = std::fs::read(&import.path)
        .map_err(|_| Error::RuntimeError(format!("{method}: cannot open '{}'", import.path)))?;
    let font = FontVec::try_from_vec(bytes)
        .map_err(|_| Error::RuntimeError(format!("{method}: invalid font '{}'", import.path)))?;
    let style_raw = named("style", 1)
        .and_then(|value| {
            value
                .as_string()
                .and_then(|text| text.to_str().ok().map(|text| text.to_string()))
        })
        .unwrap_or_else(|| "normal".to_string());
    let normalized_style = style_raw.to_ascii_lowercase().replace(['_', ' ', '-'], "");
    let style = match normalized_style.as_str() {
        "normal" | "regular" => "normal",
        "bold" => "bold",
        "italic" | "oblique" => "italic",
        "bolditalic" | "italicbold" | "boldoblique" => "bold italic",
        _ => return runtime(format!("{method}: style '{}' is not supported", style_raw)),
    }
    .to_string();
    let outline = named("outline", 2)
        .and_then(|value| number_f64(&value))
        .unwrap_or(0.0);
    if !outline.is_finite() || !(0.0..=32.0).contains(&outline) {
        return runtime(format!("{method}: outline must be 0..32"));
    }
    let mut draw = state.borrow_mut();
    let index = draw.next_id;
    draw.next_id += 1;
    draw.ids.insert(index, import.name.clone());
    if !draw.ttf_fonts.contains_key(&import.name) {
        draw.ttf_order.push(import.name.clone());
    }
    draw.ttf_fonts.insert(
        import.name,
        TtfFont {
            font,
            size: size as f32,
            style,
            outline: outline as f32,
        },
    );
    Ok(MultiValue::from_vec(vec![Value::Integer(index as i64)]))
}

fn import_audio(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    args: Vec<Value>,
) -> mlua::Result<MultiValue> {
    let method = "draw.import.audio";
    let import = parse_file_args(lua, method, args)?;
    let name = import.name.clone();
    let values = import_values(import.opts.as_ref())?;
    let named = |key: &str, index: usize| {
        import_named(import.opts.as_ref(), key).or_else(|| values.get(index).cloned())
    };
    let mode = match named("mode", 0) {
        Some(value) => value
            .as_string()
            .and_then(|text| text.to_str().ok())
            .map(|text| text.to_ascii_lowercase())
            .ok_or_else(|| Error::RuntimeError(format!("{method}: mode must be a string")))?,
        None => "sound".to_string(),
    };
    let kind = match mode.as_str() {
        "sound" => AudioKind::Sound,
        "sample" => AudioKind::Sample,
        "music" => AudioKind::Music,
        _ => {
            return runtime(format!(
                "{method}: unknown mode '{}'; use sound, sample or music",
                mode
            ));
        }
    };
    {
        let mut draw = state.borrow_mut();
        let loaded = match kind {
            AudioKind::Sample => draw.audio_extra.sample(&import.name, &import.path),
            AudioKind::Music => draw.audio_extra.music(&import.name, &import.path),
            AudioKind::Sound => draw.audio_extra.sound(&import.name, &import.path),
        };
        if !loaded {
            return runtime(format!("{method}: cannot open '{}'", import.path));
        }
        let id = draw.next_id;
        draw.next_id += 1;
        draw.ids.insert(id, import.name.clone());
    }
    Ok(MultiValue::from_vec(vec![Value::UserData(
        lua.create_userdata(SoundHandle {
            state: state.clone(),
            name,
            kind,
        })?,
    )]))
}

fn import_midi(lua: &Lua, state: &Rc<RefCell<Draw>>, args: Vec<Value>) -> mlua::Result<MultiValue> {
    let method = "draw.import.midi";
    let import = parse_file_args(lua, method, args)?;
    let Some((notes, speed)) = parse_midi(&import.path) else {
        return runtime(format!("{method}: cannot open '{}'", import.path));
    };
    let mut draw = state.borrow_mut();
    let index = draw.melodies.len();
    draw.melodies.insert(import.name.clone(), notes);
    draw.midi_speeds.insert(import.name, speed);
    Ok(MultiValue::from_vec(vec![
        Value::Integer(index as i64),
        Value::Number(speed),
    ]))
}

fn import_melody(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    args: Vec<Value>,
) -> mlua::Result<MultiValue> {
    let method = "draw.import.melody";
    if args.len() != 2 {
        return runtime(format!(
            "{method} expects name, notes or name, {{notes=...}}"
        ));
    }
    let name = required_string(lua, &args[0], method, "name")?;
    let notes_value = if let Some(table) = args[1].as_table() {
        import_named(Some(table), "notes").unwrap_or_else(|| args[1].clone())
    } else {
        args[1].clone()
    };
    let notes = parse_notes(notes_value)?;
    let count = notes.len();
    state.borrow_mut().melodies.insert(name, notes);
    Ok(MultiValue::from_vec(vec![Value::Integer(count as i64)]))
}

fn import_tilemap(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    args: Vec<Value>,
) -> mlua::Result<MultiValue> {
    let method = "draw.import.tilemap";
    if args.len() != 2 {
        return runtime(format!("{method} expects name, opts"));
    }
    let name = required_string(lua, &args[0], method, "name")?;
    let Some(opts) = args[1].as_table() else {
        return runtime(format!("{method}: opts must be a table"));
    };
    let values = import_values(Some(opts))?;
    let named = |key: &str, index: usize| {
        import_named(Some(opts), key).or_else(|| values.get(index).cloned())
    };
    let rows_value = named("rows", 0)
        .ok_or_else(|| Error::RuntimeError(format!("{method}: tilemap rows are required")))?;
    let rows = tile_rows(&rows_value)?;
    let tiles_value = named("tiles", 1)
        .ok_or_else(|| Error::RuntimeError(format!("{method}: tilemap tiles are required")))?;
    let tiles_table = tiles_value
        .as_table()
        .ok_or_else(|| Error::RuntimeError(format!("{method}: tiles must be a table")))?;
    let mut tiles = Vec::new();
    for tile in tiles_table.clone().sequence_values::<Value>() {
        tiles.push(String::from_lua(tile?, lua)?);
    }
    let size = import_int(named("size", 2).as_ref(), 0);
    if size < 1 {
        return runtime(format!("{method}: tilemap size must be positive"));
    }
    let mut solid_all = false;
    let mut solid = Vec::new();
    if let Some(value) = named("solid", 3) {
        if let Some(flag) = value.as_boolean() {
            solid_all = flag;
        } else if let Some(table) = value.as_table() {
            for entry in table.clone().sequence_values::<Value>() {
                solid.push(entry?.as_integer().ok_or_else(|| {
                    Error::RuntimeError(format!("{method}: solid entries must be tile indices"))
                })? as i32);
            }
        } else {
            return runtime(format!("{method}: solid must be a boolean or table"));
        }
    }
    let mut draw = state.borrow_mut();
    let index = draw
        .tilemaps
        .register(name.clone(), rows, tiles, size as i32);
    if let Some(map) = draw.tilemaps.get_mut(&name) {
        map.solid_all = solid_all;
        map.solid = solid;
    }
    sync_tilemap_bodies(&mut draw, &name);
    Ok(MultiValue::from_vec(vec![Value::Integer(
        index.saturating_sub(1) as i64,
    )]))
}

fn import_gif(lua: &Lua, frames: &Function, args: Vec<Value>) -> mlua::Result<MultiValue> {
    let method = "draw.import.gif";
    let import = parse_file_args(lua, method, args)?;
    let name = Value::String(lua.create_string(&import.name)?);
    let path = Value::String(lua.create_string(&import.path)?);
    let mut forwarded = vec![name, path];
    if let Some(opts) = import.opts {
        forwarded.push(Value::Table(opts));
    }
    frames.call::<MultiValue>(MultiValue::from_vec(forwarded))
}

pub(crate) fn register(
    lua: &Lua,
    module: &Table,
    state: &Rc<RefCell<Draw>>,
    frames: &Function,
) -> mlua::Result<()> {
    let import = lua.create_table()?;

    {
        let state = state.clone();
        import.set(
            "image",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_image(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "sprite",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_sprite(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "font",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_font(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "ttf",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_ttf(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "audio",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_audio(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "midi",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_midi(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "melody",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_melody(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let state = state.clone();
        import.set(
            "tilemap",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_tilemap(lua, &state, args.into_iter().collect())
            })?,
        )?;
    }
    {
        let frames = frames.clone();
        import.set(
            "gif",
            lua.create_function(move |lua, args: Variadic<Value>| {
                import_gif(lua, &frames, args.into_iter().collect())
            })?,
        )?;
    }

    let meta = lua.create_table()?;
    meta.set(
        "__call",
        lua.create_function(|_, _: MultiValue| {
            runtime::<()>(
                "draw.import is a namespace; use draw.import.image, .sprite, .font, .ttf, .audio, .midi, .melody, .tilemap or .gif",
            )
        })?,
    )?;
    import.set_metatable(Some(meta))?;
    module.set("import", import)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_file_args_supports_legacy_and_named_forms() {
        let lua = Lua::new();
        let path = Value::String(lua.create_string("assets/Inter.ttf").unwrap());
        let parsed = parse_file_args(&lua, "draw.import.ttf", vec![path.clone()]).unwrap();
        assert_eq!(parsed.name, "Inter");
        assert_eq!(parsed.path, "assets/Inter.ttf");
        assert!(parsed.opts.is_none());

        let opts = lua.create_table().unwrap();
        opts.set("size", 32.0).unwrap();
        let parsed = parse_file_args(
            &lua,
            "draw.import.ttf",
            vec![
                Value::String(lua.create_string("ui").unwrap()),
                path.clone(),
                Value::Table(opts),
            ],
        )
        .unwrap();
        assert_eq!(parsed.name, "ui");
        assert_eq!(parsed.path, "assets/Inter.ttf");
        assert!(parsed.opts.is_some());

        let parsed = parse_file_args(
            &lua,
            "draw.import.ttf",
            vec![
                Value::String(lua.create_string("ui").unwrap()),
                path.clone(),
            ],
        )
        .unwrap();
        assert_eq!(parsed.name, "ui");
        assert!(parsed.opts.is_none());

        assert!(parse_file_args(&lua, "draw.import.ttf", vec![]).is_err());
        assert!(
            parse_file_args(
                &lua,
                "draw.import.ttf",
                vec![Value::Table(lua.create_table().unwrap())]
            )
            .is_err()
        );
        assert!(
            parse_file_args(
                &lua,
                "draw.import.ttf",
                vec![path, Value::Integer(1), Value::Integer(2)]
            )
            .is_err()
        );
    }

    #[test]
    fn positive_int_validates_input() {
        let lua = Lua::new();
        assert_eq!(
            positive_int(None, 8, "draw.import.font", "count").unwrap(),
            8
        );
        assert_eq!(
            positive_int(Some(Value::Number(3.7)), 8, "draw.import.font", "count").unwrap(),
            3
        );
        assert!(
            positive_int(Some(Value::Number(0.0)), 8, "draw.import.font", "count")
                .unwrap_err()
                .to_string()
                .contains("must be positive")
        );
        assert!(
            positive_int(
                Some(Value::String(lua.create_string("bad").unwrap())),
                8,
                "draw.import.font",
                "count"
            )
            .is_err()
        );
    }
}
