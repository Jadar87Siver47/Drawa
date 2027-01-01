#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

fn pixel_len(width: usize, height: usize) -> usize {
    width.saturating_mul(height).saturating_mul(4)
}

fn color_to_rgba(color: [f32; 4]) -> [u8; 4] {
    [
        (color[0] * 255.0).round() as u8,
        (color[1] * 255.0).round() as u8,
        (color[2] * 255.0).round() as u8,
        (color[3] * 255.0).round() as u8,
    ]
}

impl Canvas {
    pub fn new(width: usize, height: usize, color: [f32; 4]) -> Self {
        let rgba = color_to_rgba(color);
        let mut pixels = vec![0; pixel_len(width, height)];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&rgba);
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Canvases {
    pub items: Vec<Option<Canvas>>,
    pub active: usize,
}

impl Canvases {
    pub fn new() -> Self {
        Self {
            items: vec![None],
            active: 0,
        }
    }

    pub fn create(&mut self, width: usize, height: usize, color: [f32; 4]) -> usize {
        let canvas = Canvas::new(width, height, color);
        self.items.push(Some(canvas));
        self.items.len() - 1
    }

    pub fn get(&self, id: usize) -> Option<&Canvas> {
        self.items.get(id)?.as_ref()
    }

    pub fn get_mut(&mut self, id: usize) -> Option<&mut Canvas> {
        self.items.get_mut(id)?.as_mut()
    }

    pub fn remove(&mut self, id: usize) -> bool {
        if id == 0 || id >= self.items.len() || self.items[id].is_none() {
            return false;
        }
        self.items[id] = None;
        if self.active == id {
            self.active = 0;
        }
        true
    }

    pub fn count(&self) -> usize {
        self.items.iter().skip(1).flatten().count()
    }

    pub fn set_active(&mut self, id: usize) -> bool {
        if id == 0 {
            self.active = 0;
            return true;
        }
        if self.get(id).is_some() {
            self.active = id;
            return true;
        }
        false
    }

    pub fn active_id(&self) -> usize {
        self.active
    }

    pub fn clear_target(
        &mut self,
        width: usize,
        height: usize,
        window_pixels: &mut [u8],
        color: [f32; 4],
    ) {
        let rgba = color_to_rgba(color);
        if self.active == 0 {
            let len = pixel_len(width, height).min(window_pixels.len());
            for pixel in window_pixels[..len].as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&rgba);
            }
            return;
        }
        if let Some(canvas) = self.get_mut(self.active) {
            if canvas.width != width || canvas.height != height {
                canvas.width = width;
                canvas.height = height;
                canvas.pixels.resize(pixel_len(width, height), 0);
            }
            for pixel in canvas.pixels.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&rgba);
            }
        }
    }

    pub fn size(&self, id: usize) -> Option<(usize, usize)> {
        self.get(id).map(|canvas| (canvas.width, canvas.height))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum GradientMode {
    Vertical,
    Horizontal,
    Diagonal,
    Radial,
}

impl GradientMode {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "vertical" | "0" => Some(Self::Vertical),
            "horizontal" | "1" => Some(Self::Horizontal),
            "diagonal" | "2" => Some(Self::Diagonal),
            "radial" | "3" => Some(Self::Radial),
            _ => None,
        }
    }
}

pub fn gradient_t(mode: GradientMode, x: usize, y: usize, width: usize, height: usize) -> f32 {
    let nx = if width > 1 {
        x as f64 / (width - 1) as f64
    } else {
        0.0
    };
    let ny = if height > 1 {
        y as f64 / (height - 1) as f64
    } else {
        0.0
    };
    let t = match mode {
        GradientMode::Vertical => ny,
        GradientMode::Horizontal => nx,
        GradientMode::Diagonal => (nx + ny) * 0.5,
        GradientMode::Radial => {
            let center_x = width.saturating_sub(1) as f64 * 0.5;
            let center_y = height.saturating_sub(1) as f64 * 0.5;
            let dx = x as f64 - center_x;
            let dy = y as f64 - center_y;
            let radius = (center_x * center_x + center_y * center_y).sqrt().max(1.0);
            (dx * dx + dy * dy).sqrt() / radius
        }
    };
    t.clamp(0.0, 1.0) as f32
}

pub fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0) as f64;
    [
        (a[0] as f64 * (1.0 - t) + b[0] as f64 * t).round() as u8,
        (a[1] as f64 * (1.0 - t) + b[1] as f64 * t).round() as u8,
        (a[2] as f64 * (1.0 - t) + b[2] as f64 * t).round() as u8,
    ]
}

#[derive(Debug, Clone)]
pub struct TerminalCell {
    pub text: String,
    pub color: [u8; 3],
}

impl TerminalCell {
    fn blank(color: [u8; 3]) -> Self {
        Self {
            text: " ".to_string(),
            color,
        }
    }

    fn is_blank(&self) -> bool {
        self.text == " "
    }
}

#[derive(Debug, Clone, Default)]
struct TerminalInput {
    #[cfg(unix)]
    saved: Option<libc::termios>,
}

impl TerminalInput {
    fn activate(&mut self) {
        #[cfg(unix)]
        {
            if self.saved.is_some() {
                return;
            }
            unsafe {
                let mut term: libc::termios = std::mem::zeroed();
                if libc::tcgetattr(libc::STDIN_FILENO, &mut term) != 0 {
                    return;
                }
                let original = term;
                term.c_lflag &= !(libc::ECHO | libc::ICANON);
                term.c_cc[libc::VMIN] = 0;
                term.c_cc[libc::VTIME] = 0;
                if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &term) == 0 {
                    libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH);
                    self.saved = Some(original);
                }
            }
        }
    }

    fn restore(&mut self) {
        #[cfg(unix)]
        {
            if let Some(saved) = self.saved.take() {
                unsafe {
                    libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH);
                    libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &saved);
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Terminal {
    width: usize,
    height: usize,
    cells: Vec<TerminalCell>,
    last: Vec<TerminalCell>,
    screen_active: bool,
    full_redraw: bool,
    dirty: bool,
    input: TerminalInput,
}

impl Terminal {
    pub fn new(width: usize, height: usize, color: [u8; 3]) -> Self {
        let blank = TerminalCell::blank(color);
        Self {
            width,
            height,
            cells: vec![blank.clone(); width.saturating_mul(height)],
            last: vec![blank; width.saturating_mul(height)],
            screen_active: false,
            full_redraw: true,
            dirty: false,
            input: TerminalInput::default(),
        }
    }

    pub fn resize(&mut self, width: usize, height: usize, color: [u8; 3]) {
        let blank = TerminalCell::blank(color);
        self.width = width;
        self.height = height;
        self.cells = vec![blank.clone(); width.saturating_mul(height)];
        self.last = vec![blank; width.saturating_mul(height)];
        self.full_redraw = true;
        self.dirty = true;
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    fn index(&self, x: i64, y: i64) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return None;
        }
        Some(y as usize * self.width + x as usize)
    }

    pub fn set(&mut self, x: i64, y: i64, text: &str, color: [u8; 3]) -> bool {
        let Some(index) = self.index(x, y) else {
            return false;
        };
        let cell = &mut self.cells[index];
        if cell.text != text || cell.color != color {
            cell.text.clear();
            cell.text.push_str(text);
            cell.color = color;
            self.dirty = true;
        }
        true
    }

    pub fn get(&self, x: i64, y: i64) -> Option<(&str, [u8; 3])> {
        let index = self.index(x, y)?;
        let cell = &self.cells[index];
        Some((cell.text.as_str(), cell.color))
    }

    pub fn clear(&mut self, color: [u8; 3]) {
        let blank = TerminalCell::blank(color);
        for cell in &mut self.cells {
            *cell = blank.clone();
        }
        self.dirty = true;
    }

    fn write_positioned<W: Write>(
        out: &mut W,
        x: usize,
        y: usize,
        cell: &TerminalCell,
    ) -> std::io::Result<()> {
        write!(out, "\x1b[{};{}H", y + 1, x + 1)?;
        if cell.is_blank() {
            write!(out, "\x1b[0m ")?;
        } else {
            write!(
                out,
                "\x1b[38;2;{};{};{}m{}",
                cell.color[0], cell.color[1], cell.color[2], cell.text
            )?;
        }
        Ok(())
    }

    pub fn present(&mut self) -> bool {
        if !self.dirty && self.screen_active {
            return true;
        }
        let mut frame = Vec::with_capacity(256 + self.width.saturating_mul(self.height) * 8);
        let mut result = Ok(());
        if !self.screen_active {
            self.input.activate();
            result = write!(frame, "\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H");
            if result.is_ok() {
                self.screen_active = true;
                self.full_redraw = true;
            }
        }
        if result.is_ok() && self.full_redraw {
            result = write!(frame, "\x1b[2J\x1b[H");
            if result.is_ok() {
                for y in 0..self.height {
                    if result.is_err() {
                        break;
                    }
                    result = write!(frame, "\x1b[{};1H", y + 1);
                    for x in 0..self.width {
                        if result.is_err() {
                            break;
                        }
                        let cell = &self.cells[y * self.width + x];
                        result = if cell.is_blank() {
                            write!(frame, " ")
                        } else {
                            write!(
                                frame,
                                "\x1b[38;2;{};{};{}m{}",
                                cell.color[0], cell.color[1], cell.color[2], cell.text
                            )
                        };
                    }
                }
            }
        } else if result.is_ok() {
            for y in 0..self.height {
                if result.is_err() {
                    break;
                }
                for x in 0..self.width {
                    if result.is_err() {
                        break;
                    }
                    let index = y * self.width + x;
                    if self.cells[index].text != self.last[index].text
                        || self.cells[index].color != self.last[index].color
                    {
                        result = Self::write_positioned(&mut frame, x, y, &self.cells[index]);
                    }
                }
            }
        }
        if result.is_ok() {
            result = write!(frame, "\x1b[0m");
        }
        if result.is_err() {
            return false;
        }
        let mut out = std::io::stdout().lock();
        if out.write_all(&frame).and_then(|_| out.flush()).is_err() {
            return false;
        }
        self.last.clone_from(&self.cells);
        self.full_redraw = false;
        self.dirty = false;
        true
    }

    pub fn stop(&mut self) -> bool {
        if !self.screen_active {
            self.input.restore();
            self.dirty = false;
            return true;
        }
        let mut out = std::io::stdout().lock();
        let result = write!(out, "\x1b[0m\x1b[?25h\x1b[?1049l").and_then(|_| out.flush());
        self.input.restore();
        self.screen_active = false;
        self.dirty = false;
        result.is_ok()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.input.restore();
    }
}

#[derive(Debug, Clone)]
pub struct Animation {
    pub name: String,
    pub frames: Vec<String>,
    pub fps: f64,
    pub started: Instant,
}

#[derive(Debug, Clone)]
pub struct Animations {
    pub map: HashMap<String, Animation>,
    pub order: Vec<String>,
}

impl Animations {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn register(&mut self, name: impl Into<String>, frames: Vec<String>, fps: f64) -> usize {
        let name = name.into();
        if !self.map.contains_key(&name) {
            self.order.push(name.clone());
        }
        let animation = Animation {
            name: name.clone(),
            frames,
            fps,
            started: Instant::now(),
        };
        let index = self.order.iter().position(|entry| entry == &name).unwrap() + 1;
        self.map.insert(name, animation);
        index
    }

    pub fn frame(&self, name: &str, now: Instant) -> Option<&str> {
        let animation = self.map.get(name)?;
        if animation.frames.is_empty() {
            return None;
        }
        let elapsed = now
            .saturating_duration_since(animation.started)
            .as_secs_f64();
        let index = if animation.fps > 0.0 {
            ((elapsed * animation.fps) as usize) % animation.frames.len()
        } else {
            0
        };
        Some(animation.frames[index].as_str())
    }

    pub fn count(&self) -> usize {
        self.map.len()
    }

    pub fn remove(&mut self, name: &str) -> bool {
        if self.map.remove(name).is_some() {
            self.order.retain(|item| item != name);
            true
        } else {
            false
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|name| self.map.contains_key(name.as_str()))
            .cloned()
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: [f32; 4],
    pub size: f64,
    pub gravity: f64,
    pub drag: f64,
}

#[derive(Debug, Clone)]
pub struct Particles {
    pub items: Vec<Particle>,
}

impl Particles {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        x: f64,
        y: f64,
        vx: f64,
        vy: f64,
        life: f64,
        color: [f32; 4],
        size: f64,
        gravity: f64,
        drag: f64,
    ) -> usize {
        let id = self.items.len();
        self.items.push(Particle {
            x,
            y,
            vx,
            vy,
            life,
            max_life: life,
            color,
            size,
            gravity,
            drag,
        });
        id
    }

    pub fn update(&mut self, dt: f64) -> usize {
        for particle in &mut self.items {
            let damping = (1.0 - particle.drag * dt).max(0.0);
            particle.vx *= damping;
            particle.vy = (particle.vy + particle.gravity * dt) * damping;
            particle.x += particle.vx * dt;
            particle.y += particle.vy * dt;
            particle.life -= dt;
        }
        self.items.retain(|particle| particle.life > 0.0);
        self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Particle> {
        self.items.iter()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    QuadIn,
    QuadOut,
    QuadInOut,
    CubicOut,
    SineInOut,
    BackOut,
    ElasticOut,
}

impl From<&str> for Easing {
    fn from(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "quadin" => Self::QuadIn,
            "quadout" => Self::QuadOut,
            "quadinout" => Self::QuadInOut,
            "cubicout" => Self::CubicOut,
            "sineinout" => Self::SineInOut,
            "backout" => Self::BackOut,
            "elasticout" => Self::ElasticOut,
            _ => Self::Linear,
        }
    }
}

impl From<String> for Easing {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl From<&String> for Easing {
    fn from(value: &String) -> Self {
        Self::from(value.as_str())
    }
}

impl Easing {
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::QuadIn => t * t,
            Self::QuadOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::QuadInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0) * (-2.0 * t + 2.0) / 2.0
                }
            }
            Self::CubicOut => 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t),
            Self::SineInOut => -(std::f64::consts::PI * t).cos() / 2.0 + 0.5,
            Self::BackOut => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                let u = t - 1.0;
                1.0 + c3 * u * u * u + c1 * u * u
            }
            Self::ElasticOut => {
                if t == 0.0 {
                    0.0
                } else if t == 1.0 {
                    1.0
                } else {
                    let c4 = (2.0 * std::f64::consts::PI) / 3.0;
                    2.0_f64.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tween {
    pub from: f64,
    pub to: f64,
    pub duration: f64,
    pub delay: f64,
    pub elapsed: f64,
    pub easing: Easing,
}

#[derive(Debug, Clone)]
pub struct Tweens {
    pub items: Vec<Option<Tween>>,
}

impl Tweens {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn create<E: Into<Easing>>(
        &mut self,
        from: f64,
        to: f64,
        duration: f64,
        easing: E,
        delay: f64,
    ) -> usize {
        let tween = Tween {
            from,
            to,
            duration,
            delay,
            elapsed: 0.0,
            easing: easing.into(),
        };
        if let Some(id) = self.items.iter().position(Option::is_none) {
            self.items[id] = Some(tween);
            return id;
        }
        self.items.push(Some(tween));
        self.items.len() - 1
    }

    pub fn value(&self, id: usize) -> Option<(f64, bool)> {
        let tween = self.items.get(id)?.as_ref()?;
        let local = tween.elapsed - tween.delay;
        if local <= 0.0 {
            return Some((tween.from, false));
        }
        let done = tween.duration <= 0.0 || local >= tween.duration;
        let t = if tween.duration <= 0.0 {
            1.0
        } else {
            (local / tween.duration).clamp(0.0, 1.0)
        };
        let value = tween.from + (tween.to - tween.from) * tween.easing.apply(t);
        Some((value, done))
    }

    pub fn update(&mut self, dt: f64) -> usize {
        let mut active = 0;
        for tween in self.items.iter_mut().flatten() {
            tween.elapsed += dt;
            if tween.elapsed < tween.delay + tween.duration {
                active += 1;
            }
        }
        active
    }

    pub fn remove(&mut self, id: usize) -> bool {
        if id < self.items.len() && self.items[id].is_some() {
            self.items[id] = None;
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn count(&self) -> usize {
        self.items.iter().flatten().count()
    }
}

#[derive(Debug, Clone)]
pub struct TileMap {
    pub name: String,
    pub rows: Vec<Vec<i32>>,
    pub tiles: Vec<String>,
    pub size: i32,
    pub solid_all: bool,
    pub solid: Vec<i32>,
    pub body_ids: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct TileMaps {
    pub map: HashMap<String, TileMap>,
    pub order: Vec<String>,
}

impl TileMaps {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn register(
        &mut self,
        name: impl Into<String>,
        rows: Vec<Vec<i32>>,
        tiles: Vec<String>,
        size: i32,
    ) -> usize {
        let name = name.into();
        if !self.map.contains_key(&name) {
            self.order.push(name.clone());
        }
        let tilemap = TileMap {
            name: name.clone(),
            rows,
            tiles,
            size,
            solid_all: false,
            solid: Vec::new(),
            body_ids: Vec::new(),
        };
        self.map.insert(name, tilemap);
        self.count()
    }

    pub fn remove(&mut self, name: &str) -> bool {
        if self.map.remove(name).is_some() {
            self.order.retain(|item| item != name);
            true
        } else {
            false
        }
    }

    pub fn count(&self) -> usize {
        self.map.len()
    }

    pub fn get(&self, name: &str) -> Option<&TileMap> {
        self.map.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut TileMap> {
        self.map.get_mut(name)
    }

    pub fn names(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|name| self.map.contains_key(name.as_str()))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn canvases_manage_active_selection_and_resize() {
        let mut canvases = Canvases::new();
        assert_eq!(canvases.active_id(), 0);
        assert_eq!(canvases.count(), 0);
        let first = canvases.create(2, 2, [1.0, 0.0, 0.0, 1.0]);
        let second = canvases.create(3, 2, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!((first, second), (1, 2));
        assert_eq!(canvases.count(), 2);
        assert_eq!(canvases.get(first).unwrap().pixels[..4], [255, 0, 0, 255]);
        assert!(canvases.set_active(second));
        assert!(!canvases.set_active(99));
        assert_eq!(canvases.active_id(), second);
        assert_eq!(canvases.size(second), Some((3, 2)));
        let mut window = vec![0u8; 2 * 2 * 4];
        canvases.clear_target(4, 1, &mut window, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(canvases.size(second), Some((4, 1)));
        assert_eq!(canvases.get(second).unwrap().pixels[..4], [0, 0, 255, 255]);
        assert!(canvases.remove(second));
        assert_eq!(canvases.active_id(), 0);
        assert!(!canvases.remove(0));
        assert!(!canvases.remove(second));
    }

    #[test]
    fn animations_register_one_based_and_advance() {
        let mut animations = Animations::new();
        assert_eq!(
            animations.register("walk", vec!["a".into(), "b".into()], 2.0),
            1
        );
        assert_eq!(animations.register("idle", vec!["i".into()], 0.0), 2);
        assert_eq!(
            animations.register("walk", vec!["a".into(), "b".into()], 4.0),
            1
        );
        assert_eq!(animations.count(), 2);
        assert_eq!(animations.names(), vec!["walk", "idle"]);
        let started = Instant::now();
        assert_eq!(animations.frame("walk", started), Some("a"));
        assert_eq!(
            animations.frame("walk", started + Duration::from_millis(400)),
            Some("b")
        );
        assert_eq!(
            animations.frame("idle", started + Duration::from_secs(10)),
            Some("i")
        );
        assert_eq!(animations.frame("missing", started), None);
        assert!(animations.remove("walk"));
        assert!(!animations.remove("walk"));
        assert_eq!(animations.names(), vec!["idle"]);
    }

    #[test]
    fn easings_and_tweens_respect_delay_and_removal() {
        assert_eq!(Easing::Linear.apply(-1.0), 0.0);
        assert_eq!(Easing::Linear.apply(2.0), 1.0);
        assert!((Easing::QuadOut.apply(0.5) - 0.75).abs() < 1e-9);
        assert_eq!(Easing::ElasticOut.apply(0.0), 0.0);
        assert_eq!(Easing::ElasticOut.apply(1.0), 1.0);
        let mut tweens = Tweens::new();
        let id = tweens.create(0.0, 10.0, 1.0, Easing::Linear, 0.5);
        assert_eq!(tweens.value(id), Some((0.0, false)));
        assert_eq!(tweens.update(0.25), 1);
        assert_eq!(tweens.value(id), Some((0.0, false)));
        assert_eq!(tweens.update(0.5), 1);
        assert_eq!(tweens.value(id), Some((2.5, false)));
        assert_eq!(tweens.update(0.75), 0);
        assert_eq!(tweens.value(id), Some((10.0, true)));
        assert_eq!(tweens.count(), 1);
        assert!(tweens.remove(id));
        assert!(!tweens.remove(id));
        assert_eq!(tweens.value(id), None);
    }
}

#[derive(Debug, Clone)]
pub struct Timer {
    pub id: usize,
    pub name: String,
    pub remaining: f64,
    pub interval: Option<f64>,
    pub repeat: bool,
    pub paused: bool,
}

#[derive(Debug, Clone)]
pub struct Timers {
    pub items: Vec<Timer>,
    pub next_id: usize,
    pub speed: f64,
}

const MAX_FIRES_PER_TIMER: usize = 32;

impl Default for Timers {
    fn default() -> Self {
        Self::new()
    }
}

impl Timers {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            next_id: 1,
            speed: 1.0,
        }
    }
    pub fn after(&mut self, seconds: f64, name: String) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Timer {
            id,
            name,
            remaining: seconds.max(0.0),
            interval: None,
            repeat: false,
            paused: false,
        });
        id
    }
    pub fn every(&mut self, seconds: f64, name: String) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let s = seconds.max(0.001);
        self.items.push(Timer {
            id,
            name,
            remaining: s,
            interval: Some(s),
            repeat: true,
            paused: false,
        });
        id
    }
    pub fn cancel(&mut self, id: usize) -> bool {
        let len = self.items.len();
        self.items.retain(|t| t.id != id);
        self.items.len() != len
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
    pub fn count(&self) -> usize {
        self.items.len()
    }
    pub fn ids(&self) -> Vec<usize> {
        self.items.iter().map(|t| t.id).collect()
    }
    pub fn get(&self, id: usize) -> Option<&Timer> {
        self.items.iter().find(|t| t.id == id)
    }
    pub fn get_mut(&mut self, id: usize) -> Option<&mut Timer> {
        self.items.iter_mut().find(|t| t.id == id)
    }
    pub fn pause(&mut self, id: usize) -> bool {
        if let Some(timer) = self.get_mut(id) {
            timer.paused = true;
            true
        } else {
            false
        }
    }
    pub fn resume(&mut self, id: usize) -> bool {
        if let Some(timer) = self.get_mut(id) {
            timer.paused = false;
            true
        } else {
            false
        }
    }
    pub fn set_remaining(&mut self, id: usize, seconds: f64) -> bool {
        if let Some(timer) = self.get_mut(id) {
            timer.remaining = seconds.max(0.0);
            true
        } else {
            false
        }
    }
    pub fn set_speed(&mut self, speed: f64) -> f64 {
        if speed.is_finite() {
            self.speed = speed.max(0.0);
        }
        self.speed
    }
    pub fn update(&mut self, dt: f64) -> Vec<(usize, String)> {
        let mut fired = Vec::new();
        if dt <= 0.0 || self.speed <= 0.0 {
            return fired;
        }
        let dt = dt * self.speed;
        let mut i = 0;
        while i < self.items.len() {
            let timer = &mut self.items[i];
            if timer.paused {
                i += 1;
                continue;
            }
            timer.remaining -= dt;
            if timer.remaining > 0.0 {
                i += 1;
                continue;
            }
            if !timer.repeat {
                fired.push((timer.id, timer.name.clone()));
                self.items.remove(i);
                continue;
            }
            let interval = timer.interval.unwrap_or(0.001).max(0.001);
            let mut bursts = 0;
            while timer.remaining <= 0.0 && bursts < MAX_FIRES_PER_TIMER {
                fired.push((timer.id, timer.name.clone()));
                timer.remaining += interval;
                bursts += 1;
            }
            if timer.remaining <= 0.0 {
                timer.remaining = interval;
            }
            i += 1;
        }
        fired
    }
}

#[derive(Debug, Clone)]
pub struct AutoClickConfig {
    pub delay: f64,
    pub interval: f64,
}

impl AutoClickConfig {
    pub fn new(delay: f64, interval: f64) -> Self {
        Self {
            delay: delay.max(0.0),
            interval: interval.max(0.01),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AutoClick {
    pub configs: HashMap<String, AutoClickConfig>,
    active: HashMap<String, f64>,
}

const MAX_AUTOCLICK_BURSTS: usize = 8;

impl AutoClick {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn configure(&mut self, name: String, config: Option<AutoClickConfig>) -> bool {
        match config {
            Some(config) => {
                self.active.remove(&name);
                self.configs.insert(name, config);
                true
            }
            None => {
                self.active.remove(&name);
                self.configs.remove(&name).is_some()
            }
        }
    }

    pub fn config(&self, name: &str) -> Option<&AutoClickConfig> {
        self.configs.get(name).or_else(|| self.configs.get("*"))
    }

    pub fn clear(&mut self) {
        self.configs.clear();
        self.active.clear();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        held_keys: &HashSet<String>,
        held_mouse: &HashSet<String>,
        pressed: &mut HashSet<String>,
        mouse_pressed: &mut HashSet<String>,
        events: &mut Vec<(String, i64, String)>,
        event_limit: usize,
    ) {
        if self.configs.is_empty() || dt <= 0.0 {
            self.active.clear();
            return;
        }
        let mut held: Vec<(String, bool)> = Vec::new();
        for name in held_keys {
            if self.configs.contains_key(name) || self.configs.contains_key("*") {
                held.push((name.clone(), false));
            }
        }
        for name in held_mouse {
            let mouse_name = format!("mouse:{name}");
            if self.configs.contains_key(&mouse_name) || self.configs.contains_key("*") {
                held.push((mouse_name, true));
            }
        }
        let mut active_now = HashSet::new();
        for (name, is_mouse) in held {
            let Some(config) = self.config(name.as_str()).cloned() else {
                continue;
            };
            active_now.insert(name.clone());
            let remaining = self.active.entry(name.clone()).or_insert(config.delay);
            *remaining -= dt;
            let mut bursts = 0;
            while *remaining <= 0.0 && bursts < MAX_AUTOCLICK_BURSTS {
                let raw = if is_mouse {
                    name.trim_start_matches("mouse:").to_string()
                } else {
                    name.clone()
                };
                if is_mouse {
                    mouse_pressed.insert(raw.clone());
                } else {
                    pressed.insert(raw.clone());
                }
                if event_limit > 0 {
                    if events.len() >= event_limit {
                        events.remove(0);
                    }
                    events.push(("autoclick".to_string(), 0, raw));
                }
                *remaining += config.interval;
                bursts += 1;
            }
            if *remaining <= 0.0 {
                *remaining = config.interval;
            }
        }
        self.active.retain(|name, _| active_now.contains(name));
    }
}

#[cfg(test)]
mod autoclick_tests {
    use super::*;

    #[test]
    fn autoclick_repeats_only_when_held() {
        let mut click = AutoClick::new();
        click.configure("space".into(), Some(AutoClickConfig::new(0.2, 0.1)));
        let mut held = HashSet::from(["space".to_string()]);
        let mouse = HashSet::new();
        let mut pressed = HashSet::new();
        let mut mouse_pressed = HashSet::new();
        let mut events = Vec::new();
        click.update(
            0.1,
            &held,
            &mouse,
            &mut pressed,
            &mut mouse_pressed,
            &mut events,
            64,
        );
        assert!(pressed.is_empty());
        click.update(
            0.1,
            &held,
            &mouse,
            &mut pressed,
            &mut mouse_pressed,
            &mut events,
            64,
        );
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].2, "space");
        assert!(pressed.contains("space"));
        held.clear();
        click.update(
            0.5,
            &held,
            &mouse,
            &mut pressed,
            &mut mouse_pressed,
            &mut events,
            64,
        );
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn timers_pause_speed_and_drift_free_repeat() {
        let mut timers = Timers::new();
        let id = timers.every(0.1, "tick".into());
        assert!(timers.pause(id));
        assert_eq!(timers.update(1.0).len(), 0);
        assert!(timers.resume(id));
        timers.set_speed(2.0);
        let fired = timers.update(0.24);
        assert_eq!(fired.len(), 4);
        assert!((timers.get(id).unwrap().remaining - 0.02).abs() < 1e-9);
        assert!(timers.set_remaining(id, 0.0));
        assert_eq!(timers.update(0.0).len(), 0);
        assert_eq!(timers.update(0.01).len(), 1);
    }
}
