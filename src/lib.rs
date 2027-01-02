pub mod shader;

mod audio_extra;
mod font;
mod image_gif;
mod image_png;
mod image_util;
mod import;
mod physics;
mod runtime;
#[cfg(feature = "framebuffer")]
mod runtime_fb;
mod support;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use ab_glyph::{Font, FontVec, ScaleFont, point};
use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use mlua::{
    Error, FromLua, Function, Lua, MetaMethod, MultiValue, Table, UserData, UserDataMethods, Value,
    Variadic,
};
use rodio::source::{SawtoothWave, SineWave, Source, SquareWave, TriangleWave};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};

use crate::audio_extra::{AudioExtra, AudioKind};
use crate::physics::{
    Body, BodyPart, BodyType, Falloff, Field, FieldKind, Joint, JointKind, ParticleKind,
    ParticlePhase, ParticleSystem, ShapeKind, Vec2, World,
};
#[cfg(not(feature = "framebuffer"))]
use crate::runtime::Runtime;
use crate::runtime::{MouseState, PostPass};
#[cfg(feature = "framebuffer")]
use crate::runtime_fb::Runtime;
use crate::shader::dsl::{ShaderSpec, compile_shader};
use crate::support::{
    Animations, Canvases, GradientMode, Particles, Terminal, TileMap, TileMaps, Tweens, gradient_t,
    mix_rgb,
};
use rapier2d::dynamics::{SoftBodyBuilder, SpringCoefficients};
use rapier2d::geometry::ColliderBuilder;
use rapier2d::math::Vector;

const SOFT_SPEC: &str = r##"
{
    uniforms = { amount = 0.35 },
    frag = function(s, u)
        local c = s.tex(s.uv)
        local blur = s.sum(4, function(i)
            local angle = i * 1.5707963
            return s.texlinear(s.uv + s.vec2(s.cos(angle), s.sin(angle)) * 0.002)
        end)
        return s.mix(c, blur * 0.25, u.amount)
    end
}
"##;

const HELP: &[(&str, &str)] = &[
    ("open", "draw.open(width, height) -> boolean"),
    ("vsync", "draw.vsync([enabled]) -> boolean"),
    ("present", "draw.present() -> boolean"),
    ("close", "draw.close()"),
    ("resize", "draw.resize(width, height) -> boolean"),
    ("fullscreen", "draw.fullscreen([enabled]) -> boolean"),
    ("resizable", "draw.resizable([enabled]) -> boolean"),
    ("cursor", "draw.cursor([name]) -> string"),
    (
        "term",
        "draw.term.* — терминальный буфер; подробнее draw.help(\"term\")",
    ),
    ("clear", "draw.clear(color)"),
    ("pixel", "draw.pixel(x, y, color)"),
    ("getpixel", "draw.getpixel(x, y) -> r, g, b, a | nil"),
    ("width", "draw.width() -> number"),
    ("height", "draw.height() -> number"),
    ("title", "draw.title([text]) -> string"),
    ("delta", "draw.delta() -> number"),
    ("fps", "draw.fps() -> number"),
    ("frameMs", "draw.frameMs() -> number"),
    (
        "timer",
        "draw.timer(seconds[, name]) -> id; событие type=timer",
    ),
    (
        "interval",
        "draw.interval(seconds[, name]) -> id; повторяющийся timer",
    ),
    ("timerCancel", "draw.timerCancel(id) -> boolean"),
    ("timerClear", "draw.timerClear() -> true"),
    ("timerPause", "draw.timerPause(id) -> boolean"),
    ("timerResume", "draw.timerResume(id) -> boolean"),
    ("timerRemaining", "draw.timerRemaining(id) -> number|nil"),
    ("timerSet", "draw.timerSet(id, seconds) -> boolean"),
    ("timerInfo", "draw.timerInfo(id) -> table|nil"),
    ("timers", "draw.timers() -> table"),
    ("timerSpeed", "draw.timerSpeed([scale]) -> number"),
    ("eventLimit", "draw.eventLimit([limit]) -> number"),
    (
        "autoClick",
        "draw.autoClick(name, [opts]) -> boolean|nil; автоповтор кнопки",
    ),
    ("autoClickClear", "draw.autoClickClear() -> true"),
    ("pollEvent", "draw.pollEvent() -> event|nil"),
    ("events", "draw.events() -> table"),
    ("overlay", "draw.overlay([enabled]) -> boolean"),
    ("alpha", "draw.alpha([a]) -> number"),
    ("mouse", "draw.mouse() -> dx, dy"),
    (
        "mouseposition",
        "draw.mouseposition([axis]) -> x, y | number",
    ),
    ("mousebutton", "draw.mousebutton() -> string | nil"),
    ("lastkey", "draw.lastkey() -> string | nil"),
    ("key", "draw.key(name) -> boolean"),
    ("keypress", "draw.keypress(name) -> boolean"),
    ("mousepress", "draw.mousepress(button) -> boolean"),
    ("wheel", "draw.wheel() -> dx, dy"),
    ("textInput", "draw.textInput() -> string"),
    ("ime", "draw.ime([enabled]) -> boolean"),
    ("gamepadcount", "draw.gamepadcount() -> number"),
    ("gamepadname", "draw.gamepadname([index]) -> string | nil"),
    (
        "gamepadbutton",
        "draw.gamepadbutton(name, [index]) -> boolean",
    ),
    (
        "gamepadpress",
        "draw.gamepadpress(name, [index]) -> boolean",
    ),
    ("gamepadstick", "draw.gamepadstick(name, [index]) -> number"),
    (
        "gamepadrumble",
        "draw.gamepadrumble(left, right, [ms], [index]) -> boolean",
    ),
    (
        "line",
        "draw.line(...) — отрезок, draw.line.* — линии; подробнее draw.help(\"line\")",
    ),
    (
        "fill",
        "draw.fill.* — immediate-заливки; подробнее draw.help(\"fill\")",
    ),
    (
        "new",
        "draw.new.* — отложенные объекты; подробнее draw.help(\"new\")",
    ),
    ("circle", "draw.circle(x, y, radius, color) -> table"),
    (
        "ellipse",
        "draw.ellipse(x, y, radiusX, radiusY, color) -> table",
    ),
    (
        "rect",
        "draw.rect(x, y, width, height, color, [angle]) -> table",
    ),
    (
        "roundRect",
        "draw.roundRect(x, y, width, height, radius, color, [angle]) -> table",
    ),
    (
        "triangle",
        "draw.triangle(x1, y1, x2, y2, x3, y3, color) -> table",
    ),
    ("polygon", "draw.polygon(points, color) -> table"),
    (
        "gradient",
        "draw.gradient(x, y, width, height, color1, color2, [mode]) -> table",
    ),
    (
        "arc",
        "draw.arc(x, y, radius, startAngle, endAngle, color, [width]) -> table",
    ),
    ("text", "draw.text(x, y, text, [font], [color]) -> table"),
    ("sprite", "draw.sprite(spec) -> table"),
    ("massive", "draw.massive{name = object, ...} -> massive"),
    (
        "draw",
        "draw.draw(x, y, name, [scale], [angle], [flip], [tint], [pivot]) | draw.draw(object|objects|massive, [selection]) -> count",
    ),
    (
        "palette",
        "draw.palette(name_or_index, r, g, b, [a]) -> index",
    ),
    (
        "import",
        "draw.import.* — загрузка изображений, спрайтов, шрифтов, звука, MIDI, мелодий, tilemap и GIF; подробнее draw.help(\"import\")",
    ),
    (
        "frames",
        "draw.frames(name, path, [opts]) -> index, count, fps",
    ),
    (
        "animation",
        "draw.animation(name, frames, [fps]) -> animation",
    ),
    ("saveImage", "draw.saveImage(path, [source]) -> boolean"),
    ("readFile", "draw.readFile(path) -> string | nil"),
    ("writeFile", "draw.writeFile(path, data) -> boolean"),
    ("exists", "draw.exists(path) -> boolean"),
    ("listDir", "draw.listDir([path]) -> table"),
    (
        "canvas",
        "draw.canvas.* — модуль; draw.canvas(...) — deprecated alias для draw.canvas.create",
    ),
    (
        "setCanvas",
        "draw.setCanvas([id]) -> previous (deprecated: draw.canvas.set)",
    ),
    (
        "canvasClear",
        "draw.canvasClear([color]) (deprecated: draw.canvas.clear)",
    ),
    (
        "canvasSize",
        "draw.canvasSize(id) -> width, height (deprecated: draw.canvas.size)",
    ),
    (
        "canvasRemove",
        "draw.canvasRemove(id) -> boolean (deprecated: draw.canvas.remove)",
    ),
    (
        "canvasCount",
        "draw.canvasCount() -> count (deprecated: draw.canvas.count)",
    ),
    (
        "canvasDraw",
        "draw.canvasDraw(id, x, y, ...) (deprecated: draw.canvas.draw)",
    ),
    (
        "shader",
        "draw.shader.* — Shadran-шейдеры и postFx; подробнее draw.help(\"shader\")",
    ),
    (
        "particle",
        "draw.particle.* — модуль; draw.particle(...) — deprecated alias для draw.particle.add",
    ),
    (
        "emit",
        "draw.emit(x, y, count, speed, life, color, ...) -> count",
    ),
    (
        "particleUpdate",
        "draw.particleUpdate([dt]) -> count (deprecated: draw.particle.update)",
    ),
    (
        "particleDraw",
        "draw.particleDraw() (deprecated: draw.particle.draw)",
    ),
    (
        "particleClear",
        "draw.particleClear() -> boolean (deprecated: draw.particle.clear)",
    ),
    (
        "particleCount",
        "draw.particleCount() -> count (deprecated: draw.particle.count)",
    ),
    (
        "tween",
        "draw.tween.* — модуль; draw.tween(...) — deprecated alias для draw.tween.create",
    ),
    (
        "tweenValue",
        "draw.tweenValue(id) -> value, done (deprecated: draw.tween.value)",
    ),
    (
        "tweenUpdate",
        "draw.tweenUpdate([dt]) -> active (deprecated: draw.tween.update)",
    ),
    (
        "tweenRemove",
        "draw.tweenRemove(id) -> boolean (deprecated: draw.tween.remove)",
    ),
    (
        "tweenClear",
        "draw.tweenClear() -> boolean (deprecated: draw.tween.clear)",
    ),
    (
        "tweenCount",
        "draw.tweenCount() -> count (deprecated: draw.tween.count)",
    ),
    (
        "audio",
        "draw.audio.* — звук и микшер; подробнее draw.help(\"audio\")",
    ),
    (
        "play",
        "draw.play(name, [volume], [speed], [wave]) -> boolean",
    ),
    ("stop", "draw.stop()"),
    (
        "ttfText",
        "draw.ttfText(x, y, font, text, [color], [alpha])",
    ),
    ("ttfSize", "draw.ttfSize(font, text) -> width, height"),
    ("ttfRemove", "draw.ttfRemove(font) -> boolean"),
    ("ttfCount", "draw.ttfCount() -> count"),
    (
        "drawTileMap",
        "draw.drawTileMap(name, [camx], [camy]) (deprecated: draw.tilemap.draw)",
    ),
    ("camera", "draw.camera([x], [y]) -> x, y"),
    (
        "screenToWorld",
        "draw.screenToWorld(x, y) -> worldx, worldy",
    ),
    (
        "tilemapRemove",
        "draw.tilemapRemove(name) -> boolean (deprecated: draw.tilemap.remove)",
    ),
    (
        "tilemapCount",
        "draw.tilemapCount() -> count (deprecated: draw.tilemap.count)",
    ),
    (
        "tilemap",
        "draw.tilemap.* — tilemap draw/remove/count; подробнее draw.help(\"tilemap\")",
    ),
    ("collision", "draw.collision(a, b) -> boolean"),
    (
        "contactangle",
        "draw.contactangle(a, b, old_b) -> angle, x, y | nil",
    ),
    (
        "physics",
        "draw.physics.* — физика; подробнее draw.help(\"physics\")",
    ),
    ("help", "draw.help([command])"),
];

const HELP_GROUPS: &[(&str, &[&str])] = &[
    (
        "Окно и кадр",
        &[
            "open",
            "vsync",
            "present",
            "close",
            "resize",
            "fullscreen",
            "resizable",
            "cursor",
            "clear",
            "pixel",
            "getpixel",
            "width",
            "height",
            "title",
            "delta",
            "fps",
            "frameMs",
            "overlay",
            "timer",
            "interval",
            "timerCancel",
            "timerClear",
            "timerPause",
            "timerResume",
            "timerRemaining",
            "timerSet",
            "timerInfo",
            "timers",
            "timerSpeed",
            "eventLimit",
            "autoClick",
            "autoClickClear",
            "pollEvent",
            "events",
            "alpha",
        ],
    ),
    (
        "Ввод",
        &[
            "key",
            "keypress",
            "lastkey",
            "mouse",
            "mouseposition",
            "mousebutton",
            "mousepress",
            "wheel",
            "textInput",
            "ime",
            "gamepadcount",
            "gamepadname",
            "gamepadbutton",
            "gamepadpress",
            "gamepadstick",
            "gamepadrumble",
        ],
    ),
    (
        "Примитивы и объекты",
        &[
            "fill",
            "line",
            "new",
            "circle",
            "ellipse",
            "rect",
            "roundRect",
            "triangle",
            "polygon",
            "gradient",
            "arc",
            "text",
            "sprite",
            "massive",
            "draw",
        ],
    ),
    (
        "Ресурсы и файлы",
        &[
            "palette",
            "import",
            "frames",
            "animation",
            "saveImage",
            "readFile",
            "writeFile",
            "exists",
            "listDir",
        ],
    ),
    (
        "Canvas",
        &[
            "canvas",
            "setCanvas",
            "canvasClear",
            "canvasSize",
            "canvasRemove",
            "canvasCount",
            "canvasDraw",
        ],
    ),
    (
        "Эффекты и анимации",
        &[
            "shader",
            "particle",
            "emit",
            "particleUpdate",
            "particleDraw",
            "particleClear",
            "particleCount",
            "tween",
            "tweenValue",
            "tweenUpdate",
            "tweenRemove",
            "tweenClear",
            "tweenCount",
        ],
    ),
    ("Терминал", &["term"]),
    ("Звук", &["audio", "play", "stop"]),
    (
        "Сцена",
        &[
            "drawTileMap",
            "camera",
            "screenToWorld",
            "tilemapRemove",
            "tilemapCount",
            "tilemap",
            "collision",
            "contactangle",
        ],
    ),
    ("Физика", &["physics"]),
    ("Шрифты", &["ttfText", "ttfSize", "ttfRemove", "ttfCount"]),
    ("Справка", &["help"]),
];

const MODULE_HELP: &[(&str, &str)] = &[
    (
        "fill",
        r#"draw.fill.rect(x, y, width, height, color, [angle])
draw.fill.circle(x, y, radius, color)
draw.fill.ellipse(x, y, radiusX, radiusY, color)
draw.fill.triangle(x1, y1, x2, y2, x3, y3, color)
draw.fill.polygon(points, color)
draw.fill.roundRect(x, y, width, height, radius, color, [angle])
draw.fill.gradient(x, y, width, height, color1, color2, [mode])"#,
    ),
    (
        "line",
        r#"draw.line(x1, y1, x2, y2, color, [width])
draw.line.segment(x1, y1, x2, y2, color, [width])
draw.line.rect(x, y, width, height, color, [lineWidth], [angle])
draw.line.circle(x, y, radius, color, [lineWidth])
draw.line.ellipse(x, y, radiusX, radiusY, color, [lineWidth])
draw.line.triangle(x1, y1, x2, y2, x3, y3, color, [lineWidth])
draw.line.polygon(points, color, [lineWidth])
draw.line.roundRect(x, y, width, height, radius, color, [lineWidth], [angle])
draw.line.arc(x, y, radius, startAngle, endAngle, color, [lineWidth])"#,
    ),
    (
        "new",
        r#"draw.new.fill.*(...)  — как draw.fill.*, но без немедленного рисования
draw.new.line.*(...)   — как draw.line.*, но без немедленного рисования
draw.new.segment(...)
draw.new.text({ x=, y=, text=, [font] или [size]=, [color]= })
draw.new.sprite({ sprite=, x=, y=, [scale]=, [angle]=, [flip]=, [tint]=, [pivot]= })"#,
    ),
    (
        "import",
        r#"draw.import.image(path, [opts])
draw.import.image(name, path, [opts])
draw.import.sprite(name, rows, [palette])
draw.import.sprite(name, { rows=..., palette=... })
draw.import.font(path, [opts])
draw.import.font(name, path, [opts])
draw.import.ttf(path, [opts])         -- opts.size, style, outline
draw.import.ttf(name, path, [opts])   -- style: normal | bold | italic | bold italic
draw.import.audio(path, [opts])       -- opts.mode: sound | sample | music
draw.import.audio(name, path, [opts])
draw.import.midi(path)
draw.import.midi(name, path)
draw.import.melody(name, notes)
draw.import.melody(name, { notes=... })
draw.import.tilemap(name, opts)
draw.import.gif(path, [opts])
draw.import.gif(name, path, [opts])

draw.import — таблица; старый вызов draw.import(...) удалён."#,
    ),
    (
        "term",
        r#"draw.term.open(width, height)
draw.term.close()
draw.term.clear([color])
draw.term.write(x, y, text, [color])
draw.term.read(x, y) -> char, r, g, b | nil
draw.term.gradient(x, y, w, h, color1, color2, [mode], [symbol])
draw.term.physics([scale], [color], [symbol])"#,
    ),
    (
        "shader",
        r#"Shadran (обычный Lua → GLSL 450, нулевой порог входа):
  draw.shader.new(name, [[
      local c = v4(0, 0, 0, 1)
      if uv.x < 0.5 and uv.y >= 0.2 then
          c = v4(1, 0, 0, 1)
      elseif not (uv.x > 0.8) or uv.y ~= 0.0 then
          c = v4(0, 1, 0, 1)
      else
          c = v4(0, 0, 1, 1)
      end
      local i = 0
      while i < 3 do i += 1 end
      repeat i -= 1 until i <= 0
      for n = 0, 4, 0.5 do c += v4(n * 0.01, 0, 0, 0) end
      return c
  ]])
  Работают if/elseif/else, while, repeat/until, числовой for (шаг может быть
  отрицательным), break и continue внутри циклов, < <= > >= == ~=, and/or/not,
  += -= *= /= %=, локальные переменные и return; generic for (for k,v in ...)
  не поддерживается; транспайлинг один раз при создании.
  Доступны и глобальные имена (uv, tex, v4, tint), и префиксы s.*/u.*.
  Строка, начинающаяся с #version, берётся как raw GLSL; spec.frag — функция
  или строка. В function-форме доступен DSL: var, :set, when, loop_while,
  loop, loop_break(), loop_continue(), lt/lte/gt/gte/eq/ne, and_/or_/not_,
  s.if_/s.else_/s.while_/s.for_.

Модуль:
  draw.shader.new(name, source_or_spec) -> shader
  draw.shader.get(name) -> shader | nil
  draw.shader.source(name)
  draw.shader.param(name, uniform, x[, y[, z[, w]]])
  draw.shader.params(name, table)
  draw.shader.remove(name)
  draw.shader.use([name])
  draw.shader.postFx([name | list | nil])
  draw.shader.postFxCount()
  draw.shader.count()

Userdata:
  shader:name()
  shader:source()
  shader:setParam(uniform, x[, y[, z[, w]]])
  shader:setParams(table)
  shader:use()
  shader:remove()"#,
    ),
    (
        "audio",
        r#"draw.audio.playSample(name, [volume], [loops], [x], [y], [pan])
draw.audio.playMusic(name, [loops], [volume])
draw.audio.stopMusic()
draw.audio.musicPause([paused])
draw.audio.musicPlaying()
draw.audio.musicVolume([volume])
draw.audio.masterVolume([volume])
draw.audio.channelVolume(channel[, volume])
draw.audio.channelPan(channel[, pan])
draw.audio.stopChannel(channel)
draw.audio.listener([x, y, spread])
draw.audio.mixerRemove(name)
draw.audio.mixerCount()

Sound userdata:
  sound:name(); sound:kind()
  sound:play([volume], [loops], [x], [y], [pan])
  sound:stop(); sound:volume([value]); sound:remove()"#,
    ),
    (
        "canvas",
        r#"draw.canvas.create(width, height, [color]) -> id
draw.canvas.set([id]) -> previous
draw.canvas.clear([color])
draw.canvas.size(id) -> width, height
draw.canvas.remove(id) -> boolean
draw.canvas.count() -> count
draw.canvas.draw(id, x, y, ...)

Deprecated aliases: draw.canvas(...), draw.setCanvas, draw.canvasClear,
draw.canvasSize, draw.canvasRemove, draw.canvasCount, draw.canvasDraw."#,
    ),
    (
        "particle",
        r#"draw.particle.add(x, y, vx, vy, life, color, [size], [gravity], [drag]) -> id
draw.particle.emit(x, y, count, speed, life, color, ...) -> count
draw.particle.update([dt]) -> count
draw.particle.draw()
draw.particle.clear() -> boolean
draw.particle.count() -> count

Deprecated aliases: draw.particle(...), draw.particleUpdate, draw.particleDraw,
draw.particleClear, draw.particleCount."#,
    ),
    (
        "tween",
        r#"draw.tween.create(from, to, duration, [easing], [delay]) -> id
draw.tween.value(id) -> value, done
draw.tween.update([dt]) -> active
draw.tween.remove(id) -> boolean
draw.tween.clear() -> boolean
draw.tween.count() -> count

Deprecated aliases: draw.tween(...), draw.tweenValue, draw.tweenUpdate,
draw.tweenRemove, draw.tweenClear, draw.tweenCount."#,
    ),
    (
        "tilemap",
        r#"draw.tilemap.draw(name, [camx], [camy])
draw.tilemap.remove(name) -> boolean
draw.tilemap.count() -> count

Deprecated aliases: draw.drawTileMap, draw.tilemapRemove, draw.tilemapCount."#,
    ),
    (
        "physics",
        r#"Мир:
  draw.physics.world([gx, gy]) -> gx, gy
  draw.physics.clear() -> boolean  (удаляет объекты; гравитация/сон/breakdown сохраняются)
  draw.physics.step([dt]) -> contacts
  draw.physics.draw([color])
  draw.physics.update([dt]) -> contacts (step + draw + drawParticles + drawArcs + effects)
  draw.physics.debug({ velocities, grid, heat, bounds, aabb, joints, contacts }) -> boolean
  draw.physics.explode(x, y, radius, power[, heat[, color]]) -> affected
  draw.physics.bounds([minX,minY,maxX,maxY[,remove]]) -> ... (nil/false clears; remove=true auto-deletes out-of-bounds)
  draw.physics.limits([bodies, particles, effects] | {bodies,particles,effects}) -> bodies, particles, effects
  draw.physics.gc() -> systems, particles, effects
  draw.physics.prune() -> particles
  draw.physics.effectsClear() -> boolean
  draw.physics.sleeping([enabled]) -> enabled
  draw.physics.pause([bool]) -> boolean; draw.physics.timeScale([scale]) -> number
  draw.physics.substeps([count]) -> count; draw.physics.fixedStep([seconds|false]) -> seconds|nil
  draw.physics.accumulator() -> number
  draw.physics.save() -> snapshot; draw.physics.load(snapshot) -> boolean
  snapshot:settings(); snapshot:counts(); snapshot:bodies()

Тела (Body или числовой id):
  draw.physics.body(shape) -> Body
  draw.physics.circle(x, y, radius[, options]) -> Body
  draw.physics.box(x, y, width, height[, options]) -> Body
  draw.physics.capsule(x, y, radius, height[, options]) -> Body
  draw.physics.polygon(x, y, points[, options]) -> Body
  draw.physics.edge(x1, y1, x2, y2[, options]) -> Body
  aliases: rect/rectangle, poly, line/segment; options.static/kinematic
  draw.physics.gravity([gx, gy]) -> gx, gy
  draw.physics.position(body) -> x, y, angle
  draw.physics.velocity(body) -> vx, vy, omega
  draw.physics.setPosition(body, x, y[, angle])
  draw.physics.setVelocity(body, vx, vy[, omega])
   draw.physics.applyForce(body, fx, fy)
   draw.physics.applyImpulse(body, ix, iy)
   draw.physics.applyTorque(body, torque)
   draw.physics.applyAngularImpulse(body, impulse)
   draw.physics.applyForceAt(body, fx, fy, px, py)
   draw.physics.applyImpulseAt(body, ix, iy, px, py)
   body:temperature([c]) -> c; body:thermalConductivity([v]) -> v (also in body options)
  draw.physics.gravityScale(body[, scale]) -> scale
   draw.physics.linearDamping(body[, value]) -> value
   draw.physics.angularDamping(body[, value]) -> value
   draw.physics.friction(body[, value]) -> value
   draw.physics.restitution(body[, value]) -> value
   draw.physics.sensor(body[, enabled]) -> enabled
   draw.physics.charge(body[, value]) -> value

  draw.physics.resistance(body[, value]) -> value
  draw.physics.pole(body[, value]) -> value
  draw.physics.ccd(body[, enabled]) -> enabled
  draw.physics.stats() -> table
  draw.physics.wake(body) -> boolean
  draw.physics.filter(body[, category[, mask]]) -> category, mask
  draw.physics.remove(body) -> boolean

Электричество и магнетизм:
  body fields: charge, resistance, pole (alias magneticPole)
  draw.physics.breakdown([value]) -> value
  draw.physics.arcs() -> table
  draw.physics.drawArcs([color])
  arc: a, b (Body), x1, y1, x2, y2, current, voltage, resistance
  при пробое воздуха дуга частично разряжает заряды и толкает тела

Поля сил:
  draw.physics.field(spec) -> Field
  draw.physics.fieldRemove(Field|id) -> boolean
  draw.physics.fieldCount(); draw.physics.fieldClear()
  kind: magnet, vortex, wind, drag, buoyancy, electric, magnetic, heat, custom
  shape: circle, box; falloff: constant, linear, inverse, gaussian, smooth
  heat: strength в °C/с (нагревает/охлаждает частицы и тела)
  custom: fn(x, y, vx, vy, temp, weight) -> fx, fy[, dTemp], умножается на strength
  magnet: strength > 0 притягивает, < 0 отталкивает
  electric/magnetic применяют силу к charge/pole; знак strength задаёт направление

Контакты, соединения и запросы:
  draw.physics.contacts() -> table
  draw.physics.callback([fn]) -> boolean
  draw.physics.contactEvents() -> table of {kind, a, b, sensor, px, py, nx, ny}
  draw.physics.onContactStart([fn]) / onContactEnd([fn]) / onSensor([fn]) -> boolean
  draw.physics.defer(fn) -> boolean (выполнить мутации вне шага Rapier)
  callback: (a, b, px, py, nx, ny, sensor)
  draw.physics.joint(kind, a, b[, options]) -> id
  draw.physics.jointRemove(id) -> boolean
  kinds: distance, spring, pin, prismatic, pinSlot, rope, weld, motor
  options.breakForce (>= 0) разрушает соединение при превышении нагрузки
  shortcuts: draw.physics.spring(a, b[, options]) и аналоги для остальных kind
  spring: stiffness (0..10000), damping; distance/rope: stiffness/damping 0..1
  rope < 1 — мягкое ограничение, 1 — жёсткое; distance — пружина
  pin/prismatic/pinSlot: min, max, speed, force (or torque), axis = x|y, damping 0..1
  weld — жёсткая фиксация; motor — относительная угловая скорость без якоря
  неподдерживаемые stiffness/damping для kind отклоняются
  draw.physics.queryPoint(x, y[, cat[, mask]]) -> table
  draw.physics.queryCircle(x, y, radius[, cat[, mask]]) -> table
  draw.physics.queryBox(x, y, width, height[, angle[, cat[, mask]]]) -> table
  draw.physics.layer(name[, slot]) -> mask; draw.physics.layers() -> table
  cat/mask поддерживают выражения именованных слоёв: "player|enemy", "~player", 0x4
  draw.physics.shapeCast(shape, x1, y1, x2, y2[, cat[, mask]|filter]) -> hit|nil
  draw.physics.overlap(shape, x, y[, cat[, mask]|filter]) -> table of Body
  shape: "point" или {shape="circle", radius=r} / {shape="box", width=w, height=h[, angle=deg]}
  draw.physics.raycast(x1, y1, x2, y2[, cat[, mask]]) -> Body, x, y, nx, ny, t
  draw.physics.raycastAll(x1, y1, x2, y2[, cat[, mask]]) -> table of hits
  draw.physics.raycastReflect(x, y, dx, dy, length, bounces[, cat[, mask]]) -> table
  draw.physics.bodyCount(); draw.physics.jointCount()
  draw.physics.softBody(spec[, color]) -> SoftBody
  draw.physics.softBodyRemove(SoftBody|id) -> boolean
  draw.physics.softBodyCount(); draw.physics.softBodies()
  soft kinds: rope, disk, grid, polygon; pinned, stiffness, damping
  soft collisions: collision, friction, restitution; color, width, filled
  draw.physics.stats() -> bodies, joints, softBodies, particles, particleSystems, contacts, effects, ...

Порошки и жидкости:
  draw.physics.material(name[, overrides]) -> spec (water, ice, steam, sand, lava, oil, gunpowder, mud, fire, smoke, metal)
  draw.physics.defaults([spec]) -> spec (общие поля для particles/powder/fluid)
  draw.physics.model({ fn|force, bodyForce, phase, onPhase, category, mask }) -> id
  draw.physics.modelRemove(id) -> boolean
  draw.physics.particles(spec) -> Particles
  draw.physics.powder(spec); draw.physics.fluid(spec) -> Particles
  draw.physics.particlesRemove(Particles|id) -> boolean
  draw.physics.particlesCount(); draw.physics.particleSystemCount()
  draw.physics.particleSystems(); draw.physics.particlesClear()
  draw.physics.drawParticles([color]) -> boolean
  spec: kind, x, y, count, radius, spacing, smoothing, mass,
        pressure (fluid), viscosity, fluidity, friction,
        cohesion (powder/fluid surface tension), damping, gravityScale,
        restitution, collision, coupling, charge, pole (alias magneticPole),
        category, mask, maxVelocity, maxParticles, color, metaballs,
        temperature, ambient, cooling, conduction, density, ignition, burnHeat,
        burnRate, freeze, boil, solidColor, liquidColor, gasColor, fireColor
  particles: powder piles up; fluid uses PBF pressure + surface tension for
  droplets, splashes and leveling flow; systems exchange heat and contacts
  temperature in C: freeze < temp - 0.5 -> solid (ice), boil < temp + 0.5 ->
  gas (steam, rises); solid -> liquid above freeze + 0.5 (sand melts to lava),
  gas -> liquid below boil - 0.5; field kind="heat" heats/cools particles
  and bodies; ignition + burnHeat + fuel burn with flame and smoke;
  density controls layering and buoyancy; wetness strengthens cohesion
  particles collide with bodies by category/mask; swept CCD stops fast particles tunneling
  coupling controls push transferred to bodies (0 leaves bodies asleep)
  force fields act on particles; electric uses charge, magnetic uses pole
  p:filter([category, mask]); p:maxVelocity([limit]); p:pressure([v])
  p:damping([v]); p:coupling([v]); p:restitution([v]); p:collision([bool])
  p:charge([v]); p:pole([v]); p:metaballs([bool])
  p:temperature([c]); p:ambient([c]); p:cooling([v]); p:conduction([v])
  p:freeze([c|false]); p:boil([c|false]); p:heat(index[, c]); p:phase(index)
  p:density([v]); p:ignition([c|false]); p:burnHeat([v])
  p:wetness(index); p:burning(index); p:queryCircle(x, y, r); p:nearest(x, y)

Body userdata:
  body:id(); body:alive(); body:position(); body:velocity()
  body:setPosition(x, y[, angle]); body:setVelocity(vx, vy[, omega])
   body:applyForce(fx, fy); body:applyImpulse(ix, iy)
   body:applyTorque(torque); body:applyAngularImpulse(impulse)
   body:applyForceAt(fx, fy, px, py); body:applyImpulseAt(ix, iy, px, py)
   body:linearDamping([v]); body:angularDamping([v])
   body:friction([v]); body:restitution([v]); body:sensor([bool])
   body:charge([value]); body:resistance([value]); body:pole([value])

  body:gravityScale([scale]); body:sleeping(); body:wake()
  body:mass(); body:weight(); body:inertia(); body:energy()
  body:containsPoint(x, y); body:filter([category[, mask]])
  body:clone([dx, dy]) -> Body; body:draw([color]); body:sprite([name]); body:lifetime([seconds]); body:remove()
  body spec: mass (alias weight); lifetime/ttl seconds; sprite name; body:weight() = mass * gravity length

SoftBody userdata:
  body:id(); body:alive(); body:remove(); body:wake(); body:center()
  body:particleCount(); body:particle(i); body:setParticle(i, x, y)
  body:volume(); body:volumeFactor([value])

Particles userdata:
  p:id(); p:alive(); p:remove(); p:count(); p:clear()
  p:emit(count[, x, y, vx, vy]); p:particle(i); p:setParticle(i, x, y[, vx, vy])
  p:kind([powder|fluid]); p:radius([r]); p:viscosity([v]); p:fluidity([f])
  p:friction([f])
  p:cohesion([c]); p:gravityScale([s]); p:color([color]); p:metaballs([bool])
  p:temperature([c]); p:ambient([c]); p:cooling([rate]); p:conduction([rate])
  p:freeze([c|false]); p:boil([c|false]); p:heat(index[, c]); p:phase(index)

Field userdata:
  field:id(); field:alive(); field:position(); field:setPosition(x, y[, angle])
  field:strength([value]); field:enabled([bool]); field:remove()"#,
    ),
];

fn help_overview() -> String {
    let mut text = String::from("Drawa API\n\n");
    for &(title, names) in HELP_GROUPS {
        text.push_str(title);
        text.push_str(":\n");
        for &name in names {
            if let Some((_, signature)) = HELP.iter().find(|(entry, _)| *entry == name) {
                text.push_str("  ");
                text.push_str(signature);
                text.push('\n');
            }
        }
        text.push('\n');
    }
    text.push_str("Подробнее: draw.help(\"команда\") или draw.help(\"модуль\").\n");
    text
}

#[derive(Clone, Copy)]
struct Note {
    frequency: f32,
    beats: f32,
}

struct TtfFont {
    font: FontVec,
    size: f32,
    style: String,
    outline: f32,
}

#[derive(Clone)]
struct BitmapFont {
    sprite: String,
    cell_width: usize,
    cell_height: usize,
    first: u8,
    scale: usize,
}

#[derive(Default)]
struct GamepadSlotState {
    held: HashSet<String>,
    pressed: HashSet<String>,
    axes: HashMap<String, f32>,
}

#[derive(Clone)]
struct Sprite {
    width: usize,
    height: usize,
    rows: Vec<Vec<i32>>,
    colors: Vec<[f32; 4]>,
}

struct SpriteDraw {
    name: String,
    x: f64,
    y: f64,
    scale: usize,
    angle: f64,
    flip_x: bool,
    flip_y: bool,
    tint: Option<[f32; 4]>,
    pivot_x: Option<f64>,
    pivot_y: Option<f64>,
}

struct Draw {
    shaders: HashMap<String, ShaderSpec>,
    sprites: HashMap<String, Sprite>,
    sprite_order: Vec<String>,
    ids: HashMap<usize, String>,
    next_id: usize,
    active: Option<String>,
    postfx: Vec<String>,
    palette: HashMap<String, [f32; 4]>,
    palette_slots: Vec<[f32; 4]>,
    palette_order: Vec<String>,
    alpha: u8,
    canvases: Canvases,
    terminal: Option<Terminal>,
    animations: Animations,
    tilemaps: TileMaps,
    camera: (f64, f64),
    mouse: MouseState,
    particles: Particles,
    tweens: Tweens,
    melodies: HashMap<String, Vec<Note>>,
    midi_speeds: HashMap<String, f64>,
    ttf_fonts: HashMap<String, TtfFont>,
    ttf_order: Vec<String>,
    bitmap_fonts: HashMap<String, BitmapFont>,
    bitmap_order: Vec<String>,
    listener_spread: f64,
    audio: Option<MixerDeviceSink>,
    players: Vec<Player>,
    audio_extra: AudioExtra,
    timers: support::Timers,
    auto_click: support::AutoClick,
    events: Vec<(String, i64, String)>,
    event_limit: usize,
    frame: Vec<u8>,
    width: usize,
    height: usize,
    vsync: bool,
    runtime: Option<Runtime>,
    held: HashSet<String>,
    pressed: HashSet<String>,
    gamepad: Option<Gilrs>,
    gamepad_held: HashSet<String>,
    gamepad_pressed: HashSet<String>,
    gamepad_axes: HashMap<String, f32>,
    gamepad_slots: Vec<GamepadSlotState>,
    gamepad_count: usize,
    rumbles: Vec<(gilrs::ff::Effect, Instant)>,
    physics: World,
    physics_callback: Option<Function>,
    contact_start_callback: Option<Function>,
    contact_end_callback: Option<Function>,
    sensor_callback: Option<Function>,
    deferred: Vec<Function>,
    perf_overlay: bool,
    fps_frames: u32,
    fps_last: Instant,
    fps_value: f64,
    frame_ms: f64,
    perf_stats: physics::PhysicsStats,
    perf_limits: (usize, usize, usize),
    title: String,
    fullscreen: bool,
    resizable: bool,
    cursor: String,
    ime: bool,
    started: Instant,
    last: Instant,
    closed: bool,
}

impl Draw {
    fn clone_for_overlay(
        &self,
        perf_stats: physics::PhysicsStats,
        perf_limits: (usize, usize, usize),
    ) -> Self {
        Self {
            shaders: HashMap::new(),
            sprites: HashMap::new(),
            sprite_order: Vec::new(),
            ids: HashMap::new(),
            next_id: 0,
            active: None,
            postfx: Vec::new(),
            palette: HashMap::new(),
            palette_slots: Vec::new(),
            palette_order: Vec::new(),
            alpha: self.alpha,
            canvases: Canvases::new(),
            terminal: None,
            animations: Animations::new(),
            tilemaps: TileMaps::new(),
            camera: self.camera,
            mouse: MouseState {
                dx: self.mouse.dx,
                dy: self.mouse.dy,
                x: self.mouse.x,
                y: self.mouse.y,
                button: self.mouse.button.clone(),
                pressed: self.mouse.pressed.clone(),
                held: self.mouse.held.clone(),
                wheel_x: self.mouse.wheel_x,
                wheel_y: self.mouse.wheel_y,
                last_key: self.mouse.last_key.clone(),
                text: self.mouse.text.clone(),
            },
            particles: Particles::new(),
            tweens: Tweens::new(),
            melodies: HashMap::new(),
            midi_speeds: HashMap::new(),
            ttf_fonts: HashMap::new(),
            ttf_order: Vec::new(),
            bitmap_fonts: HashMap::new(),
            bitmap_order: Vec::new(),
            listener_spread: 0.0,
            audio: None,
            players: Vec::new(),
            audio_extra: AudioExtra::new(),
            timers: support::Timers::new(),
            auto_click: support::AutoClick::new(),
            events: Vec::new(),
            event_limit: 256,
            frame: self.frame.clone(),
            width: self.width,
            height: self.height,
            vsync: self.vsync,
            runtime: None,
            held: HashSet::new(),
            pressed: HashSet::new(),
            gamepad: None,
            gamepad_held: HashSet::new(),
            gamepad_pressed: HashSet::new(),
            gamepad_axes: HashMap::new(),
            gamepad_slots: Vec::new(),
            gamepad_count: 0,
            rumbles: Vec::new(),
            physics: World::default(),
            physics_callback: None,
            contact_start_callback: None,
            contact_end_callback: None,
            sensor_callback: None,
            deferred: Vec::new(),
            perf_overlay: self.perf_overlay,
            fps_frames: self.fps_frames,
            fps_last: self.fps_last,
            fps_value: self.fps_value,
            frame_ms: self.frame_ms,
            perf_stats,
            perf_limits,
            title: String::new(),
            fullscreen: false,
            resizable: false,
            cursor: String::new(),
            ime: false,
            started: self.started,
            last: self.last,
            closed: false,
        }
    }
}

impl Draw {
    fn update_timers(&mut self, dt: f64) {
        let Self {
            auto_click,
            timers,
            events,
            event_limit,
            held,
            pressed,
            mouse,
            ..
        } = self;
        auto_click.update(
            dt,
            held,
            &mouse.held,
            pressed,
            &mut mouse.pressed,
            events,
            *event_limit,
        );
        for (id, name) in timers.update(dt) {
            push_event(events, *event_limit, ("timer".to_string(), id as i64, name));
        }
    }
}

impl Default for Draw {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            shaders: HashMap::new(),
            sprites: HashMap::new(),
            sprite_order: Vec::new(),
            ids: HashMap::new(),
            next_id: 1,
            active: None,
            postfx: Vec::new(),
            palette: HashMap::new(),
            palette_slots: Vec::new(),
            palette_order: Vec::new(),
            alpha: 255,
            canvases: Canvases::new(),
            terminal: None,
            animations: Animations::new(),
            tilemaps: TileMaps::new(),
            camera: (0.0, 0.0),
            mouse: MouseState::default(),
            particles: Particles::new(),
            tweens: Tweens::new(),
            melodies: HashMap::new(),
            midi_speeds: HashMap::new(),
            ttf_fonts: HashMap::new(),
            ttf_order: Vec::new(),
            bitmap_fonts: HashMap::new(),
            bitmap_order: Vec::new(),
            listener_spread: 220.0,
            audio: None,
            players: Vec::new(),
            audio_extra: AudioExtra::new(),
            timers: support::Timers::new(),
            auto_click: support::AutoClick::new(),
            events: Vec::new(),
            event_limit: 256,
            frame: vec![0; 4],
            width: 1,
            height: 1,
            vsync: true,
            runtime: None,
            held: HashSet::new(),
            pressed: HashSet::new(),
            gamepad: None,
            gamepad_held: HashSet::new(),
            gamepad_pressed: HashSet::new(),
            gamepad_axes: HashMap::new(),
            gamepad_slots: Vec::new(),
            gamepad_count: 0,
            rumbles: Vec::new(),
            physics: World::default(),
            physics_callback: None,
            contact_start_callback: None,
            contact_end_callback: None,
            sensor_callback: None,
            deferred: Vec::new(),
            perf_overlay: false,
            fps_frames: 0,
            fps_last: now,
            fps_value: 0.0,
            frame_ms: 0.0,
            perf_stats: physics::PhysicsStats::default(),
            perf_limits: (usize::MAX, usize::MAX, 256),
            title: "draw".to_string(),
            fullscreen: false,
            resizable: true,
            cursor: "default".to_string(),
            ime: true,
            started: now,
            last: now,
            closed: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrimitiveKind {
    FillRect,
    FillCircle,
    FillEllipse,
    FillTriangle,
    FillPolygon,
    FillRoundRect,
    FillGradient,
    LineSegment,
    LineRect,
    LineCircle,
    LineEllipse,
    LineTriangle,
    LinePolygon,
    LineRoundRect,
    LineArc,
    Text,
    Sprite,
}

impl PrimitiveKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::FillRect => "fill.rect",
            Self::FillCircle => "fill.circle",
            Self::FillEllipse => "fill.ellipse",
            Self::FillTriangle => "fill.triangle",
            Self::FillPolygon => "fill.polygon",
            Self::FillRoundRect => "fill.roundRect",
            Self::FillGradient => "fill.gradient",
            Self::LineSegment => "line.segment",
            Self::LineRect => "line.rect",
            Self::LineCircle => "line.circle",
            Self::LineEllipse => "line.ellipse",
            Self::LineTriangle => "line.triangle",
            Self::LinePolygon => "line.polygon",
            Self::LineRoundRect => "line.roundRect",
            Self::LineArc => "line.arc",
            Self::Text => "text",
            Self::Sprite => "sprite",
        }
    }
}

#[derive(Clone)]
struct BodyHandle {
    state: Rc<RefCell<Draw>>,
    id: usize,
}

struct PhysicsSnapshot {
    snapshot: Rc<physics::WorldSnapshot>,
}

impl UserData for PhysicsSnapshot {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!(
                "PhysicsSnapshot(bodies={}, joints={})",
                this.snapshot.bodies.len(),
                this.snapshot.joints.len()
            ))
        });
        methods.add_method("settings", |lua, this, ()| {
            let table = lua.create_table()?;
            let snap = &this.snapshot;
            table.set("gravityX", snap.gravity.x)?;
            table.set("gravityY", snap.gravity.y)?;
            table.set("sleep", snap.sleep_enabled)?;
            table.set("breakdown", snap.breakdown)?;
            table.set("maxBodies", snap.max_bodies as i64)?;
            table.set("maxParticles", snap.max_particles as i64)?;
            table.set("maxEffects", snap.max_effects as i64)?;
            table.set("autoRemove", snap.auto_remove_out_of_bounds)?;
            table.set("paused", snap.paused)?;
            table.set("timeScale", snap.time_scale)?;
            table.set("substeps", snap.substeps as i64)?;
            table.set("fixedStep", snap.fixed_step)?;
            table.set(
                "bounds",
                snap.bounds
                    .map(|(a, b, c, d)| lua.create_sequence_from([a, b, c, d]))
                    .transpose()?,
            )?;
            Ok(table)
        });
        methods.add_method("counts", |lua, this, ()| {
            let table = lua.create_table()?;
            let snap = &this.snapshot;
            table.set("bodies", snap.bodies.len() as i64)?;
            table.set("joints", snap.joints.len() as i64)?;
            table.set("fields", snap.fields.len() as i64)?;
            table.set("particleSystems", snap.particle_systems.len() as i64)?;
            let mut particles = 0usize;
            for system in &snap.particle_systems {
                particles += system.particles.len();
            }
            table.set("particles", particles as i64)?;
            Ok(table)
        });
        methods.add_method("bodies", |lua, this, ()| {
            let result = lua.create_table()?;
            for body in &this.snapshot.bodies {
                if !body.used {
                    continue;
                }
                let entry = lua.create_table()?;
                entry.set("id", body.id as i64)?;
                entry.set("shape", format!("{:?}", body.shape))?;
                entry.set("x", body.x)?;
                entry.set("y", body.y)?;
                entry.set("angle", physics::rad_to_deg(body.angle))?;
                entry.set("vx", body.vx)?;
                entry.set("vy", body.vy)?;
                entry.set("mass", body.mass)?;
                entry.set("temperature", body.temperature)?;
                entry.set("category", body.category)?;
                entry.set("mask", body.mask)?;
                entry.set("sensor", body.sensor)?;
                entry.set("lifetime", body.lifetime)?;
                result.set(body.id as i64, entry)?;
            }
            Ok(result)
        });
    }
}

impl UserData for BodyHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Body({})", this.id))
        });
        methods.add_method("id", |_, this, ()| Ok(this.id as i64));
        methods.add_method("alive", |_, this, ()| {
            Ok(this.state.borrow().physics.body(this.id).is_some())
        });
        methods.add_method(
            "clone",
            |lua, this, (dx, dy): (Option<f64>, Option<f64>)| {
                let dx = finite_number(dx.unwrap_or(0.0), "dx must be finite")?;
                let dy = finite_number(dy.unwrap_or(0.0), "dy must be finite")?;
                let new_id = this
                    .state
                    .borrow_mut()
                    .physics
                    .clone_body(this.id, physics::Vec2::new(dx, dy))
                    .ok_or_else(|| {
                        Error::RuntimeError(format!("body {} is not defined", this.id))
                    })?;
                Ok(Value::UserData(lua.create_userdata(BodyHandle {
                    state: this.state.clone(),
                    id: new_id,
                })?))
            },
        );
        methods.add_method("position", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            Ok((body.x, body.y, physics::rad_to_deg(body.angle)))
        });
        methods.add_method(
            "setPosition",
            |_, this, (x, y, angle): (f64, f64, Option<f64>)| {
                let mut draw = this.state.borrow_mut();
                let current_angle = draw
                    .physics
                    .body(this.id)
                    .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?
                    .angle;
                let x = finite_number(x, "x must be finite")?;
                let y = finite_number(y, "y must be finite")?;
                let angle = match angle {
                    Some(angle) => {
                        physics::deg_to_rad(finite_number(angle, "angle must be finite")?)
                    }
                    None => current_angle,
                };
                if !draw.physics.set_position(this.id, x, y, angle) {
                    return runtime(format!("body {} is not defined", this.id));
                }
                Ok(true)
            },
        );
        methods.add_method("velocity", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            Ok((body.vx, body.vy, physics::rad_to_deg(body.omega)))
        });
        methods.add_method("mass", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            Ok(body.mass)
        });
        methods.add_method("weight", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            let gravity = draw.physics.gravity;
            Ok(body.mass * (gravity.x * gravity.x + gravity.y * gravity.y).sqrt())
        });
        methods.add_method("inertia", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            Ok(body.inertia)
        });
        methods.add_method("energy", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            let linear = 0.5 * body.mass * (body.vx * body.vx + body.vy * body.vy);
            let angular = 0.5 * body.inertia * body.omega * body.omega;
            Ok(linear + angular)
        });
        methods.add_method("containsPoint", |_, this, (x, y): (f64, f64)| {
            let x = finite_number(x, "x must be finite")?;
            let y = finite_number(y, "y must be finite")?;
            let mut draw = this.state.borrow_mut();
            Ok(draw
                .physics
                .query_point(Vec2::new(x, y), u32::MAX, u32::MAX)
                .contains(&this.id))
        });
        methods.add_method(
            "setVelocity",
            |_, this, (vx, vy, omega): (f64, f64, Option<f64>)| {
                let mut draw = this.state.borrow_mut();
                let current_omega = draw
                    .physics
                    .body(this.id)
                    .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?
                    .omega;
                let vx = finite_number(vx, "vx must be finite")?;
                let vy = finite_number(vy, "vy must be finite")?;
                let omega = match omega {
                    Some(omega) => {
                        physics::deg_to_rad(finite_number(omega, "omega must be finite")?)
                    }
                    None => current_omega,
                };
                if !draw.physics.set_velocity(this.id, vx, vy, omega) {
                    return runtime(format!("body {} is not defined", this.id));
                }
                Ok(true)
            },
        );
        methods.add_method("applyForce", |_, this, (fx, fy): (f64, f64)| {
            let mut draw = this.state.borrow_mut();
            let fx = finite_number(fx, "fx must be finite")?;
            let fy = finite_number(fy, "fy must be finite")?;
            if !draw.physics.apply_force(this.id, fx, fy) {
                return runtime(format!("body {} is not defined", this.id));
            }
            Ok(true)
        });
        methods.add_method("applyImpulse", |_, this, (ix, iy): (f64, f64)| {
            let mut draw = this.state.borrow_mut();
            let ix = finite_number(ix, "ix must be finite")?;
            let iy = finite_number(iy, "iy must be finite")?;
            if !draw.physics.apply_impulse(this.id, ix, iy) {
                return runtime(format!("body {} is not defined", this.id));
            }
            Ok(true)
        });
        methods.add_method("applyTorque", |_, this, torque: f64| {
            let mut draw = this.state.borrow_mut();
            let torque = finite_number(torque, "torque must be finite")?;
            if !draw.physics.apply_torque(this.id, torque) {
                return runtime(format!("body {} is not defined", this.id));
            }
            Ok(true)
        });
        methods.add_method("applyAngularImpulse", |_, this, impulse: f64| {
            let mut draw = this.state.borrow_mut();
            let impulse = finite_number(impulse, "angular impulse must be finite")?;
            if !draw.physics.apply_torque_impulse(this.id, impulse) {
                return runtime(format!("body {} is not defined", this.id));
            }
            Ok(true)
        });
        methods.add_method("linearDamping", |_, this, damping: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(damping) = damping {
                let damping = finite_number(damping, "linear damping must be finite")?;
                if !(0.0..=1_000_000_000.0).contains(&damping) {
                    return runtime("linear damping must be within 0..1e9");
                }
                if !draw.physics.set_linear_damping(this.id, damping) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.linear_damping)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("angularDamping", |_, this, damping: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(damping) = damping {
                let damping = finite_number(damping, "angular damping must be finite")?;
                if !(0.0..=1_000_000_000.0).contains(&damping) {
                    return runtime("angular damping must be within 0..1e9");
                }
                if !draw.physics.set_angular_damping(this.id, damping) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.angular_damping)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("friction", |_, this, friction: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(friction) = friction {
                let friction = finite_number(friction, "friction must be finite")?;
                if !(0.0..=1_000_000_000.0).contains(&friction) {
                    return runtime("friction must be within 0..1e9");
                }
                if !draw.physics.set_friction(this.id, friction) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.friction)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("restitution", |_, this, restitution: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(restitution) = restitution {
                let restitution = finite_number(restitution, "restitution must be finite")?;
                if !(0.0..=1.0).contains(&restitution) {
                    return runtime("restitution must be within 0..1");
                }
                if !draw.physics.set_restitution(this.id, restitution) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.restitution)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("sensor", |_, this, enabled: Option<bool>| {
            let mut draw = this.state.borrow_mut();
            if let Some(enabled) = enabled
                && !draw.physics.set_sensor(this.id, enabled)
            {
                return runtime(format!("body {} is not defined", this.id));
            }
            draw.physics
                .body(this.id)
                .map(|body| body.sensor)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method(
            "applyForceAt",
            |_, this, (fx, fy, px, py): (f64, f64, f64, f64)| {
                let mut draw = this.state.borrow_mut();
                let fx = finite_number(fx, "fx must be finite")?;
                let fy = finite_number(fy, "fy must be finite")?;
                let px = finite_number(px, "px must be finite")?;
                let py = finite_number(py, "py must be finite")?;
                if !draw.physics.apply_force_at(this.id, fx, fy, px, py) {
                    return runtime(format!("body {} is not defined", this.id));
                }
                Ok(true)
            },
        );
        methods.add_method(
            "applyImpulseAt",
            |_, this, (ix, iy, px, py): (f64, f64, f64, f64)| {
                let mut draw = this.state.borrow_mut();
                let ix = finite_number(ix, "ix must be finite")?;
                let iy = finite_number(iy, "iy must be finite")?;
                let px = finite_number(px, "px must be finite")?;
                let py = finite_number(py, "py must be finite")?;
                if !draw.physics.apply_impulse_at(this.id, ix, iy, px, py) {
                    return runtime(format!("body {} is not defined", this.id));
                }
                Ok(true)
            },
        );
        methods.add_method("gravityScale", |_, this, scale: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(scale) = scale {
                let scale = finite_number(scale, "gravity scale must be finite")?;
                if scale.abs() > 1000.0 {
                    return runtime("gravity scale must be within -1000..1000");
                }
                if !draw.physics.set_gravity_scale(this.id, scale) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.gravity_scale)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("charge", |_, this, charge: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(charge) = charge {
                let charge = finite_number(charge, "charge must be finite")?;
                if charge.abs() > 1_000_000_000_000.0 {
                    return runtime("charge must be within -1e12..1e12");
                }
                if !draw.physics.set_charge(this.id, charge) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.charge)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("resistance", |_, this, resistance: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(resistance) = resistance {
                let resistance = finite_number(resistance, "resistance must be finite")?;
                if !(0.0..=1_000_000_000_000.0).contains(&resistance) {
                    return runtime("resistance must be within 0..1e12");
                }
                if !draw.physics.set_resistance(this.id, resistance) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.resistance)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("pole", |_, this, pole: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            if let Some(pole) = pole {
                let pole = finite_number(pole, "magnetic pole must be finite")?;
                if pole.abs() > 1_000_000_000_000.0 {
                    return runtime("magnetic pole must be within -1e12..1e12");
                }
                if !draw.physics.set_pole(this.id, pole) {
                    return runtime(format!("body {} is not defined", this.id));
                }
            }
            draw.physics
                .body(this.id)
                .map(|body| body.pole)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("temperature", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let body = draw
                .physics
                .body_mut(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            if let Some(value) = value {
                let value = finite_number(value, "body temperature must be finite")?;
                if !(physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE)
                    .contains(&value)
                {
                    return runtime("body temperature is out of range");
                }
                body.temperature = value;
            }
            Ok(body.temperature)
        });
        methods.add_method("thermalConductivity", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let body = draw
                .physics
                .body_mut(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            if let Some(value) = value {
                let value = finite_number(value, "thermal conductivity must be finite")?;
                if !(0.0..=100.0).contains(&value) {
                    return runtime("thermal conductivity must be 0..100");
                }
                body.thermal_conductivity = value;
            }
            Ok(body.thermal_conductivity)
        });
        methods.add_method("ccd", |_, this, enabled: Option<bool>| {
            let mut draw = this.state.borrow_mut();
            if let Some(enabled) = enabled
                && !draw.physics.set_ccd(this.id, enabled)
            {
                return runtime(format!("body {} is not defined", this.id));
            }
            draw.physics
                .body(this.id)
                .map(|body| body.ccd)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))
        });
        methods.add_method("sleeping", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw
                .physics
                .body(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("body {} is not defined", this.id)))?;
            Ok(body.sleeping)
        });
        methods.add_method("wake", |_, this, ()| {
            this.state.borrow_mut().physics.wake(this.id);
            Ok(true)
        });
        methods.add_method(
            "filter",
            |_, this, (category, mask): (Option<Value>, Option<Value>)| {
                let (category, mask) = {
                    let draw = this.state.borrow();
                    let category = match category {
                        Some(value) if !matches!(value, Value::Nil) => Some(parse_layer_value(
                            &value,
                            &draw.physics,
                            "body.filter: category",
                        )?),
                        _ => None,
                    };
                    let mask = match mask {
                        Some(value) if !matches!(value, Value::Nil) => Some(parse_layer_value(
                            &value,
                            &draw.physics,
                            "body.filter: mask",
                        )?),
                        _ => None,
                    };
                    (category, mask)
                };
                let mut draw = this.state.borrow_mut();
                if !draw.physics.set_filter(this.id, category, mask) {
                    return runtime(format!("body {} is not defined", this.id));
                }
                let body = draw.physics.body(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!("body {} is not defined", this.id))
                })?;
                Ok((body.category, body.mask))
            },
        );
        methods.add_method("remove", |_, this, ()| {
            Ok(this.state.borrow_mut().physics.remove_body(this.id))
        });
        methods.add_method("draw", |_, this, color: Option<Value>| {
            let mut draw = this.state.borrow_mut();
            let Some(body) = draw.physics.body(this.id).cloned() else {
                return runtime(format!("body {} is not defined", this.id));
            };
            let default_color = match color {
                Some(value) if !matches!(value, Value::Nil) => Some(color_value(&draw, value)?),
                _ => None,
            };
            draw_physics_body(&mut draw, &body, default_color);
            Ok(true)
        });
        methods.add_method("sprite", |lua, this, name: Option<String>| {
            let mut draw = this.state.borrow_mut();
            if let Some(name) = name {
                if !draw.sprites.contains_key(&name) {
                    return runtime(format!("unknown sprite '{}'", name));
                }
                let Some(body) = draw.physics.body_mut(this.id) else {
                    return runtime(format!("body {} is not defined", this.id));
                };
                body.sprite = name;
                body.has_sprite = true;
                return Ok(Value::Boolean(true));
            }
            let Some(body) = draw.physics.body(this.id) else {
                return runtime(format!("body {} is not defined", this.id));
            };
            if body.has_sprite {
                Ok(Value::String(lua.create_string(&body.sprite)?))
            } else {
                Ok(Value::Nil)
            }
        });
        methods.add_method("lifetime", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let Some(body) = draw.physics.body_mut(this.id) else {
                return runtime(format!("body {} is not defined", this.id));
            };
            if let Some(value) = value {
                if value > 0.0 {
                    body.lifetime = Some(value);
                } else {
                    body.lifetime = None;
                }
            }
            Ok(body.lifetime.unwrap_or(-1.0))
        });
    }
}

#[derive(Clone)]
struct SoftBodyUserData {
    state: Rc<RefCell<Draw>>,
    id: usize,
}

impl UserData for SoftBodyUserData {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("SoftBody({})", this.id))
        });
        methods.add_method("id", |_, this, ()| Ok(this.id as i64));
        methods.add_method("alive", |_, this, ()| {
            Ok(this.state.borrow().physics.soft_body(this.id).is_some())
        });
        methods.add_method("remove", |_, this, ()| {
            Ok(this.state.borrow_mut().physics.remove_soft_body(this.id))
        });
        methods.add_method("wake", |_, this, ()| {
            let mut draw = this.state.borrow_mut();
            let Some(handle) = draw
                .physics
                .soft_body_entry(this.id)
                .and_then(|entry| entry.handle)
            else {
                return runtime(format!("soft body {} is not defined", this.id));
            };
            if let Some(body) = draw.physics.soft_body_mut(handle) {
                body.wake_up();
            }
            Ok(true)
        });
        methods.add_method("center", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw.physics.soft_body(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("soft body {} is not defined", this.id))
            })?;
            let center = body.center_of_mass();
            Ok((center.x as f64, center.y as f64))
        });
        methods.add_method("particleCount", |_, this, ()| {
            let draw = this.state.borrow();
            draw.physics
                .soft_body(this.id)
                .map(|body| body.num_particles())
                .ok_or_else(|| Error::RuntimeError(format!("soft body {} is not defined", this.id)))
        });
        methods.add_method("particle", |_, this, index: i64| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let draw = this.state.borrow();
            let body = draw.physics.soft_body(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("soft body {} is not defined", this.id))
            })?;
            let index = index as usize - 1;
            if index >= body.num_particles() {
                return runtime("particle index is out of range");
            }
            let point = body.particle_position(index);
            Ok((point.x as f64, point.y as f64))
        });
        methods.add_method("setParticle", |_, this, (index, x, y): (i64, f64, f64)| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let x = finite_number(x, "x must be finite")?;
            let y = finite_number(y, "y must be finite")?;
            let mut draw = this.state.borrow_mut();
            let Some(handle) = draw
                .physics
                .soft_body_entry(this.id)
                .and_then(|entry| entry.handle)
            else {
                return runtime(format!("soft body {} is not defined", this.id));
            };
            let index = index as usize - 1;
            let Some(body) = draw.physics.soft_body_mut(handle) else {
                return runtime(format!("soft body {} is not defined", this.id));
            };
            if index >= body.num_particles() {
                return runtime("particle index is out of range");
            }
            body.set_particle_position(index, Vector::new(x as f32, y as f32));
            Ok(true)
        });
        methods.add_method("volume", |_, this, ()| {
            let draw = this.state.borrow();
            let body = draw.physics.soft_body(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("soft body {} is not defined", this.id))
            })?;
            Ok((body.volume() as f64, body.rest_volume() as f64))
        });
        methods.add_method("volumeFactor", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let Some(handle) = draw
                .physics
                .soft_body_entry(this.id)
                .and_then(|entry| entry.handle)
            else {
                return runtime(format!("soft body {} is not defined", this.id));
            };
            let body = draw.physics.soft_body_mut(handle).ok_or_else(|| {
                Error::RuntimeError(format!("soft body {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "volume factor must be finite")?;
                if value < 0.0 {
                    return runtime("volume factor must be non-negative");
                }
                body.set_volume_factor(value as f32);
            }
            Ok(body.volume_factor() as f64)
        });
    }
}

#[derive(Clone)]
struct ParticleSystemUserData {
    state: Rc<RefCell<Draw>>,
    id: usize,
}

fn particle_kind(value: &Value) -> Option<ParticleKind> {
    let name = value.as_string()?.to_str().ok()?.to_ascii_lowercase();
    match name.as_str() {
        "powder" | "sand" | "granular" | "grain" => Some(ParticleKind::Powder),
        "fluid" | "liquid" | "water" => Some(ParticleKind::Fluid),
        _ => None,
    }
}

fn particle_threshold(key: &str, value: Value) -> mlua::Result<Option<f64>> {
    if matches!(value, Value::Boolean(false)) {
        return Ok(None);
    }
    let number = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("particle {key} must be finite or false")))?;
    let number = finite_number(number, &format!("particle {key} must be finite"))?;
    if !(physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE).contains(&number) {
        return runtime(format!("particle {key} is out of range"));
    }
    Ok(Some(number))
}

impl UserData for ParticleSystemUserData {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Particles({})", this.id))
        });
        methods.add_method("id", |_, this, ()| Ok(this.id as i64));
        methods.add_method("alive", |_, this, ()| {
            Ok(this
                .state
                .borrow()
                .physics
                .particle_system(this.id)
                .is_some())
        });
        methods.add_method("remove", |_, this, ()| {
            Ok(this
                .state
                .borrow_mut()
                .physics
                .remove_particle_system(this.id))
        });
        methods.add_method("count", |_, this, ()| {
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            Ok(system.particles.len() as i64)
        });
        methods.add_method("clear", |_, this, ()| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            system.clear();
            Ok(true)
        });
        methods.add_method(
            "filter",
            |_, this, (category, mask): (Option<u32>, Option<u32>)| {
                let mut draw = this.state.borrow_mut();
                let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!("particle system {} is not defined", this.id))
                })?;
                if let Some(category) = category {
                    system.category = category;
                }
                if let Some(mask) = mask {
                    system.mask = mask;
                }
                Ok((system.category, system.mask))
            },
        );
        methods.add_method("maxVelocity", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "max velocity must be finite")?;
                if !(0.0..=1_000_000.0).contains(&value) {
                    return runtime("max velocity must be 0..1000000");
                }
                system.max_velocity = value;
            }
            Ok(system.max_velocity)
        });
        methods.add_method(
            "emit",
            |_, this, (count, x, y, vx, vy): (i64, Option<f64>, Option<f64>, Option<f64>, Option<f64>)| {
                if count < 0 {
                    return runtime("particle count must be non-negative");
                }
                let x = finite_number(x.unwrap_or(0.0), "x must be finite")?;
                let y = finite_number(y.unwrap_or(0.0), "y must be finite")?;
                let vx = finite_number(vx.unwrap_or(0.0), "vx must be finite")?;
                let vy = finite_number(vy.unwrap_or(0.0), "vy must be finite")?;
                let mut draw = this.state.borrow_mut();
                let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!(
                        "particle system {} is not defined",
                        this.id
                    ))
                })?;
                system.emit(count as usize, x, y, vx, vy);
                let len = system.particles.len() as i64;
                let _ = system;
                draw.physics.enforce_limits();
                Ok(len)
            },
        );
        methods.add_method("particle", |_, this, index: i64| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let particle = system
                .particles
                .get(index as usize - 1)
                .ok_or_else(|| Error::RuntimeError("particle index is out of range".into()))?;
            Ok((
                particle.x,
                particle.y,
                particle.vx,
                particle.vy,
                particle.mass,
            ))
        });
        methods.add_method(
            "setParticle",
            |_, this, (index, x, y, vx, vy): (i64, f64, f64, Option<f64>, Option<f64>)| {
                if index <= 0 {
                    return runtime("particle index must be positive");
                }
                let x = finite_number(x, "x must be finite")?;
                let y = finite_number(y, "y must be finite")?;
                let mut draw = this.state.borrow_mut();
                let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!("particle system {} is not defined", this.id))
                })?;
                let particle = system
                    .particles
                    .get_mut(index as usize - 1)
                    .ok_or_else(|| Error::RuntimeError("particle index is out of range".into()))?;
                particle.x = x;
                particle.y = y;
                if let Some(vx) = vx {
                    particle.vx = finite_number(vx, "vx must be finite")?;
                }
                if let Some(vy) = vy {
                    particle.vy = finite_number(vy, "vy must be finite")?;
                }
                Ok(true)
            },
        );
        methods.add_method("kind", |_, this, value: Option<Value>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value
                && !matches!(value, Value::Nil)
            {
                let kind = particle_kind(&value).ok_or_else(|| {
                    Error::RuntimeError("particle kind must be powder or fluid".into())
                })?;
                system.kind = kind;
            }
            Ok(match system.kind {
                ParticleKind::Powder => "powder",
                ParticleKind::Fluid => "fluid",
            })
        });
        methods.add_method("metaballs", |_, this, value: Option<bool>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                system.metaballs = value;
            }
            Ok(system.metaballs)
        });
        methods.add_method("radius", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "radius must be finite")?;
                if !(0.1..=32.0).contains(&value) {
                    return runtime("particle radius must be 0.1..32");
                }
                system.radius = value;
            }
            Ok(system.radius)
        });
        methods.add_method("viscosity", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "viscosity must be finite")?;
                if value < 0.0 {
                    return runtime("viscosity must be non-negative");
                }
                system.viscosity = value;
            }
            Ok(system.viscosity)
        });
        methods.add_method("fluidity", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "fluidity must be finite")?;
                system.fluidity = value.clamp(0.0, 4.0);
            }
            Ok(system.fluidity)
        });
        methods.add_method("friction", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "friction must be finite")?;
                system.friction = value.clamp(0.0, 1.0);
            }
            Ok(system.friction)
        });
        methods.add_method("cohesion", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "cohesion must be finite")?;
                if value < 0.0 {
                    return runtime("cohesion must be non-negative");
                }
                system.cohesion = value;
            }
            Ok(system.cohesion)
        });
        methods.add_method("gravityScale", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "gravity scale must be finite")?;
                system.gravity_scale = value.clamp(-100.0, 100.0);
            }
            Ok(system.gravity_scale)
        });
        methods.add_method("pressure", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "pressure must be finite")?;
                if value < 0.0 {
                    return runtime("pressure must be non-negative");
                }
                system.pressure = value;
            }
            Ok(system.pressure)
        });
        methods.add_method("damping", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "damping must be finite")?;
                if value < 0.0 {
                    return runtime("damping must be non-negative");
                }
                system.damping = value;
            }
            Ok(system.damping)
        });
        methods.add_method("coupling", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "coupling must be finite")?;
                if !(0.0..=4.0).contains(&value) {
                    return runtime("coupling must be 0..4");
                }
                system.coupling = value;
            }
            Ok(system.coupling)
        });
        methods.add_method("restitution", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "restitution must be finite")?;
                system.restitution = value.clamp(0.0, 1.0);
            }
            Ok(system.restitution)
        });
        methods.add_method("collision", |_, this, value: Option<bool>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                system.collision = value;
            }
            Ok(system.collision)
        });
        methods.add_method("charge", |_, this, charge: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(charge) = charge {
                let charge = finite_number(charge, "charge must be finite")?;
                if charge.abs() > 1_000_000_000_000.0 {
                    return runtime("charge must be within -1e12..1e12");
                }
                system.charge = charge;
            }
            Ok(system.charge)
        });
        methods.add_method("pole", |_, this, pole: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(pole) = pole {
                let pole = finite_number(pole, "magnetic pole must be finite")?;
                if pole.abs() > 1_000_000_000_000.0 {
                    return runtime("magnetic pole must be within -1e12..1e12");
                }
                system.pole = pole;
            }
            Ok(system.pole)
        });
        methods.add_method("color", |_, this, value: Option<Value>| {
            let mut draw = this.state.borrow_mut();
            let Some(value) = value else {
                let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!("particle system {} is not defined", this.id))
                })?;
                return Ok((
                    system.color[0],
                    system.color[1],
                    system.color[2],
                    system.color[3],
                ));
            };
            let color = color_value(&draw, value)?;
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            system.color = [
                color[0] as f64,
                color[1] as f64,
                color[2] as f64,
                color[3] as f64,
            ];
            Ok((
                system.color[0],
                system.color[1],
                system.color[2],
                system.color[3],
            ))
        });
        methods.add_method("temperature", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "particle temperature must be finite")?;
                if !(physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE)
                    .contains(&value)
                {
                    return runtime("particle temperature is out of range");
                }
                system.temperature = value;
                for particle in &mut system.particles {
                    particle.temperature = value;
                }
            }
            Ok(system.temperature)
        });
        methods.add_method("ambient", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "particle ambient must be finite")?;
                if !(physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE)
                    .contains(&value)
                {
                    return runtime("particle ambient is out of range");
                }
                system.ambient = value;
            }
            Ok(system.ambient)
        });
        methods.add_method("cooling", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "particle cooling must be finite")?;
                if !(0.0..=100.0).contains(&value) {
                    return runtime("particle cooling must be 0..100");
                }
                system.cooling = value;
            }
            Ok(system.cooling)
        });
        methods.add_method("conduction", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "particle conduction must be finite")?;
                if !(0.0..=100.0).contains(&value) {
                    return runtime("particle conduction must be 0..100");
                }
                system.conduction = value;
            }
            Ok(system.conduction)
        });
        for (name, key) in [("freeze", "freeze"), ("boil", "boil")] {
            methods.add_method(name, move |_, this, value: Option<Value>| {
                let mut draw = this.state.borrow_mut();
                let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!("particle system {} is not defined", this.id))
                })?;
                if let Some(value) = value
                    && !matches!(value, Value::Nil)
                {
                    let threshold = particle_threshold(key, value)?;
                    let freeze = if key == "freeze" {
                        threshold
                    } else {
                        system.freeze
                    };
                    let boil = if key == "boil" {
                        threshold
                    } else {
                        system.boil
                    };
                    if matches!((freeze, boil), (Some(f), Some(b)) if b < f) {
                        return runtime("particle boil must not be below freeze");
                    }
                    if key == "freeze" {
                        system.freeze = threshold;
                    } else {
                        system.boil = threshold;
                    }
                }
                Ok(
                    match if key == "freeze" {
                        system.freeze
                    } else {
                        system.boil
                    } {
                        Some(value) => Value::Number(value),
                        None => Value::Nil,
                    },
                )
            });
        }
        methods.add_method("heat", |_, this, (index, value): (i64, Option<f64>)| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let particle = system
                .particles
                .get_mut(index as usize - 1)
                .ok_or_else(|| Error::RuntimeError("particle index is out of range".into()))?;
            if let Some(value) = value {
                let value = finite_number(value, "particle temperature must be finite")?;
                if !(physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE)
                    .contains(&value)
                {
                    return runtime("particle temperature is out of range");
                }
                particle.temperature = value;
            }
            Ok(particle.temperature)
        });
        methods.add_method("phase", |_, this, index: i64| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let particle = system
                .particles
                .get(index as usize - 1)
                .ok_or_else(|| Error::RuntimeError("particle index is out of range".into()))?;
            Ok(match particle.phase {
                ParticlePhase::Solid => "solid",
                ParticlePhase::Liquid => "liquid",
                ParticlePhase::Gas => "gas",
            })
        });
        methods.add_method("density", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                let value = finite_number(value, "particle density must be finite")?;
                if !(0.05..=100.0).contains(&value) {
                    return runtime("particle density must be 0.05..100");
                }
                system.density = value;
            }
            Ok(system.density)
        });
        methods.add_method("ignition", |_, this, value: Option<Value>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value
                && !matches!(value, Value::Nil)
            {
                system.ignition = particle_threshold("ignition", value)?;
            }
            Ok(match system.ignition {
                Some(value) => Value::Number(value),
                None => Value::Nil,
            })
        });
        methods.add_method("burnHeat", |_, this, value: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let system = draw.physics.particle_system_mut(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            if let Some(value) = value {
                system.burn_heat =
                    finite_number(value, "burn heat must be finite")?.clamp(0.0, 100_000.0);
            }
            Ok(system.burn_heat)
        });
        methods.add_method("wetness", |_, this, index: i64| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let particle = system
                .particles
                .get(index as usize - 1)
                .ok_or_else(|| Error::RuntimeError("particle index is out of range".into()))?;
            Ok(particle.wetness)
        });
        methods.add_method("burning", |_, this, index: i64| {
            if index <= 0 {
                return runtime("particle index must be positive");
            }
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let particle = system
                .particles
                .get(index as usize - 1)
                .ok_or_else(|| Error::RuntimeError("particle index is out of range".into()))?;
            Ok(particle.burning)
        });
        methods.add_method("queryCircle", |_, this, (x, y, radius): (f64, f64, f64)| {
            let x = finite_number(x, "x must be finite")?;
            let y = finite_number(y, "y must be finite")?;
            let radius = finite_number(radius, "radius must be finite")?;
            if !(0.0..=100_000.0).contains(&radius) {
                return runtime("query radius must be 0..100000");
            }
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let radius_sq = radius * radius;
            let mut found = Vec::new();
            for (index, particle) in system.particles.iter().enumerate() {
                let dx = particle.x - x;
                let dy = particle.y - y;
                if dx * dx + dy * dy <= radius_sq {
                    found.push(index as i64 + 1);
                }
            }
            Ok(found)
        });
        methods.add_method("nearest", |_, this, (x, y): (f64, f64)| {
            let x = finite_number(x, "x must be finite")?;
            let y = finite_number(y, "y must be finite")?;
            let draw = this.state.borrow();
            let system = draw.physics.particle_system(this.id).ok_or_else(|| {
                Error::RuntimeError(format!("particle system {} is not defined", this.id))
            })?;
            let mut best: Option<(f64, usize)> = None;
            for (index, particle) in system.particles.iter().enumerate() {
                let dx = particle.x - x;
                let dy = particle.y - y;
                let dist_sq = dx * dx + dy * dy;
                if best.is_none_or(|(best_sq, _)| dist_sq < best_sq) {
                    best = Some((dist_sq, index));
                }
            }
            Ok(match best {
                Some((dist_sq, index)) => MultiValue::from_vec(vec![
                    Value::Integer(index as i64 + 1),
                    Value::Number(dist_sq.sqrt()),
                ]),
                None => MultiValue::from_vec(vec![Value::Nil]),
            })
        });
    }
}

#[derive(Clone)]
struct FieldHandle {
    state: Rc<RefCell<Draw>>,
    id: usize,
}

impl UserData for FieldHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Field({})", this.id))
        });
        methods.add_method("id", |_, this, ()| Ok(this.id as i64));
        methods.add_method("alive", |_, this, ()| {
            Ok(this.state.borrow().physics.field(this.id).is_some())
        });
        methods.add_method("position", |_, this, ()| {
            let draw = this.state.borrow();
            let field = draw
                .physics
                .field(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("field {} is not defined", this.id)))?;
            Ok((field.x, field.y, physics::rad_to_deg(field.angle)))
        });
        methods.add_method(
            "setPosition",
            |_, this, (x, y, angle): (f64, f64, Option<f64>)| {
                let mut draw = this.state.borrow_mut();
                let field = draw.physics.field_mut(this.id).ok_or_else(|| {
                    Error::RuntimeError(format!("field {} is not defined", this.id))
                })?;
                field.x = finite_number(x, "x must be finite")?;
                field.y = finite_number(y, "y must be finite")?;
                if let Some(angle) = angle {
                    field.angle =
                        physics::deg_to_rad(finite_number(angle, "angle must be finite")?);
                }
                Ok(true)
            },
        );
        methods.add_method("strength", |_, this, strength: Option<f64>| {
            let mut draw = this.state.borrow_mut();
            let field = draw
                .physics
                .field_mut(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("field {} is not defined", this.id)))?;
            if let Some(strength) = strength {
                field.strength = finite_number(strength, "strength must be finite")?;
            }
            Ok(field.strength)
        });
        methods.add_method("enabled", |_, this, enabled: Option<bool>| {
            let mut draw = this.state.borrow_mut();
            let field = draw
                .physics
                .field_mut(this.id)
                .ok_or_else(|| Error::RuntimeError(format!("field {} is not defined", this.id)))?;
            if let Some(enabled) = enabled {
                field.enabled = enabled;
            }
            Ok(field.enabled)
        });
        methods.add_method("remove", |_, this, ()| {
            Ok(this.state.borrow_mut().physics.remove_field(this.id))
        });
    }
}

#[derive(Clone)]
struct ShaderHandle {
    name: String,
    source: Function,
    set_param: Function,
    set_params: Function,
    remove: Function,
    use_fn: Function,
}

impl UserData for ShaderHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(this.name.clone()));
        methods.add_method("name", |_, this, ()| Ok(this.name.clone()));
        methods.add_method("source", |_, this, ()| {
            this.source.call::<Value>(this.name.clone())
        });
        methods.add_method(
            "setParam",
            |lua, this, (uniform, args): (String, Variadic<Value>)| {
                let mut values = Vec::with_capacity(args.len() + 2);
                values.push(Value::String(lua.create_string(&this.name)?));
                values.push(Value::String(lua.create_string(&uniform)?));
                values.extend(args);
                this.set_param.call::<Value>(MultiValue::from_vec(values))
            },
        );
        methods.add_method("setParams", |_, this, params: Table| {
            this.set_params.call::<Value>((this.name.clone(), params))
        });
        methods.add_method("remove", |_, this, ()| {
            this.remove.call::<Value>(this.name.clone())
        });
        methods.add_method("use", |_, this, ()| {
            this.use_fn.call::<Value>(this.name.clone())
        });
    }
}

#[derive(Clone)]
struct SoundHandle {
    state: Rc<RefCell<Draw>>,
    name: String,
    kind: AudioKind,
}

impl UserData for SoundHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(this.name.clone()));
        methods.add_method("name", |_, this, ()| Ok(this.name.clone()));
        methods.add_method("kind", |_, this, ()| Ok(this.kind.as_str()));
        methods.add_method("play", |_, this, args: Variadic<Value>| {
            let args: Vec<Value> = args.into_iter().collect();
            let volume = args.first().and_then(number_f64).unwrap_or(255.0);
            let loops = args
                .get(1)
                .and_then(|value| value.as_integer())
                .unwrap_or(1);
            if !(0..=1_000_000).contains(&loops) {
                return runtime("sound:play: loops must be non-negative");
            }
            let loops = if loops == 0 { -1 } else { loops };
            if this.kind == AudioKind::Music {
                let mut draw = this.state.borrow_mut();
                draw.audio_extra.musicvolume(extra_volume(volume));
                let played = draw.audio_extra.playmusic_ex(
                    &this.name,
                    extra_volume(volume),
                    0.0,
                    loops as i32,
                );
                return Ok(Value::Boolean(played));
            }
            let has_x = args
                .get(2)
                .is_some_and(|value| !matches!(value, Value::Nil));
            let has_y = args
                .get(3)
                .is_some_and(|value| !matches!(value, Value::Nil));
            let has_pan = args
                .get(4)
                .is_some_and(|value| !matches!(value, Value::Nil));
            let (listener_x, listener_y, spread) = {
                let draw = this.state.borrow();
                let position = draw.audio_extra.listener_position();
                (position[0], position[1], draw.listener_spread)
            };
            let x = args.get(2).and_then(number_f64).unwrap_or(listener_x);
            let y = args.get(3).and_then(number_f64).unwrap_or(listener_y);
            let mut effective_volume = mixer_volume(volume);
            let mut pan = if has_pan {
                args.get(4).and_then(number_f64).unwrap_or(0.0)
            } else {
                0.0
            };
            if has_x || has_y {
                let distance = ((x - listener_x).powi(2) + (y - listener_y).powi(2)).sqrt();
                effective_volume *= (1.0 - distance / spread).max(0.0);
                if !has_pan && spread > 0.0 {
                    pan = ((x - listener_x) / spread).clamp(-1.0, 1.0);
                }
            }
            let position = if has_x || has_y {
                Some([x, y, 0.0])
            } else {
                None
            };
            let mut draw = this.state.borrow_mut();
            let channel = draw.audio_extra.playsample_ex(
                &this.name,
                extra_volume(effective_volume),
                extra_pan(pan),
                position,
                loops as i32,
            );
            Ok(Value::Integer(channel.map(|id| id - 1).unwrap_or(0)))
        });
        methods.add_method("stop", |_, this, ()| {
            let mut draw = this.state.borrow_mut();
            if this.kind == AudioKind::Music
                && draw.audio_extra.music_name() == Some(this.name.as_str())
            {
                Ok(draw.audio_extra.stopmusic())
            } else {
                Ok(false)
            }
        });
        methods.add_method("volume", |_, this, volume: Option<f64>| {
            if this.kind != AudioKind::Music {
                return Ok(Value::Nil);
            }
            let mut draw = this.state.borrow_mut();
            if let Some(volume) = volume {
                draw.audio_extra.musicvolume(extra_volume(volume));
            }
            Ok(Value::Number(legacy_volume(
                draw.audio_extra.music_volume(),
            )))
        });
        methods.add_method("remove", |_, this, ()| {
            Ok(this.state.borrow_mut().audio_extra.mixerremove(&this.name))
        });
    }
}

#[derive(Clone)]
struct AnimationHandle {
    state: Rc<RefCell<Draw>>,
    name: String,
}

impl UserData for AnimationHandle {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| Ok(this.name.clone()));
        methods.add_method("name", |_, this, ()| Ok(this.name.clone()));
        methods.add_method("frame", |_, this, ()| {
            Ok(this
                .state
                .borrow()
                .animations
                .frame(&this.name, Instant::now())
                .map(str::to_string))
        });
        methods.add_method("sprite", |_, this, ()| {
            Ok(this
                .state
                .borrow()
                .animations
                .frame(&this.name, Instant::now())
                .map(str::to_string))
        });
        methods.add_method("setFps", |_, this, fps: f64| {
            if !fps.is_finite() || fps < 0.0 {
                return Ok(false);
            }
            let mut draw = this.state.borrow_mut();
            if let Some(animation) = draw.animations.map.get_mut(&this.name) {
                animation.fps = fps;
                animation.started = Instant::now();
                Ok(true)
            } else {
                Ok(false)
            }
        });
        methods.add_method("count", |_, this, ()| {
            let draw = this.state.borrow();
            Ok(draw
                .animations
                .map
                .get(&this.name)
                .map(|animation| animation.frames.len())
                .unwrap_or(0))
        });
        methods.add_method("remove", |_, this, ()| {
            Ok(this.state.borrow_mut().animations.remove(&this.name))
        });
    }
}

fn body_id(value: Value) -> mlua::Result<usize> {
    if let Some(userdata) = value.as_userdata() {
        return Ok(userdata.borrow::<BodyHandle>()?.id);
    }
    physics_id(value)
}

fn body_userdata(lua: &Lua, state: &Rc<RefCell<Draw>>, id: usize) -> mlua::Result<Value> {
    Ok(Value::UserData(lua.create_userdata(BodyHandle {
        state: state.clone(),
        id,
    })?))
}

fn call_contact_event(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    callback: &Function,
    event: &physics::ContactEvent,
) -> mlua::Result<()> {
    callback.call::<()>((
        body_userdata(lua, state, event.a)?,
        body_userdata(lua, state, event.b)?,
        event.px,
        event.py,
        event.nx,
        event.ny,
        event.sensor,
    ))
}

fn soft_body_id(value: Value) -> mlua::Result<usize> {
    if let Some(userdata) = value.as_userdata() {
        return Ok(userdata.borrow::<SoftBodyUserData>()?.id);
    }
    let id = value
        .as_integer()
        .ok_or_else(|| Error::RuntimeError("physics soft body id must be an integer".into()))?;
    if id <= 0 {
        return runtime("physics soft body id must be positive");
    }
    Ok(id as usize)
}

fn soft_body_userdata(lua: &Lua, state: &Rc<RefCell<Draw>>, id: usize) -> mlua::Result<Value> {
    Ok(Value::UserData(lua.create_userdata(SoftBodyUserData {
        state: state.clone(),
        id,
    })?))
}

fn ray_hit_table(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    hit: &physics::RayHit,
) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.set("body", body_userdata(lua, state, hit.id)?)?;
    table.set("x", hit.x)?;
    table.set("y", hit.y)?;
    table.set("nx", hit.nx)?;
    table.set("ny", hit.ny)?;
    table.set("t", hit.t)?;
    Ok(table)
}

fn particle_system_id(value: Value) -> mlua::Result<usize> {
    if let Some(userdata) = value.as_userdata() {
        return Ok(userdata.borrow::<ParticleSystemUserData>()?.id);
    }
    let id = value
        .as_integer()
        .ok_or_else(|| Error::RuntimeError("particle system id must be an integer".into()))?;
    if id <= 0 {
        return runtime("particle system id must be positive");
    }
    Ok(id as usize)
}

fn particle_system_userdata(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    id: usize,
) -> mlua::Result<Value> {
    Ok(Value::UserData(lua.create_userdata(
        ParticleSystemUserData {
            state: state.clone(),
            id,
        },
    )?))
}

fn field_id(value: Value) -> mlua::Result<usize> {
    if let Some(userdata) = value.as_userdata() {
        return Ok(userdata.borrow::<FieldHandle>()?.id);
    }
    let id = value
        .as_integer()
        .ok_or_else(|| Error::RuntimeError("physics field id must be an integer".into()))?;
    if id <= 0 {
        return runtime("physics field id must be positive");
    }
    Ok(id as usize)
}

fn field_userdata(lua: &Lua, state: &Rc<RefCell<Draw>>, id: usize) -> mlua::Result<Value> {
    Ok(Value::UserData(lua.create_userdata(FieldHandle {
        state: state.clone(),
        id,
    })?))
}

fn primitive_arg(args: &Table, index: usize) -> mlua::Result<Value> {
    args.raw_get(index)
}

fn primitive_number(args: &Table, index: usize, label: &str) -> mlua::Result<f64> {
    let value = primitive_arg(args, index)?;
    let number = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be a number", label)))?;
    finite_number(number, &format!("{} must be finite", label))
}

fn primitive_int(args: &Table, index: usize, default: i64) -> mlua::Result<i64> {
    let value = primitive_arg(args, index)?;
    if matches!(value, Value::Nil) {
        return Ok(default);
    }
    let number =
        number_f64(&value).ok_or_else(|| Error::RuntimeError("expected an integer".into()))?;
    if !number.is_finite() || number.fract() != 0.0 {
        return runtime("expected an integer");
    }
    Ok(number as i64)
}

fn primitive_opt_number(args: &Table, index: usize) -> mlua::Result<Option<f64>> {
    let value = primitive_arg(args, index)?;
    if matches!(value, Value::Nil) {
        return Ok(None);
    }
    let number =
        number_f64(&value).ok_or_else(|| Error::RuntimeError("expected a number".into()))?;
    Ok(Some(finite_number(number, "expected a finite number")?))
}

fn primitive_color(state: &Draw, args: &Table, index: usize) -> mlua::Result<[f32; 4]> {
    color_value(state, primitive_arg(args, index)?)
}

fn primitive_sprite(state: &Draw, object: &Table) -> mlua::Result<SpriteDraw> {
    let sprite_spec: Value = object.get("sprite")?;
    let sprite_spec = if matches!(sprite_spec, Value::Nil) {
        object.get("name")?
    } else {
        sprite_spec
    };
    if matches!(sprite_spec, Value::Nil) {
        return runtime("missing 'sprite'");
    }
    let name = object_sprite_name(state, sprite_spec)?;
    let x = required_number(object, "x")?;
    let y = required_number(object, "y")?;
    let scale = field_integer(object, "scale", 1)?;
    if !(1..=1_000_000).contains(&scale) {
        return runtime("scale must be 1..1000000");
    }
    let angle = field_number(object, "angle", 0.0)?;
    let flip: Value = object.get("flip")?;
    let flip = flip.as_table();
    let flip_x = flip
        .and_then(|table| table.raw_get::<Value>(1).ok())
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let flip_y = flip
        .and_then(|table| table.raw_get::<Value>(2).ok())
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let tint_spec: Value = object.get("tint")?;
    let tint = if matches!(tint_spec, Value::Nil) {
        None
    } else {
        Some(color_value(state, tint_spec)?)
    };
    let pivot: Value = object.get("pivot")?;
    let pivot = pivot.as_table();
    let pivot_x = pivot
        .and_then(|table| table.raw_get::<Value>(1).ok())
        .and_then(|value| number_f64(&value));
    let pivot_y = pivot
        .and_then(|table| table.raw_get::<Value>(2).ok())
        .and_then(|value| number_f64(&value));
    Ok(SpriteDraw {
        name,
        x,
        y,
        scale: scale as usize,
        angle,
        flip_x,
        flip_y,
        tint,
        pivot_x,
        pivot_y,
    })
}

fn primitive_render(lua: &Lua, state: &Rc<RefCell<Draw>>, object: &Table) -> mlua::Result<()> {
    let kind: String = object.get("__primitive")?;
    if kind == PrimitiveKind::Sprite.as_str() {
        let spec = {
            let draw = state.borrow();
            primitive_sprite(&draw, object)?
        };
        let mut draw = state.borrow_mut();
        draw_sprite_advanced(&mut draw, &spec)?;
        return Ok(());
    }
    let args: Table = object.get("args")?;
    match kind.as_str() {
        "fill.rect" => {
            let x = primitive_number(&args, 1, "x")?;
            let y = primitive_number(&args, 2, "y")?;
            let width = primitive_number(&args, 3, "width")?;
            let height = primitive_number(&args, 4, "height")?;
            let angle = primitive_opt_number(&args, 6)?.unwrap_or(0.0);
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 5)?
            };
            let mut draw = state.borrow_mut();
            fill_rotated_rect(
                &mut draw,
                x + width * 0.5,
                y + height * 0.5,
                width,
                height,
                angle,
                color,
            );
        }
        "fill.circle" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let radius = primitive_number(&args, 3, "radius")? as i32;
            if radius < 0 {
                return runtime("radius must be non-negative");
            }
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 4)?
            };
            let mut draw = state.borrow_mut();
            fill_circle(&mut draw, x, y, radius, color);
        }
        "fill.ellipse" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let rx = primitive_number(&args, 3, "radiusX")?;
            let ry = primitive_number(&args, 4, "radiusY")?;
            if rx < 0.0 || ry < 0.0 {
                return runtime("radii must be non-negative");
            }
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 5)?
            };
            let mut draw = state.borrow_mut();
            fill_ellipse(&mut draw, x, y, rx as i32, ry as i32, None, color);
        }
        "fill.triangle" => {
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 7)?
            };
            let mut draw = state.borrow_mut();
            fill_triangle(
                &mut draw,
                primitive_number(&args, 1, "x1")? as i32,
                primitive_number(&args, 2, "y1")? as i32,
                primitive_number(&args, 3, "x2")? as i32,
                primitive_number(&args, 4, "y2")? as i32,
                primitive_number(&args, 5, "x3")? as i32,
                primitive_number(&args, 6, "y3")? as i32,
                color,
            );
        }
        "fill.polygon" => {
            let points = parse_polygon_points(primitive_arg(&args, 1)?)?;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 2)?
            };
            let mut draw = state.borrow_mut();
            fill_polygon(&mut draw, &points, color);
        }
        "fill.roundRect" => {
            let x = primitive_number(&args, 1, "x")?;
            let y = primitive_number(&args, 2, "y")?;
            let width = primitive_number(&args, 3, "width")?;
            let height = primitive_number(&args, 4, "height")?;
            let radius = primitive_number(&args, 5, "radius")?;
            if radius < 0.0 {
                return runtime("radius must be non-negative");
            }
            let angle = primitive_opt_number(&args, 7)?.unwrap_or(0.0);
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 6)?
            };
            let mut draw = state.borrow_mut();
            fill_round_rect(&mut draw, x, y, width, height, radius, angle, 0, color);
        }
        "fill.gradient" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let width = primitive_number(&args, 3, "width")?.abs().max(1.0) as i32;
            let height = primitive_number(&args, 4, "height")?.abs().max(1.0) as i32;
            let mode = {
                let value = primitive_arg(&args, 7)?;
                if matches!(value, Value::Nil) {
                    "vertical".to_string()
                } else {
                    String::from_lua(value, lua)?.to_ascii_lowercase()
                }
            };
            let colors = {
                let draw = state.borrow();
                [
                    primitive_color(&draw, &args, 5)?,
                    primitive_color(&draw, &args, 6)?,
                ]
            };
            let mut draw = state.borrow_mut();
            let center_x = x as f64 + width as f64 * 0.5;
            let center_y = y as f64 + height as f64 * 0.5;
            let max_radius = (center_x.powi(2) + center_y.powi(2)).sqrt().max(1.0);
            for py in y..y + height {
                for px in x..x + width {
                    let t = match mode.as_str() {
                        "horizontal" | "1" => (px - x) as f64 / (width - 1).max(1) as f64,
                        "diagonal" | "2" => {
                            ((px - x) as f64 / (width - 1).max(1) as f64
                                + (py - y) as f64 / (height - 1).max(1) as f64)
                                * 0.5
                        }
                        "radial" | "3" => {
                            let dx = px as f64 - center_x;
                            let dy = py as f64 - center_y;
                            (dx * dx + dy * dy).sqrt() / max_radius
                        }
                        _ => (py - y) as f64 / (height - 1).max(1) as f64,
                    };
                    let t = t.clamp(0.0, 1.0) as f32;
                    let color = [
                        colors[0][0] * (1.0 - t) + colors[1][0] * t,
                        colors[0][1] * (1.0 - t) + colors[1][1] * t,
                        colors[0][2] * (1.0 - t) + colors[1][2] * t,
                        colors[0][3] * (1.0 - t) + colors[1][3] * t,
                    ];
                    put_pixel(&mut draw, px, py, color);
                }
            }
        }
        "line.segment" => {
            let width = primitive_int(&args, 6, 1)?;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 5)?
            };
            let mut draw = state.borrow_mut();
            draw_thick_line(
                &mut draw,
                primitive_number(&args, 1, "x1")? as i32,
                primitive_number(&args, 2, "y1")? as i32,
                primitive_number(&args, 3, "x2")? as i32,
                primitive_number(&args, 4, "y2")? as i32,
                width.max(1) as i32,
                color,
            );
        }
        "line.rect" => {
            let x = primitive_number(&args, 1, "x")?;
            let y = primitive_number(&args, 2, "y")?;
            let width = primitive_number(&args, 3, "width")?;
            let height = primitive_number(&args, 4, "height")?;
            let line_width = primitive_int(&args, 6, 1)?.max(1) as i32;
            let angle = primitive_opt_number(&args, 7)?.unwrap_or(0.0);
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 5)?
            };
            let mut draw = state.borrow_mut();
            stroke_rect_shape(&mut draw, x, y, width, height, angle, line_width, color);
        }
        "line.circle" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let radius = primitive_number(&args, 3, "radius")? as i32;
            if radius < 0 {
                return runtime("radius must be non-negative");
            }
            let line_width = primitive_int(&args, 5, 1)?.max(1) as i32;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 4)?
            };
            let mut draw = state.borrow_mut();
            draw_circle_shape(
                &mut draw,
                x,
                y,
                radius,
                line_width.min(radius.max(1)),
                color,
            )?;
        }
        "line.ellipse" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let rx = primitive_number(&args, 3, "radiusX")? as i32;
            let ry = primitive_number(&args, 4, "radiusY")? as i32;
            if rx < 0 || ry < 0 {
                return runtime("radii must be non-negative");
            }
            let line_width = primitive_int(&args, 6, 1)?.max(1) as i32;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 5)?
            };
            let mut draw = state.borrow_mut();
            let inner = if line_width >= rx || line_width >= ry {
                None
            } else {
                Some(((rx - line_width).max(0), (ry - line_width).max(0)))
            };
            fill_ellipse(&mut draw, x, y, rx, ry, inner, color);
        }
        "line.triangle" => {
            let line_width = primitive_int(&args, 8, 1)?.max(1) as i32;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 7)?
            };
            let points = [
                (
                    primitive_number(&args, 1, "x1")?,
                    primitive_number(&args, 2, "y1")?,
                ),
                (
                    primitive_number(&args, 3, "x2")?,
                    primitive_number(&args, 4, "y2")?,
                ),
                (
                    primitive_number(&args, 5, "x3")?,
                    primitive_number(&args, 6, "y3")?,
                ),
            ];
            let mut draw = state.borrow_mut();
            for index in 0..3 {
                let a = points[index];
                let b = points[(index + 1) % 3];
                draw_thick_line(
                    &mut draw, a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, line_width, color,
                );
            }
        }
        "line.polygon" => {
            let points = parse_polygon_points(primitive_arg(&args, 1)?)?;
            let line_width = primitive_int(&args, 3, 1)?.max(1) as i32;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 2)?
            };
            let mut draw = state.borrow_mut();
            for index in 0..points.len() {
                let a = points[index];
                let b = points[(index + 1) % points.len()];
                draw_thick_line(
                    &mut draw, a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, line_width, color,
                );
            }
        }
        "line.roundRect" => {
            let x = primitive_number(&args, 1, "x")?;
            let y = primitive_number(&args, 2, "y")?;
            let width = primitive_number(&args, 3, "width")?;
            let height = primitive_number(&args, 4, "height")?;
            let radius = primitive_number(&args, 5, "radius")?;
            if radius < 0.0 {
                return runtime("radius must be non-negative");
            }
            let line_width = primitive_int(&args, 7, 1)?.max(1);
            let angle = primitive_opt_number(&args, 8)?.unwrap_or(0.0);
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 6)?
            };
            let mut draw = state.borrow_mut();
            fill_round_rect(
                &mut draw, x, y, width, height, radius, angle, line_width, color,
            );
        }
        "line.arc" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let radius = primitive_number(&args, 3, "radius")?;
            if radius < 0.0 {
                return runtime("radius must be non-negative");
            }
            let start = primitive_number(&args, 4, "startAngle")?;
            let end = primitive_number(&args, 5, "endAngle")?;
            let line_width = primitive_int(&args, 7, 1)?.max(1) as i32;
            let color = {
                let draw = state.borrow();
                primitive_color(&draw, &args, 6)?
            };
            let mut draw = state.borrow_mut();
            stroke_arc(
                &mut draw,
                x,
                y,
                radius.round() as i32,
                start,
                end,
                line_width,
                color,
            );
        }
        "text" => {
            let x = primitive_number(&args, 1, "x")? as i32;
            let y = primitive_number(&args, 2, "y")? as i32;
            let text = String::from_lua(primitive_arg(&args, 3)?, lua)?;
            let color = {
                let draw = state.borrow();
                match primitive_arg(&args, 5)? {
                    Value::Nil => [1.0, 1.0, 1.0, 1.0],
                    value => color_value(&draw, value)?,
                }
            };
            let font = {
                let value = primitive_arg(&args, 4)?;
                value
                    .as_string()
                    .and_then(|text| text.to_str().ok())
                    .map(|text| text.to_owned())
            };
            let mut draw = state.borrow_mut();
            if let Some(font) = font {
                draw_bitmap_text(&mut draw, x, y, &text, &font, color);
            } else {
                let size = primitive_int(&args, 4, 1)? as i32;
                draw_text(&mut draw, x, y, &text, size, color);
            }
        }
        other => return runtime(format!("unknown draw primitive '{}'", other)),
    }
    Ok(())
}

fn primitive_field(kind: PrimitiveKind, key: &str) -> Option<usize> {
    use PrimitiveKind::*;
    Some(match (kind, key) {
        (LineSegment, "x1" | "x0") => 1,
        (LineSegment, "y1" | "y0") => 2,
        (LineSegment, "x2") => 3,
        (LineSegment, "y2") => 4,
        (LineSegment, "color") => 5,
        (LineSegment, "width" | "lineWidth" | "stroke") => 6,
        (FillRect | LineRect, "x") => 1,
        (FillRect | LineRect, "y") => 2,
        (FillRect | LineRect, "width" | "w") => 3,
        (FillRect | LineRect, "height" | "h") => 4,
        (FillRect | LineRect, "color") => 5,
        (FillRect, "angle") => 6,
        (LineRect, "lineWidth" | "stroke") => 6,
        (LineRect, "angle") => 7,
        (FillCircle | LineCircle, "x") => 1,
        (FillCircle | LineCircle, "y") => 2,
        (FillCircle | LineCircle, "radius") => 3,
        (FillCircle | LineCircle, "color") => 4,
        (LineCircle, "lineWidth" | "stroke") => 5,
        (FillEllipse | LineEllipse, "x") => 1,
        (FillEllipse | LineEllipse, "y") => 2,
        (FillEllipse | LineEllipse, "radiusX" | "radius_x" | "rx") => 3,
        (FillEllipse | LineEllipse, "radiusY" | "radius_y" | "ry") => 4,
        (FillEllipse | LineEllipse, "color") => 5,
        (LineEllipse, "lineWidth" | "stroke") => 6,
        (FillTriangle | LineTriangle, "x1") => 1,
        (FillTriangle | LineTriangle, "y1") => 2,
        (FillTriangle | LineTriangle, "x2") => 3,
        (FillTriangle | LineTriangle, "y2") => 4,
        (FillTriangle | LineTriangle, "x3") => 5,
        (FillTriangle | LineTriangle, "y3") => 6,
        (FillTriangle | LineTriangle, "color") => 7,
        (LineTriangle, "lineWidth" | "stroke") => 8,
        (FillPolygon | LinePolygon, "points") => 1,
        (FillPolygon | LinePolygon, "color") => 2,
        (LinePolygon, "lineWidth" | "stroke") => 3,
        (FillRoundRect | LineRoundRect, "x") => 1,
        (FillRoundRect | LineRoundRect, "y") => 2,
        (FillRoundRect | LineRoundRect, "width" | "w") => 3,
        (FillRoundRect | LineRoundRect, "height" | "h") => 4,
        (FillRoundRect | LineRoundRect, "radius") => 5,
        (FillRoundRect | LineRoundRect, "color") => 6,
        (FillRoundRect, "angle") => 7,
        (LineRoundRect, "lineWidth" | "stroke") => 7,
        (LineRoundRect, "angle") => 8,
        (FillGradient, "x") => 1,
        (FillGradient, "y") => 2,
        (FillGradient, "width" | "w") => 3,
        (FillGradient, "height" | "h") => 4,
        (FillGradient, "color1") => 5,
        (FillGradient, "color2") => 6,
        (FillGradient, "mode") => 7,
        (LineArc, "x") => 1,
        (LineArc, "y") => 2,
        (LineArc, "radius") => 3,
        (LineArc, "startAngle" | "start_angle" | "start") => 4,
        (LineArc, "endAngle" | "end_angle" | "end") => 5,
        (LineArc, "color") => 6,
        (LineArc, "lineWidth" | "stroke") => 7,
        (Text, "x") => 1,
        (Text, "y") => 2,
        (Text, "text") => 3,
        (Text, "font" | "size") => 4,
        (Text, "color") => 5,
        _ => return None,
    })
}

fn primitive_attach_fields(lua: &Lua, object: &Table, kind: PrimitiveKind) -> mlua::Result<()> {
    let meta = lua.create_table()?;
    let get_field = lua.create_function(move |_, (table, key): (Table, Value)| {
        let Some(name) = key.as_string().and_then(|name| name.to_str().ok()) else {
            return Ok(Value::Nil);
        };
        let Some(index) = primitive_field(kind, &name) else {
            return Ok(Value::Nil);
        };
        let args: Table = table.raw_get("args")?;
        args.raw_get(index)
    })?;
    meta.set("__index", get_field)?;
    let set_field = lua.create_function(move |_, (table, key, value): (Table, Value, Value)| {
        if let Some(name) = key.as_string().and_then(|name| name.to_str().ok())
            && let Some(index) = primitive_field(kind, &name)
        {
            let args: Table = table.raw_get("args")?;
            args.raw_set(index, value)?;
            return Ok(());
        }
        table.raw_set(key, value)
    })?;
    meta.set("__newindex", set_field)?;
    object.set_metatable(Some(meta))?;
    Ok(())
}

fn primitive_build(lua: &Lua, kind: PrimitiveKind, args: Vec<Value>) -> mlua::Result<Table> {
    if kind == PrimitiveKind::Sprite {
        if args.len() != 1 {
            return runtime("draw.sprite expects a table");
        }
        let Some(object) = args[0].as_table() else {
            return runtime("draw.sprite expects a table");
        };
        object.set("__primitive", kind.as_str())?;
        return Ok(object.clone());
    }
    let args = if args.len() == 1 {
        if let Some(object) = args[0].as_table() {
            primitive_named_args(object, kind)?
        } else {
            args
        }
    } else {
        args
    };
    primitive_validate(kind, args.len())?;
    let object = lua.create_table()?;
    object.set("__primitive", kind.as_str())?;
    let values = lua.create_table()?;
    for (index, value) in args.into_iter().enumerate() {
        values.raw_set(index + 1, value)?;
    }
    object.set("args", values)?;
    primitive_attach_fields(lua, &object, kind)?;
    Ok(object)
}

fn primitive_validate(kind: PrimitiveKind, len: usize) -> mlua::Result<()> {
    let ok = match kind {
        PrimitiveKind::FillRect => (5..=6).contains(&len),
        PrimitiveKind::FillCircle => len == 4,
        PrimitiveKind::FillEllipse => len == 5,
        PrimitiveKind::FillTriangle => len == 7,
        PrimitiveKind::FillPolygon => len == 2,
        PrimitiveKind::FillRoundRect => (6..=7).contains(&len),
        PrimitiveKind::FillGradient => (6..=7).contains(&len),
        PrimitiveKind::LineSegment => (5..=6).contains(&len),
        PrimitiveKind::LineRect => (5..=7).contains(&len),
        PrimitiveKind::LineCircle => (4..=5).contains(&len),
        PrimitiveKind::LineEllipse => (5..=6).contains(&len),
        PrimitiveKind::LineTriangle => (7..=8).contains(&len),
        PrimitiveKind::LinePolygon => (2..=3).contains(&len),
        PrimitiveKind::LineRoundRect => (6..=8).contains(&len),
        PrimitiveKind::LineArc => (6..=7).contains(&len),
        PrimitiveKind::Text => (3..=5).contains(&len),
        PrimitiveKind::Sprite => len == 1,
    };
    if ok {
        Ok(())
    } else {
        runtime(format!("invalid arguments for draw.{}", kind.as_str()))
    }
}

fn primitive_named_args(object: &Table, kind: PrimitiveKind) -> mlua::Result<Vec<Value>> {
    let required = |keys: &[&str]| required_object_field(object, keys);
    let optional = |keys: &[&str]| object_field(object, keys);
    Ok(match kind {
        PrimitiveKind::FillRect => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["color"])?,
            optional(&["angle"])?,
        ],
        PrimitiveKind::FillCircle => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radius"])?,
            required(&["color"])?,
        ],
        PrimitiveKind::FillEllipse => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radiusX", "radius_x", "rx"])?,
            required(&["radiusY", "radius_y", "ry"])?,
            required(&["color"])?,
        ],
        PrimitiveKind::FillTriangle => vec![
            required(&["x1"])?,
            required(&["y1"])?,
            required(&["x2"])?,
            required(&["y2"])?,
            required(&["x3"])?,
            required(&["y3"])?,
            required(&["color"])?,
        ],
        PrimitiveKind::FillPolygon => vec![required(&["points"])?, required(&["color"])?],
        PrimitiveKind::FillRoundRect => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["radius"])?,
            required(&["color"])?,
            optional(&["angle"])?,
        ],
        PrimitiveKind::FillGradient => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["color1"])?,
            required(&["color2"])?,
            optional(&["mode"])?,
        ],
        PrimitiveKind::LineSegment => vec![
            required(&["x1"])?,
            required(&["y1"])?,
            required(&["x2"])?,
            required(&["y2"])?,
            required(&["color"])?,
            optional(&["width"])?,
        ],
        PrimitiveKind::LineRect => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
            optional(&["angle"])?,
        ],
        PrimitiveKind::LineCircle => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radius"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
        ],
        PrimitiveKind::LineEllipse => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radiusX", "radius_x", "rx"])?,
            required(&["radiusY", "radius_y", "ry"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
        ],
        PrimitiveKind::LineTriangle => vec![
            required(&["x1"])?,
            required(&["y1"])?,
            required(&["x2"])?,
            required(&["y2"])?,
            required(&["x3"])?,
            required(&["y3"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
        ],
        PrimitiveKind::LinePolygon => vec![
            required(&["points"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
        ],
        PrimitiveKind::LineRoundRect => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["radius"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
            optional(&["angle"])?,
        ],
        PrimitiveKind::LineArc => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radius"])?,
            required(&["startAngle", "start_angle", "start"])?,
            required(&["endAngle", "end_angle", "end"])?,
            required(&["color"])?,
            optional(&["lineWidth", "stroke"])?,
        ],
        PrimitiveKind::Text => text_object_args(object)?,
        PrimitiveKind::Sprite => Vec::new(),
    })
}

fn primitive_function(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    kind: PrimitiveKind,
    draw_now: bool,
) -> mlua::Result<Function> {
    let state = state.clone();
    lua.create_function(move |lua, args: Variadic<Value>| {
        let object = primitive_build(lua, kind, args.into_iter().collect())?;
        if draw_now {
            primitive_render(lua, &state, &object)?;
        }
        Ok(Value::Table(object))
    })
}

fn primitive_object(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    kind: PrimitiveKind,
) -> mlua::Result<Function> {
    primitive_function(lua, state, kind, false)
}

fn primitive_immediate(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    kind: PrimitiveKind,
) -> mlua::Result<Function> {
    primitive_function(lua, state, kind, true)
}

fn primitive_register_fill(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    table: &Table,
    draw_now: bool,
) -> mlua::Result<()> {
    let make = |kind| {
        if draw_now {
            primitive_immediate(lua, state, kind)
        } else {
            primitive_object(lua, state, kind)
        }
    };
    table.set("rect", make(PrimitiveKind::FillRect)?)?;
    table.set("circle", make(PrimitiveKind::FillCircle)?)?;
    table.set("ellipse", make(PrimitiveKind::FillEllipse)?)?;
    table.set("triangle", make(PrimitiveKind::FillTriangle)?)?;
    table.set("polygon", make(PrimitiveKind::FillPolygon)?)?;
    table.set("roundRect", make(PrimitiveKind::FillRoundRect)?)?;
    table.set("gradient", make(PrimitiveKind::FillGradient)?)?;
    Ok(())
}

fn primitive_register_line(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    table: &Table,
    draw_now: bool,
) -> mlua::Result<()> {
    let make = |kind| {
        if draw_now {
            primitive_immediate(lua, state, kind)
        } else {
            primitive_object(lua, state, kind)
        }
    };
    table.set("segment", make(PrimitiveKind::LineSegment)?)?;
    table.set("rect", make(PrimitiveKind::LineRect)?)?;
    table.set("circle", make(PrimitiveKind::LineCircle)?)?;
    table.set("ellipse", make(PrimitiveKind::LineEllipse)?)?;
    table.set("triangle", make(PrimitiveKind::LineTriangle)?)?;
    table.set("polygon", make(PrimitiveKind::LinePolygon)?)?;
    table.set("roundRect", make(PrimitiveKind::LineRoundRect)?)?;
    table.set("arc", make(PrimitiveKind::LineArc)?)?;
    Ok(())
}

fn massive_build(lua: &Lua, input: Table) -> mlua::Result<Table> {
    let mut entries = Vec::new();
    for entry in input.pairs::<Value, Value>() {
        let (key, value) = entry?;
        let name = match key {
            Value::String(text) => text.to_str()?.to_string(),
            Value::Integer(index) => index.to_string(),
            _ => return runtime("draw.massive keys must be strings or integers"),
        };
        let Some(object) = value.as_table() else {
            return runtime("draw.massive values must be drawable objects");
        };
        let marker: Value = object.get("__primitive")?;
        if marker.is_nil() {
            return runtime("draw.massive values must be drawable objects");
        }
        entries.push((name, Value::Table(object.clone())));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let result = lua.create_table()?;
    result.set("__massive", true)?;
    result.set("count", entries.len())?;
    let list = lua.create_table()?;
    for (index, (name, object)) in entries.into_iter().enumerate() {
        let entry = lua.create_table()?;
        entry.set("name", name)?;
        entry.set("object", object)?;
        list.raw_set(index + 1, entry)?;
    }
    result.set("entries", list)?;
    Ok(result)
}

fn massive_selection(value: Value) -> mlua::Result<(HashSet<String>, HashSet<String>)> {
    let mut only = HashSet::new();
    let mut except = HashSet::new();
    if matches!(value, Value::Nil) {
        return Ok((only, except));
    }
    let Some(table) = value.as_table() else {
        return runtime("massive selection must be a table or nil");
    };
    for item in table.clone().sequence_values::<Value>() {
        let item = item?;
        let Some(name) = item.as_string() else {
            return runtime("massive selection entries must be strings");
        };
        let name = name.to_str()?.to_string();
        if let Some(stripped) = name.strip_prefix('-') {
            except.insert(stripped.to_string());
        } else {
            only.insert(name);
        }
    }
    for (key, target) in [("only", &mut only), ("except", &mut except)] {
        let value: Value = table.get(key)?;
        if matches!(value, Value::Nil) {
            continue;
        }
        let Some(list) = value.as_table() else {
            return runtime(format!("massive selection {} must be a table", key));
        };
        for item in list.clone().sequence_values::<Value>() {
            let item = item?;
            let Some(name) = item.as_string() else {
                return runtime(format!("massive selection {} entries must be strings", key));
            };
            target.insert(name.to_str()?.to_string());
        }
    }
    Ok((only, except))
}

fn massive_draw(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    massive: &Table,
    selection: Value,
) -> mlua::Result<usize> {
    let (only, except) = massive_selection(selection)?;
    let entries: Table = massive.get("entries")?;
    let mut count = 0;
    for index in 1..=entries.raw_len() {
        let entry: Table = entries.raw_get(index)?;
        let name: String = entry.get("name")?;
        if !only.is_empty() && !only.contains(&name) {
            continue;
        }
        if except.contains(&name) {
            continue;
        }
        let object: Table = entry.get("object")?;
        primitive_render(lua, state, &object)?;
        count += 1;
    }
    Ok(count)
}

fn draw_primitive_value(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    value: Value,
    selection: Option<Value>,
) -> mlua::Result<usize> {
    let Some(table) = value.as_table() else {
        return runtime("draw.draw expects a drawable object, array, or massive");
    };
    let massive: Value = table.get("__massive")?;
    if massive.as_boolean() == Some(true) {
        return massive_draw(lua, state, table, selection.unwrap_or(Value::Nil));
    }
    let marker: Value = table.get("__primitive")?;
    if !marker.is_nil() {
        primitive_render(lua, state, table)?;
        return Ok(1);
    }
    let mut count = 0;
    for index in 1..=table.raw_len() {
        let item: Value = table.raw_get(index)?;
        if matches!(item, Value::Nil) {
            continue;
        }
        let Some(object) = item.as_table() else {
            return runtime(format!(
                "draw.draw: item {} must be a drawable object",
                index
            ));
        };
        primitive_render(lua, state, object)?;
        count += 1;
    }
    Ok(count)
}

fn runtime<T>(message: impl Into<String>) -> mlua::Result<T> {
    Err(Error::RuntimeError(message.into()))
}

fn key_alias(name: &str) -> String {
    match name.trim().to_ascii_lowercase().as_str() {
        "esc" => "escape".to_string(),
        "control" => "ctrl".to_string(),
        "return" => "enter".to_string(),
        "del" => "delete".to_string(),
        other => other.to_string(),
    }
}

fn number_value(value: &Value) -> Option<f32> {
    if let Some(number) = value.as_number() {
        return Some(number as f32);
    }
    value.as_integer().map(|integer| integer as f32)
}

fn number_f64(value: &Value) -> Option<f64> {
    if let Some(number) = value.as_number() {
        return Some(number);
    }
    value.as_integer().map(|integer| integer as f64)
}

fn finite_number(value: f64, message: &str) -> mlua::Result<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        runtime(message)
    }
}

fn field_number(table: &Table, key: &str, default: f64) -> mlua::Result<f64> {
    let value: Value = table.get(key)?;
    if matches!(value, Value::Nil) {
        return Ok(default);
    }
    let value = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be a number", key)))?;
    finite_number(value, &format!("{} must be finite", key))
}

fn required_number(table: &Table, key: &str) -> mlua::Result<f64> {
    let value: Value = table.get(key)?;
    if matches!(value, Value::Nil) {
        return runtime(format!("missing '{}'", key));
    }
    let value = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be a number", key)))?;
    finite_number(value, &format!("{} must be finite", key))
}

fn field_integer(table: &Table, key: &str, default: i64) -> mlua::Result<i64> {
    let value: Value = table.get(key)?;
    if matches!(value, Value::Nil) {
        return Ok(default);
    }
    let number = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be an integer", key)))?;
    if !number.is_finite() || number.fract() != 0.0 {
        return runtime(format!("{} must be an integer", key));
    }
    Ok(number as i64)
}

fn optional_integer(values: &[Value], index: usize, default: i64) -> mlua::Result<usize> {
    let Some(value) = values.get(index) else {
        return Ok(default as usize);
    };
    if matches!(value, Value::Nil) {
        return Ok(default as usize);
    }
    let number =
        number_f64(value).ok_or_else(|| Error::RuntimeError("scale must be an integer".into()))?;
    if !number.is_finite() || number.fract() != 0.0 {
        return runtime("scale must be an integer");
    }
    Ok(number as usize)
}

fn field_bool(table: &Table, key: &str, default: bool) -> mlua::Result<bool> {
    let value: Value = table.get(key)?;
    if matches!(value, Value::Nil) {
        return Ok(default);
    }
    value
        .as_boolean()
        .ok_or_else(|| Error::RuntimeError(format!("{} must be a boolean", key)))
}

fn field_u32(table: &Table, key: &str, default: u32) -> mlua::Result<u32> {
    let value: Value = table.get(key)?;
    if matches!(value, Value::Nil) {
        return Ok(default);
    }
    let number = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be an integer", key)))?;
    if !number.is_finite() || number < 0.0 || number > u32::MAX as f64 {
        return runtime(format!("{} must be 0..4294967295", key));
    }
    Ok(number as u32)
}

fn table_value_ci(table: &Table, key: &str) -> mlua::Result<Option<Value>> {
    let value: Value = table.get(key)?;
    if !matches!(value, Value::Nil) {
        return Ok(Some(value));
    }
    let target = key.to_ascii_lowercase();
    for pair in table.clone().pairs::<String, Value>() {
        let (name, value) = pair?;
        if name.to_ascii_lowercase() == target {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

fn field_number_ci(table: &Table, key: &str, default: f64) -> mlua::Result<f64> {
    let Some(value) = table_value_ci(table, key)? else {
        return Ok(default);
    };
    let value = number_f64(&value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be a number", key)))?;
    finite_number(value, &format!("{} must be finite", key))
}

fn merge_spec_tables(lua: &Lua, base: &Table, overrides: &Table) -> mlua::Result<Table> {
    let result = lua.create_table()?;
    for pair in base.clone().pairs::<Value, Value>() {
        let (key, value) = pair?;
        result.set(key, value)?;
    }
    for pair in overrides.clone().pairs::<Value, Value>() {
        let (key, value) = pair?;
        let mut matched = false;
        if let Some(name) = key.as_string().and_then(|name| name.to_str().ok()) {
            let target = name.to_ascii_lowercase();
            for existing in result.clone().pairs::<String, Value>() {
                let (existing_name, _) = existing?;
                if existing_name.to_ascii_lowercase() == target {
                    result.set(existing_name, value.clone())?;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            result.set(key, value)?;
        }
    }
    Ok(result)
}

fn resolve_name(lua: &Lua, state: &Draw, value: Value) -> mlua::Result<String> {
    if let Value::String(_) = &value {
        return String::from_lua(value, lua);
    }
    let id = i64::from_lua(value, lua)?;
    state
        .ids
        .get(&(id as usize))
        .cloned()
        .ok_or_else(|| Error::RuntimeError(format!("unknown shader id {}", id)))
}

fn value_vec4(value: Value, default: [f32; 4]) -> mlua::Result<[f32; 4]> {
    let mut out = default;
    if let Some(number) = number_value(&value) {
        out[0] = number;
        return Ok(out);
    }
    let table = value.as_table().ok_or_else(|| {
        Error::RuntimeError("uniform value must be a number or numeric table".into())
    })?;
    let mut count = 0;
    for item in table.clone().sequence_values::<Value>() {
        if count >= 4 {
            return runtime("uniform value must have at most 4 components");
        }
        out[count] = number_value(&item?)
            .ok_or_else(|| Error::RuntimeError("uniform component must be a number".into()))?;
        count += 1;
    }
    if count == 0 {
        return runtime("uniform value must have at least 1 component");
    }
    Ok(out)
}

fn color_value(state: &Draw, value: Value) -> mlua::Result<[f32; 4]> {
    if let Some(name) = value.as_string().and_then(|string| string.to_str().ok()) {
        return state
            .palette
            .get(name.as_ref())
            .copied()
            .ok_or_else(|| Error::RuntimeError(format!("unknown palette '{}'", name)));
    }
    if let Some(index) = value.as_integer() {
        if index < 0 || index as usize >= state.palette_slots.len() {
            return runtime("palette index is out of range");
        }
        return Ok(state.palette_slots[index as usize]);
    }
    let table = value.as_table().ok_or_else(|| {
        Error::RuntimeError("color must be a palette name, index, or numeric table".into())
    })?;
    let mut values = [0.0f32, 0.0, 0.0, 1.0];
    let mut count = 0;
    for item in table.clone().sequence_values::<Value>() {
        if count >= 4 {
            return runtime("color must have at most 4 components");
        }
        values[count] = number_value(&item?)
            .ok_or_else(|| Error::RuntimeError("color component must be a number".into()))?;
        count += 1;
    }
    if !(3..=4).contains(&count) {
        return runtime("color must have 3 or 4 components");
    }
    values[0] /= 255.0;
    values[1] /= 255.0;
    values[2] /= 255.0;
    if count == 4 && values[3] > 1.0 {
        values[3] /= 255.0;
    }
    Ok(values)
}

enum TerminalColorSpec {
    Solid([u8; 3]),
    Gradient {
        from: [u8; 3],
        to: [u8; 3],
        mode: GradientMode,
    },
}

fn rgb_from_color(color: [f32; 4]) -> [u8; 3] {
    [
        (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn terminal_color_spec(
    state: &Draw,
    value: Value,
    default_mode: GradientMode,
) -> mlua::Result<TerminalColorSpec> {
    if let Some(table) = value.as_table() {
        let from = table.get::<Value>("from")?;
        let to = table.get::<Value>("to")?;
        if !from.is_nil() || !to.is_nil() {
            if from.is_nil() || to.is_nil() {
                return runtime("gradient color requires both 'from' and 'to'");
            }
            let mode = match table.get::<Value>("mode")? {
                Value::String(text) => {
                    let text = text.to_str()?.to_ascii_lowercase();
                    GradientMode::from_name(&text).ok_or_else(|| {
                        Error::RuntimeError(format!("unknown gradient mode '{}'", text))
                    })?
                }
                Value::Nil => default_mode,
                _ => return runtime("gradient mode must be a string"),
            };
            return Ok(TerminalColorSpec::Gradient {
                from: rgb_from_color(color_value(state, from)?),
                to: rgb_from_color(color_value(state, to)?),
                mode,
            });
        }
    }
    Ok(TerminalColorSpec::Solid(rgb_from_color(color_value(
        state, value,
    )?)))
}

fn point_in_convex_polygon(x: f64, y: f64, vertices: &[Vec2]) -> bool {
    if vertices.len() < 3 {
        return false;
    }
    let mut sign = 0.0f64;
    for index in 0..vertices.len() {
        let a = vertices[index];
        let b = vertices[(index + 1) % vertices.len()];
        let cross = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        if cross.abs() <= 1e-9 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if sign != cross.signum() {
            return false;
        }
    }
    true
}

fn restore_canvas(draw: &mut Draw) {
    let id = draw.canvases.active_id();
    if id == 0 {
        return;
    }
    if let Some(canvas) = draw.canvases.get_mut(id) {
        std::mem::swap(&mut draw.frame, &mut canvas.pixels);
        std::mem::swap(&mut draw.width, &mut canvas.width);
        std::mem::swap(&mut draw.height, &mut canvas.height);
    }
    draw.canvases.active = 0;
}

fn select_canvas(draw: &mut Draw, id: usize) -> mlua::Result<usize> {
    let previous = draw.canvases.active_id();
    restore_canvas(draw);
    if id == 0 {
        return Ok(previous);
    }
    if draw.canvases.get(id).is_none() {
        return runtime("draw.setcanvas: canvas is not defined");
    }
    {
        let canvas = draw.canvases.get_mut(id).unwrap();
        std::mem::swap(&mut draw.frame, &mut canvas.pixels);
        std::mem::swap(&mut draw.width, &mut canvas.width);
        std::mem::swap(&mut draw.height, &mut canvas.height);
    }
    draw.canvases.active = id;
    Ok(previous)
}

fn alpha_value(value: f64) -> f64 {
    if value <= 1.0 {
        value.clamp(0.0, 1.0)
    } else {
        (value / 255.0).clamp(0.0, 1.0)
    }
}

fn mixer_volume(value: f64) -> f64 {
    if value <= 1.0 {
        (value * 255.0).clamp(0.0, 255.0)
    } else {
        value.clamp(0.0, 255.0)
    }
}

fn extra_volume(value: f64) -> f64 {
    mixer_volume(value) / 255.0 * 100.0
}

fn legacy_volume(value: f64) -> f64 {
    (value / 100.0 * 255.0).clamp(0.0, 255.0)
}

fn master_gain(master_volume: f64) -> f32 {
    (master_volume / 100.0).clamp(0.0, 1.0) as f32
}

fn extra_pan(value: f64) -> f64 {
    value.clamp(-1.0, 1.0) * 100.0
}

fn legacy_pan(value: f64) -> f64 {
    value / 100.0
}

#[derive(Clone)]
pub(crate) struct LoadedImage {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) pixels: Vec<[u8; 4]>,
}

fn load_image(path: &str) -> Option<LoadedImage> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        return image_png::decode(&bytes);
    }
    if bytes.starts_with(b"qoif") {
        return image_util::decode_qoi(&bytes);
    }
    if bytes.starts_with(b"P6") || bytes.starts_with(b"P3") {
        return image_util::decode_ppm(&bytes);
    }
    if bytes.starts_with(b"P5") || bytes.starts_with(b"P2") {
        return image_util::decode_pgm(&bytes);
    }
    if bytes.starts_with(b"P4") || bytes.starts_with(b"P1") {
        return image_util::decode_pbm(&bytes);
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        return image_util::decode_jpeg(&bytes);
    }
    if bytes.len() >= 18
        && bytes[2] < 12
        && let Some(image) = image_util::decode_tga(&bytes)
    {
        return Some(image);
    }
    if bytes.len() >= 54 && &bytes[0..2] == b"BM" {
        return image_util::decode_bmp(&bytes);
    }
    None
}

fn tile_from_char(ch: char) -> Option<i32> {
    if ch == '.' || ch == ' ' {
        return Some(-1);
    }
    if ch.is_ascii_digit() {
        return Some((ch as u8 - b'0') as i32);
    }
    if ch.is_ascii_lowercase() {
        return Some(10 + (ch as u8 - b'a') as i32);
    }
    if ch.is_ascii_uppercase() {
        return Some(36 + (ch as u8 - b'A') as i32);
    }
    None
}

fn tile_rows(value: &Value) -> mlua::Result<Vec<Vec<i32>>> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("tilemap rows must be a table".into()))?;
    let mut rows = Vec::new();
    for row in table.clone().sequence_values::<Value>() {
        let row = row?;
        let mut cells = Vec::new();
        if let Some(text) = row.as_string().and_then(|text| text.to_str().ok()) {
            for ch in text.chars() {
                cells.push(
                    tile_from_char(ch)
                        .ok_or_else(|| Error::RuntimeError("invalid tile character".into()))?,
                );
            }
        } else if let Some(table) = row.as_table() {
            for cell in table.clone().sequence_values::<Value>() {
                let cell = cell?;
                if matches!(cell, Value::Nil) {
                    cells.push(-1);
                } else {
                    cells.push(
                        number_f64(&cell)
                            .ok_or_else(|| Error::RuntimeError("tile must be a number".into()))?
                            as i32,
                    );
                }
            }
        } else {
            return runtime("tilemap row must be a string or table");
        }
        rows.push(cells);
    }
    Ok(rows)
}

fn read_vlq(bytes: &[u8], cursor: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for _ in 0..4 {
        let byte = *bytes.get(*cursor)?;
        *cursor += 1;
        value = (value << 7) | (byte & 0x7f) as u32;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

fn midi_note_frequency(note: u8) -> f32 {
    440.0 * 2.0f32.powf((note as f32 - 69.0) / 12.0)
}

fn parse_midi(path: &str) -> Option<(Vec<Note>, f64)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 14 || &bytes[0..4] != b"MThd" {
        return None;
    }
    let header_len = u32::from_be_bytes(bytes[4..8].try_into().ok()?) as usize;
    if bytes.len() < 8 + header_len {
        return None;
    }
    let division = u16::from_be_bytes(bytes[12..14].try_into().ok()?) as f64;
    if division < 1.0 {
        return None;
    }
    let mut cursor = 8 + header_len;
    let mut tempo = 500_000u32;
    let mut events: Vec<(u64, u8, u8, u64)> = Vec::new();
    while cursor + 8 <= bytes.len() {
        if &bytes[cursor..cursor + 4] != b"MTrk" {
            break;
        }
        let length = u32::from_be_bytes(bytes[cursor + 4..cursor + 8].try_into().ok()?) as usize;
        cursor += 8;
        if bytes.len() < cursor + length {
            return None;
        }
        let end = cursor + length;
        let mut tick = 0u64;
        let mut running_status = 0u8;
        while cursor < end {
            tick += read_vlq(&bytes[..end], &mut cursor)? as u64;
            let mut status = *bytes.get(cursor)?;
            if status & 0x80 != 0 {
                cursor += 1;
                if status != 0xff {
                    running_status = status;
                }
            } else {
                status = running_status;
            }
            if status == 0xff {
                let kind = *bytes.get(cursor)?;
                cursor += 1;
                let size = read_vlq(&bytes[..end], &mut cursor)? as usize;
                if cursor + size > end {
                    return None;
                }
                if kind == 0x51 && size >= 3 {
                    tempo = ((bytes[cursor] as u32) << 16)
                        | ((bytes[cursor + 1] as u32) << 8)
                        | bytes[cursor + 2] as u32;
                }
                cursor += size;
                continue;
            }
            let channel = status & 0x0f;
            let kind = status & 0xf0;
            let (a, b) = match kind {
                0x80 | 0x90 | 0xa0 | 0xb0 | 0xe0 => {
                    if cursor + 2 > end {
                        return None;
                    }
                    let values = (bytes[cursor], bytes[cursor + 1]);
                    cursor += 2;
                    values
                }
                0xc0 | 0xd0 => {
                    let value = *bytes.get(cursor)?;
                    cursor += 1;
                    (value, 0)
                }
                _ => return None,
            };
            if channel == 9 {
                continue;
            }
            if kind == 0x90 && b > 0 {
                events.push((tick, a, b, 0));
            } else if kind == 0x80 || (kind == 0x90 && b == 0) {
                let note = a;
                if let Some(position) = events
                    .iter()
                    .rposition(|item| item.1 == note && item.3 == 0)
                {
                    events[position].3 = tick;
                }
            }
        }
        cursor = end;
    }
    let beats_per_second = 60_000_000.0 / tempo as f64 / 60.0;
    let mut notes = Vec::new();
    for (start, note, _, end) in events {
        if end <= start {
            continue;
        }
        notes.push(Note {
            frequency: midi_note_frequency(note),
            beats: ((end - start) as f64 / division) as f32,
        });
    }
    notes.sort_by_key(|note| (note.frequency * 1000.0) as u64);
    Some((notes, beats_per_second))
}

#[derive(Clone, Copy, PartialEq)]
enum LegacyShapeKind {
    Point,
    Circle,
    Polygon,
}

struct LegacyShape {
    kind: LegacyShapeKind,
    center: (f64, f64),
    radius: f64,
    points: Vec<(f64, f64)>,
}

impl LegacyShape {
    fn contains(&self, point: (f64, f64)) -> bool {
        match self.kind {
            LegacyShapeKind::Point => {
                (point.0 - self.center.0).abs() < 0.6 && (point.1 - self.center.1).abs() < 0.6
            }
            LegacyShapeKind::Circle => {
                let dx = point.0 - self.center.0;
                let dy = point.1 - self.center.1;
                dx * dx + dy * dy <= self.radius * self.radius
            }
            LegacyShapeKind::Polygon => {
                if self.points.len() < 3 {
                    return false;
                }
                let mut inside = false;
                let mut previous = self.points.len() - 1;
                for current in 0..self.points.len() {
                    let (ax, ay) = self.points[previous];
                    let (bx, by) = self.points[current];
                    if (ay > point.1) != (by > point.1)
                        && point.0 < (bx - ax) * (point.1 - ay) / (by - ay) + ax
                    {
                        inside = !inside;
                    }
                    previous = current;
                }
                inside
            }
        }
    }
}

fn shape_field_number(table: &Table, key: &str) -> mlua::Result<f64> {
    let value: Value = table.get(key)?;
    number_f64(&value).ok_or_else(|| Error::RuntimeError(format!("shape {} must be a number", key)))
}

fn rotate_points(points: &[(f64, f64)], center: (f64, f64), angle_deg: f64) -> Vec<(f64, f64)> {
    let radians = angle_deg.to_radians();
    let c = radians.cos();
    let s = radians.sin();
    points
        .iter()
        .map(|(x, y)| {
            let dx = x - center.0;
            let dy = y - center.1;
            (center.0 + dx * c - dy * s, center.1 + dx * s + dy * c)
        })
        .collect()
}

fn parse_legacy_shape(lua: &Lua, draw: &Draw, value: Value) -> mlua::Result<LegacyShape> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("collision arguments must be tables".into()))?;
    for key in ["point", "circle", "square", "triangle"] {
        let part: Value = table.get(key)?;
        if let Some(part) = part.as_table() {
            return match key {
                "point" => {
                    let x = shape_field_number(part, "x")?;
                    let y = shape_field_number(part, "y")?;
                    Ok(LegacyShape {
                        kind: LegacyShapeKind::Point,
                        center: (x, y),
                        radius: 0.0,
                        points: vec![(x, y)],
                    })
                }
                "circle" => {
                    let x = shape_field_number(part, "x")?;
                    let y = shape_field_number(part, "y")?;
                    let radius = shape_field_number(part, "radius")?.abs();
                    Ok(LegacyShape {
                        kind: LegacyShapeKind::Circle,
                        center: (x, y),
                        radius,
                        points: Vec::new(),
                    })
                }
                "square" => {
                    let x = shape_field_number(part, "x")?;
                    let y = shape_field_number(part, "y")?;
                    let width = shape_field_number(part, "width")?.abs();
                    let height = shape_field_number(part, "height")?.abs();
                    let angle: f64 = {
                        let value: Value = part.get("angle")?;
                        value.as_number().unwrap_or(0.0)
                    };
                    let center = (x + width * 0.5, y + height * 0.5);
                    let corners = [
                        (x, y),
                        (x + width, y),
                        (x + width, y + height),
                        (x, y + height),
                    ];
                    Ok(LegacyShape {
                        kind: LegacyShapeKind::Polygon,
                        center,
                        radius: width.max(height) * 0.5,
                        points: rotate_points(&corners, center, angle),
                    })
                }
                _ => {
                    let x1 = shape_field_number(part, "x1")?;
                    let y1 = shape_field_number(part, "y1")?;
                    let x2 = shape_field_number(part, "x2")?;
                    let y2 = shape_field_number(part, "y2")?;
                    let x3 = shape_field_number(part, "x3")?;
                    let y3 = shape_field_number(part, "y3")?;
                    Ok(LegacyShape {
                        kind: LegacyShapeKind::Polygon,
                        center: ((x1 + x2 + x3) / 3.0, (y1 + y2 + y3) / 3.0),
                        radius: 0.0,
                        points: vec![(x1, y1), (x2, y2), (x3, y3)],
                    })
                }
            };
        }
    }
    let name: String = {
        let value: Value = table.get("sprite")?;
        if let Some(name) = value.as_string().and_then(|name| name.to_str().ok()) {
            name.to_string()
        } else if let Some(part) = value.as_table() {
            String::from_lua(part.get("name")?, lua)?
        } else {
            return runtime("draw.collision: expected sprite, point, circle, square, or triangle");
        }
    };
    let sprite = draw
        .sprites
        .get(&name)
        .ok_or_else(|| Error::RuntimeError(format!("unknown sprite '{}'", name)))?;
    let x = shape_field_number(table, "x")?;
    let y = shape_field_number(table, "y")?;
    let scale = {
        let value: Value = table.get("scale")?;
        value.as_number().unwrap_or(1.0).max(1.0)
    };
    let angle = {
        let value: Value = table.get("angle")?;
        value.as_number().unwrap_or(0.0)
    };
    let flip: Value = table.get("flip")?;
    let flip_x = flip
        .as_table()
        .and_then(|table| table.raw_get::<Value>(1).ok())
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let flip_y = flip
        .as_table()
        .and_then(|table| table.raw_get::<Value>(2).ok())
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let pivot: Value = table.get("pivot")?;
    let pivot_x = pivot
        .as_table()
        .and_then(|table| table.raw_get::<Value>(1).ok())
        .and_then(|value| number_f64(&value))
        .unwrap_or(sprite.width as f64 * 0.5);
    let pivot_y = pivot
        .as_table()
        .and_then(|table| table.raw_get::<Value>(2).ok())
        .and_then(|value| number_f64(&value))
        .unwrap_or(sprite.height as f64 * 0.5);
    let flipped_pivot_x = if flip_x {
        sprite.width as f64 - pivot_x
    } else {
        pivot_x
    };
    let flipped_pivot_y = if flip_y {
        sprite.height as f64 - pivot_y
    } else {
        pivot_y
    };
    let start_x = x - flipped_pivot_x * scale;
    let start_y = y - flipped_pivot_y * scale;
    let center = (
        start_x + sprite.width as f64 * scale * 0.5,
        start_y + sprite.height as f64 * scale * 0.5,
    );
    let radians = angle.to_radians();
    let c = radians.cos();
    let s = radians.sin();
    let mut points = Vec::new();
    for (row_index, row) in sprite.rows.iter().enumerate() {
        for (column, index) in row.iter().enumerate() {
            if *index < 0 {
                continue;
            }
            let local_x = column as f64 * scale + scale * 0.5;
            let local_y = row_index as f64 * scale + scale * 0.5;
            let dx = local_x - sprite.width as f64 * scale * 0.5;
            let dy = local_y - sprite.height as f64 * scale * 0.5;
            points.push((center.0 + dx * c - dy * s, center.1 + dx * s + dy * c));
        }
    }
    Ok(LegacyShape {
        kind: LegacyShapeKind::Polygon,
        center,
        radius: 0.0,
        points,
    })
}

fn point_segment_distance(point: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq <= 0.0 {
        0.0
    } else {
        (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / length_sq).clamp(0.0, 1.0)
    };
    let projected = (a.0 + dx * t, a.1 + dy * t);
    ((point.0 - projected.0).powi(2) + (point.1 - projected.1).powi(2)).sqrt()
}

fn shapes_overlap(a: &LegacyShape, b: &LegacyShape) -> bool {
    match (a.kind, b.kind) {
        (LegacyShapeKind::Circle, LegacyShapeKind::Circle) => {
            let dx = a.center.0 - b.center.0;
            let dy = a.center.1 - b.center.1;
            (dx * dx + dy * dy).sqrt() <= a.radius + b.radius
        }
        (LegacyShapeKind::Circle, _) | (_, LegacyShapeKind::Circle) => {
            let (circle, polygon) = if a.kind == LegacyShapeKind::Circle {
                (a, b)
            } else {
                (b, a)
            };
            if polygon.contains(circle.center) {
                return true;
            }
            polygon.points.iter().any(|point| {
                let dx = point.0 - circle.center.0;
                let dy = point.1 - circle.center.1;
                dx * dx + dy * dy <= circle.radius * circle.radius
            }) || polygon.points.windows(2).any(|pair| {
                point_segment_distance(circle.center, pair[0], pair[1]) <= circle.radius
            }) || (polygon.points.len() > 2
                && point_segment_distance(
                    circle.center,
                    polygon.points[polygon.points.len() - 1],
                    polygon.points[0],
                ) <= circle.radius)
        }
        _ => {
            if !a.points.is_empty() && a.points.iter().any(|point| b.contains(*point)) {
                return true;
            }
            if !b.points.is_empty() && b.points.iter().any(|point| a.contains(*point)) {
                return true;
            }
            if a.points.len() >= 3 && b.points.len() >= 3 {
                for polygon in [a.points.as_slice(), b.points.as_slice()] {
                    let mut edges: Vec<[(f64, f64); 2]> =
                        polygon.windows(2).map(|pair| [pair[0], pair[1]]).collect();
                    if polygon.len() > 2 {
                        edges.push([polygon[polygon.len() - 1], polygon[0]]);
                    }
                    for pair in &edges {
                        let dx = pair[1].0 - pair[0].0;
                        let dy = pair[1].1 - pair[0].1;
                        let length = (dx * dx + dy * dy).sqrt();
                        if length <= 0.0 {
                            continue;
                        }
                        let axis = (-dy / length, dx / length);
                        let project = |points: &[(f64, f64)]| {
                            let mut min = f64::INFINITY;
                            let mut max = f64::NEG_INFINITY;
                            for point in points {
                                let value = point.0 * axis.0 + point.1 * axis.1;
                                min = min.min(value);
                                max = max.max(value);
                            }
                            (min, max)
                        };
                        let (amin, amax) = project(&a.points);
                        let (bmin, bmax) = project(&b.points);
                        if amax < bmin || bmax < amin {
                            return false;
                        }
                    }
                }
                return true;
            }
            false
        }
    }
}

fn legacy_angle_from_vector(dx: f64, dy: f64) -> Option<f64> {
    if !dx.is_finite() || !dy.is_finite() || dx * dx + dy * dy < 1e-18 {
        return None;
    }
    let degrees = dy.atan2(dx).to_degrees().round().rem_euclid(360.0);
    Some(degrees)
}

fn legacy_shapes_same_kind(a: &LegacyShape, b: &LegacyShape) -> bool {
    a.kind == b.kind && a.points.len() == b.points.len()
}

fn interpolate_legacy_shape(a: &LegacyShape, b: &LegacyShape, t: f64) -> Option<LegacyShape> {
    if !legacy_shapes_same_kind(a, b) {
        return None;
    }
    let lerp = |x: f64, y: f64| x + (y - x) * t;
    let points = if a.points.is_empty() {
        Vec::new()
    } else {
        a.points
            .iter()
            .zip(b.points.iter())
            .map(|(from, to)| (lerp(from.0, to.0), lerp(from.1, to.1)))
            .collect()
    };
    Some(LegacyShape {
        kind: a.kind,
        center: (lerp(a.center.0, b.center.0), lerp(a.center.1, b.center.1)),
        radius: lerp(a.radius, b.radius),
        points,
    })
}

fn legacy_surface_angle(
    shape: &LegacyShape,
    contact: (f64, f64),
    other_center: (f64, f64),
) -> Option<f64> {
    match shape.kind {
        LegacyShapeKind::Point => legacy_angle_from_vector(
            other_center.0 - shape.center.0,
            other_center.1 - shape.center.1,
        ),
        LegacyShapeKind::Circle => {
            let mut dx = contact.0 - shape.center.0;
            let mut dy = contact.1 - shape.center.1;
            if dx * dx + dy * dy < 1e-12 {
                dx = other_center.0 - shape.center.0;
                dy = other_center.1 - shape.center.1;
            }
            legacy_angle_from_vector(dx, dy)
        }
        LegacyShapeKind::Polygon => {
            if shape.points.len() < 3 {
                return legacy_angle_from_vector(
                    contact.0 - shape.center.0,
                    contact.1 - shape.center.1,
                );
            }
            let mut best = f64::INFINITY;
            let mut normal = (0.0, 0.0);
            for (index, start) in shape.points.iter().enumerate() {
                let end = shape.points[(index + 1) % shape.points.len()];
                let ex = end.0 - start.0;
                let ey = end.1 - start.1;
                let length_sq = ex * ex + ey * ey;
                if length_sq <= 0.0 {
                    continue;
                }
                let t = (((contact.0 - start.0) * ex + (contact.1 - start.1) * ey) / length_sq)
                    .clamp(0.0, 1.0);
                let qx = start.0 + ex * t;
                let qy = start.1 + ey * t;
                let distance = (contact.0 - qx).powi(2) + (contact.1 - qy).powi(2);
                if distance >= best {
                    continue;
                }
                best = distance;
                let mut nx = ey;
                let mut ny = -ex;
                if nx * (shape.center.0 - start.0) + ny * (shape.center.1 - start.1) > 0.0 {
                    nx = -nx;
                    ny = -ny;
                }
                normal = (nx, ny);
            }
            legacy_angle_from_vector(normal.0, normal.1)
        }
    }
}

fn tile_is_solid(map: &TileMap, tile: i32) -> bool {
    tile >= 0 && (map.solid_all || map.solid.contains(&tile))
}

fn clear_tilemap_body_ids(draw: &mut Draw, name: Option<&str>) {
    for map in draw.tilemaps.map.values_mut() {
        if name.is_none_or(|target| map.name == target) {
            map.body_ids.clear();
        }
    }
}

fn sync_tilemap_bodies(draw: &mut Draw, name: &str) {
    let Some(map) = draw.tilemaps.get(name).cloned() else {
        return;
    };
    for id in &map.body_ids {
        draw.physics.remove_body(*id);
    }
    let mut body_ids = Vec::new();
    let size = map.size as f64;
    for (row, cells) in map.rows.iter().enumerate() {
        for (column, tile) in cells.iter().enumerate() {
            if !tile_is_solid(&map, *tile) {
                continue;
            }
            let body = Body {
                shape: ShapeKind::Box,
                kind: BodyType::Static,
                x: (column as f64 + 0.5) * size,
                y: (row as f64 + 0.5) * size,
                half_w: size * 0.5,
                half_h: size * 0.5,
                ..Body::default()
            };
            if let Some(id) = draw.physics.add_body(body) {
                body_ids.push(id);
            }
        }
    }
    if let Some(map) = draw.tilemaps.get_mut(name) {
        map.body_ids = body_ids;
    }
}

fn contact_point(a: &LegacyShape, b: &LegacyShape) -> (f64, f64) {
    let mut found = Vec::new();
    for point in &b.points {
        if a.contains(*point) {
            found.push(*point);
        }
    }
    for point in &a.points {
        if b.contains(*point) {
            found.push(*point);
        }
    }
    if found.is_empty() {
        return b.center;
    }
    let x = found.iter().map(|point| point.0).sum::<f64>() / found.len() as f64;
    let y = found.iter().map(|point| point.1).sum::<f64>() / found.len() as f64;
    (x, y)
}

fn draw_ttf(
    draw: &mut Draw,
    name: &str,
    x: f64,
    y: f64,
    text: &str,
    color: [f32; 4],
    alpha: f64,
) -> bool {
    let Some(font) = draw.ttf_fonts.get(name) else {
        return false;
    };
    let size = font.size as f64;
    let scaled = font.font.as_scaled(font.size);
    let bold = font.style.contains("bold");
    let italic = font.style.contains("italic");
    let outline = font.outline.max(0.0) as f64;
    let bold_shift = if bold {
        (font.size * 0.045).max(0.75) as f64
    } else {
        0.0
    };
    let italic_shear = if italic { 0.22 } else { 0.0 };
    let mut offsets = Vec::new();
    if bold {
        offsets.push((-bold_shift, 0.0));
        offsets.push((bold_shift, 0.0));
    }
    offsets.push((0.0, 0.0));
    if outline > 0.0 {
        let steps = ((outline * 5.0).ceil() as usize).clamp(8, 48);
        let base = offsets.clone();
        let mut expanded = Vec::with_capacity(base.len() * steps);
        for step in 0..steps {
            let angle = std::f64::consts::TAU * step as f64 / steps as f64;
            let ox = outline * angle.cos();
            let oy = outline * angle.sin();
            for &(bx, by) in &base {
                expanded.push((bx + ox, by + oy));
            }
        }
        offsets = expanded;
    }
    let mut samples = Vec::new();
    let mut cursor_x = x;
    let mut cursor_y = y;
    for ch in text.chars() {
        if ch == '\n' {
            cursor_x = x;
            cursor_y += size;
            continue;
        }
        let id = font.font.glyph_id(ch);
        let glyph = id.with_scale_and_position(font.size, point(0.0, 0.0));
        if let Some(outlined) = font.font.outline_glyph(glyph) {
            let baseline_local = -outlined.px_bounds().min.y as f64;
            let mut glyph_samples = Vec::new();
            outlined.draw(|gx, gy, coverage| {
                if coverage > 0.0 {
                    glyph_samples.push((gx as f64, gy as f64, coverage));
                }
            });
            for (gx, gy, coverage) in glyph_samples {
                let shear_dx = italic_shear * (baseline_local - gy);
                for &(ox, oy) in &offsets {
                    samples.push((
                        (cursor_x + gx + ox + shear_dx).round() as i32,
                        (cursor_y + gy + oy).round() as i32,
                        coverage,
                    ));
                }
            }
        }
        cursor_x += scaled.h_advance(id) as f64;
    }
    samples.sort_unstable_by_key(|&(px, py, _)| (py, px));
    let scale = alpha.clamp(0.0, 1.0);
    let mut index = 0;
    while index < samples.len() {
        let (px, py, mut coverage) = samples[index];
        index += 1;
        while index < samples.len() && samples[index].0 == px && samples[index].1 == py {
            coverage = coverage.max(samples[index].2);
            index += 1;
        }
        let mut tinted = color;
        tinted[3] *= coverage.min(1.0) * scale as f32;
        put_pixel(draw, px, py, tinted);
    }
    true
}

fn ttf_metrics(draw: &Draw, name: &str, text: &str) -> Option<(f64, f64)> {
    let font = draw.ttf_fonts.get(name)?;
    let size = font.size as f64;
    let scaled = font.font.as_scaled(font.size);
    let mut line_width = 0.0_f64;
    let mut max_width = 0.0_f64;
    let mut lines = 1;
    for ch in text.chars() {
        if ch == '\n' {
            max_width = max_width.max(line_width);
            line_width = 0.0;
            lines += 1;
            continue;
        }
        line_width += scaled.h_advance(font.font.glyph_id(ch)) as f64;
    }
    max_width = max_width.max(line_width);
    if font.style.contains("italic") {
        max_width += size * 0.22;
    }
    let padding = font.outline.max(0.0) as f64 * 2.0;
    Some((max_width + padding, size * lines as f64 + padding))
}

fn color_distance(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) + (a[3] - b[3]).powi(2)
}

fn nearest_color(colors: &[[f32; 4]], color: &[f32; 4]) -> Option<usize> {
    colors
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            color_distance(a, color)
                .partial_cmp(&color_distance(b, color))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _)| index)
}

fn register_image_sprite_data(
    draw: &mut Draw,
    name: &str,
    image: &LoadedImage,
    max_colors: usize,
    use_alpha: bool,
    palette: Option<&[[f32; 4]]>,
) -> Option<(usize, usize, usize)> {
    let limit = max_colors.clamp(1, 256);
    let mut colors: Vec<[f32; 4]> = palette
        .filter(|colors| !colors.is_empty())
        .map(|colors| colors.to_vec())
        .unwrap_or_default();
    let mut rows = Vec::with_capacity(image.height);
    for row in image.pixels.chunks(image.width) {
        let mut cells = Vec::with_capacity(image.width);
        for pixel in row {
            let color = [
                pixel[0] as f32 / 255.0,
                pixel[1] as f32 / 255.0,
                pixel[2] as f32 / 255.0,
                if use_alpha {
                    pixel[3] as f32 / 255.0
                } else {
                    1.0
                },
            ];
            let index = if !colors.is_empty() {
                nearest_color(&colors, &color)?
            } else {
                match colors.iter().position(|stored| {
                    (stored[0] - color[0]).abs() < 0.002
                        && (stored[1] - color[1]).abs() < 0.002
                        && (stored[2] - color[2]).abs() < 0.002
                        && (stored[3] - color[3]).abs() < 0.002
                }) {
                    Some(index) => index,
                    None if colors.len() < limit => {
                        colors.push(color);
                        colors.len() - 1
                    }
                    None => nearest_color(&colors, &color)?,
                }
            };
            cells.push(index as i32);
        }
        rows.push(cells);
    }
    let sprite_index = match draw.sprite_order.iter().position(|old| old == name) {
        Some(index) => index,
        None => {
            draw.sprite_order.push(name.to_string());
            draw.sprite_order.len() - 1
        }
    };
    draw.sprites.insert(
        name.to_string(),
        Sprite {
            width: image.width,
            height: image.height,
            rows,
            colors: colors.clone(),
        },
    );
    if draw.palette_slots.len() < colors.len() {
        draw.palette_slots.resize(colors.len(), [0.0; 4]);
        draw.palette_order.resize(colors.len(), String::new());
    }
    for (slot, color) in colors.iter().enumerate() {
        draw.palette_slots[slot] = *color;
        draw.palette_order[slot].clear();
    }
    Some((sprite_index, 0, colors.len()))
}

fn asset_name_from_path(path: &str) -> Option<String> {
    let file = path.rsplit(['/', '\\']).next()?;
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    (!stem.is_empty()).then(|| stem.to_string())
}

fn save_image(path: &str, image: &LoadedImage) -> bool {
    let lower = path.to_ascii_lowercase();
    let bytes = if lower.ends_with(".ppm") {
        Some(image_util::encode_ppm(image))
    } else if lower.ends_with(".bmp") {
        Some(image_util::encode_bmp(image))
    } else if lower.ends_with(".qoi") {
        image_util::encode_qoi(image)
    } else if lower.ends_with(".png") {
        image_png::encode(image)
    } else {
        return false;
    };
    let Some(bytes) = bytes else {
        return false;
    };
    std::fs::write(path, bytes).is_ok()
}

fn import_values(table: Option<&Table>) -> mlua::Result<Vec<Value>> {
    let Some(table) = table else {
        return Ok(Vec::new());
    };
    table
        .clone()
        .sequence_values::<Value>()
        .collect::<mlua::Result<Vec<Value>>>()
}

fn import_named(table: Option<&Table>, key: &str) -> Option<Value> {
    let value = table?.get::<Value>(key).ok()?;
    (!matches!(value, Value::Nil)).then_some(value)
}

fn import_bool(value: Option<&Value>, default: bool) -> bool {
    let Some(value) = value else {
        return default;
    };
    if let Some(flag) = value.as_boolean() {
        flag
    } else if let Some(number) = number_f64(value) {
        number != 0.0
    } else if let Some(text) = value.as_string().and_then(|text| text.to_str().ok()) {
        matches!(text.to_ascii_lowercase().as_str(), "1" | "true" | "yes")
    } else {
        default
    }
}

fn import_int(value: Option<&Value>, default: i64) -> i64 {
    value
        .and_then(number_f64)
        .map(|number| number as i64)
        .unwrap_or(default)
}

fn import_palette(draw: &Draw, value: Option<&Value>) -> mlua::Result<Vec<[f32; 4]>> {
    let Some(table) = value.and_then(Value::as_table) else {
        return Ok(Vec::new());
    };
    let mut colors = Vec::new();
    for entry in table.clone().sequence_values::<Value>() {
        colors.push(color_value(draw, entry?)?);
    }
    Ok(colors)
}

fn draw_bitmap_text(
    draw: &mut Draw,
    x: i32,
    y: i32,
    text: &str,
    font_name: &str,
    color: [f32; 4],
) -> bool {
    let Some(font) = draw.bitmap_fonts.get(font_name).cloned() else {
        return false;
    };
    let Some(sprite) = draw.sprites.get(&font.sprite).cloned() else {
        return false;
    };
    let columns = sprite.width / font.cell_width.max(1);
    if columns == 0 {
        return false;
    }
    let mut cursor_x = x;
    let mut cursor_y = y;
    for ch in text.chars() {
        if ch == '\n' {
            cursor_x = x;
            cursor_y += font.cell_height as i32 * font.scale as i32;
            continue;
        }
        let code = ch as u32;
        if code < font.first as u32 {
            continue;
        }
        let slot = (code - font.first as u32) as usize;
        let cell_x = slot % columns;
        let cell_y = slot / columns;
        for py in 0..font.cell_height {
            for px in 0..font.cell_width {
                let source_x = cell_x * font.cell_width + px;
                let source_y = cell_y * font.cell_height + py;
                let Some(index) = sprite
                    .rows
                    .get(source_y)
                    .and_then(|row| row.get(source_x))
                    .copied()
                else {
                    continue;
                };
                if index < 0 {
                    continue;
                }
                let Some(source) = sprite.colors.get(index as usize).copied() else {
                    continue;
                };
                let mut mixed = color;
                mixed[3] *= source[3];
                for sy in 0..font.scale {
                    for sx in 0..font.scale {
                        put_pixel(
                            draw,
                            cursor_x + px as i32 * font.scale as i32 + sx as i32,
                            cursor_y + py as i32 * font.scale as i32 + sy as i32,
                            mixed,
                        );
                    }
                }
            }
        }
        cursor_x += font.cell_width as i32 * font.scale as i32;
    }
    true
}

fn note_frequency(note: &str) -> Option<f32> {
    let text = note.trim();
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut semitone = match bytes[0].to_ascii_uppercase() {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut index = 1;
    if index < bytes.len() {
        match bytes[index] {
            b'#' => {
                semitone += 1;
                index += 1;
            }
            b'b' => {
                semitone -= 1;
                index += 1;
            }
            _ => {}
        }
    }
    let octave: i32 = text.get(index..)?.parse().ok()?;
    let midi = (octave + 1) * 12 + semitone;
    Some(440.0 * 2.0f32.powf((midi - 69) as f32 / 12.0))
}

fn parse_notes(value: Value) -> mlua::Result<Vec<Note>> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("melody notes must be a table".into()))?;
    let mut notes = Vec::new();
    for item in table.clone().sequence_values::<Value>() {
        let item = item?;
        let (note, beats) = if let Some(entry) = item.as_table() {
            let named = entry
                .get::<Value>("note")
                .ok()
                .filter(|value| !matches!(value, Value::Nil));
            let note = match named {
                Some(value) => value,
                None => entry.get::<Value>(1)?,
            };
            let duration = entry
                .get::<Value>("duration")
                .ok()
                .filter(|value| !matches!(value, Value::Nil));
            let beats = match duration {
                Some(value) => number_value(&value),
                None => entry
                    .get::<Value>(2)
                    .ok()
                    .filter(|value| !matches!(value, Value::Nil))
                    .and_then(|value| number_value(&value)),
            }
            .unwrap_or(1.0);
            (note, beats)
        } else {
            (item.clone(), 1.0)
        };
        let frequency = note
            .as_string()
            .and_then(|string| string.to_str().ok())
            .and_then(|string| note_frequency(string.as_ref()))
            .unwrap_or(0.0);
        notes.push(Note {
            frequency,
            beats: beats.max(0.01),
        });
    }
    Ok(notes)
}

fn append_note(player: &Player, wave: &str, frequency: f32, duration: Duration, amplitude: f32) {
    if frequency <= 0.0 {
        player.append(SineWave::new(440.0).take_duration(duration).amplify(0.0));
        return;
    }
    let gain = amplitude
        * match wave {
            "square" => 0.12,
            "saw" | "sawtooth" => 0.16,
            "triangle" => 0.22,
            _ => 0.2,
        };
    match wave {
        "square" => player.append(
            SquareWave::new(frequency)
                .take_duration(duration)
                .amplify(gain),
        ),
        "saw" | "sawtooth" => player.append(
            SawtoothWave::new(frequency)
                .take_duration(duration)
                .amplify(gain),
        ),
        "triangle" => player.append(
            TriangleWave::new(frequency)
                .take_duration(duration)
                .amplify(gain),
        ),
        _ => player.append(
            SineWave::new(frequency)
                .take_duration(duration)
                .amplify(gain),
        ),
    }
}

fn button_name(button: Button) -> Option<&'static str> {
    match button {
        Button::South => Some("a"),
        Button::East => Some("b"),
        Button::North => Some("x"),
        Button::West => Some("y"),
        Button::C => Some("c"),
        Button::Z => Some("z"),
        Button::LeftTrigger => Some("lb"),
        Button::LeftTrigger2 => Some("lt"),
        Button::RightTrigger => Some("rb"),
        Button::RightTrigger2 => Some("rt"),
        Button::Select => Some("back"),
        Button::Start => Some("start"),
        Button::Mode => Some("mode"),
        Button::LeftThumb => Some("l3"),
        Button::RightThumb => Some("r3"),
        Button::DPadUp => Some("dpadup"),
        Button::DPadDown => Some("dpaddown"),
        Button::DPadLeft => Some("dpadleft"),
        Button::DPadRight => Some("dpadright"),
        _ => None,
    }
}

fn axis_name(axis: Axis) -> Option<&'static str> {
    match axis {
        Axis::LeftStickX => Some("leftx"),
        Axis::LeftStickY => Some("lefty"),
        Axis::RightStickX => Some("rightx"),
        Axis::RightStickY => Some("righty"),
        Axis::DPadX => Some("dpadx"),
        Axis::DPadY => Some("dpady"),
        Axis::LeftZ => Some("triggerleft"),
        Axis::RightZ => Some("triggerright"),
        _ => None,
    }
}

fn gamepad_button(name: &str) -> Option<Button> {
    match name.trim().to_ascii_lowercase().as_str() {
        "a" | "south" | "cross" => Some(Button::South),
        "b" | "east" | "circle" => Some(Button::East),
        "x" | "north" | "triangle" => Some(Button::North),
        "y" | "west" | "square" => Some(Button::West),
        "c" => Some(Button::C),
        "z" => Some(Button::Z),
        "lb" | "leftshoulder" | "lefttrigger" => Some(Button::LeftTrigger),
        "l2" | "lefttrigger2" | "lt2" => Some(Button::LeftTrigger2),
        "rb" | "rightshoulder" | "righttrigger" => Some(Button::RightTrigger),
        "r2" | "righttrigger2" | "rt2" => Some(Button::RightTrigger2),
        "back" | "select" => Some(Button::Select),
        "start" => Some(Button::Start),
        "mode" | "guide" => Some(Button::Mode),
        "l3" | "leftthumb" | "leftstick" => Some(Button::LeftThumb),
        "r3" | "rightthumb" | "rightstick" => Some(Button::RightThumb),
        "dpadup" | "up" => Some(Button::DPadUp),
        "dpaddown" | "down" => Some(Button::DPadDown),
        "dpadleft" | "left" => Some(Button::DPadLeft),
        "dpadright" | "right" => Some(Button::DPadRight),
        _ => None,
    }
}

fn gamepad_axis(name: &str) -> Option<Axis> {
    match name.trim().to_ascii_lowercase().as_str() {
        "leftx" | "lx" => Some(Axis::LeftStickX),
        "lefty" | "ly" => Some(Axis::LeftStickY),
        "rightx" | "rx" => Some(Axis::RightStickX),
        "righty" | "ry" => Some(Axis::RightStickY),
        "leftz" | "triggerleft" | "lt" => Some(Axis::LeftZ),
        "rightz" | "triggerright" | "rt" => Some(Axis::RightZ),
        "dpadx" => Some(Axis::DPadX),
        "dpady" => Some(Axis::DPadY),
        _ => None,
    }
}

fn parse_gamepad_index(args: &[Value], position: usize) -> mlua::Result<Option<usize>> {
    let Some(value) = args.get(position) else {
        return Ok(None);
    };
    if matches!(value, Value::Nil) {
        return Ok(None);
    }
    let index = value
        .as_integer()
        .ok_or_else(|| Error::RuntimeError("gamepad index must be 1..4".into()))?;
    if !(1..=4).contains(&index) {
        return runtime("gamepad index must be 1..4");
    }
    Ok(Some(index as usize - 1))
}

fn gamepad_slot_mut(state: &mut Draw, index: Option<usize>) -> Option<&mut GamepadSlotState> {
    let index = index?;
    if index >= 4 {
        return None;
    }
    while state.gamepad_slots.len() <= index {
        state.gamepad_slots.push(GamepadSlotState::default());
    }
    Some(&mut state.gamepad_slots[index])
}

fn gamepad_press(state: &mut Draw, index: Option<usize>, name: &str) {
    if !state.gamepad_held.contains(name) {
        state.gamepad_pressed.insert(name.to_string());
    }
    state.gamepad_held.insert(name.to_string());
    if let Some(slot) = gamepad_slot_mut(state, index) {
        if !slot.held.contains(name) {
            slot.pressed.insert(name.to_string());
        }
        slot.held.insert(name.to_string());
    }
}

fn gamepad_release(state: &mut Draw, index: Option<usize>, name: &str) {
    state.gamepad_held.remove(name);
    if let Some(slot) = gamepad_slot_mut(state, index) {
        slot.held.remove(name);
    }
}

fn gamepad_axis_update(state: &mut Draw, index: Option<usize>, axis: Axis, value: f32) {
    let Some(name) = axis_name(axis) else {
        return;
    };
    let value = normalize_gamepad_axis(axis, value);
    if value.abs() >= 0.5 && state.gamepad_axes.get(name).copied().unwrap_or(0.0).abs() < 0.5 {
        state.gamepad_pressed.insert(name.to_string());
    }
    state.gamepad_axes.insert(name.to_string(), value);
    if let Some(slot) = gamepad_slot_mut(state, index) {
        if value.abs() >= 0.5 && slot.axes.get(name).copied().unwrap_or(0.0).abs() < 0.5 {
            slot.pressed.insert(name.to_string());
        }
        slot.axes.insert(name.to_string(), value);
    }
}

fn gamepad_canonical_name(name: &str) -> String {
    let key = name.trim().to_ascii_lowercase();
    if let Some(button) = gamepad_button(&key) {
        return button_name(button).unwrap_or(key.as_str()).to_string();
    }
    if let Some(axis) = gamepad_axis(&key) {
        return axis_name(axis).unwrap_or(key.as_str()).to_string();
    }
    key
}

fn normalize_gamepad_axis(axis: Axis, value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if matches!(axis, Axis::LeftZ | Axis::RightZ) {
        return ((value + 1.0) / 2.0).clamp(0.0, 1.0);
    }
    const DEADZONE: f32 = 0.15;
    if value.abs() < DEADZONE {
        return 0.0;
    }
    (value - value.signum() * DEADZONE) / (1.0 - DEADZONE)
}

fn poll_gamepad(state: &mut Draw) {
    if state.gamepad.is_none() {
        state.gamepad = Gilrs::new().ok();
    }
    let Some(mut gilrs) = state.gamepad.take() else {
        return;
    };
    let ids: Vec<GamepadId> = gilrs.gamepads().map(|(id, _)| id).collect();
    while let Some(event) = gilrs.next_event() {
        let slot = ids.iter().position(|id| *id == event.id);
        match event.event {
            EventType::ButtonPressed(button, _) => {
                if let Some(name) = button_name(button) {
                    gamepad_press(state, slot, name);
                }
            }
            EventType::ButtonRepeated(button, _) => {
                if let Some(name) = button_name(button) {
                    gamepad_press(state, slot, name);
                }
            }
            EventType::ButtonReleased(button, _) => {
                if let Some(name) = button_name(button) {
                    gamepad_release(state, slot, name);
                }
            }
            EventType::ButtonChanged(button, value, _) => {
                if let Some(name) = button_name(button) {
                    if value >= 0.5 {
                        gamepad_press(state, slot, name);
                    } else {
                        gamepad_release(state, slot, name);
                    }
                }
            }
            EventType::AxisChanged(axis, value, _) => {
                gamepad_axis_update(state, slot, axis, value);
            }
            _ => {}
        }
    }
    state.gamepad_count = gilrs.gamepads().count();
    while state.gamepad_slots.len() < state.gamepad_count.min(4) {
        state.gamepad_slots.push(GamepadSlotState::default());
    }
    state.gamepad = Some(gilrs);
}

fn gamepad_value(state: &mut Draw, name: &str, index: Option<usize>) -> f32 {
    poll_gamepad(state);
    let key = name.trim().to_ascii_lowercase();
    if let Some(index) = index
        && let Some(value) = state
            .gamepad_slots
            .get(index)
            .and_then(|slot| slot.axes.get(&key))
            .copied()
    {
        return value;
    }
    if index.is_none()
        && let Some(value) = state.gamepad_axes.get(&key).copied()
    {
        return value;
    }
    let Some(gilrs) = state.gamepad.as_ref() else {
        return 0.0;
    };
    let mut best: f32 = 0.0;
    let mut consider = |value: f32| {
        if value.abs() > best.abs() {
            best = value;
        }
    };
    if let Some(index) = index {
        if let Some((_, gamepad)) = gilrs.gamepads().nth(index) {
            if let Some(button) = gamepad_button(&key) {
                consider(
                    gamepad
                        .button_data(button)
                        .map(|data| data.value())
                        .unwrap_or(0.0),
                );
            }
            if let Some(axis) = gamepad_axis(&key) {
                consider(normalize_gamepad_axis(axis, gamepad.value(axis)));
            }
        }
    } else {
        for (_, gamepad) in gilrs.gamepads() {
            if let Some(button) = gamepad_button(&key) {
                consider(
                    gamepad
                        .button_data(button)
                        .map(|data| data.value())
                        .unwrap_or(0.0),
                );
            }
            if let Some(axis) = gamepad_axis(&key) {
                consider(normalize_gamepad_axis(axis, gamepad.value(axis)));
            }
        }
    }
    best
}

fn start_rumble(
    state: &mut Draw,
    strong: f32,
    weak: f32,
    duration_ms: u32,
    index: Option<usize>,
) -> bool {
    poll_gamepad(state);
    let Some(mut gilrs) = state.gamepad.take() else {
        return false;
    };
    let now = Instant::now();
    state.rumbles.retain(|(_, until)| *until > now);
    let mut ids: Vec<GamepadId> = gilrs
        .gamepads()
        .filter(|(_, gamepad)| gamepad.is_connected() && gamepad.is_ff_supported())
        .map(|(id, _)| id)
        .collect();
    if let Some(index) = index {
        let selected = gilrs.gamepads().nth(index).map(|(id, _)| id);
        ids.retain(|id| Some(*id) == selected);
    }
    if ids.is_empty() {
        state.gamepad = Some(gilrs);
        return false;
    }
    let duration = Ticks::from_ms(duration_ms.max(50));
    let strong = (strong.clamp(0.0, 1.0) * u16::MAX as f32) as u16;
    let weak = (weak.clamp(0.0, 1.0) * u16::MAX as f32) as u16;
    let effect = EffectBuilder::new()
        .add_effect(BaseEffect {
            kind: BaseEffectType::Strong { magnitude: strong },
            scheduling: Replay {
                after: Ticks::default(),
                play_for: duration,
                with_delay: Ticks::default(),
            },
            envelope: Default::default(),
        })
        .add_effect(BaseEffect {
            kind: BaseEffectType::Weak { magnitude: weak },
            scheduling: Replay {
                after: Ticks::default(),
                play_for: duration,
                with_delay: Ticks::default(),
            },
            envelope: Default::default(),
        })
        .gamepads(&ids)
        .finish(&mut gilrs);
    state.gamepad = Some(gilrs);
    let Ok(effect) = effect else {
        return false;
    };
    let started = effect.play().is_ok();
    state.rumbles.push((
        effect,
        now + Duration::from_millis(duration_ms.max(50) as u64),
    ));
    started
}

fn opaque_bytes(color: [f32; 4]) -> [u8; 4] {
    [
        (color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (color[2].clamp(0.0, 1.0) * 255.0) as u8,
        255,
    ]
}

fn push_event(events: &mut Vec<(String, i64, String)>, limit: usize, event: (String, i64, String)) {
    if limit > 0 {
        if events.len() >= limit {
            events.remove(0);
        }
        events.push(event);
    }
}

fn effective_alpha(state: &Draw, color: [f32; 4]) -> f32 {
    (color[3].clamp(0.0, 1.0) * state.alpha as f32 / 255.0).clamp(0.0, 1.0)
}

fn fill_opaque_rect(
    state: &mut Draw,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
    bytes: [u8; 4],
) {
    if state.width == 0
        || state.height == 0
        || min_x > max_x
        || min_y > max_y
        || max_x < 0
        || max_y < 0
    {
        return;
    }
    let x0 = min_x.max(0) as usize;
    let y0 = min_y.max(0) as usize;
    let x1 = (max_x as usize).min(state.width - 1);
    let y1 = (max_y as usize).min(state.height - 1);
    if x0 > x1 || y0 > y1 {
        return;
    }
    for y in y0..=y1 {
        let start = (y * state.width + x0) * 4;
        let end = (y * state.width + x1 + 1) * 4;
        for chunk in state.frame[start..end].as_chunks_mut::<4>().0 {
            chunk.copy_from_slice(&bytes);
        }
    }
}

fn put_pixel(state: &mut Draw, x: i32, y: i32, color: [f32; 4]) {
    if x < 0 || y < 0 || x as usize >= state.width || y as usize >= state.height {
        return;
    }
    let index = (y as usize * state.width + x as usize) * 4;
    let alpha = effective_alpha(state, color);
    if alpha >= 1.0 {
        state.frame[index..index + 4].copy_from_slice(&opaque_bytes(color));
        return;
    }
    for channel in 0..3 {
        let value =
            color[channel] * alpha + state.frame[index + channel] as f32 / 255.0 * (1.0 - alpha);
        state.frame[index + channel] = (value.clamp(0.0, 1.0) * 255.0) as u8;
    }
    state.frame[index + 3] = 255;
}

fn fill_rect(state: &mut Draw, x: i32, y: i32, width: i32, height: i32, color: [f32; 4]) {
    if width <= 0 || height <= 0 {
        return;
    }
    if effective_alpha(state, color) >= 1.0 {
        fill_opaque_rect(
            state,
            x,
            y,
            x + width - 1,
            y + height - 1,
            opaque_bytes(color),
        );
        return;
    }
    for row in y..y + height {
        for column in x..x + width {
            put_pixel(state, column, row, color);
        }
    }
}

fn draw_line(state: &mut Draw, x0: i32, y0: i32, x1: i32, y1: i32, color: [f32; 4]) {
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut error = dx + dy;
    loop {
        put_pixel(state, x, y, color);
        if x == x1 && y == y1 {
            break;
        }
        let doubled = 2 * error;
        if doubled >= dy {
            error += dy;
            x += sx;
        }
        if doubled <= dx {
            error += dx;
            y += sy;
        }
    }
}

fn draw_thick_line(
    state: &mut Draw,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    width: i32,
    color: [f32; 4],
) {
    let width = width.max(1);
    for offset in 0..width {
        draw_line(state, x0, y0 + offset, x1, y1 + offset, color);
        if offset > 0 {
            draw_line(state, x0 + offset, y0, x1 + offset, y1, color);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_rect_shape(
    state: &mut Draw,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    angle_deg: f64,
    line_width: i32,
    color: [f32; 4],
) {
    let center = (x + width * 0.5, y + height * 0.5);
    let corners = [
        (x, y),
        (x + width, y),
        (x + width, y + height),
        (x, y + height),
    ];
    let points = rotate_points(&corners, center, angle_deg);
    for index in 0..4 {
        let a = points[index];
        let b = points[(index + 1) % 4];
        draw_thick_line(
            state, a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, line_width, color,
        );
    }
}

fn draw_circle_shape(
    state: &mut Draw,
    x: i32,
    y: i32,
    radius: i32,
    fill: i32,
    color: [f32; 4],
) -> mlua::Result<()> {
    if radius < 0 {
        return runtime("draw.circle: radius must be non-negative");
    }
    if fill < 0 {
        return runtime("draw.circle: fill must be non-negative");
    }
    if fill == 0 {
        return Ok(());
    }
    if fill >= radius {
        fill_circle(state, x, y, radius, color);
    } else {
        let inner = if fill == 0 {
            (radius - 1).max(0)
        } else {
            radius - fill
        };
        for py in y - radius..=y + radius {
            for px in x - radius..=x + radius {
                let dx = px - x;
                let dy = py - y;
                let outer = dx * dx + dy * dy <= radius * radius;
                let inner_hit = dx * dx + dy * dy <= inner * inner;
                if outer && !inner_hit {
                    put_pixel(state, px, py, color);
                }
            }
        }
    }
    Ok(())
}

fn fill_circle(state: &mut Draw, cx: i32, cy: i32, radius: i32, color: [f32; 4]) {
    let radius = radius.max(0);
    for y in cy - radius..=cy + radius {
        for x in cx - radius..=cx + radius {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= radius * radius {
                put_pixel(state, x, y, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_triangle(
    state: &mut Draw,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: [f32; 4],
) {
    let min_x = x0.min(x1).min(x2);
    let max_x = x0.max(x1).max(x2);
    let min_y = y0.min(y1).min(y2);
    let max_y = y0.max(y1).max(y2);
    let sign = |ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64| {
        (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    };
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f64 + 0.5;
            let py = y as f64 + 0.5;
            let a = sign(x0 as f64, y0 as f64, x1 as f64, y1 as f64, px, py);
            let b = sign(x1 as f64, y1 as f64, x2 as f64, y2 as f64, px, py);
            let c = sign(x2 as f64, y2 as f64, x0 as f64, y0 as f64, px, py);
            if (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0) {
                put_pixel(state, x, y, color);
            }
        }
    }
}

fn fill_rotated_rect(
    state: &mut Draw,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    angle_deg: f64,
    color: [f32; 4],
) {
    let angle = physics::deg_to_rad(angle_deg);
    let c = angle.cos();
    let s = angle.sin();
    let half_w = width.abs() * 0.5;
    let half_h = height.abs() * 0.5;
    let reach_x = (half_w * c.abs() + half_h * s.abs()).ceil() as i32;
    let reach_y = (half_w * s.abs() + half_h * c.abs()).ceil() as i32;
    let cx = physics::round_half_away(x) as i32;
    let cy = physics::round_half_away(y) as i32;
    if angle_deg % 360.0 == 0.0 {
        let min_x = (x - half_w).ceil() as i32;
        let max_x = (x + half_w).floor() as i32;
        let min_y = (y - half_h).ceil() as i32;
        let max_y = (y + half_h).floor() as i32;
        if effective_alpha(state, color) >= 1.0 {
            fill_opaque_rect(state, min_x, min_y, max_x, max_y, opaque_bytes(color));
        } else {
            for py in min_y..=max_y {
                for px in min_x..=max_x {
                    put_pixel(state, px, py, color);
                }
            }
        }
        return;
    }
    for py in cy - reach_y..=cy + reach_y {
        for px in cx - reach_x..=cx + reach_x {
            let dx = px as f64 - x;
            let dy = py as f64 - y;
            let local_x = dx * c + dy * s;
            let local_y = -dx * s + dy * c;
            if local_x.abs() <= half_w && local_y.abs() <= half_h {
                put_pixel(state, px, py, color);
            }
        }
    }
}

fn ellipse_contains(dx: i32, dy: i32, rx: i32, ry: i32) -> bool {
    if rx < 0 || ry < 0 {
        return false;
    }
    if rx == 0 && ry == 0 {
        return dx == 0 && dy == 0;
    }
    if rx == 0 {
        return dx == 0 && (dy as f64 / ry as f64).abs() <= 1.0;
    }
    if ry == 0 {
        return dy == 0 && (dx as f64 / rx as f64).abs() <= 1.0;
    }
    let nx = dx as f64 / rx as f64;
    let ny = dy as f64 / ry as f64;
    nx * nx + ny * ny <= 1.0
}

fn fill_ellipse(
    state: &mut Draw,
    cx: i32,
    cy: i32,
    rx: i32,
    ry: i32,
    inner: Option<(i32, i32)>,
    color: [f32; 4],
) {
    if rx < 0 || ry < 0 {
        return;
    }
    for py in cy - ry..=cy + ry {
        for px in cx - rx..=cx + rx {
            let dx = px - cx;
            let dy = py - cy;
            if ellipse_contains(dx, dy, rx, ry)
                && !inner
                    .map(|(irx, iry)| ellipse_contains(dx, dy, irx, iry))
                    .unwrap_or(false)
            {
                put_pixel(state, px, py, color);
            }
        }
    }
}

fn fill_polygon(state: &mut Draw, points: &[(f64, f64)], color: [f32; 4]) {
    if points.len() < 3 {
        return;
    }
    let min_y = points
        .iter()
        .map(|point| point.1)
        .fold(f64::INFINITY, f64::min)
        .floor() as i32;
    let max_y = points
        .iter()
        .map(|point| point.1)
        .fold(f64::NEG_INFINITY, f64::max)
        .ceil() as i32;
    let mut crossings = Vec::new();
    for py in min_y..=max_y {
        let scan_y = py as f64 + 0.5;
        crossings.clear();
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            if (a.1 <= scan_y && b.1 > scan_y) || (b.1 <= scan_y && a.1 > scan_y) {
                let t = (scan_y - a.1) / (b.1 - a.1);
                crossings.push(a.0 + (b.0 - a.0) * t);
            }
        }
        crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in crossings.as_chunks::<2>().0 {
            let start = pair[0].ceil() as i32;
            let end = pair[1].floor() as i32;
            for px in start..=end {
                put_pixel(state, px, py, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_arc(
    state: &mut Draw,
    cx: i32,
    cy: i32,
    radius: i32,
    start_angle: f64,
    end_angle: f64,
    width: i32,
    color: [f32; 4],
) {
    if radius < 0 || width < 1 {
        return;
    }
    let span = end_angle - start_angle;
    if span.abs() >= 360.0 {
        let inner = (radius - width).max(0);
        for py in cy - radius..=cy + radius {
            for px in cx - radius..=cx + radius {
                let dx = px - cx;
                let dy = py - cy;
                let distance = dx * dx + dy * dy;
                if distance <= radius * radius && distance > inner * inner {
                    put_pixel(state, px, py, color);
                }
            }
        }
        return;
    }
    let steps = (span.abs() / 3.0).ceil().clamp(8.0, 2048.0) as usize;
    for offset in 0..width {
        let current = radius - offset;
        if current < 0 {
            break;
        }
        let mut previous = None;
        for index in 0..=steps {
            let t = index as f64 / steps as f64;
            let angle = (start_angle + span * t).to_radians();
            let x = (cx as f64 + angle.cos() * current as f64).round() as i32;
            let y = (cy as f64 + angle.sin() * current as f64).round() as i32;
            if let Some((px, py)) = previous {
                draw_line(state, px, py, x, y, color);
            }
            previous = Some((x, y));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_round_rect(
    state: &mut Draw,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
    angle_deg: f64,
    fill: i64,
    color: [f32; 4],
) {
    let half_w = width.abs() * 0.5;
    let half_h = height.abs() * 0.5;
    let radius = radius.abs().min(half_w).min(half_h);
    let angle = angle_deg.to_radians();
    let c = angle.cos();
    let s = angle.sin();
    let center_x = x + width * 0.5;
    let center_y = y + height * 0.5;
    let reach_x = (half_w * c.abs() + half_h * s.abs()).ceil() as i32 + 1;
    let reach_y = (half_w * s.abs() + half_h * c.abs()).ceil() as i32 + 1;
    let cx = center_x.round() as i32;
    let cy = center_y.round() as i32;
    let stroke = if fill < 0 { 1.0 } else { fill as f64 };
    for py in cy - reach_y..=cy + reach_y {
        for px in cx - reach_x..=cx + reach_x {
            let dx = px as f64 - center_x;
            let dy = py as f64 - center_y;
            let local_x = dx * c + dy * s;
            let local_y = -dx * s + dy * c;
            let qx = local_x.abs() - half_w + radius;
            let qy = local_y.abs() - half_h + radius;
            let distance = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - radius;
            let inside = if fill == 0 {
                distance <= 0.0
            } else {
                distance <= 0.0 && distance > -stroke
            };
            if inside {
                put_pixel(state, px, py, color);
            }
        }
    }
}

fn physics_part_pose(body: &Body, part: &BodyPart) -> (f64, f64, f64) {
    let c = body.angle.cos();
    let s = body.angle.sin();
    let x = body.x + part.x * c - part.y * s;
    let y = body.y + part.x * s + part.y * c;
    (x, y, body.angle + part.angle)
}

fn physics_part_points(part: &BodyPart, angle: f64) -> Vec<(f64, f64)> {
    let c = angle.cos();
    let s = angle.sin();
    part.points
        .iter()
        .map(|point| (point.x * c - point.y * s, point.x * s + point.y * c))
        .collect()
}

fn draw_physics_part(state: &mut Draw, body: &Body, part: &BodyPart, color: [f32; 4]) {
    let (x, y, angle) = physics_part_pose(body, part);
    let angle_deg = physics::rad_to_deg(angle);
    match part.shape {
        ShapeKind::Circle => {
            fill_circle(
                state,
                physics::round_half_away(x) as i32,
                physics::round_half_away(y) as i32,
                physics::round_half_away(part.radius) as i32,
                color,
            );
        }
        ShapeKind::Box => {
            fill_rotated_rect(
                state,
                x,
                y,
                part.half_w * 2.0,
                part.half_h * 2.0,
                angle_deg,
                color,
            );
        }
        ShapeKind::Triangle => {
            let c = angle.cos();
            let s = angle.sin();
            let vertices = part.verts.map(|point| {
                Vec2::new(x + point.x * c - point.y * s, y + point.x * s + point.y * c)
            });
            fill_triangle(
                state,
                physics::round_half_away(vertices[0].x) as i32,
                physics::round_half_away(vertices[0].y) as i32,
                physics::round_half_away(vertices[1].x) as i32,
                physics::round_half_away(vertices[1].y) as i32,
                physics::round_half_away(vertices[2].x) as i32,
                physics::round_half_away(vertices[2].y) as i32,
                color,
            );
        }
        ShapeKind::Capsule => {
            let (width, height) = if part.capsule_vertical {
                (part.radius * 2.0, part.capsule_half_height * 2.0)
            } else {
                (part.capsule_half_height * 2.0, part.radius * 2.0)
            };
            fill_rotated_rect(state, x, y, width, height, angle_deg, color);
            let c = angle.cos();
            let s = angle.sin();
            let (offset_x, offset_y) = if part.capsule_vertical {
                (0.0, part.capsule_half_height)
            } else {
                (part.capsule_half_height, 0.0)
            };
            for sign in [-1.0, 1.0] {
                let ox = offset_x * sign;
                let oy = offset_y * sign;
                fill_circle(
                    state,
                    physics::round_half_away(x + ox * c - oy * s) as i32,
                    physics::round_half_away(y + ox * s + oy * c) as i32,
                    physics::round_half_away(part.radius) as i32,
                    color,
                );
            }
        }
        ShapeKind::Polygon => {
            let points = physics_part_points(part, angle)
                .into_iter()
                .map(|(px, py)| (x + px, y + py))
                .collect::<Vec<_>>();
            fill_polygon(state, &points, color);
        }
        ShapeKind::Edge | ShapeKind::Polyline => {
            let points = physics_part_points(part, angle)
                .into_iter()
                .map(|(px, py)| (x + px, y + py))
                .collect::<Vec<_>>();
            for pair in points.windows(2) {
                draw_line(
                    state,
                    physics::round_half_away(pair[0].0) as i32,
                    physics::round_half_away(pair[0].1) as i32,
                    physics::round_half_away(pair[1].0) as i32,
                    physics::round_half_away(pair[1].1) as i32,
                    color,
                );
            }
        }
    }
}

fn draw_physics_body(state: &mut Draw, body: &Body, default_color: Option<[f32; 4]>) {
    let color = if body.has_color {
        match state.palette.get(&body.color).copied() {
            Some(color) => color,
            None => default_color.unwrap_or([1.0, 1.0, 1.0, 1.0]),
        }
    } else {
        default_color.unwrap_or([1.0, 1.0, 1.0, 1.0])
    };
    let x = body.x;
    let y = body.y;
    let angle = physics::rad_to_deg(body.angle);
    if body.has_sprite
        && draw_sprite_at(
            state,
            x,
            y,
            &body.sprite,
            body.sprite_scale.max(1.0) as usize,
            angle,
        )
    {
        return;
    }
    if body.parts.is_empty() {
        draw_physics_part(state, body, &BodyPart::from_body(body), color);
    } else {
        for part in &body.parts {
            draw_physics_part(state, body, part, color);
        }
    }
}

fn draw_perf_overlay(state: &mut Draw) {
    let stats = state.perf_stats;
    let (max_bodies, max_particles, max_effects) = state.perf_limits;
    let lines = [
        format!("FPS {:.1}  frame {:.2}ms", state.fps_value, state.frame_ms),
        format!(
            "step {:.2}ms em {:.2}ms part {:.2}ms sync {:.2}ms contact {:.2}ms",
            stats.step_ms, stats.em_ms, stats.particles_ms, stats.sync_ms, stats.contacts_ms
        ),
        format!(
            "bodies {}/{} joints {} soft {} fields {}",
            stats.bodies, max_bodies, stats.joints, stats.soft_bodies, stats.fields
        ),
        format!(
            "particles {}/{} systems {} effects {}/{}",
            stats.particles, max_particles, stats.particle_systems, stats.effects, max_effects
        ),
        format!(
            "contacts {} arcs {} emPairs {}",
            stats.contacts, stats.arcs, stats.em_pairs
        ),
    ];
    let mut max_len = 0usize;
    for line in &lines {
        max_len = max_len.max(line.len());
    }
    let w = (max_len as i32 * 5 + 8).max(120);
    let h = (lines.len() as i32 * 6 + 6).max(20);
    fill_rect(state, 4, 4, w, h, [0.0, 0.0, 0.0, 0.55]);
    for (i, line) in lines.iter().enumerate() {
        draw_text(state, 8, 7 + i as i32 * 6, line, 0, [0.9, 1.0, 0.9, 1.0]);
    }
}

fn draw_physics_arcs(state: &mut Draw, color: [f32; 4]) {
    let arcs = state.physics.arcs.clone();
    if arcs.is_empty() {
        return;
    }
    for arc in arcs {
        let x1 = physics::round_half_away(arc.x1) as i32;
        let y1 = physics::round_half_away(arc.y1) as i32;
        let x2 = physics::round_half_away(arc.x2) as i32;
        let y2 = physics::round_half_away(arc.y2) as i32;
        draw_line(state, x1, y1, x2, y2, color);
    }
}

fn draw_soft_bodies(state: &mut Draw, default_color: Option<[f32; 4]>) {
    let entries = state.physics.soft_body_entries.clone();
    if entries.is_empty() {
        return;
    }
    for entry in entries {
        let Some(body) = state.physics.soft_body(entry.id) else {
            continue;
        };
        let positions = body
            .particle_positions()
            .map(|point| (point.x as f64, point.y as f64))
            .collect::<Vec<_>>();
        let boundary = body.boundary().to_vec();
        let cells = body.cells().to_vec();
        let color = if entry.color[3] <= 0.0 {
            default_color.unwrap_or([0.85, 0.9, 1.0, 1.0])
        } else {
            [
                entry.color[0] as f32,
                entry.color[1] as f32,
                entry.color[2] as f32,
                entry.color[3] as f32,
            ]
        };
        if entry.filled {
            if !cells.is_empty() {
                for cell in &cells {
                    let Some(a) = positions.get(cell.vertices[0] as usize) else {
                        continue;
                    };
                    let Some(b) = positions.get(cell.vertices[1] as usize) else {
                        continue;
                    };
                    let Some(c) = positions.get(cell.vertices[2] as usize) else {
                        continue;
                    };
                    fill_triangle(
                        state,
                        physics::round_half_away(a.0) as i32,
                        physics::round_half_away(a.1) as i32,
                        physics::round_half_away(b.0) as i32,
                        physics::round_half_away(b.1) as i32,
                        physics::round_half_away(c.0) as i32,
                        physics::round_half_away(c.1) as i32,
                        color,
                    );
                }
            } else if boundary.len() >= 3 {
                let polygon = boundary
                    .iter()
                    .filter_map(|segment| positions.get(segment[0] as usize).copied())
                    .collect::<Vec<_>>();
                if polygon.len() >= 3 {
                    fill_polygon(state, &polygon, color);
                }
            }
        }
        let thickness = (entry.line_width.round() as i32).clamp(1, 9);
        let offset = thickness / 2;
        for segment in &boundary {
            let Some(a) = positions.get(segment[0] as usize) else {
                continue;
            };
            let Some(b) = positions.get(segment[1] as usize) else {
                continue;
            };
            let x0 = physics::round_half_away(a.0) as i32;
            let y0 = physics::round_half_away(a.1) as i32;
            let x1 = physics::round_half_away(b.0) as i32;
            let y1 = physics::round_half_away(b.1) as i32;
            for dy in -offset..=offset {
                draw_line(state, x0, y0 + dy, x1, y1 + dy, color);
            }
        }
    }
}

fn draw_fluid_metaballs(
    state: &mut Draw,
    system: &physics::ParticleSystem,
    particles: &[&physics::Particle],
    color: [f32; 4],
) {
    if state.width < 3 || state.height < 3 || particles.is_empty() {
        return;
    }
    let kernel_r = (system.radius * 3.0).max(system.spacing * 1.45).max(2.5);
    let iso_radius = (system.radius * 1.35).min(kernel_r * 0.9).max(0.75);
    let q_iso = (iso_radius * iso_radius) / (kernel_r * kernel_r);
    let threshold = (1.0 - q_iso).max(0.02).powi(3) as f32;
    let rk_i = kernel_r.ceil() as i32;
    let pad = rk_i + 1;
    let mut min_x = i32::MAX;
    let mut max_x = i32::MIN;
    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    for particle in particles {
        if !particle.x.is_finite() || !particle.y.is_finite() {
            continue;
        }
        let px = physics::round_half_away(particle.x) as i32;
        let py = physics::round_half_away(particle.y) as i32;
        min_x = min_x.min(px - pad);
        max_x = max_x.max(px + pad);
        min_y = min_y.min(py - pad);
        max_y = max_y.max(py + pad);
    }
    let min_x = min_x.max(1);
    let max_x = max_x.min(state.width as i32 - 2);
    let min_y = min_y.max(1);
    let max_y = max_y.min(state.height as i32 - 2);
    if min_x > max_x || min_y > max_y {
        return;
    }
    let buf_w = (max_x - min_x + 1) as usize;
    let buf_h = (max_y - min_y + 1) as usize;
    let mut field = vec![0.0_f32; buf_w * buf_h];
    let mut row_min = vec![max_x; buf_h];
    let mut row_max = vec![min_x; buf_h];
    let mut has_span = vec![false; buf_h];
    let inv_rk2 = (1.0 / (kernel_r * kernel_r)) as f32;
    for particle in particles {
        if !particle.x.is_finite() || !particle.y.is_finite() {
            continue;
        }
        let cx = physics::round_half_away(particle.x) as i32;
        let cy = physics::round_half_away(particle.y) as i32;
        let sx0 = (cx - rk_i).max(min_x);
        let sx1 = (cx + rk_i).min(max_x);
        let sy0 = (cy - rk_i).max(min_y);
        let sy1 = (cy + rk_i).min(max_y);
        if sx0 > sx1 || sy0 > sy1 {
            continue;
        }
        for py in sy0..=sy1 {
            let dy = (py - cy) as f32;
            let dy2 = dy * dy;
            let row = (py - min_y) as usize;
            if !has_span[row] {
                has_span[row] = true;
                row_min[row] = sx0;
                row_max[row] = sx1;
            } else {
                row_min[row] = row_min[row].min(sx0);
                row_max[row] = row_max[row].max(sx1);
            }
            let base = row * buf_w;
            for px in sx0..=sx1 {
                let dx = (px - cx) as f32;
                let q = (dx * dx + dy2) * inv_rk2;
                if q < 1.0 {
                    let u = 1.0 - q;
                    field[base + (px - min_x) as usize] += u * u * u;
                }
            }
        }
    }
    for py in min_y..=max_y {
        let row = (py - min_y) as usize;
        if !has_span[row] {
            continue;
        }
        let x_start = (row_min[row] - 1).max(min_x);
        let x_end = (row_max[row] + 1).min(max_x);
        if x_start > x_end {
            continue;
        }
        for px in x_start..=x_end {
            let ix = (px - min_x) as usize;
            let idx = row * buf_w + ix;
            let value = field[idx];
            if value <= 0.0 {
                continue;
            }
            let left = if ix > 0 { field[idx - 1] } else { value };
            let right = if ix + 1 < buf_w {
                field[idx + 1]
            } else {
                value
            };
            let up = if row > 0 { field[idx - buf_w] } else { value };
            let down = if row + 1 < buf_h {
                field[idx + buf_w]
            } else {
                value
            };
            let gx = (right - left) * 0.5;
            let gy = (down - up) * 0.5;
            let glen = (gx * gx + gy * gy).sqrt();
            let f = value - threshold;
            let dist = f / glen.max(1e-6);
            let coverage = (dist + 0.5).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            put_pixel(
                state,
                px,
                py,
                [color[0], color[1], color[2], color[3] * coverage],
            );
        }
    }
}

fn draw_physics_particles(state: &mut Draw, default_color: Option<[f32; 4]>) {
    let systems = std::mem::take(&mut state.physics.particle_systems);
    if systems
        .iter()
        .all(|system| !system.used || system.particles.is_empty())
    {
        state.physics.particle_systems = systems;
        return;
    }
    for system in &systems {
        if !system.used || system.particles.is_empty() {
            continue;
        }
        let color = if system.color[3] <= 0.0 {
            default_color.unwrap_or([0.85, 0.75, 0.55, 1.0])
        } else {
            [
                system.color[0] as f32,
                system.color[1] as f32,
                system.color[2] as f32,
                system.color[3] as f32,
            ]
        };
        let phase_color = |phase: physics::ParticlePhase| {
            let phase_color = system.phase_color(phase);
            if phase_color[3] <= 0.0 {
                color
            } else {
                [
                    phase_color[0] as f32,
                    phase_color[1] as f32,
                    phase_color[2] as f32,
                    phase_color[3] as f32,
                ]
            }
        };
        let radius = physics::round_half_away(system.radius).max(1.0) as i32;
        let mut solid = Vec::new();
        let mut liquid = Vec::new();
        let mut gas = Vec::new();
        for particle in &system.particles {
            match particle.phase {
                physics::ParticlePhase::Solid => solid.push(particle),
                physics::ParticlePhase::Liquid => liquid.push(particle),
                physics::ParticlePhase::Gas => gas.push(particle),
            }
        }
        if !liquid.is_empty() {
            let liquid_color = phase_color(physics::ParticlePhase::Liquid);
            if system.metaballs {
                draw_fluid_metaballs(state, system, &liquid, liquid_color);
            } else {
                for particle in liquid {
                    let cx = physics::round_half_away(particle.x) as i32;
                    let cy = physics::round_half_away(particle.y) as i32;
                    fill_circle(
                        state,
                        cx,
                        cy,
                        (physics::round_half_away(system.radius * 1.55) as i32).max(radius + 1),
                        [
                            liquid_color[0],
                            liquid_color[1],
                            liquid_color[2],
                            liquid_color[3] * 0.45,
                        ],
                    );
                    fill_circle(
                        state,
                        cx,
                        cy,
                        (radius as f32 * 0.9).round().max(1.0) as i32,
                        [
                            (liquid_color[0] * 1.15).min(1.0),
                            (liquid_color[1] * 1.15).min(1.0),
                            (liquid_color[2] * 1.15).min(1.0),
                            liquid_color[3] * 0.7,
                        ],
                    );
                }
            }
        }
        let solid_color = phase_color(physics::ParticlePhase::Solid);
        let fire_color: [f32; 4] = if system.fire_color[3] > 0.0 {
            [
                system.fire_color[0] as f32,
                system.fire_color[1] as f32,
                system.fire_color[2] as f32,
                system.fire_color[3] as f32,
            ]
        } else {
            [1.0, 0.55, 0.1, 0.95]
        };
        for particle in solid {
            let wet = particle.wetness.clamp(0.0, 1.0) as f32;
            let draw_color = if particle.burning {
                fire_color
            } else {
                [
                    solid_color[0] * (1.0 - 0.35 * wet),
                    solid_color[1] * (1.0 - 0.25 * wet),
                    solid_color[2] * (1.0 - 0.15 * wet),
                    solid_color[3],
                ]
            };
            fill_circle(
                state,
                physics::round_half_away(particle.x) as i32,
                physics::round_half_away(particle.y) as i32,
                radius,
                draw_color,
            );
        }
        let gas_color = phase_color(physics::ParticlePhase::Gas);
        let gas_radius = (physics::round_half_away(system.radius * 2.5) as i32).max(radius + 1);
        for particle in gas {
            let draw_color = if particle.burning {
                [
                    fire_color[0],
                    fire_color[1],
                    fire_color[2],
                    fire_color[3] * 0.65,
                ]
            } else {
                [
                    gas_color[0],
                    gas_color[1],
                    gas_color[2],
                    gas_color[3] * 0.45,
                ]
            };
            fill_circle(
                state,
                physics::round_half_away(particle.x) as i32,
                physics::round_half_away(particle.y) as i32,
                gas_radius,
                draw_color,
            );
        }
    }
    state.physics.particle_systems = systems;
}

fn heat_color(temp: f64) -> [f32; 4] {
    let t = ((temp - 0.0) / 300.0).clamp(0.0, 1.0) as f32;
    let cold = ((0.0 - temp) / 50.0).clamp(0.0, 1.0) as f32;
    [
        (t + cold * 0.2).min(1.0),
        (1.0 - (t - cold).abs()).clamp(0.1, 1.0),
        (1.0 - t + cold * 0.9).min(1.0),
        0.8,
    ]
}

fn draw_physics_effects(state: &mut Draw) {
    let effects = std::mem::take(&mut state.physics.effects);
    if effects.is_empty() {
        state.physics.effects = effects;
        return;
    }
    for effect in &effects {
        let progress = (effect.age / effect.duration.max(1e-6)).clamp(0.0, 1.0);
        let alpha = effect.color[3] as f32 * (1.0 - progress) as f32;
        let radius = effect.radius * (0.35 + progress * 1.4);
        let color = [
            effect.color[0] as f32,
            effect.color[1] as f32,
            effect.color[2] as f32,
            alpha,
        ];
        let steps = 24;
        let cx = effect.x;
        let cy = effect.y;
        for step in 0..steps {
            let a0 = step as f64 * std::f64::consts::TAU / steps as f64;
            let a1 = (step + 1) as f64 * std::f64::consts::TAU / steps as f64;
            draw_line(
                state,
                physics::round_half_away(cx + a0.cos() * radius) as i32,
                physics::round_half_away(cy + a0.sin() * radius) as i32,
                physics::round_half_away(cx + a1.cos() * radius) as i32,
                physics::round_half_away(cy + a1.sin() * radius) as i32,
                color,
            );
        }
        fill_circle(
            state,
            physics::round_half_away(cx) as i32,
            physics::round_half_away(cy) as i32,
            (radius * 0.18).max(1.0) as i32,
            [color[0], color[1], color[2], alpha * 0.5],
        );
    }
    state.physics.effects = effects;
}

fn body_aabb_half(body: &physics::Body) -> (f64, f64) {
    match body.shape {
        physics::ShapeKind::Circle => {
            let r = body.radius.max(0.0);
            (r, r)
        }
        physics::ShapeKind::Capsule => {
            let r = body.radius.max(0.0);
            let h = body.capsule_half_height.max(0.0);
            if body.capsule_vertical {
                (r, r + h)
            } else {
                (r + h, r)
            }
        }
        physics::ShapeKind::Box => {
            let c = body.angle.cos().abs();
            let s = body.angle.sin().abs();
            let w = body.half_w.max(0.0);
            let h = body.half_h.max(0.0);
            (w * c + h * s, w * s + h * c)
        }
        physics::ShapeKind::Triangle | physics::ShapeKind::Polygon => {
            let points = if body.points.is_empty() {
                body.verts.to_vec()
            } else {
                body.points.clone()
            };
            let mut max_x = 0.0f64;
            let mut max_y = 0.0f64;
            for point in points {
                max_x = max_x.max(point.x.abs());
                max_y = max_y.max(point.y.abs());
            }
            (max_x, max_y)
        }
        physics::ShapeKind::Edge | physics::ShapeKind::Polyline => {
            let mut max_x = 0.0f64;
            let mut max_y = 0.0f64;
            for point in &body.points {
                max_x = max_x.max(point.x.abs());
                max_y = max_y.max(point.y.abs());
            }
            (max_x, max_y)
        }
    }
}

#[derive(Default)]
struct PhysicsDebugOptions {
    velocities: bool,
    grid: bool,
    heat: bool,
    bounds: bool,
    aabb: bool,
    joints: bool,
    contacts: bool,
}

fn draw_physics_debug(state: &mut Draw, opts: PhysicsDebugOptions) {
    let PhysicsDebugOptions {
        velocities,
        grid,
        heat,
        bounds,
        aabb,
        joints,
        contacts,
    } = opts;
    if bounds && let Some((min_x, min_y, max_x, max_y)) = state.physics.bounds {
        let (x0, y0) = (
            physics::round_half_away(min_x) as i32,
            physics::round_half_away(min_y) as i32,
        );
        let (x1, y1) = (
            physics::round_half_away(max_x) as i32,
            physics::round_half_away(max_y) as i32,
        );
        let color = [1.0, 0.4, 0.4, 0.9];
        draw_line(state, x0, y0, x1, y0, color);
        draw_line(state, x1, y0, x1, y1, color);
        draw_line(state, x1, y1, x0, y1, color);
        draw_line(state, x0, y1, x0, y0, color);
    }
    if grid {
        let cell = 32.0;
        let width = state.width as f64;
        let height = state.height as f64;
        let offset_x = state.camera.0;
        let offset_y = state.camera.1;
        let mut x = ((-offset_x) % cell + cell) % cell;
        while x < width {
            draw_line(
                state,
                physics::round_half_away(x) as i32,
                physics::round_half_away(offset_y) as i32,
                physics::round_half_away(x) as i32,
                physics::round_half_away(offset_y + height) as i32,
                [0.4, 0.5, 0.6, 0.2],
            );
            x += cell;
        }
        let mut y = ((-offset_y) % cell + cell) % cell;
        while y < height {
            draw_line(
                state,
                physics::round_half_away(offset_x) as i32,
                physics::round_half_away(y) as i32,
                physics::round_half_away(offset_x + width) as i32,
                physics::round_half_away(y) as i32,
                [0.4, 0.5, 0.6, 0.2],
            );
            y += cell;
        }
    }
    let bodies = state.physics.bodies.clone();
    for body in &bodies {
        if !body.used {
            continue;
        }
        if heat {
            let color = heat_color(body.temperature);
            let radius = physics::round_half_away(body.radius.max(2.0)) as i32;
            fill_circle(
                state,
                physics::round_half_away(body.x) as i32,
                physics::round_half_away(body.y) as i32,
                radius,
                [color[0], color[1], color[2], 0.3],
            );
        }
        if velocities {
            draw_line(
                state,
                physics::round_half_away(body.x) as i32,
                physics::round_half_away(body.y) as i32,
                physics::round_half_away(body.x + body.vx * 0.1) as i32,
                physics::round_half_away(body.y + body.vy * 0.1) as i32,
                [0.2, 1.0, 0.4, 0.8],
            );
        }
        if aabb {
            let (hx, hy) = body_aabb_half(body);
            let x0 = physics::round_half_away(body.x - hx) as i32;
            let y0 = physics::round_half_away(body.y - hy) as i32;
            let x1 = physics::round_half_away(body.x + hx) as i32;
            let y1 = physics::round_half_away(body.y + hy) as i32;
            let color = [0.3, 0.8, 1.0, 0.6];
            draw_line(state, x0, y0, x1, y0, color);
            draw_line(state, x1, y0, x1, y1, color);
            draw_line(state, x1, y1, x0, y1, color);
            draw_line(state, x0, y1, x0, y0, color);
        }
    }
    if joints {
        let joints = state.physics.joints.clone();
        let bodies = state.physics.bodies.clone();
        for joint in &joints {
            if !joint.used {
                continue;
            }
            let a = bodies.iter().find(|body| body.used && body.id == joint.a);
            let b = bodies.iter().find(|body| body.used && body.id == joint.b);
            let transform = |body: &physics::Body, local: physics::Vec2| {
                let c = body.angle.cos();
                let s = body.angle.sin();
                (
                    physics::round_half_away(body.x + local.x * c - local.y * s) as i32,
                    physics::round_half_away(body.y + local.x * s + local.y * c) as i32,
                )
            };
            let pa = a.map(|body| transform(body, joint.local_a));
            let pb = b.map(|body| transform(body, joint.local_b));
            let color = [1.0, 0.9, 0.2, 0.9];
            if let (Some((ax, ay)), Some((bx, by))) = (pa, pb) {
                draw_line(state, ax, ay, bx, by, color);
                fill_circle(state, ax, ay, 2, color);
                fill_circle(state, bx, by, 2, color);
            } else if let Some((ax, ay)) = pa {
                fill_circle(state, ax, ay, 2, color);
            } else if let Some((bx, by)) = pb {
                fill_circle(state, bx, by, 2, color);
            }
        }
    }
    if contacts {
        let contacts = state.physics.contacts.clone();
        for contact in &contacts {
            let px = physics::round_half_away(contact.px) as i32;
            let py = physics::round_half_away(contact.py) as i32;
            let color = [1.0, 0.3, 0.9, 0.9];
            fill_circle(state, px, py, 2, color);
            draw_line(
                state,
                px,
                py,
                physics::round_half_away(contact.px + contact.nx * 8.0) as i32,
                physics::round_half_away(contact.py + contact.ny * 8.0) as i32,
                color,
            );
        }
    }
    if heat {
        let systems = std::mem::take(&mut state.physics.particle_systems);
        for system in &systems {
            if !system.used {
                continue;
            }
            for particle in &system.particles {
                let color = heat_color(particle.temperature);
                fill_circle(
                    state,
                    physics::round_half_away(particle.x) as i32,
                    physics::round_half_away(particle.y) as i32,
                    physics::round_half_away(system.radius).max(1.0) as i32,
                    [color[0], color[1], color[2], 0.55],
                );
            }
        }
        state.physics.particle_systems = systems;
    }
}

fn parse_polygon_point(point: &Table) -> mlua::Result<(f64, f64)> {
    let named_x: Value = point.get("x")?;
    let named_y: Value = point.get("y")?;
    let (x, y) = if number_f64(&named_x).is_some() || number_f64(&named_y).is_some() {
        (named_x, named_y)
    } else {
        (point.get(1)?, point.get(2)?)
    };
    let x = number_f64(&x)
        .ok_or_else(|| Error::RuntimeError("draw.polygon: point x must be a number".into()))?;
    let y = number_f64(&y)
        .ok_or_else(|| Error::RuntimeError("draw.polygon: point y must be a number".into()))?;
    Ok((x, y))
}

fn parse_shape_points(value: Value, label: &str, min_points: usize) -> mlua::Result<Vec<Vec2>> {
    let table = value.as_table().ok_or_else(|| {
        Error::RuntimeError(format!("draw.physicsbody: {label} expects a points table"))
    })?;
    let entries = table
        .clone()
        .sequence_values::<Value>()
        .collect::<mlua::Result<Vec<_>>>()?;
    if entries.len() < min_points {
        return Err(Error::RuntimeError(format!(
            "draw.physicsbody: {label} expects at least {min_points} points"
        )));
    }
    let mut points = Vec::with_capacity(entries.len());
    if entries.iter().all(|entry| number_f64(entry).is_some()) {
        if entries.len() % 2 != 0 {
            return Err(Error::RuntimeError(format!(
                "draw.physicsbody: {label} flat points must be x, y pairs"
            )));
        }
        for pair in entries.as_chunks::<2>().0 {
            let x = number_f64(&pair[0]).ok_or_else(|| {
                Error::RuntimeError(format!("draw.physicsbody: {label} x must be a number"))
            })?;
            let y = number_f64(&pair[1]).ok_or_else(|| {
                Error::RuntimeError(format!("draw.physicsbody: {label} y must be a number"))
            })?;
            points.push(Vec2::new(x, y));
        }
    } else {
        for entry in entries {
            let point = entry.as_table().ok_or_else(|| {
                Error::RuntimeError(format!("draw.physicsbody: {label} points must be tables"))
            })?;
            let named_x: Value = point.get("x")?;
            let named_y: Value = point.get("y")?;
            let (x, y) = if number_f64(&named_x).is_some() || number_f64(&named_y).is_some() {
                (named_x, named_y)
            } else {
                (point.get(1)?, point.get(2)?)
            };
            let x = number_f64(&x).ok_or_else(|| {
                Error::RuntimeError(format!(
                    "draw.physicsbody: {label} point x must be a number"
                ))
            })?;
            let y = number_f64(&y).ok_or_else(|| {
                Error::RuntimeError(format!(
                    "draw.physicsbody: {label} point y must be a number"
                ))
            })?;
            points.push(Vec2::new(x, y));
        }
    }
    Ok(points)
}

fn polygon_points_area(points: &[Vec2]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        area += a.x * b.y - a.y * b.x;
    }
    area.abs() * 0.5
}

fn parse_physics_part(table: &Table) -> mlua::Result<BodyPart> {
    let mut part = BodyPart {
        x: field_number(table, "x", 0.0)?,
        y: field_number(table, "y", 0.0)?,
        angle: physics::deg_to_rad(field_number(table, "angle", 0.0)?),
        ..BodyPart::default()
    };

    let shape_spec: Value = table.get("shape")?;
    let shape_name = shape_spec
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_ascii_lowercase());
    let circle: Value = table.get("circle")?;
    let box_shape: Value = table.get("box")?;
    let capsule: Value = table.get("capsule")?;
    let polygon: Value = table.get("polygon")?;
    let edge: Value = table.get("edge")?;
    let polyline: Value = table.get("polyline")?;
    let triangle: Value = table.get("triangle")?;

    if let Some(shape) = shape_name.as_deref() {
        match shape {
            "circle" => {
                part.radius = field_number(table, "radius", field_number(table, "r", -1.0)?)?;
                if part.radius <= 0.0 {
                    return Err(Error::RuntimeError(
                        "draw.physicsbody: part radius must be positive".into(),
                    ));
                }
                part.shape = ShapeKind::Circle;
            }
            "box" | "rect" | "rectangle" => {
                let width = field_number(table, "width", field_number(table, "w", -1.0)?)?;
                let height = field_number(table, "height", field_number(table, "h", -1.0)?)?;
                if width <= 0.0 || height <= 0.0 {
                    return Err(Error::RuntimeError(
                        "draw.physicsbody: part box size must be positive".into(),
                    ));
                }
                part.half_w = width * 0.5;
                part.half_h = height * 0.5;
                part.shape = ShapeKind::Box;
            }
            "triangle" | "tri" => {
                parse_triangle_part(table, &mut part)?;
            }
            "capsule" => {
                parse_capsule_part(table, &mut part)?;
            }
            "polygon" | "convex" => {
                part.points = parse_shape_points(table.get("points")?, "part polygon", 3)?;
                if polygon_points_area(&part.points) <= 1e-9 {
                    return Err(Error::RuntimeError(
                        "draw.physicsbody: part polygon is degenerate".into(),
                    ));
                }
                part.shape = ShapeKind::Polygon;
            }
            "edge" | "segment" => {
                part.points = parse_shape_points(table.get("points")?, "part edge", 2)?;
                part.points.truncate(2);
                part.shape = ShapeKind::Edge;
            }
            "polyline" | "chain" => {
                part.points = parse_shape_points(table.get("points")?, "part polyline", 2)?;
                part.shape = ShapeKind::Polyline;
            }
            _ => {
                return Err(Error::RuntimeError(
                    "draw.physicsbody: unknown part shape".into(),
                ));
            }
        }
    } else if !matches!(circle, Value::Nil) {
        let circle = circle.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part circle must be a table".into())
        })?;
        part.radius = field_number(circle, "radius", -1.0)?;
        if part.radius <= 0.0 {
            return Err(Error::RuntimeError(
                "draw.physicsbody: part radius must be positive".into(),
            ));
        }
        part.shape = ShapeKind::Circle;
    } else if !matches!(box_shape, Value::Nil) {
        let box_shape = box_shape.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part box must be a table".into())
        })?;
        let width = field_number(box_shape, "width", -1.0)?;
        let height = field_number(box_shape, "height", -1.0)?;
        if width <= 0.0 || height <= 0.0 {
            return Err(Error::RuntimeError(
                "draw.physicsbody: part box size must be positive".into(),
            ));
        }
        part.half_w = width * 0.5;
        part.half_h = height * 0.5;
        part.shape = ShapeKind::Box;
    } else if !matches!(triangle, Value::Nil) {
        let triangle = triangle.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part triangle must be a table".into())
        })?;
        parse_triangle_part(triangle, &mut part)?;
    } else if !matches!(capsule, Value::Nil) {
        let capsule = capsule.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part capsule must be a table".into())
        })?;
        parse_capsule_part(capsule, &mut part)?;
    } else if !matches!(polygon, Value::Nil) {
        let polygon = polygon.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part polygon must be a table".into())
        })?;
        part.points = parse_shape_points(polygon.get("points")?, "part polygon", 3)?;
        if polygon_points_area(&part.points) <= 1e-9 {
            return Err(Error::RuntimeError(
                "draw.physicsbody: part polygon is degenerate".into(),
            ));
        }
        part.shape = ShapeKind::Polygon;
    } else if !matches!(edge, Value::Nil) {
        let edge = edge.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part edge must be a table".into())
        })?;
        part.points = parse_shape_points(edge.get("points")?, "part edge", 2)?;
        part.points.truncate(2);
        part.shape = ShapeKind::Edge;
    } else if !matches!(polyline, Value::Nil) {
        let polyline = polyline.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: part polyline must be a table".into())
        })?;
        part.points = parse_shape_points(polyline.get("points")?, "part polyline", 2)?;
        part.shape = ShapeKind::Polyline;
    } else {
        return Err(Error::RuntimeError(
            "draw.physicsbody: part expects circle, box, triangle, capsule, polygon, edge, or polyline"
                .into(),
        ));
    }
    Ok(part)
}

fn parse_physics_parts(value: Value) -> mlua::Result<Vec<BodyPart>> {
    let table = value.as_table().ok_or_else(|| {
        Error::RuntimeError("draw.physicsbody: compound expects a parts table".into())
    })?;
    let mut parts = Vec::new();
    for entry in table.clone().sequence_values::<Value>() {
        let entry = entry?;
        let part_table = entry.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: compound parts must be tables".into())
        })?;
        parts.push(parse_physics_part(part_table)?);
    }
    if parts.is_empty() {
        return Err(Error::RuntimeError(
            "draw.physicsbody: compound expects at least one part".into(),
        ));
    }
    Ok(parts)
}

fn parse_triangle_part(table: &Table, part: &mut BodyPart) -> mlua::Result<()> {
    let first: Value = table.raw_get(1)?;
    if number_f64(&first).is_some() {
        for (index, vertex) in part.verts.iter_mut().enumerate() {
            let x: Value = table.raw_get(index * 2 + 1)?;
            let y: Value = table.raw_get(index * 2 + 2)?;
            let x = number_f64(&x).ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: part triangle needs 6 numbers".into())
            })?;
            let y = number_f64(&y).ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: part triangle needs 6 numbers".into())
            })?;
            *vertex = Vec2::new(x, y);
        }
    } else {
        let names = ["x1", "y1", "x2", "y2", "x3", "y3"];
        for (index, name) in names.iter().enumerate() {
            let value = field_number(table, name, 0.0)?;
            if index % 2 == 0 {
                part.verts[index / 2].x = value;
            } else {
                part.verts[index / 2].y = value;
            }
        }
    }
    if polygon_points_area(&part.verts) <= 1e-9 {
        return Err(Error::RuntimeError(
            "draw.physicsbody: part triangle is degenerate".into(),
        ));
    }
    part.shape = ShapeKind::Triangle;
    Ok(())
}

fn parse_capsule_part(table: &Table, part: &mut BodyPart) -> mlua::Result<()> {
    part.radius = field_number(table, "radius", field_number(table, "r", -1.0)?)?;
    if part.radius <= 0.0 {
        return Err(Error::RuntimeError(
            "draw.physicsbody: capsule radius must be positive".into(),
        ));
    }
    let height = field_number(
        table,
        "height",
        field_number(table, "h", field_number(table, "length", -1.0)?)?,
    )?;
    if height <= 0.0 || height + 1e-9 < part.radius * 2.0 {
        return Err(Error::RuntimeError(
            "draw.physicsbody: capsule height must be at least 2 * radius".into(),
        ));
    }
    part.capsule_half_height = (height * 0.5 - part.radius).max(0.0);
    let axis: Value = table.get("axis")?;
    let axis = axis
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_owned())
        .unwrap_or_else(|| "vertical".to_owned());
    part.capsule_vertical = !matches!(axis.as_str(), "horizontal" | "x" | "h");
    part.shape = ShapeKind::Capsule;
    Ok(())
}

fn parse_polygon_points(value: Value) -> mlua::Result<Vec<(f64, f64)>> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("draw.polygon expects a points table".into()))?;
    let entries = table
        .clone()
        .sequence_values::<Value>()
        .collect::<mlua::Result<Vec<_>>>()?;
    if entries.is_empty() {
        return Err(Error::RuntimeError(
            "draw.polygon expects at least 3 points".into(),
        ));
    }
    let mut points = Vec::with_capacity(entries.len());
    if entries.iter().all(|entry| number_f64(entry).is_some()) {
        if entries.len() % 2 != 0 {
            return Err(Error::RuntimeError(
                "draw.polygon flat points must be x, y pairs".into(),
            ));
        }
        for pair in entries.as_chunks::<2>().0 {
            let x = number_f64(&pair[0])
                .ok_or_else(|| Error::RuntimeError("draw.polygon: x must be a number".into()))?;
            let y = number_f64(&pair[1])
                .ok_or_else(|| Error::RuntimeError("draw.polygon: y must be a number".into()))?;
            points.push((x, y));
        }
    } else {
        for entry in entries {
            let point = entry
                .as_table()
                .ok_or_else(|| Error::RuntimeError("draw.polygon points must be tables".into()))?;
            points.push(parse_polygon_point(point)?);
        }
    }
    if points.len() < 3 {
        return Err(Error::RuntimeError(
            "draw.polygon expects at least 3 points".into(),
        ));
    }
    Ok(points)
}

fn draw_sprite_at(
    state: &mut Draw,
    x: f64,
    y: f64,
    name: &str,
    scale: usize,
    angle_deg: f64,
) -> bool {
    let Some(sprite) = state.sprites.get(name).cloned() else {
        return false;
    };
    let scale = scale.max(1);
    let width = sprite.width * scale;
    let height = sprite.height * scale;
    let angle = physics::deg_to_rad(angle_deg);
    let c = angle.cos();
    let s = angle.sin();
    let pivot_x = sprite.width as f64 * 0.5;
    let pivot_y = sprite.height as f64 * 0.5;
    let reach_x = ((width as f64 * c.abs() + height as f64 * s.abs()) * 0.5).ceil() as i32;
    let reach_y = ((width as f64 * s.abs() + height as f64 * c.abs()) * 0.5).ceil() as i32;
    let cx = physics::round_half_away(x) as i32;
    let cy = physics::round_half_away(y) as i32;
    for py in cy - reach_y..=cy + reach_y {
        for px in cx - reach_x..=cx + reach_x {
            let dx = px as f64 - x;
            let dy = py as f64 - y;
            let local_x = dx * c + dy * s + pivot_x;
            let local_y = -dx * s + dy * c + pivot_y;
            if local_x < 0.0 || local_y < 0.0 {
                continue;
            }
            let source_x = (local_x / scale as f64) as usize;
            let source_y = (local_y / scale as f64) as usize;
            let Some(row) = sprite.rows.get(source_y) else {
                continue;
            };
            let Some(index) = row.get(source_x).copied() else {
                continue;
            };
            if index < 0 {
                continue;
            }
            if let Some(color) = sprite.colors.get(index as usize).copied() {
                put_pixel(state, px, py, color);
            }
        }
    }
    true
}

fn draw_sprite_advanced(state: &mut Draw, spec: &SpriteDraw) -> mlua::Result<bool> {
    let sprite = state
        .sprites
        .get(&spec.name)
        .cloned()
        .ok_or_else(|| Error::RuntimeError(format!("unknown sprite '{}'", spec.name)))?;
    let scale = spec.scale.max(1);
    let pivot_x = spec.pivot_x.unwrap_or(sprite.width as f64 * 0.5);
    let pivot_y = spec.pivot_y.unwrap_or(sprite.height as f64 * 0.5);
    if !pivot_x.is_finite() || !pivot_y.is_finite() {
        return runtime("pivot must be finite");
    }
    let flipped_pivot_x = if spec.flip_x {
        sprite.width as f64 - pivot_x
    } else {
        pivot_x
    };
    let flipped_pivot_y = if spec.flip_y {
        sprite.height as f64 - pivot_y
    } else {
        pivot_y
    };
    let start_x = spec.x - flipped_pivot_x * scale as f64;
    let start_y = spec.y - flipped_pivot_y * scale as f64;
    let angle_rad = physics::deg_to_rad(spec.angle);
    let c = angle_rad.cos();
    let s = angle_rad.sin();
    let scaled_w = sprite.width as f64 * scale as f64;
    let scaled_h = sprite.height as f64 * scale as f64;
    let reach_x = ((scaled_w * c.abs() + scaled_h * s.abs()) * 0.5).ceil() as i32;
    let reach_y = ((scaled_w * s.abs() + scaled_h * c.abs()) * 0.5).ceil() as i32;
    let center_x = physics::round_half_away(start_x + scaled_w * 0.5) as i32;
    let center_y = physics::round_half_away(start_y + scaled_h * 0.5) as i32;
    for py in center_y - reach_y..=center_y + reach_y {
        for px in center_x - reach_x..=center_x + reach_x {
            let dx = px as f64 - start_x - scaled_w * 0.5;
            let dy = py as f64 - start_y - scaled_h * 0.5;
            let local_x = dx * c + dy * s + scaled_w * 0.5;
            let local_y = -dx * s + dy * c + scaled_h * 0.5;
            if local_x < 0.0 || local_y < 0.0 {
                continue;
            }
            let source_x = (local_x / scale as f64) as usize;
            let source_y = (local_y / scale as f64) as usize;
            let Some(index) = sprite
                .rows
                .get(source_y)
                .and_then(|row| row.get(source_x))
                .copied()
            else {
                continue;
            };
            if index < 0 {
                continue;
            }
            let source_x = if spec.flip_x {
                sprite.width - 1 - source_x
            } else {
                source_x
            };
            let source_y = if spec.flip_y {
                sprite.height - 1 - source_y
            } else {
                source_y
            };
            let index = sprite
                .rows
                .get(source_y)
                .and_then(|row| row.get(source_x))
                .copied()
                .unwrap_or(-1);
            if index < 0 {
                continue;
            }
            let Some(color) = sprite.colors.get(index as usize).copied() else {
                continue;
            };
            let color = match spec.tint {
                Some(tint) => [
                    color[0] * tint[0],
                    color[1] * tint[1],
                    color[2] * tint[2],
                    color[3] * tint[3],
                ],
                None => color,
            };
            put_pixel(state, px, py, color);
        }
    }
    Ok(true)
}

fn draw_text(state: &mut Draw, x: i32, y: i32, text: &str, size: i32, color: [f32; 4]) {
    const SIZES: [i32; 4] = [4, 8, 16, 24];
    let scale = SIZES[size.clamp(0, 3) as usize];
    let mut cursor_x = x;
    let mut cursor_y = y;
    for byte in text.bytes() {
        if byte == b'\n' {
            cursor_x = x;
            cursor_y += scale + 1;
            continue;
        }
        if !(0x20..0x7f).contains(&byte) {
            continue;
        }
        let rows = font::glyph(byte);
        for py in 0..scale {
            let source_y = py * 8 / scale;
            let row = rows[source_y as usize];
            for px in 0..scale {
                let source_x = px * 8 / scale;
                if row & (1 << source_x) != 0 {
                    fill_rect(state, cursor_x + px, cursor_y + py, 1, 1, color);
                }
            }
        }
        cursor_x += scale + 1;
    }
}

fn parse_sprite_rows(value: Value) -> mlua::Result<Vec<Vec<i32>>> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("sprite rows must be a table".into()))?;
    let mut rows = Vec::new();
    for row in table.clone().sequence_values::<Value>() {
        let row = row?;
        let mut values = Vec::new();
        if let Some(text) = row.as_string().and_then(|text| text.to_str().ok()) {
            for part in text.split(|ch: char| ch == ',' || ch.is_whitespace()) {
                if part.is_empty() {
                    continue;
                }
                let value: f64 = part
                    .parse()
                    .map_err(|_| Error::RuntimeError("sprite row contains a non-number".into()))?;
                values.push(value as i32);
            }
        } else if let Some(row) = row.as_table() {
            for value in row.clone().sequence_values::<Value>() {
                let value = value?;
                let number = number_value(&value).ok_or_else(|| {
                    Error::RuntimeError("sprite row contains a non-number".into())
                })?;
                values.push(number as i32);
            }
        } else {
            return runtime("sprite row must be a table or string");
        }
        rows.push(values);
    }
    if rows.is_empty() {
        return runtime("sprite must have at least one row");
    }
    Ok(rows)
}

fn parse_sprite(draw: &Draw, rows: Value, palette: Option<Value>) -> mlua::Result<Sprite> {
    let rows = parse_sprite_rows(rows)?;
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut colors = Vec::new();
    if let Some(palette) = palette
        && !matches!(palette, Value::Nil)
    {
        let table = palette
            .as_table()
            .ok_or_else(|| Error::RuntimeError("sprite palette must be a table".into()))?;
        for value in table.clone().sequence_values::<Value>() {
            colors.push(color_value(draw, value?)?);
        }
    }
    if colors.is_empty() {
        let max_index = rows
            .iter()
            .flat_map(|row| row.iter())
            .filter(|index| **index >= 0)
            .map(|index| *index as usize)
            .max()
            .unwrap_or(0);
        colors.resize(max_index + 1, [0.0; 4]);
        for (index, color) in colors.iter_mut().enumerate() {
            *color = draw.palette_slots.get(index).copied().ok_or_else(|| {
                Error::RuntimeError(format!("sprite uses undefined palette index {}", index))
            })?;
        }
    }
    Ok(Sprite {
        width,
        height: rows.len(),
        rows,
        colors,
    })
}

fn copy_table_entries(target: &Table, source: &Table) -> mlua::Result<()> {
    for pair in source.pairs::<Value, Value>() {
        let (key, value) = pair?;
        target.set(key, value)?;
    }
    Ok(())
}

fn merge_physics_options(target: &Table, value: Option<Value>, label: &str) -> mlua::Result<()> {
    let Some(value) = value else {
        return Ok(());
    };
    if matches!(value, Value::Nil) {
        return Ok(());
    }
    let source = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError(format!("{label}: options must be a table")))?;
    copy_table_entries(target, source)
}

fn positional_number(value: Option<&Value>, label: &str) -> mlua::Result<f64> {
    let value = value.ok_or_else(|| Error::RuntimeError(format!("{label} is required")))?;
    number_f64(value).ok_or_else(|| Error::RuntimeError(format!("{label} must be a number")))
}

fn spawn_shaped_body(
    lua: &Lua,
    state: &Rc<RefCell<Draw>>,
    shape: &str,
    options: Table,
) -> mlua::Result<Value> {
    options.set("shape", shape)?;
    let body = {
        let draw = state.borrow();
        parse_physics_body(&draw, Value::Table(options))?
    };
    let id = state
        .borrow_mut()
        .physics
        .add_body(body)
        .ok_or_else(|| Error::RuntimeError("physics body limit reached".into()))?;
    body_userdata(lua, state, id)
}

fn parse_physics_body(draw: &Draw, value: Value) -> mlua::Result<Body> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("draw.physicsbody: expected a table".into()))?;
    let mut body = Body {
        restitution: 0.0,
        friction: 0.5,
        ..Body::default()
    };
    body.x = field_number(table, "x", 0.0)?;
    body.y = field_number(table, "y", 0.0)?;
    body.angle = field_number(table, "angle", 0.0)?;
    body.vx = field_number(table, "vx", 0.0)?;
    body.vy = field_number(table, "vy", 0.0)?;
    body.omega = field_number(table, "omega", 0.0)?;
    body.restitution = field_number(table, "restitution", 0.0)?;
    body.friction = field_number(table, "friction", 0.5)?;
    body.linear_damping = field_number(
        table,
        "linearDamping",
        field_number(table, "lineardamping", 0.0)?,
    )?;
    body.angular_damping = field_number(
        table,
        "angularDamping",
        field_number(table, "angulardamping", 0.0)?,
    )?;
    body.gravity_scale = field_number(
        table,
        "gravityScale",
        field_number(table, "gravityscale", 1.0)?,
    )?;
    body.can_sleep = field_bool(table, "sleep", true)?;
    let density = field_number(table, "density", 0.001)?;
    let mass = field_number(table, "mass", field_number(table, "weight", -1.0)?)?;
    let scale = field_number(table, "scale", 1.0)?;
    body.sensor = field_bool(table, "sensor", false)?;
    body.ccd = field_bool(table, "ccd", field_bool(table, "bullet", false)?)?;
    body.category = field_layer(
        table,
        "category",
        u32::MAX,
        &draw.physics,
        "draw.physicsbody: category",
    )?;
    body.mask = field_layer(
        table,
        "mask",
        u32::MAX,
        &draw.physics,
        "draw.physicsbody: mask",
    )?;
    body.charge = field_number(table, "charge", 0.0)?;
    body.resistance = field_number(table, "resistance", 1.0)?;
    body.pole = field_number_ci(table, "pole", field_number_ci(table, "magneticPole", 0.0)?)?;
    body.temperature = field_number_ci(table, "temperature", 20.0)?;
    body.thermal_conductivity = field_number_ci(table, "thermalConductivity", 1.0)?;
    if !(physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE)
        .contains(&body.temperature)
        || !(0.0..=100.0).contains(&body.thermal_conductivity)
    {
        return runtime("draw.physicsbody: invalid temperature parameters");
    }
    let lifetime = field_number_ci(table, "lifetime", field_number_ci(table, "ttl", -1.0)?)?;
    if lifetime > 0.0 {
        if !lifetime.is_finite() || lifetime > 1_000_000.0 {
            return runtime("draw.physicsbody: lifetime must be finite and <= 1000000");
        }
        body.lifetime = Some(lifetime);
    }
    let body_type: Value = table.get("type")?;
    let body_type_name = body_type
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_string());
    let static_flag = field_bool(table, "static", false)?;
    let kinematic_flag = field_bool(table, "kinematic", false)?;
    if body_type_name.is_none() && static_flag && kinematic_flag {
        return runtime("draw.physicsbody: static and kinematic cannot both be true");
    }
    body.kind = match body_type_name.as_deref() {
        None if static_flag => BodyType::Static,
        None if kinematic_flag => BodyType::Kinematic,
        None | Some("dynamic") => BodyType::Dynamic,
        Some("static") => BodyType::Static,
        Some("kinematic") | Some("kinematicVelocity") | Some("kinematicvelocity") => {
            BodyType::Kinematic
        }
        Some(_) => return runtime("draw.physicsbody: invalid type"),
    };
    let color: Value = table.get("color")?;
    if let Some(name) = color.as_string().and_then(|name| name.to_str().ok()) {
        if !draw.palette.contains_key(name.as_ref()) {
            return runtime(format!("unknown palette '{}'", name));
        }
        body.color = name.as_ref().to_string();
        body.has_color = true;
    }
    if !(0.0..=1.0).contains(&body.restitution) {
        return runtime("draw.physicsbody: restitution must be 0..1");
    }
    if !(0.0..=1000.0).contains(&body.friction) {
        return runtime("draw.physicsbody: friction must be 0..1000");
    }
    if density <= 0.0
        || scale < 1.0
        || scale > 1_000_000.0
        || body.linear_damping < 0.0
        || body.angular_damping < 0.0
        || !body.gravity_scale.is_finite()
        || body.gravity_scale.abs() > 1000.0
        || mass < -1.0
        || !body.charge.is_finite()
        || body.charge.abs() > 1_000_000_000_000.0
        || !body.pole.is_finite()
        || body.pole.abs() > 1_000_000_000_000.0
        || !body.resistance.is_finite()
        || body.resistance < 0.0
        || body.resistance > 1_000_000_000_000.0
    {
        return runtime("draw.physicsbody: invalid body parameters");
    }
    body.sprite_scale = scale;

    let shape_spec: Value = table.get("shape")?;
    let shape_name = shape_spec
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_ascii_lowercase());
    let circle: Value = table.get("circle")?;
    let box_shape: Value = table.get("box")?;
    let sprite: Value = table.get("sprite")?;
    let triangle: Value = table.get("triangle")?;
    let parts: Value = table.get("parts")?;
    let compound: Value = table.get("compound")?;
    if let Some(shape) = shape_name.as_deref() {
        match shape {
            "circle" => {
                body.radius = field_number(table, "radius", field_number(table, "r", -1.0)?)?;
                if body.radius <= 0.0 {
                    return runtime("draw.physicsbody: radius must be positive");
                }
                body.shape = ShapeKind::Circle;
            }
            "box" | "rect" | "rectangle" => {
                let width = field_number(table, "width", field_number(table, "w", -1.0)?)?;
                let height = field_number(table, "height", field_number(table, "h", -1.0)?)?;
                if width <= 0.0 || height <= 0.0 {
                    return runtime("draw.physicsbody: box size must be positive");
                }
                body.half_w = width * 0.5;
                body.half_h = height * 0.5;
                body.shape = ShapeKind::Box;
            }
            "sprite" => {
                let name = sprite
                    .as_string()
                    .and_then(|name| name.to_str().ok())
                    .ok_or_else(|| {
                        Error::RuntimeError("draw.physicsbody: sprite must be a name".into())
                    })?;
                let some_sprite = draw.sprites.get(name.as_ref()).ok_or_else(|| {
                    Error::RuntimeError(format!(
                        "draw.physicsbody: sprite '{}' is not defined",
                        name
                    ))
                })?;
                body.half_w = some_sprite.width as f64 * scale * 0.5;
                body.half_h = some_sprite.height as f64 * scale * 0.5;
                body.sprite = name.to_string();
                body.has_sprite = true;
                body.shape = ShapeKind::Box;
            }
            "triangle" | "tri" => {
                let names = ["x1", "y1", "x2", "y2", "x3", "y3"];
                let mut values = [0.0f64; 6];
                for (index, name) in names.iter().enumerate() {
                    values[index] = field_number(table, name, 0.0)?;
                }
                for index in 0..3 {
                    body.verts[index] = Vec2::new(values[index * 2], values[index * 2 + 1]);
                }
                if physics::shape_area(&body) <= 1e-9 {
                    return runtime("draw.physicsbody: triangle is degenerate");
                }
                body.shape = ShapeKind::Triangle;
            }
            "capsule" => {
                let mut part = BodyPart::default();
                parse_capsule_part(table, &mut part)?;
                body.radius = part.radius;
                body.capsule_half_height = part.capsule_half_height;
                body.capsule_vertical = part.capsule_vertical;
                body.shape = ShapeKind::Capsule;
            }
            "polygon" | "convex" => {
                body.points = parse_shape_points(table.get("points")?, "polygon", 3)?;
                if polygon_points_area(&body.points) <= 1e-9 {
                    return runtime("draw.physicsbody: polygon is degenerate");
                }
                body.shape = ShapeKind::Polygon;
            }
            "edge" | "segment" => {
                body.points = parse_shape_points(table.get("points")?, "edge", 2)?;
                body.points.truncate(2);
                body.shape = ShapeKind::Edge;
            }
            "polyline" | "chain" => {
                body.points = parse_shape_points(table.get("points")?, "polyline", 2)?;
                body.shape = ShapeKind::Polyline;
            }
            "compound" | "parts" => {
                body.parts = parse_physics_parts(parts.clone())?;
                body.shape = body.parts[0].shape;
            }
            _ => return runtime("draw.physicsbody: unknown shape"),
        }
    } else if !matches!(circle, Value::Nil) {
        let circle = circle.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: circle must be a table".into())
        })?;
        body.radius = field_number(circle, "radius", -1.0)?;
        if body.radius <= 0.0 {
            return runtime("draw.physicsbody: radius must be positive");
        }
        body.shape = ShapeKind::Circle;
    } else if !matches!(box_shape, Value::Nil) {
        let box_shape = box_shape
            .as_table()
            .ok_or_else(|| Error::RuntimeError("draw.physicsbody: box must be a table".into()))?;
        let width = field_number(box_shape, "width", -1.0)?;
        let height = field_number(box_shape, "height", -1.0)?;
        if width <= 0.0 || height <= 0.0 {
            return runtime("draw.physicsbody: box size must be positive");
        }
        body.half_w = width * 0.5;
        body.half_h = height * 0.5;
        body.shape = ShapeKind::Box;
    } else if !matches!(sprite, Value::Nil) {
        let name = sprite
            .as_string()
            .and_then(|name| name.to_str().ok())
            .ok_or_else(|| Error::RuntimeError("draw.physicsbody: sprite must be a name".into()))?;
        let some_sprite = draw.sprites.get(name.as_ref()).ok_or_else(|| {
            Error::RuntimeError(format!(
                "draw.physicsbody: sprite '{}' is not defined",
                name
            ))
        })?;
        body.half_w = some_sprite.width as f64 * scale * 0.5;
        body.half_h = some_sprite.height as f64 * scale * 0.5;
        body.sprite = name.as_ref().to_string();
        body.has_sprite = true;
        body.shape = ShapeKind::Box;
    } else if !matches!(triangle, Value::Nil) {
        let triangle = triangle.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsbody: triangle must be a table".into())
        })?;
        let first: Value = triangle.raw_get(1)?;
        if number_f64(&first).is_some() {
            let mut values = [0.0f64; 6];
            for (index, value) in values.iter_mut().enumerate() {
                let item: Value = triangle.raw_get(index + 1)?;
                *value = number_f64(&item).ok_or_else(|| {
                    Error::RuntimeError("draw.physicsbody: triangle needs 6 numbers".into())
                })?;
            }
            for index in 0..3 {
                body.verts[index] = Vec2::new(values[index * 2], values[index * 2 + 1]);
            }
        } else {
            let names = ["x1", "y1", "x2", "y2", "x3", "y3"];
            let mut values = [0.0f64; 6];
            for (index, name) in names.iter().enumerate() {
                values[index] = field_number(triangle, name, 0.0)?;
            }
            for index in 0..3 {
                body.verts[index] = Vec2::new(values[index * 2], values[index * 2 + 1]);
            }
        }
        if physics::shape_area(&body) <= 1e-9 {
            return runtime("draw.physicsbody: triangle is degenerate");
        }
        body.shape = ShapeKind::Triangle;
    } else {
        let capsule_value: Value = table.get("capsule")?;
        let polygon_value: Value = table.get("polygon")?;
        let edge_value: Value = table.get("edge")?;
        let polyline_value: Value = table.get("polyline")?;
        if !matches!(capsule_value, Value::Nil) {
            let capsule = capsule_value.as_table().ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: capsule must be a table".into())
            })?;
            let mut part = BodyPart::default();
            parse_capsule_part(capsule, &mut part)?;
            body.radius = part.radius;
            body.capsule_half_height = part.capsule_half_height;
            body.capsule_vertical = part.capsule_vertical;
            body.shape = ShapeKind::Capsule;
        } else if !matches!(polygon_value, Value::Nil) {
            let polygon = polygon_value.as_table().ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: polygon must be a table".into())
            })?;
            body.points = parse_shape_points(polygon.get("points")?, "polygon", 3)?;
            if polygon_points_area(&body.points) <= 1e-9 {
                return runtime("draw.physicsbody: polygon is degenerate");
            }
            body.shape = ShapeKind::Polygon;
        } else if !matches!(edge_value, Value::Nil) {
            let edge = edge_value.as_table().ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: edge must be a table".into())
            })?;
            body.points = parse_shape_points(edge.get("points")?, "edge", 2)?;
            body.points.truncate(2);
            body.shape = ShapeKind::Edge;
        } else if !matches!(polyline_value, Value::Nil) {
            let polyline = polyline_value.as_table().ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: polyline must be a table".into())
            })?;
            body.points = parse_shape_points(polyline.get("points")?, "polyline", 2)?;
            body.shape = ShapeKind::Polyline;
        } else if !matches!(&parts, Value::Nil) {
            body.parts = parse_physics_parts(parts.clone())?;
            body.shape = body.parts[0].shape;
        } else if !matches!(&compound, Value::Nil) {
            let compound = compound.as_table().ok_or_else(|| {
                Error::RuntimeError("draw.physicsbody: compound must be a table".into())
            })?;
            let parts_value: Value = compound.get("parts")?;
            body.parts = parse_physics_parts(parts_value)?;
            body.shape = body.parts[0].shape;
        } else {
            return runtime(
                "draw.physicsbody: expected circle, box, sprite, triangle, capsule, polygon, edge, polyline, or compound",
            );
        }
    }

    body.angle = physics::deg_to_rad(body.angle);
    body.omega = physics::deg_to_rad(body.omega);
    body.mass = if mass < 0.0 {
        physics::shape_area(&body) * density
    } else {
        mass
    };
    if !body.mass.is_finite() || body.mass <= 0.0 {
        body.mass = 0.001;
    }
    if body.kind == BodyType::Dynamic {
        body.inv_mass = 1.0 / body.mass;
        body.inertia = match body.shape {
            ShapeKind::Circle => 0.5 * body.mass * body.radius * body.radius,
            ShapeKind::Box if body.parts.is_empty() => {
                body.mass
                    * ((body.half_w * 2.0) * (body.half_w * 2.0)
                        + (body.half_h * 2.0) * (body.half_h * 2.0))
                    / 12.0
            }
            _ => {
                let radius = physics::body_radius(&body).max(1.0);
                body.mass * radius * radius
            }
        };
        if body.inertia > 0.0 {
            body.inv_inertia = 1.0 / body.inertia;
        }
    }
    Ok(body)
}

fn parse_soft_body_pins(table: &Table, count: usize) -> mlua::Result<Vec<u32>> {
    let value: Value = table.get("pinned")?;
    let value = if matches!(value, Value::Nil) {
        table.get::<Value>("pin")?
    } else {
        value
    };
    if matches!(value, Value::Nil) {
        let mut pinned = Vec::new();
        if field_bool(table, "pinStart", false)? {
            pinned.push(0);
        }
        if field_bool(table, "pinEnd", false)? {
            pinned.push((count.saturating_sub(1)) as u32);
        }
        return Ok(pinned);
    }
    if let Some(text) = value.as_string() {
        return Ok(match text.to_str()?.to_ascii_lowercase().as_str() {
            "start" | "first" => vec![0],
            "end" | "last" => vec![(count.saturating_sub(1)) as u32],
            "both" => {
                let mut values = vec![0];
                if count > 1 {
                    values.push((count - 1) as u32);
                }
                values
            }
            _ => {
                return runtime(
                    "physics.softBody: pinned must be start, end, both, a bool, or a table",
                );
            }
        });
    }
    if let Some(enabled) = value.as_boolean() {
        return Ok(if enabled { vec![0] } else { Vec::new() });
    }
    let pins = value
        .as_table()
        .ok_or_else(|| {
            Error::RuntimeError(
                "physics.softBody: pinned must be start, end, both, a bool, or a table".into(),
            )
        })?
        .clone()
        .sequence_values::<i64>()
        .collect::<mlua::Result<Vec<_>>>()?;
    let mut result = Vec::with_capacity(pins.len());
    for pin in pins {
        if pin < 1 || pin as usize > count {
            return runtime("physics.softBody: pinned index is out of range");
        }
        let pin = (pin - 1) as u32;
        if !result.contains(&pin) {
            result.push(pin);
        }
    }
    Ok(result)
}

fn parse_particle_system(draw: &Draw, table: &Table) -> mlua::Result<ParticleSystem> {
    let kind_value: Value = table.get("kind")?;
    let fluid_flag = field_bool(table, "fluid", false)?;
    let kind = if matches!(kind_value, Value::Nil) {
        if fluid_flag {
            ParticleKind::Fluid
        } else {
            ParticleKind::Powder
        }
    } else {
        particle_kind(&kind_value)
            .ok_or_else(|| Error::RuntimeError("particle kind must be powder or fluid".into()))?
    };
    let powder = kind == ParticleKind::Powder;
    let radius = finite_number(field_number(table, "radius", 2.0)?, "radius must be finite")?;
    if !(0.1..=32.0).contains(&radius) {
        return runtime("particle radius must be 0.1..32");
    }
    let smoothing = finite_number(
        field_number(table, "smoothing", (radius * 4.0).max(6.0))?,
        "smoothing must be finite",
    )?;
    if !(radius * 2.0..=128.0).contains(&smoothing) {
        return runtime("particle smoothing must be at least 2 * radius and at most 128");
    }
    let spacing = finite_number(
        field_number(table, "spacing", radius * 2.05)?,
        "spacing must be finite",
    )?;
    if !(radius * 1.5..=128.0).contains(&spacing) {
        return runtime("particle spacing must be at least 1.5 * radius and at most 128");
    }
    let pressure_default = if powder { 0.0 } else { 18.0 };
    let viscosity_default = if powder { 0.15 } else { 0.3 };
    let friction_default = if powder { 0.75 } else { 0.02 };
    let cohesion_default = if powder { 4.0 } else { 20_000.0 };
    let restitution_default = if powder { 0.02 } else { 0.05 };
    let pressure = finite_number(
        field_number(table, "pressure", pressure_default)?,
        "pressure must be finite",
    )?;
    let viscosity = finite_number(
        field_number(table, "viscosity", viscosity_default)?,
        "viscosity must be finite",
    )?;
    let fluidity = finite_number(
        field_number(table, "fluidity", 1.0)?,
        "fluidity must be finite",
    )?;
    let friction = finite_number(
        field_number(table, "friction", friction_default)?,
        "friction must be finite",
    )?;
    let cohesion = finite_number(
        field_number(table, "cohesion", cohesion_default)?,
        "cohesion must be finite",
    )?;
    let damping = finite_number(
        field_number(table, "damping", if powder { 0.02 } else { 0.005 })?,
        "damping must be finite",
    )?;
    let gravity_scale = field_number_ci(table, "gravityScale", 1.0)?;
    let restitution = finite_number(
        field_number(table, "restitution", restitution_default)?,
        "restitution must be finite",
    )?;
    let particle_mass = finite_number(
        field_number(table, "mass", 1.0)?,
        "particle mass must be finite",
    )?;
    let coupling = finite_number(
        field_number(table, "coupling", 1.0)?,
        "particle coupling must be finite",
    )?;
    let max_velocity = field_number_ci(table, "maxVelocity", 4000.0)?;
    let charge = finite_number(field_number(table, "charge", 0.0)?, "charge must be finite")?;
    let pole = field_number_ci(table, "pole", field_number_ci(table, "magneticPole", 0.0)?)?;
    if charge.abs() > 1_000_000_000_000.0 || pole.abs() > 1_000_000_000_000.0 {
        return runtime("charge and pole must be within -1e12..1e12");
    }
    if pressure < 0.0
        || viscosity < 0.0
        || !(0.0..=4.0).contains(&fluidity)
        || cohesion < 0.0
        || damping < 0.0
        || gravity_scale.abs() > 100.0
        || !(0.0..=1.0).contains(&friction)
        || !(0.0..=1.0).contains(&restitution)
        || !(0.0..=4.0).contains(&coupling)
        || particle_mass <= 0.0
        || !(0.0..=1_000_000.0).contains(&max_velocity)
    {
        return runtime("invalid particle parameters");
    }
    let max_particles = field_u32(table, "maxParticles", 4096)? as usize;
    if max_particles == 0 || max_particles > 100_000 {
        return runtime("particle maxParticles must be 1..100000");
    }
    let color: Value = table.get("color")?;
    let color = if matches!(color, Value::Nil) {
        if powder {
            [0.85, 0.75, 0.55, 1.0]
        } else {
            [0.35, 0.65, 1.0, 1.0]
        }
    } else {
        let color = color_value(draw, color)?;
        [
            color[0] as f64,
            color[1] as f64,
            color[2] as f64,
            color[3] as f64,
        ]
    };
    let temperature = finite_number(
        field_number(table, "temperature", 20.0)?,
        "particle temperature must be finite",
    )?;
    let ambient = finite_number(
        field_number(table, "ambient", 20.0)?,
        "particle ambient must be finite",
    )?;
    let cooling = finite_number(
        field_number(table, "cooling", 0.25)?,
        "particle cooling must be finite",
    )?;
    let conduction = finite_number(
        field_number(table, "conduction", 2.0)?,
        "particle conduction must be finite",
    )?;
    let density = field_number_ci(table, "density", 1.0)?;
    let burn_heat = field_number_ci(table, "burnHeat", 0.0)?;
    let burn_rate = field_number_ci(table, "burnRate", 1.0)?;
    let optional_threshold = |key: &str| -> mlua::Result<Option<f64>> {
        let Some(value) = table_value_ci(table, key)? else {
            return Ok(None);
        };
        if matches!(value, Value::Boolean(false)) {
            return Ok(None);
        }
        let number = number_f64(&value)
            .ok_or_else(|| Error::RuntimeError(format!("particle {key} must be finite")))?;
        finite_number(number, &format!("particle {key} must be finite")).map(Some)
    };
    let freeze = optional_threshold("freeze")?;
    let boil = optional_threshold("boil")?;
    let ignition = optional_threshold("ignition")?;
    let valid_temp = |value: f64| {
        (physics::MIN_PARTICLE_TEMPERATURE..=physics::MAX_PARTICLE_TEMPERATURE).contains(&value)
    };
    if !valid_temp(temperature)
        || !valid_temp(ambient)
        || !(0.0..=100.0).contains(&cooling)
        || !(0.0..=100.0).contains(&conduction)
        || !(0.05..=100.0).contains(&density)
        || !(0.0..=100_000.0).contains(&burn_heat)
        || !(0.0..=100.0).contains(&burn_rate)
        || freeze.is_some_and(|value| !valid_temp(value))
        || boil.is_some_and(|value| !valid_temp(value))
        || ignition.is_some_and(|value| !valid_temp(value))
        || matches!((freeze, boil), (Some(f), Some(b)) if b < f)
    {
        return runtime("invalid particle temperature parameters");
    }
    let phase_color = |key: &str, default: [f64; 4]| -> mlua::Result<[f64; 4]> {
        let Some(value) = table_value_ci(table, key)? else {
            return Ok(default);
        };
        let parsed = color_value(draw, value)?;
        Ok([
            parsed[0] as f64,
            parsed[1] as f64,
            parsed[2] as f64,
            parsed[3] as f64,
        ])
    };
    let solid_color = phase_color(
        "solidColor",
        if powder { color } else { [0.8, 0.92, 1.0, 1.0] },
    )?;
    let liquid_color = phase_color(
        "liquidColor",
        if powder {
            [1.0, 0.35, 0.08, 1.0]
        } else {
            color
        },
    )?;
    let gas_color = phase_color(
        "gasColor",
        if powder {
            [0.85, 0.88, 0.95, 0.4]
        } else {
            [0.9, 0.95, 1.0, 0.45]
        },
    )?;
    let mut system = ParticleSystem {
        kind,
        radius,
        smoothing,
        spacing,
        pressure,
        viscosity,
        fluidity,
        friction,
        cohesion,
        damping,
        gravity_scale,
        restitution,
        particle_mass,
        max_particles,
        collision: field_bool(table, "collision", true)?,
        coupling,
        category: field_u32(table, "category", u32::MAX)?,
        mask: field_u32(table, "mask", u32::MAX)?,
        charge,
        pole,
        max_velocity,
        color,
        solid_color,
        liquid_color,
        gas_color,
        fire_color: phase_color("fireColor", [1.0, 0.55, 0.1, 0.95])?,
        temperature,
        ambient,
        cooling,
        conduction,
        density,
        ignition,
        burn_heat,
        burn_rate,
        freeze,
        boil,
        metaballs: field_bool(table, "metaballs", true)?,
        ..ParticleSystem::default()
    };
    let count = field_u32(table, "count", 200)? as usize;
    let x = finite_number(field_number(table, "x", 0.0)?, "x must be finite")?;
    let y = finite_number(field_number(table, "y", 0.0)?, "y must be finite")?;
    let vx = finite_number(field_number(table, "vx", 0.0)?, "vx must be finite")?;
    let vy = finite_number(field_number(table, "vy", 0.0)?, "vy must be finite")?;
    system.emit(count, x, y, vx, vy);
    Ok(system)
}

fn parse_soft_body(table: &Table) -> mlua::Result<(SoftBodyBuilder, f64, bool)> {
    let kind_value: Value = table.get("kind")?;
    let kind = kind_value
        .as_string()
        .and_then(|text| text.to_str().ok())
        .map(|text| text.to_ascii_lowercase())
        .unwrap_or_else(|| "rope".to_string());
    let x = field_number(table, "x", 0.0)?;
    let y = field_number(table, "y", 0.0)?;
    let mut builder = match kind.as_str() {
        "rope" => {
            let x1 = field_number(table, "x1", x)?;
            let y1 = field_number(table, "y1", y)?;
            let x2 = field_number(table, "x2", x1 + 100.0)?;
            let y2 = field_number(table, "y2", y1)?;
            let segments = field_number(table, "segments", 16.0)? as usize;
            if !(2..=512).contains(&segments) {
                return runtime("physics.softBody: rope segments must be 2..512");
            }
            SoftBodyBuilder::rope(
                Vector::new(x1 as f32, y1 as f32),
                Vector::new(x2 as f32, y2 as f32),
                segments,
            )
        }
        "disk" | "circle" => {
            let radius = field_number(table, "radius", field_number(table, "r", 1.0)?)?;
            let segments = field_number(table, "segments", 24.0)? as usize;
            if radius <= 0.0 || !(3..=512).contains(&segments) {
                return runtime(
                    "physics.softBody: disk radius must be positive and segments 3..512",
                );
            }
            SoftBodyBuilder::disk(Vector::new(x as f32, y as f32), radius as f32, segments)
        }
        "grid" | "box" | "rect" => {
            let width = field_number(table, "width", field_number(table, "w", 2.0)?)?;
            let height = field_number(table, "height", field_number(table, "h", 2.0)?)?;
            let nx = field_number(table, "nx", 6.0)? as usize;
            let ny = field_number(table, "ny", 6.0)? as usize;
            if width <= 0.0 || height <= 0.0 || !(2..=128).contains(&nx) || !(2..=128).contains(&ny)
            {
                return runtime("physics.softBody: grid size must be positive and nx/ny 2..128");
            }
            SoftBodyBuilder::grid(
                Vector::new(x as f32, y as f32),
                Vector::new((width * 0.5) as f32, (height * 0.5) as f32),
                nx,
                ny,
            )
        }
        "polygon" => {
            let value: Value = table.get("points")?;
            let points = parse_shape_points(value, "soft body", 3)?;
            SoftBodyBuilder::polygon(
                points
                    .into_iter()
                    .map(|point| Vector::new(point.x as f32, point.y as f32))
                    .collect(),
            )
        }
        _ => return runtime("physics.softBody: kind must be rope, disk, grid, or polygon"),
    };
    let stiffness = field_number(table, "stiffness", 60.0)?;
    let damping = field_number(table, "damping", 1.0)?;
    let linear_damping = field_number(table, "linearDamping", 0.5)?;
    let gravity_scale = field_number(table, "gravityScale", 1.0)?;
    let particle_mass = field_number(table, "mass", 1.0)?;
    if !x.is_finite()
        || !y.is_finite()
        || !stiffness.is_finite()
        || stiffness <= 0.0
        || !damping.is_finite()
        || damping < 0.0
        || !linear_damping.is_finite()
        || linear_damping < 0.0
        || !gravity_scale.is_finite()
        || !particle_mass.is_finite()
        || particle_mass <= 0.0
    {
        return runtime("physics.softBody: invalid soft body parameters");
    }
    builder = builder
        .softness(SpringCoefficients::new(stiffness as f32, damping as f32))
        .linear_damping(linear_damping as f32)
        .gravity_scale(gravity_scale as f32)
        .particle_mass(particle_mass as f32);
    let particle_count = builder.particle_positions().len();
    let pins = parse_soft_body_pins(table, particle_count)?;
    builder = builder.pinned_particles(pins);
    let volume_factor: Value = table.get("volumeFactor")?;
    if !matches!(volume_factor, Value::Nil) {
        let factor = number_f64(&volume_factor).ok_or_else(|| {
            Error::RuntimeError("physics.softBody: volumeFactor must be a number".into())
        })?;
        if !factor.is_finite() || factor < 0.0 {
            return runtime("physics.softBody: volumeFactor must be finite and non-negative");
        }
        builder = builder.volume_factor(factor as f32);
    }
    let volume_preservation: Value = table.get("volumePreservation")?;
    if !matches!(volume_preservation, Value::Nil) {
        builder = builder.volume_preservation(volume_preservation.as_boolean().unwrap_or(true));
    }
    builder = builder
        .shape_matching(field_bool(table, "shapeMatching", false)?)
        .self_contacts(field_bool(table, "selfContacts", false)?);
    let collision = field_bool(table, "collision", true)?;
    if collision {
        let friction = field_number(table, "friction", 0.5)?;
        let restitution = field_number(table, "restitution", 0.0)?;
        if !friction.is_finite() || friction < 0.0 || !restitution.is_finite() || restitution < 0.0
        {
            return runtime("physics.softBody: invalid friction or restitution");
        }
        builder = builder.surface_collider(
            ColliderBuilder::ball(0.1)
                .friction(friction as f32)
                .restitution(restitution as f32),
        );
    } else {
        builder = builder.no_surface_collider();
    }
    let line_width = field_number(table, "width", 1.0)?;
    if !line_width.is_finite() || line_width < 0.0 || line_width > 64.0 {
        return runtime("physics.softBody: width must be 0..64");
    }
    let filled = field_bool(table, "filled", kind != "rope")?;
    Ok((builder, line_width, filled))
}

fn parse_physics_joint(
    kind: &str,
    a: usize,
    b: usize,
    world: &World,
    options: Option<Value>,
) -> mlua::Result<Joint> {
    let kind = match kind.to_ascii_lowercase().as_str() {
        "distance" => JointKind::Distance,
        "spring" => JointKind::Spring,
        "pin" => JointKind::Pin,
        "prismatic" | "prism" | "slider" | "slide" => JointKind::Prismatic,
        "pinslot" | "pin_slot" | "groove" => JointKind::PinSlot,
        "rope" => JointKind::Rope,
        "weld" => JointKind::Weld,
        "motor" => JointKind::Motor,
        _ => return runtime("draw.physicsjoint: unknown joint type"),
    };
    let body_a = world
        .body(a)
        .ok_or_else(|| Error::RuntimeError(format!("draw.physics: body {} is not defined", a)))?;
    let body_b = world
        .body(b)
        .ok_or_else(|| Error::RuntimeError(format!("draw.physics: body {} is not defined", b)))?;
    let dist = ((body_b.x - body_a.x).powi(2) + (body_b.y - body_a.y).powi(2)).sqrt();
    let (stiffness, damping) = match kind {
        JointKind::Spring => (100.0, 2.0),
        JointKind::Rope | JointKind::Pin | JointKind::Prismatic | JointKind::PinSlot => (1.0, 1.0),
        JointKind::Weld | JointKind::Motor | JointKind::Distance => (1.0, 0.0),
    };
    let mut joint = Joint {
        kind,
        a,
        b,
        rest: dist,
        stiffness,
        damping,
        rest_angle: body_b.angle - body_a.angle,
        ..Joint::default()
    };
    let supports_stiffness = matches!(
        kind,
        JointKind::Spring | JointKind::Distance | JointKind::Rope
    );
    let supports_damping = matches!(
        kind,
        JointKind::Spring
            | JointKind::Distance
            | JointKind::Rope
            | JointKind::Pin
            | JointKind::Prismatic
            | JointKind::PinSlot
    );
    if let Some(options) = options
        && !matches!(options, Value::Nil)
    {
        let table = options.as_table().ok_or_else(|| {
            Error::RuntimeError("draw.physicsjoint: options must be a table".into())
        })?;
        let stiffness_value: Value = table.get("stiffness")?;
        let damping_value: Value = table.get("damping")?;
        if !supports_stiffness && !matches!(stiffness_value, Value::Nil) {
            return runtime("draw.physicsjoint: stiffness is not supported for this joint type");
        }
        if !supports_damping && !matches!(damping_value, Value::Nil) {
            return runtime("draw.physicsjoint: damping is not supported for this joint type");
        }
        joint.rest = field_number(table, "length", field_number(table, "rest", dist)?)?;
        joint.stiffness = field_number(table, "stiffness", joint.stiffness)?;
        joint.damping = field_number(table, "damping", joint.damping)?;
        joint.local_a.x = field_number(table, "ax", 0.0)?;
        joint.local_a.y = field_number(table, "ay", 0.0)?;
        joint.local_b.x = field_number(table, "bx", 0.0)?;
        joint.local_b.y = field_number(table, "by", 0.0)?;
        let angle = field_number(table, "angle", physics::rad_to_deg(joint.rest_angle))?;
        joint.rest_angle = physics::deg_to_rad(angle);
        let speed = field_number(table, "speed", 0.0)?;
        joint.motor_speed = if matches!(kind, JointKind::Prismatic | JointKind::PinSlot) {
            speed
        } else {
            physics::deg_to_rad(speed)
        };
        joint.max_torque = field_number(table, "force", field_number(table, "torque", 0.0)?)?;
        joint.axis.x = field_number(table, "axisX", field_number(table, "axisx", 1.0)?)?;
        joint.axis.y = field_number(table, "axisY", field_number(table, "axisy", 0.0)?)?;
        let axis_value: Value = table.get("axis")?;
        if let Some(axis) = axis_value.as_string() {
            match axis.to_str()?.to_ascii_lowercase().as_str() {
                "x" | "horizontal" => joint.axis = Vec2::new(1.0, 0.0),
                "y" | "vertical" => joint.axis = Vec2::new(0.0, 1.0),
                _ => return runtime("draw.physicsjoint: axis must be x or y"),
            }
        }
        let min_value: Value = table.get("min")?;
        let max_value: Value = table.get("max")?;
        let has_limits = !matches!(min_value, Value::Nil) || !matches!(max_value, Value::Nil);
        joint.limits_enabled = field_bool(table, "limits", has_limits)?;
        let limit_min = field_number(table, "min", 0.0)?;
        let limit_max = field_number(table, "max", 0.0)?;
        if matches!(kind, JointKind::Pin) {
            joint.limit_min = physics::deg_to_rad(limit_min);
            joint.limit_max = physics::deg_to_rad(limit_max);
        } else {
            joint.limit_min = limit_min;
            joint.limit_max = limit_max;
        }
        joint.break_force = field_number_ci(table, "breakForce", 0.0)?;
    }
    if !joint.rest.is_finite()
        || joint.rest < 0.0
        || !joint.stiffness.is_finite()
        || joint.stiffness < 0.0
        || !joint.damping.is_finite()
        || joint.damping < 0.0
        || !joint.rest_angle.is_finite()
        || !joint.motor_speed.is_finite()
        || !joint.max_torque.is_finite()
        || joint.max_torque < 0.0
        || !joint.axis.x.is_finite()
        || !joint.axis.y.is_finite()
        || !joint.limit_min.is_finite()
        || !joint.limit_max.is_finite()
        || !joint.break_force.is_finite()
        || !(0.0..=1e9).contains(&joint.break_force)
    {
        return runtime("draw.physicsjoint: invalid joint parameters");
    }
    if joint.limits_enabled && joint.limit_min > joint.limit_max {
        return runtime("draw.physicsjoint: min must not exceed max");
    }
    if matches!(kind, JointKind::Prismatic | JointKind::PinSlot)
        && joint.axis.x * joint.axis.x + joint.axis.y * joint.axis.y <= 1e-12
    {
        return runtime("draw.physicsjoint: axis must not be zero");
    }
    if !matches!(kind, JointKind::Spring | JointKind::Motor) && joint.stiffness > 1.0 {
        return runtime("draw.physicsjoint: stiffness must be 0..1");
    }
    if !matches!(kind, JointKind::Spring | JointKind::Weld | JointKind::Motor)
        && joint.damping > 1.0
    {
        return runtime("draw.physicsjoint: damping must be 0..1");
    }
    if kind == JointKind::Spring && joint.stiffness > 10_000.0 {
        return runtime("draw.physicsjoint: stiffness is too large");
    }
    if joint.max_torque > 1e9 {
        return runtime("draw.physicsjoint: torque is too large");
    }
    Ok(joint)
}

fn parse_physics_field(value: Value) -> mlua::Result<(Field, Option<physics::CustomFieldFn>)> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError("draw.physics.field: expected a table".into()))?;
    let mut custom_fn = None;
    let kind_value: Value = table.get("kind")?;
    let kind_name = kind_value
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_string())
        .unwrap_or_else(|| "magnet".to_string())
        .to_ascii_lowercase();
    let kind = match kind_name.as_str() {
        "magnet" => FieldKind::Magnet,
        "vortex" => FieldKind::Vortex,
        "wind" => FieldKind::Wind,
        "drag" => FieldKind::Drag,
        "buoyancy" => FieldKind::Buoyancy,
        "electric" => FieldKind::Electric,
        "magnetic" => FieldKind::Magnetic,
        "heat" | "heater" | "cooler" => FieldKind::Heat,
        "custom" | "script" => {
            let function: Function = table_value_ci(table, "fn")?
                .and_then(|value| value.as_function().cloned())
                .ok_or_else(|| {
                    Error::RuntimeError("draw.physics.field: custom requires fn".into())
                })?;
            let callback: physics::CustomFieldFn = Rc::new(move |x, y, vx, vy, temp, weight| {
                match function.call::<(f64, f64, Option<f64>)>((x, y, vx, vy, temp, weight)) {
                    Ok((fx, fy, dtemp)) => (fx, fy, dtemp.unwrap_or(0.0)),
                    Err(_) => (0.0, 0.0, 0.0),
                }
            });
            custom_fn = Some(callback);
            FieldKind::Custom
        }
        _ => return runtime("draw.physics.field: unknown field kind"),
    };
    let shape_value: Value = table.get("shape")?;
    let shape_name = shape_value
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_string())
        .unwrap_or_else(|| "circle".to_string())
        .to_ascii_lowercase();
    let mut field = Field {
        kind,
        x: field_number(table, "x", 0.0)?,
        y: field_number(table, "y", 0.0)?,
        angle: physics::deg_to_rad(field_number(table, "angle", 0.0)?),
        strength: field_number(table, "strength", 0.0)?,
        max_force: field_number(table, "maxForce", field_number(table, "maxforce", 0.0)?)?,
        direction: physics::deg_to_rad(field_number(table, "direction", 0.0)?),
        category: field_u32(table, "category", u32::MAX)?,
        mask: field_u32(table, "mask", u32::MAX)?,
        enabled: field_bool(table, "enabled", true)?,
        ..Field::default()
    };
    match shape_name.as_str() {
        "circle" => {
            field.shape = ShapeKind::Circle;
            field.radius = field_number(table, "radius", field_number(table, "r", -1.0)?)?;
            if !field.radius.is_finite() || field.radius <= 0.0 {
                return runtime("draw.physics.field: radius must be positive");
            }
        }
        "box" | "rect" | "rectangle" => {
            field.shape = ShapeKind::Box;
            let width = field_number(table, "width", field_number(table, "w", -1.0)?)?;
            let height = field_number(table, "height", field_number(table, "h", -1.0)?)?;
            if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
                return runtime("draw.physics.field: box size must be positive");
            }
            field.half_w = width * 0.5;
            field.half_h = height * 0.5;
        }
        _ => return runtime("draw.physics.field: shape must be circle or box"),
    }
    let falloff_value: Value = table.get("falloff")?;
    let falloff_name = falloff_value
        .as_string()
        .and_then(|name| name.to_str().ok())
        .map(|name| name.to_string())
        .unwrap_or_else(|| "linear".to_string())
        .to_ascii_lowercase();
    field.falloff = match falloff_name.as_str() {
        "constant" => Falloff::Constant,
        "linear" => Falloff::Linear,
        "inverse" => Falloff::Inverse,
        "gaussian" => Falloff::Gaussian,
        "smooth" | "smoothstep" => Falloff::Smooth,
        _ => {
            return runtime(
                "draw.physics.field: falloff must be constant, linear, inverse, gaussian, or smooth",
            );
        }
    };
    if !field.x.is_finite()
        || !field.y.is_finite()
        || !field.angle.is_finite()
        || !field.strength.is_finite()
        || field.strength.abs() > 1e12
        || !field.direction.is_finite()
        || !field.max_force.is_finite()
        || field.max_force < 0.0
        || field.max_force > 1e12
    {
        return runtime("draw.physics.field: invalid field parameters");
    }
    Ok((field, custom_fn))
}

fn physics_material(lua: &Lua, name: &str, overrides: Option<Table>) -> mlua::Result<Table> {
    let base = lua.create_table()?;
    let entries: &[(&str, Value)] = match name {
        "water" => &[
            ("kind", Value::String(lua.create_string("fluid")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.25, 0.6, 1.0, 1.0])?),
            ),
            ("pressure", Value::Number(18.0)),
            ("viscosity", Value::Number(0.3)),
            ("cohesion", Value::Number(20_000.0)),
            ("density", Value::Number(1.0)),
            ("freeze", Value::Number(0.0)),
            ("boil", Value::Number(100.0)),
            ("cooling", Value::Number(0.05)),
            ("conduction", Value::Number(4.0)),
            ("metaballs", Value::Boolean(true)),
        ],
        "ice" => &[
            ("kind", Value::String(lua.create_string("powder")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.75, 0.9, 1.0, 1.0])?),
            ),
            ("friction", Value::Number(0.25)),
            ("cohesion", Value::Number(100.0)),
            ("density", Value::Number(0.92)),
            ("freeze", Value::Number(0.0)),
            ("boil", Value::Number(100.0)),
            ("cooling", Value::Number(0.2)),
            ("conduction", Value::Number(3.0)),
            ("metaballs", Value::Boolean(false)),
        ],
        "steam" => &[
            ("kind", Value::String(lua.create_string("fluid")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.85, 0.9, 1.0, 0.35])?),
            ),
            (
                "gasColor",
                Value::Table(lua.create_sequence_from([0.85, 0.9, 1.0, 0.35])?),
            ),
            ("temperature", Value::Number(130.0)),
            ("freeze", Value::Number(0.0)),
            ("boil", Value::Number(100.0)),
            ("cooling", Value::Number(0.1)),
            ("density", Value::Number(0.2)),
            ("pressure", Value::Number(4.0)),
            ("metaballs", Value::Boolean(false)),
        ],
        "sand" => &[
            ("kind", Value::String(lua.create_string("powder")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.85, 0.72, 0.45, 1.0])?),
            ),
            ("friction", Value::Number(0.8)),
            ("cohesion", Value::Number(4.0)),
            ("density", Value::Number(1.6)),
            ("freeze", Value::Number(1400.0)),
            ("metaballs", Value::Boolean(false)),
        ],
        "lava" => &[
            ("kind", Value::String(lua.create_string("powder")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.9, 0.25, 0.04, 1.0])?),
            ),
            (
                "solidColor",
                Value::Table(lua.create_sequence_from([0.35, 0.32, 0.3, 1.0])?),
            ),
            (
                "liquidColor",
                Value::Table(lua.create_sequence_from([1.0, 0.35, 0.05, 1.0])?),
            ),
            (
                "gasColor",
                Value::Table(lua.create_sequence_from([0.5, 0.5, 0.55, 0.3])?),
            ),
            ("temperature", Value::Number(1200.0)),
            ("freeze", Value::Number(700.0)),
            ("boil", Value::Number(2500.0)),
            ("cooling", Value::Number(0.08)),
            ("conduction", Value::Number(3.0)),
            ("density", Value::Number(2.8)),
            ("friction", Value::Number(0.4)),
            ("viscosity", Value::Number(0.8)),
            ("metaballs", Value::Boolean(true)),
        ],
        "oil" => &[
            ("kind", Value::String(lua.create_string("fluid")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.35, 0.28, 0.12, 1.0])?),
            ),
            ("density", Value::Number(0.8)),
            ("pressure", Value::Number(12.0)),
            ("viscosity", Value::Number(0.8)),
            ("cohesion", Value::Number(18_000.0)),
            ("freeze", Value::Number(-20.0)),
            ("boil", Value::Number(300.0)),
            ("cooling", Value::Number(0.05)),
            ("conduction", Value::Number(1.5)),
            ("ignition", Value::Number(250.0)),
            ("burnHeat", Value::Number(600.0)),
            (
                "fireColor",
                Value::Table(lua.create_sequence_from([1.0, 0.6, 0.15, 0.95])?),
            ),
        ],
        "gunpowder" => &[
            ("kind", Value::String(lua.create_string("powder")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.3, 0.3, 0.32, 1.0])?),
            ),
            (
                "gasColor",
                Value::Table(lua.create_sequence_from([0.35, 0.35, 0.38, 0.5])?),
            ),
            (
                "fireColor",
                Value::Table(lua.create_sequence_from([1.0, 0.5, 0.1, 0.95])?),
            ),
            ("friction", Value::Number(0.85)),
            ("cohesion", Value::Number(2.0)),
            ("density", Value::Number(1.4)),
            ("ignition", Value::Number(180.0)),
            ("burnHeat", Value::Number(1200.0)),
            ("burnRate", Value::Number(1.2)),
            ("metaballs", Value::Boolean(false)),
        ],
        "mud" => &[
            ("kind", Value::String(lua.create_string("fluid")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.38, 0.28, 0.18, 1.0])?),
            ),
            ("density", Value::Number(1.4)),
            ("pressure", Value::Number(8.0)),
            ("viscosity", Value::Number(1.6)),
            ("cohesion", Value::Number(26_000.0)),
            ("friction", Value::Number(0.5)),
            ("freeze", Value::Number(-2.0)),
            ("boil", Value::Number(100.0)),
            ("metaballs", Value::Boolean(true)),
        ],
        "fire" => &[
            ("kind", Value::String(lua.create_string("fluid")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([1.0, 0.5, 0.1, 0.85])?),
            ),
            (
                "gasColor",
                Value::Table(lua.create_sequence_from([1.0, 0.55, 0.12, 0.7])?),
            ),
            ("temperature", Value::Number(900.0)),
            ("ignition", Value::Number(100.0)),
            ("burnHeat", Value::Number(1500.0)),
            ("burnRate", Value::Number(2.0)),
            ("cooling", Value::Number(1.5)),
            ("density", Value::Number(0.1)),
            ("pressure", Value::Number(2.0)),
            ("boil", Value::Number(50.0)),
            ("metaballs", Value::Boolean(false)),
        ],
        "smoke" => &[
            ("kind", Value::String(lua.create_string("fluid")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.35, 0.35, 0.38, 0.35])?),
            ),
            (
                "gasColor",
                Value::Table(lua.create_sequence_from([0.35, 0.35, 0.38, 0.35])?),
            ),
            ("temperature", Value::Number(120.0)),
            ("cooling", Value::Number(0.4)),
            ("density", Value::Number(0.15)),
            ("pressure", Value::Number(2.0)),
            ("boil", Value::Number(20.0)),
            ("metaballs", Value::Boolean(false)),
        ],
        "metal" => &[
            ("kind", Value::String(lua.create_string("powder")?)),
            (
                "color",
                Value::Table(lua.create_sequence_from([0.65, 0.68, 0.72, 1.0])?),
            ),
            (
                "liquidColor",
                Value::Table(lua.create_sequence_from([1.0, 0.8, 0.4, 1.0])?),
            ),
            ("density", Value::Number(7.8)),
            ("friction", Value::Number(0.6)),
            ("cohesion", Value::Number(20.0)),
            ("freeze", Value::Number(1500.0)),
            ("boil", Value::Number(3000.0)),
            ("conduction", Value::Number(12.0)),
            ("cooling", Value::Number(0.2)),
            ("metaballs", Value::Boolean(false)),
        ],
        _ => {
            return runtime(
                "draw.physics.material: unknown material (water, ice, steam, sand, lava, oil, gunpowder, mud, fire, smoke, metal)",
            );
        }
    };
    for (key, value) in entries {
        base.set(*key, value.clone())?;
    }
    if let Some(overrides) = overrides {
        merge_spec_tables(lua, &base, &overrides)
    } else {
        Ok(base)
    }
}

fn parse_u32_value(value: &Value, label: &str) -> mlua::Result<u32> {
    let number = number_f64(value)
        .ok_or_else(|| Error::RuntimeError(format!("{} must be an integer", label)))?;
    if !number.is_finite() || number < 0.0 || number > u32::MAX as f64 {
        return runtime(format!("{} must be 0..4294967295", label));
    }
    Ok(number as u32)
}

fn field_layer(
    table: &Table,
    key: &str,
    default: u32,
    world: &physics::World,
    label: &str,
) -> mlua::Result<u32> {
    let value: Value = table.get(key)?;
    if matches!(value, Value::Nil) {
        return Ok(default);
    }
    parse_layer_value(&value, world, label)
}

fn parse_layer_value(value: &Value, world: &physics::World, label: &str) -> mlua::Result<u32> {
    if let Value::String(text) = value {
        let text = text.to_str()?;
        return world
            .layer_mask(&text)
            .ok_or_else(|| Error::RuntimeError(format!("{}: invalid layer expression", label)));
    }
    parse_u32_value(value, label)
}

fn parse_query_filter(
    value: &Value,
    world: &physics::World,
    label: &str,
) -> mlua::Result<(u32, u32)> {
    if let Value::Table(table) = value {
        let category = match table.get::<Option<Value>>("category")? {
            Some(value) if !matches!(value, Value::Nil) => {
                parse_layer_value(&value, world, &format!("{}: category", label))?
            }
            _ => u32::MAX,
        };
        let mask = match table.get::<Option<Value>>("mask")? {
            Some(value) if !matches!(value, Value::Nil) => {
                parse_layer_value(&value, world, &format!("{}: mask", label))?
            }
            _ => u32::MAX,
        };
        return Ok((category, mask));
    }
    let mask = parse_layer_value(value, world, label)?;
    Ok((u32::MAX, mask))
}

fn parse_query_shape(value: Value) -> mlua::Result<physics::QueryShape> {
    match value {
        Value::String(text) => {
            let text = text.to_str()?;
            match text.to_ascii_lowercase().as_str() {
                "point" => Ok(physics::QueryShape::Point),
                _ => runtime(r#"shape must be "point" or {shape="circle"|"box", ...}"#),
            }
        }
        Value::Table(table) => {
            let kind: String = table.get("shape")?;
            match kind.to_ascii_lowercase().as_str() {
                "point" => Ok(physics::QueryShape::Point),
                "circle" => {
                    let radius: f64 = table.get("radius")?;
                    let radius = finite_number(radius, "circle radius must be finite")?;
                    if !(0.0..=100_000.0).contains(&radius) {
                        return runtime("circle radius must be 0..100000");
                    }
                    Ok(physics::QueryShape::Circle { radius })
                }
                "box" => {
                    let width: f64 = table.get("width")?;
                    let height: f64 = table.get("height")?;
                    let width = finite_number(width, "box width must be finite")?;
                    let height = finite_number(height, "box height must be finite")?;
                    let angle: Option<f64> = table.get("angle")?;
                    let angle = finite_number(angle.unwrap_or(0.0), "box angle must be finite")?;
                    if !(0.0..=100_000.0).contains(&width) || !(0.0..=100_000.0).contains(&height) {
                        return runtime("box width and height must be 0..100000");
                    }
                    Ok(physics::QueryShape::Box {
                        width,
                        height,
                        angle: physics::deg_to_rad(angle),
                    })
                }
                _ => runtime(r#"shape.shape must be "point", "circle", or "box""#),
            }
        }
        _ => runtime(r#"shape must be "point" or {shape="circle"|"box", ...}"#),
    }
}

fn physics_id(value: Value) -> mlua::Result<usize> {
    let id = value
        .as_integer()
        .ok_or_else(|| Error::RuntimeError("physics body id must be an integer".into()))?;
    if id <= 0 {
        return runtime("physics body id must be positive");
    }
    Ok(id as usize)
}

fn register_soft(lua: &Lua, state: &mut Draw) -> mlua::Result<()> {
    let spec: Table = lua.load(SOFT_SPEC).eval()?;
    let compiled = compile_shader(lua, "soft".to_string(), spec)?;
    state.shaders.insert("soft".to_string(), compiled);
    state.ids.insert(0, "soft".to_string());
    Ok(())
}

fn object_sprite_name(state: &Draw, value: Value) -> mlua::Result<String> {
    if let Some(name) = value.as_string().and_then(|name| name.to_str().ok()) {
        return Ok(name.to_string());
    }
    if let Some(index) = value.as_integer() {
        if index >= 0
            && let Some(name) = state.sprite_order.get(index as usize)
        {
            return Ok(name.clone());
        }
        return runtime(format!("sprite index {} is out of range", index));
    }
    runtime("sprite must be a name or index")
}

fn add_object_context(label: &str, error: Error) -> Error {
    let message = match error {
        Error::RuntimeError(message) => message,
        other => other.to_string(),
    };
    Error::RuntimeError(format!("{}: {}", label, message))
}

fn object_field(table: &Table, keys: &[&str]) -> mlua::Result<Value> {
    for key in keys {
        let value: Value = table.get(*key)?;
        if !matches!(value, Value::Nil) {
            return Ok(value);
        }
    }
    Ok(Value::Nil)
}

fn required_object_field(table: &Table, keys: &[&str]) -> mlua::Result<Value> {
    let value = object_field(table, keys)?;
    if matches!(value, Value::Nil) {
        return runtime(format!("missing '{}'", keys[0]));
    }
    Ok(value)
}

fn object_form(args: &[Value], kind: &str) -> mlua::Result<Option<Value>> {
    if args.len() == 1
        && let Some(object) = args[0].as_table()
    {
        object.set("__draw", kind)?;
        return Ok(Some(Value::Table(object.clone())));
    }
    Ok(None)
}

fn text_object_args(object: &Table) -> mlua::Result<Vec<Value>> {
    let x = required_object_field(object, &["x"])?;
    let y = required_object_field(object, &["y"])?;
    let text = required_object_field(object, &["text"])?;
    let font = object_field(object, &["font"])?;
    let size = object_field(object, &["size"])?;
    let color = object_field(object, &["color"])?;
    let mut args = vec![x, y, text];
    if font.as_string().is_some() {
        args.push(font);
        if !matches!(color, Value::Nil) {
            args.push(color);
        }
    } else {
        let size = if !matches!(font, Value::Nil) {
            font
        } else if !matches!(size, Value::Nil) {
            size
        } else {
            Value::Integer(1)
        };
        args.push(size);
        if !matches!(color, Value::Nil) {
            args.push(color);
        }
    }
    Ok(args)
}

fn shape_object_args(object: &Table, kind: &str) -> mlua::Result<Vec<Value>> {
    let required = |keys: &[&str]| required_object_field(object, keys);
    let optional = |keys: &[&str]| object_field(object, keys);
    Ok(match kind {
        "line" => vec![
            required(&["x1", "x0"])?,
            required(&["y1", "y0"])?,
            required(&["x2"])?,
            required(&["y2"])?,
            required(&["color"])?,
            optional(&["width"])?,
        ],
        "ellipse" => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radius_x", "rx"])?,
            required(&["radius_y", "ry"])?,
            required(&["color"])?,
            optional(&["fill"])?,
        ],
        "square" => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["color"])?,
            optional(&["fill"])?,
            optional(&["angle"])?,
        ],
        "roundrect" => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["radius"])?,
            required(&["color"])?,
            optional(&["fill"])?,
            optional(&["angle"])?,
        ],
        "gradient" => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["width", "w"])?,
            required(&["height", "h"])?,
            required(&["color1"])?,
            required(&["color2"])?,
            optional(&["mode"])?,
        ],
        "triangle" => vec![
            required(&["x1"])?,
            required(&["y1"])?,
            required(&["x2"])?,
            required(&["y2"])?,
            required(&["x3"])?,
            required(&["y3"])?,
            required(&["color"])?,
            optional(&["fill"])?,
        ],
        "polygon" => vec![
            required(&["points"])?,
            required(&["color"])?,
            optional(&["fill"])?,
        ],
        "arc" => vec![
            required(&["x"])?,
            required(&["y"])?,
            required(&["radius"])?,
            required(&["start_angle", "start"])?,
            required(&["end_angle", "end"])?,
            required(&["color"])?,
            optional(&["width"])?,
        ],
        "text" => text_object_args(object)?,
        other => return runtime(format!("unknown draw object type '{}'", other)),
    })
}

fn draw_registered_object(module: &Table, object: &Table, kind: &str) -> mlua::Result<()> {
    let function: Value = module.get(kind)?;
    let Some(function) = function.as_function() else {
        return runtime(format!("draw object type '{}' is not available", kind));
    };
    let args = shape_object_args(object, kind)?;
    function.call::<()>(MultiValue::from_vec(args))?;
    Ok(())
}

fn draw_object(
    state: &std::rc::Rc<std::cell::RefCell<Draw>>,
    module: &Table,
    object: &Table,
) -> mlua::Result<()> {
    let kind: String = object.get("__draw")?;
    match kind.as_str() {
        "circle" => {
            let x = required_number(object, "x")? as i32;
            let y = required_number(object, "y")? as i32;
            let radius = required_number(object, "radius")? as i32;
            let fill = field_number(object, "fill", radius as f64)? as i32;
            let color_spec: Value = object.get("color")?;
            if matches!(color_spec, Value::Nil) {
                return runtime("missing 'color'");
            }
            let color = {
                let draw = state.borrow();
                color_value(&draw, color_spec)?
            };
            let mut draw = state.borrow_mut();
            draw_circle_shape(&mut draw, x, y, radius, fill, color)?;
        }
        "sprite" => {
            let sprite_spec: Value = object.get("sprite")?;
            let sprite_spec = if matches!(sprite_spec, Value::Nil) {
                object.get("name")?
            } else {
                sprite_spec
            };
            if matches!(sprite_spec, Value::Nil) {
                return runtime("missing 'sprite'");
            }
            let name = {
                let draw = state.borrow();
                object_sprite_name(&draw, sprite_spec)?
            };
            let x = required_number(object, "x")?;
            let y = required_number(object, "y")?;
            let scale = field_integer(object, "scale", 1)?;
            if !(1..=1_000_000).contains(&scale) {
                return runtime("scale must be 1..1000000");
            }
            let angle = field_number(object, "angle", 0.0)?;
            let flip_value: Value = object.get("flip")?;
            let flip = flip_value.as_table();
            let flip_x = flip
                .and_then(|table| table.raw_get::<Value>(1).ok())
                .and_then(|value| value.as_boolean())
                .unwrap_or(false);
            let flip_y = flip
                .and_then(|table| table.raw_get::<Value>(2).ok())
                .and_then(|value| value.as_boolean())
                .unwrap_or(false);
            let tint_spec: Value = object.get("tint")?;
            let tint = if matches!(tint_spec, Value::Nil) {
                None
            } else {
                let draw = state.borrow();
                Some(color_value(&draw, tint_spec)?)
            };
            let pivot_value: Value = object.get("pivot")?;
            let pivot = pivot_value.as_table();
            let pivot_x = pivot
                .and_then(|table| table.raw_get::<Value>(1).ok())
                .and_then(|value| number_f64(&value));
            let pivot_y = pivot
                .and_then(|table| table.raw_get::<Value>(2).ok())
                .and_then(|value| number_f64(&value));
            let spec = SpriteDraw {
                name,
                x,
                y,
                scale: scale as usize,
                angle,
                flip_x,
                flip_y,
                tint,
                pivot_x,
                pivot_y,
            };
            let mut draw = state.borrow_mut();
            draw_sprite_advanced(&mut draw, &spec)?;
        }
        "line" | "ellipse" | "square" | "roundrect" | "gradient" | "triangle" | "polygon"
        | "arc" | "text" => draw_registered_object(module, object, &kind)?,
        other => return runtime(format!("unknown draw object type '{}'", other)),
    }
    Ok(())
}

fn draw_objects(
    state: &std::rc::Rc<std::cell::RefCell<Draw>>,
    module: &Table,
    value: Value,
    label: &str,
) -> mlua::Result<usize> {
    let table = value
        .as_table()
        .ok_or_else(|| Error::RuntimeError(format!("{} expects a table", label)))?;
    let marker: Value = table.get("__draw")?;
    if !matches!(marker, Value::Nil) {
        draw_object(state, module, table).map_err(|error| add_object_context(label, error))?;
        return Ok(1);
    }
    let mut count = 0;
    for index in 1..=table.raw_len() {
        let item: Value = table.raw_get(index)?;
        if matches!(item, Value::Nil) {
            continue;
        }
        let Some(object) = item.as_table() else {
            return runtime(format!("{}: item {} must be a table", label, index));
        };
        draw_object(state, module, object)
            .map_err(|error| add_object_context(&format!("{}: item {}", label, index), error))?;
        count += 1;
    }
    Ok(count)
}

fn callable_table(lua: &Lua, function: Function) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    let meta = lua.create_table()?;
    meta.set(
        "__call",
        lua.create_function(move |_, args: MultiValue| {
            let values: Vec<Value> = args.into_iter().skip(1).collect();
            function.call::<MultiValue>(MultiValue::from_vec(values))
        })?,
    )?;
    table.set_metatable(Some(meta))?;
    Ok(table)
}

pub fn create_module(lua: &Lua) -> mlua::Result<Table> {
    let state = std::rc::Rc::new(std::cell::RefCell::new(Draw::default()));
    register_soft(lua, &mut state.borrow_mut())?;
    let table = lua.create_table()?;

    {
        let state = state.clone();
        table.set(
            "shader",
            lua.create_function(move |lua, (name, spec): (String, Table)| {
                let mut compiled = compile_shader(lua, name.clone(), spec)?;
                let mut draw = state.borrow_mut();
                if let Some(old) = draw.shaders.get(&name) {
                    let preserved: Vec<(usize, usize)> = compiled
                        .uniforms()
                        .iter()
                        .enumerate()
                        .filter_map(|(slot, uniform)| {
                            old.uniforms()
                                .iter()
                                .position(|old| old.name == uniform.name)
                                .map(|old_slot| (slot, old_slot))
                        })
                        .collect();
                    for (slot, old_slot) in preserved {
                        compiled.values_mut()[slot] = old.values()[old_slot];
                    }
                }
                let id = draw.next_id;
                draw.next_id += 1;
                draw.shaders.insert(name.clone(), compiled);
                draw.ids.insert(id, name);
                Ok(id)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "shadersource",
            lua.create_function(move |lua, value: Value| {
                let draw = state.borrow();
                let name = resolve_name(lua, &draw, value)?;
                let shader = draw
                    .shaders
                    .get(&name)
                    .ok_or_else(|| Error::RuntimeError(format!("unknown shader '{}'", name)))?;
                Ok(shader.glsl().to_string())
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "shaderparam",
            lua.create_function(
                move |lua, (value, uniform, args): (Value, String, Variadic<Value>)| {
                    let name = {
                        let draw = state.borrow();
                        resolve_name(lua, &draw, value)?
                    };
                    let args: Vec<Value> = args.into_iter().collect();
                    if args.is_empty() || args.len() > 4 {
                        return runtime("shaderparam expects 1 to 4 value components");
                    }
                    let mut draw = state.borrow_mut();
                    let shader = draw
                        .shaders
                        .get_mut(&name)
                        .ok_or_else(|| Error::RuntimeError(format!("unknown shader '{}'", name)))?;
                    let Some(slot) = shader.uniforms().iter().position(|u| u.name == uniform)
                    else {
                        return Ok(false);
                    };
                    let mut values = shader.values()[slot];
                    for (index, arg) in args.iter().enumerate() {
                        values[index] = number_value(arg).ok_or_else(|| {
                            Error::RuntimeError("shaderparam component must be a number".into())
                        })?;
                    }
                    Ok(shader.set_uniform(&uniform, values))
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "shaderparams",
            lua.create_function(move |lua, (value, params): (Value, Table)| {
                let name = {
                    let draw = state.borrow();
                    resolve_name(lua, &draw, value)?
                };
                let mut draw = state.borrow_mut();
                let shader = draw
                    .shaders
                    .get_mut(&name)
                    .ok_or_else(|| Error::RuntimeError(format!("unknown shader '{}'", name)))?;
                let mut count = 0;
                for entry in params.pairs::<String, Value>() {
                    let (uniform, value) = entry?;
                    let slot = shader
                        .uniforms()
                        .iter()
                        .position(|u| u.name == uniform)
                        .ok_or_else(|| {
                            Error::RuntimeError(format!("unknown uniform '{}'", uniform))
                        })?;
                    let values = value_vec4(value, shader.values()[slot])?;
                    shader.values_mut()[slot] = values;
                    count += 1;
                }
                Ok(count)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "shaderremove",
            lua.create_function(move |lua, value: Value| {
                let name = {
                    let draw = state.borrow();
                    resolve_name(lua, &draw, value)?
                };
                let mut draw = state.borrow_mut();
                let removed = draw.shaders.remove(&name).is_some();
                draw.ids.retain(|_, stored| stored != &name);
                draw.postfx.retain(|stored| stored != &name);
                if draw.active.as_deref() == Some(name.as_str()) {
                    draw.active = None;
                }
                Ok(removed)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "shadercount",
            lua.create_function(move |_, ()| Ok(state.borrow().shaders.len()))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "setshader",
            lua.create_function(move |lua, value: Value| {
                if matches!(&value, Value::Nil) {
                    state.borrow_mut().active = None;
                    return Ok(true);
                }
                let name = {
                    let draw = state.borrow();
                    resolve_name(lua, &draw, value)?
                };
                if !state.borrow().shaders.contains_key(&name) {
                    return Ok(false);
                }
                state.borrow_mut().active = Some(name);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "postfx",
            lua.create_function(move |lua, value: Value| {
                let mut draw = state.borrow_mut();
                let names = match value {
                    Value::Nil => Vec::new(),
                    Value::String(_) | Value::Integer(_) => {
                        let name = resolve_name(lua, &draw, value)?;
                        if !draw.shaders.contains_key(&name) {
                            return runtime(format!("unknown shader '{}'", name));
                        }
                        vec![name]
                    }
                    Value::Table(table) => {
                        let mut names = Vec::new();
                        for item in table.sequence_values::<Value>() {
                            let name = resolve_name(lua, &draw, item?)?;
                            if !draw.shaders.contains_key(&name) {
                                return runtime(format!("unknown shader '{}'", name));
                            }
                            names.push(name);
                        }
                        names
                    }
                    _ => return runtime("draw.postfx expects shader, list, or nil"),
                };
                draw.postfx = names;
                Ok(draw.postfx.len() as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "postfxcount",
            lua.create_function(move |_, ()| Ok(state.borrow().postfx.len() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "palette",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if !(4..=5).contains(&args.len()) {
                    return runtime("draw.palette expects name_or_index, r, g, b, [a]");
                }
                let component = |value: &Value, label: &str| -> mlua::Result<f32> {
                    let number = number_f64(value).ok_or_else(|| {
                        Error::RuntimeError(format!("{} must be a number", label))
                    })?;
                    if !number.is_finite() {
                        return runtime(format!("{} must be finite", label));
                    }
                    Ok((number.clamp(0.0, 255.0) / 255.0) as f32)
                };
                let color = [
                    component(&args[1], "red")?,
                    component(&args[2], "green")?,
                    component(&args[3], "blue")?,
                    match args.get(4) {
                        Some(alpha) => component(alpha, "alpha")?,
                        None => 1.0,
                    },
                ];
                let mut draw = state.borrow_mut();
                let index = if let Some(name) = args[0]
                    .as_string()
                    .and_then(|name| name.to_str().ok())
                    .map(|name| name.to_string())
                {
                    if name.is_empty() {
                        return runtime("palette name must not be empty");
                    }
                    let index = match draw.palette_order.iter().position(|old| old == &name) {
                        Some(index) => index,
                        None => {
                            draw.palette_order.push(name.clone());
                            draw.palette_slots.push([0.0; 4]);
                            draw.palette_order.len() - 1
                        }
                    };
                    draw.palette.insert(name, color);
                    index
                } else if let Some(index) = args[0].as_integer() {
                    if index < 0 {
                        return runtime("palette index must be non-negative");
                    }
                    let index = index as usize;
                    if draw.palette_slots.len() <= index {
                        draw.palette_slots.resize(index + 1, [0.0; 4]);
                        draw.palette_order.resize(index + 1, String::new());
                    }
                    if let Some(name) = draw.palette_order.get(index).cloned()
                        && !name.is_empty()
                    {
                        draw.palette.remove(&name);
                        draw.palette_order[index].clear();
                    }
                    index
                } else {
                    return runtime("draw.palette expects a name or index");
                };
                draw.palette_slots[index] = color;
                Ok(index)
            })?,
        )?;
    }

    {
        let state = state.clone();
        let module = table.clone();
        table.set(
            "draw",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() == 1 && args[0].as_table().is_some() {
                    let count = draw_objects(&state, &module, args[0].clone(), "draw.draw")?;
                    return Ok(Value::Integer(count as i64));
                }
                if !(3..=8).contains(&args.len()) {
                    return runtime(
                        "draw.draw expects x, y, name, [scale], [angle], [flip], [tint], [pivot]",
                    );
                }
                let x = number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("x must be a number".into()))?;
                let y = number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("y must be a number".into()))?;
                let name = args[2]
                    .as_string()
                    .and_then(|name| name.to_str().ok())
                    .map(|name| name.to_string())
                    .ok_or_else(|| Error::RuntimeError("sprite name must be a string".into()))?;
                let scale = optional_integer(&args, 3, 1)?;
                if !(1..=1_000_000).contains(&scale) {
                    return runtime("draw.draw: scale must be 1..1000000");
                }
                let angle = args
                    .get(4)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(0)
                    .rem_euclid(360) as f64;
                let flip = args.get(5).and_then(|value| value.as_table());
                let flip_x = flip
                    .and_then(|table| table.raw_get::<Value>(1).ok())
                    .and_then(|value| value.as_boolean())
                    .unwrap_or(false);
                let flip_y = flip
                    .and_then(|table| table.raw_get::<Value>(2).ok())
                    .and_then(|value| value.as_boolean())
                    .unwrap_or(false);
                let tint = {
                    let draw = state.borrow();
                    match args.get(6) {
                        Some(value) if !matches!(value, Value::Nil) => {
                            Some(color_value(&draw, value.clone())?)
                        }
                        _ => None,
                    }
                };
                let pivot = args.get(7).and_then(|value| value.as_table());
                let pivot_x = pivot
                    .and_then(|table| table.raw_get::<Value>(1).ok())
                    .and_then(|value| number_f64(&value));
                let pivot_y = pivot
                    .and_then(|table| table.raw_get::<Value>(2).ok())
                    .and_then(|value| number_f64(&value));
                let spec = SpriteDraw {
                    name,
                    x,
                    y,
                    scale,
                    angle,
                    flip_x,
                    flip_y,
                    tint,
                    pivot_x,
                    pivot_y,
                };
                let mut draw = state.borrow_mut();
                draw_sprite_advanced(&mut draw, &spec)?;
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "circle",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() == 1
                    && let Some(object) = args[0].as_table()
                {
                    object.set("__draw", "circle")?;
                    return Ok(Value::Table(object.clone()));
                }
                if !(4..=5).contains(&args.len()) {
                    return runtime("draw.circle expects x, y, radius, color, [fill]");
                }
                let x = number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("x must be a number".into()))?
                    as i32;
                let y = number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("y must be a number".into()))?
                    as i32;
                let radius = number_f64(&args[2])
                    .ok_or_else(|| Error::RuntimeError("radius must be a number".into()))?
                    as i32;
                let fill = match args.get(4) {
                    Some(value) if !matches!(value, Value::Nil) => number_f64(value)
                        .ok_or_else(|| Error::RuntimeError("fill must be a number".into()))?
                        as i32,
                    _ => radius,
                };
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[3].clone())?
                };
                let mut draw = state.borrow_mut();
                draw_circle_shape(&mut draw, x, y, radius, fill, color)?;
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        table.set(
            "sprite",
            lua.create_function(move |_, value: Value| {
                let Some(object) = value.as_table() else {
                    return runtime(
                        "draw.sprite expects a table: draw.sprite{sprite=..., x=..., y=...}",
                    );
                };
                object.set("__draw", "sprite")?;
                Ok(Value::Table(object.clone()))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "triangle",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "triangle")? {
                    return Ok(object);
                }
                if !(7..=8).contains(&args.len()) {
                    return runtime("draw.triangle expects x1, y1, x2, y2, x3, y3, color, [fill]");
                }
                let x0 = number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("x1 must be a number".into()))?
                    as i32;
                let y0 = number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("y1 must be a number".into()))?
                    as i32;
                let x1 = number_f64(&args[2])
                    .ok_or_else(|| Error::RuntimeError("x2 must be a number".into()))?
                    as i32;
                let y1 = number_f64(&args[3])
                    .ok_or_else(|| Error::RuntimeError("y2 must be a number".into()))?
                    as i32;
                let x2 = number_f64(&args[4])
                    .ok_or_else(|| Error::RuntimeError("x3 must be a number".into()))?
                    as i32;
                let y2 = number_f64(&args[5])
                    .ok_or_else(|| Error::RuntimeError("y3 must be a number".into()))?
                    as i32;
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[6].clone())?
                };
                let fill = args
                    .get(7)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1);
                if fill < 0 {
                    return runtime("draw.triangle: fill must be non-negative");
                }
                let mut draw = state.borrow_mut();
                if fill == 0 {
                    draw_line(&mut draw, x0, y0, x1, y1, color);
                    draw_line(&mut draw, x1, y1, x2, y2, color);
                    draw_line(&mut draw, x2, y2, x0, y0, color);
                } else {
                    fill_triangle(&mut draw, x0, y0, x1, y1, x2, y2, color);
                }
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "ellipse",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "ellipse")? {
                    return Ok(object);
                }
                if !(5..=6).contains(&args.len()) {
                    return runtime("draw.ellipse expects x, y, radius_x, radius_y, color, [fill]");
                }
                let x = number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("x must be a number".into()))?
                    as i32;
                let y = number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("y must be a number".into()))?
                    as i32;
                let rx = number_f64(&args[2])
                    .ok_or_else(|| Error::RuntimeError("radius_x must be a number".into()))?;
                let ry = number_f64(&args[3])
                    .ok_or_else(|| Error::RuntimeError("radius_y must be a number".into()))?;
                if rx < 0.0 || ry < 0.0 {
                    return runtime("draw.ellipse: radii must be non-negative");
                }
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[4].clone())?
                };
                let limit = rx.min(ry);
                let fill = args
                    .get(5)
                    .and_then(|value| value.as_integer())
                    .map(|fill| fill as f64)
                    .unwrap_or(limit);
                if fill < 0.0 {
                    return runtime("draw.ellipse: fill must be non-negative");
                }
                let rx = rx as i32;
                let ry = ry as i32;
                let fill = fill as i32;
                let mut draw = state.borrow_mut();
                if fill >= limit as i32 {
                    fill_ellipse(&mut draw, x, y, rx, ry, None, color);
                } else {
                    let (inner_rx, inner_ry) = if fill == 0 {
                        ((rx - 1).max(0), (ry - 1).max(0))
                    } else {
                        ((rx - fill).max(0), (ry - fill).max(0))
                    };
                    fill_ellipse(&mut draw, x, y, rx, ry, Some((inner_rx, inner_ry)), color);
                }
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "roundrect",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "roundrect")? {
                    return Ok(object);
                }
                if args.len() < 6 {
                    return runtime("draw.roundrect expects x, y, width, height, radius, color");
                }
                let x = number_f64(&args[0]).ok_or_else(|| {
                    Error::RuntimeError("draw.roundrect: x must be a number".into())
                })?;
                let y = number_f64(&args[1]).ok_or_else(|| {
                    Error::RuntimeError("draw.roundrect: y must be a number".into())
                })?;
                let width = number_f64(&args[2]).ok_or_else(|| {
                    Error::RuntimeError("draw.roundrect: width must be a number".into())
                })?;
                let height = number_f64(&args[3]).ok_or_else(|| {
                    Error::RuntimeError("draw.roundrect: height must be a number".into())
                })?;
                let radius = number_f64(&args[4]).ok_or_else(|| {
                    Error::RuntimeError("draw.roundrect: radius must be a number".into())
                })?;
                if radius < 0.0 {
                    return runtime("draw.roundrect: radius must be non-negative");
                }
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[5].clone())?
                };
                let fill = args
                    .get(6)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(0);
                let angle = args.get(7).and_then(number_f64).unwrap_or(0.0);
                let mut draw = state.borrow_mut();
                fill_round_rect(&mut draw, x, y, width, height, radius, angle, fill, color);
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "polygon",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "polygon")? {
                    return Ok(object);
                }
                if args.len() < 2 {
                    return runtime("draw.polygon expects points, color");
                }
                let points = parse_polygon_points(args[0].clone())?;
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[1].clone())?
                };
                let fill = args
                    .get(2)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1);
                if fill < 0 {
                    return runtime("draw.polygon: fill must be non-negative");
                }
                let mut draw = state.borrow_mut();
                if fill == 0 {
                    for index in 0..points.len() {
                        let a = points[index];
                        let b = points[(index + 1) % points.len()];
                        draw_line(
                            &mut draw, a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, color,
                        );
                    }
                } else {
                    fill_polygon(&mut draw, &points, color);
                }
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "arc",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "arc")? {
                    return Ok(object);
                }
                if args.len() < 6 {
                    return runtime("draw.arc expects x, y, radius, start_angle, end_angle, color");
                }
                let x = number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("draw.arc: x must be a number".into()))?
                    as i32;
                let y = number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("draw.arc: y must be a number".into()))?
                    as i32;
                let radius = number_f64(&args[2]).ok_or_else(|| {
                    Error::RuntimeError("draw.arc: radius must be a number".into())
                })?;
                if radius < 0.0 {
                    return runtime("draw.arc: radius must be non-negative");
                }
                let start_angle = number_f64(&args[3]).ok_or_else(|| {
                    Error::RuntimeError("draw.arc: start_angle must be a number".into())
                })?;
                let end_angle = number_f64(&args[4]).ok_or_else(|| {
                    Error::RuntimeError("draw.arc: end_angle must be a number".into())
                })?;
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[5].clone())?
                };
                let width = args
                    .get(6)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1)
                    .max(1) as i32;
                let mut draw = state.borrow_mut();
                stroke_arc(
                    &mut draw,
                    x,
                    y,
                    radius.round() as i32,
                    start_angle,
                    end_angle,
                    width,
                    color,
                );
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "open",
            lua.create_function(move |_, (width, height): (i64, i64)| {
                let mut draw = state.borrow_mut();
                restore_canvas(&mut draw);
                let title = draw.title.clone();
                draw.width = width.max(1) as usize;
                draw.height = height.max(1) as usize;
                draw.frame = vec![0; draw.width * draw.height * 4];
                draw.physics.reset();
                clear_tilemap_body_ids(&mut draw, None);
                let runtime = Runtime::new(width.max(1) as u32, height.max(1) as u32, &title)
                    .map_err(Error::RuntimeError)?;
                let (vsync, fullscreen, resizable, cursor, ime) = (
                    draw.vsync,
                    draw.fullscreen,
                    draw.resizable,
                    draw.cursor.clone(),
                    draw.ime,
                );
                draw.runtime = Some(runtime);
                if let Some(runtime) = draw.runtime.as_mut() {
                    runtime.set_vsync(vsync);
                    runtime.set_resizable(resizable);
                    runtime.set_fullscreen(fullscreen);
                    runtime.set_ime_allowed(ime);
                    runtime.set_cursor(&cursor).map_err(Error::RuntimeError)?;
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "vsync",
            lua.create_function(move |_, enabled: Option<bool>| {
                let mut draw = state.borrow_mut();
                if let Some(enabled) = enabled {
                    draw.vsync = enabled;
                    if let Some(runtime) = draw.runtime.as_mut() {
                        runtime.set_vsync(enabled);
                    }
                }
                Ok(draw.vsync)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "clear",
            lua.create_function(move |_, value: Value| {
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, value)?
                };
                let mut draw = state.borrow_mut();
                for index in (0..draw.frame.len()).step_by(4) {
                    draw.frame[index] = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
                    draw.frame[index + 1] = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
                    draw.frame[index + 2] = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
                    draw.frame[index + 3] = 255;
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "square",
            lua.create_function(
                move |_,
                      (x, y, width, height, color, mode): (
                    i64,
                    i64,
                    i64,
                    i64,
                    Value,
                    Option<i64>,
                )| {
                    let color = {
                        let draw = state.borrow();
                        color_value(&draw, color)?
                    };
                    let mut draw = state.borrow_mut();
                    if mode == Some(0) {
                        fill_rect(&mut draw, x as i32, y as i32, width as i32, 1, color);
                        fill_rect(
                            &mut draw,
                            x as i32,
                            y as i32 + height as i32 - 1,
                            width as i32,
                            1,
                            color,
                        );
                        fill_rect(&mut draw, x as i32, y as i32, 1, height as i32, color);
                        fill_rect(
                            &mut draw,
                            x as i32 + width as i32 - 1,
                            y as i32,
                            1,
                            height as i32,
                            color,
                        );
                    } else {
                        fill_rect(
                            &mut draw,
                            x as i32,
                            y as i32,
                            width as i32,
                            height as i32,
                            color,
                        );
                    }
                    Ok(true)
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "line",
            lua.create_function(
                move |_, (x0, y0, x1, y1, color): (i64, i64, i64, i64, Value)| {
                    let color = {
                        let draw = state.borrow();
                        color_value(&draw, color)?
                    };
                    let mut draw = state.borrow_mut();
                    draw_line(&mut draw, x0 as i32, y0 as i32, x1 as i32, y1 as i32, color);
                    Ok(true)
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "text",
            lua.create_function(
                move |_, (x, y, text, size, color): (i64, i64, String, i64, Value)| {
                    let color = {
                        let draw = state.borrow();
                        color_value(&draw, color)?
                    };
                    let mut draw = state.borrow_mut();
                    draw_text(&mut draw, x as i32, y as i32, &text, size as i32, color);
                    Ok(true)
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "key",
            lua.create_function(move |_, name: String| {
                Ok(state.borrow().held.contains(&key_alias(&name)))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "keypress",
            lua.create_function(move |_, name: String| {
                Ok(state.borrow_mut().pressed.remove(&key_alias(&name)))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "delta",
            lua.create_function(move |_, ()| Ok(state.borrow().last.elapsed().as_secs_f64()))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "overlay",
            lua.create_function(move |_, enabled: Option<bool>| {
                let mut draw = state.borrow_mut();
                if let Some(enabled) = enabled {
                    draw.perf_overlay = enabled;
                }
                Ok(draw.perf_overlay)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "fps",
            lua.create_function(move |_, ()| Ok(state.borrow().fps_value))?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "frameMs",
            lua.create_function(move |_, ()| Ok(state.borrow().frame_ms))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "timer",
            lua.create_function(move |_, (seconds, name): (f64, Option<String>)| {
                if !seconds.is_finite() || seconds < 0.0 {
                    return runtime("draw.timer: seconds must be finite and >= 0");
                }
                Ok(state
                    .borrow_mut()
                    .timers
                    .after(seconds, name.unwrap_or_default()) as i64)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "interval",
            lua.create_function(move |_, (seconds, name): (f64, Option<String>)| {
                if !seconds.is_finite() || seconds <= 0.0 {
                    return runtime("draw.interval: seconds must be finite and > 0");
                }
                Ok(state
                    .borrow_mut()
                    .timers
                    .every(seconds, name.unwrap_or_default()) as i64)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerCancel",
            lua.create_function(move |_, id: i64| {
                Ok(state.borrow_mut().timers.cancel(id.max(0) as usize))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerClear",
            lua.create_function(move |_, ()| {
                state.borrow_mut().timers.clear();
                Ok(true)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerPause",
            lua.create_function(move |_, id: i64| {
                Ok(state.borrow_mut().timers.pause(id.max(0) as usize))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerResume",
            lua.create_function(move |_, id: i64| {
                Ok(state.borrow_mut().timers.resume(id.max(0) as usize))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerRemaining",
            lua.create_function(move |_, id: i64| {
                Ok(state
                    .borrow()
                    .timers
                    .get(id.max(0) as usize)
                    .map(|timer| timer.remaining))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerSet",
            lua.create_function(move |_, (id, seconds): (i64, f64)| {
                if !seconds.is_finite() {
                    return runtime("draw.timerSet: seconds must be finite");
                }
                Ok(state
                    .borrow_mut()
                    .timers
                    .set_remaining(id.max(0) as usize, seconds))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerInfo",
            lua.create_function(move |lua, id: i64| {
                let draw = state.borrow();
                let Some(timer) = draw.timers.get(id.max(0) as usize) else {
                    return Ok(Value::Nil);
                };
                let t = lua.create_table()?;
                t.set("id", timer.id as i64)?;
                t.set("name", timer.name.as_str())?;
                t.set("remaining", timer.remaining)?;
                t.set("interval", timer.interval)?;
                t.set("repeat", timer.repeat)?;
                t.set("paused", timer.paused)?;
                Ok(Value::Table(t))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timers",
            lua.create_function(move |lua, ()| {
                let out = lua.create_table()?;
                for id in state.borrow().timers.ids() {
                    out.raw_push(id as i64)?;
                }
                Ok(out)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "timerSpeed",
            lua.create_function(move |_, scale: Option<f64>| {
                let mut draw = state.borrow_mut();
                if let Some(scale) = scale {
                    draw.timers.set_speed(scale);
                }
                Ok(draw.timers.speed)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "eventLimit",
            lua.create_function(move |_, limit: Option<i64>| {
                let mut draw = state.borrow_mut();
                if let Some(limit) = limit {
                    draw.event_limit = limit.clamp(0, 4096) as usize;
                    if draw.event_limit > 0 {
                        while draw.events.len() > draw.event_limit {
                            draw.events.remove(0);
                        }
                    }
                }
                Ok(draw.event_limit as i64)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "autoClick",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.is_empty() {
                    return runtime("draw.autoClick expects a button name");
                }
                let Some(name) = args[0].as_string() else {
                    return runtime("draw.autoClick: button name must be a string");
                };
                let name = name.to_str()?;
                let canonical = if name == "*" {
                    "*".to_string()
                } else if let Some(mouse) = name.strip_prefix("mouse:") {
                    match mouse.to_ascii_lowercase().as_str() {
                        "left" | "middle" | "right" => {
                            format!("mouse:{}", mouse.to_ascii_lowercase())
                        }
                        _ => {
                            return runtime(
                                "draw.autoClick: mouse button must be left, middle or right",
                            );
                        }
                    }
                } else {
                    key_alias(&name)
                };
                let mut draw = state.borrow_mut();
                match args.get(1) {
                    None => Ok(if draw.auto_click.config(&canonical).is_some() {
                        Value::Boolean(true)
                    } else {
                        Value::Nil
                    }),
                    Some(Value::Nil) | Some(Value::Boolean(false)) => {
                        draw.auto_click.configure(canonical, None);
                        Ok(Value::Boolean(false))
                    }
                    Some(Value::Boolean(true)) => {
                        draw.auto_click
                            .configure(canonical, Some(support::AutoClickConfig::new(0.3, 0.08)));
                        Ok(Value::Boolean(true))
                    }
                    Some(Value::Table(options)) => {
                        let enabled = options.get::<Option<bool>>("enabled")?.unwrap_or(true);
                        if !enabled {
                            draw.auto_click.configure(canonical, None);
                            return Ok(Value::Boolean(false));
                        }
                        let delay = options.get::<Option<f64>>("delay")?.unwrap_or(0.3);
                        let interval = options.get::<Option<f64>>("interval")?.unwrap_or(0.08);
                        if !delay.is_finite() || !interval.is_finite() || interval <= 0.0 {
                            return runtime(
                                "draw.autoClick: delay and interval must be finite, interval > 0",
                            );
                        }
                        draw.auto_click.configure(
                            canonical,
                            Some(support::AutoClickConfig::new(delay, interval)),
                        );
                        Ok(Value::Boolean(true))
                    }
                    _ => runtime("draw.autoClick options must be boolean or table"),
                }
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "autoClickClear",
            lua.create_function(move |_, ()| {
                state.borrow_mut().auto_click.clear();
                Ok(true)
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "pollEvent",
            lua.create_function(move |lua, ()| {
                let mut draw = state.borrow_mut();
                if draw.events.is_empty() {
                    return Ok(Value::Nil);
                }
                let (kind, id, name) = draw.events.remove(0);
                let t = lua.create_table()?;
                t.set("type", kind)?;
                t.set("id", id)?;
                t.set("name", name)?;
                Ok(Value::Table(t))
            })?,
        )?;
    }
    {
        let state = state.clone();
        table.set(
            "events",
            lua.create_function(move |lua, ()| {
                let mut draw = state.borrow_mut();
                let out = lua.create_table()?;
                for (kind, id, name) in draw.events.drain(..) {
                    let t = lua.create_table()?;
                    t.set("type", kind)?;
                    t.set("id", id)?;
                    t.set("name", name)?;
                    out.raw_push(t)?;
                }
                Ok(out)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "present",
            lua.create_function(move |_, ()| {
                let mut draw = state.borrow_mut();
                restore_canvas(&mut draw);
                poll_gamepad(&mut draw);
                let now = Instant::now();
                let delta = now.duration_since(draw.last).as_secs_f32();
                draw.last = now;
                draw.frame_ms = delta as f64 * 1000.0;
                draw.fps_frames += 1;
                let fps_elapsed = now.duration_since(draw.fps_last).as_secs_f64();
                if fps_elapsed >= 0.5 {
                    draw.fps_value = draw.fps_frames as f64 / fps_elapsed;
                    draw.fps_frames = 0;
                    draw.fps_last = now;
                }
                draw.rumbles.retain(|(_, until)| *until > now);
                draw.players.retain(|player| !player.empty());
                let Some(mut runtime) = draw.runtime.take() else {
                    let terminal_ok = match draw.terminal.as_mut() {
                        Some(terminal) => terminal.present(),
                        None => true,
                    };
                    return Ok(terminal_ok);
                };
                let draw_ref: &mut Draw = &mut draw;
                let alive = runtime.pump(
                    &mut draw_ref.held,
                    &mut draw_ref.pressed,
                    &mut draw_ref.mouse,
                );
                if !alive {
                    draw.closed = true;
                    draw.runtime = Some(runtime);
                    if let Some(mut terminal) = draw.terminal.take() {
                        terminal.stop();
                    }
                    return Ok(false);
                }
                draw.update_timers(delta as f64);
                let mut passes = Vec::new();
                if draw.postfx.is_empty() {
                    if let Some(name) = draw.active.as_ref()
                        && let Some(shader) = draw.shaders.get(name)
                    {
                        passes.push(PostPass {
                            name: name.as_str(),
                            source: shader.glsl(),
                            textures: shader.textures().len(),
                            values: shader.values(),
                        });
                    }
                } else {
                    for name in &draw.postfx {
                        if let Some(shader) = draw.shaders.get(name) {
                            passes.push(PostPass {
                                name: name.as_str(),
                                source: shader.glsl(),
                                textures: shader.textures().len(),
                                values: shader.values(),
                            });
                        }
                    }
                }
                let elapsed = draw.started.elapsed().as_secs_f32();
                let show_overlay = draw.perf_overlay;
                let perf_stats = draw.physics.stats();
                let perf_limits = draw.physics.limits();
                let overlay_frame = if show_overlay {
                    let mut overlay = draw.clone_for_overlay(perf_stats, perf_limits);
                    draw_perf_overlay(&mut overlay);
                    Some(overlay.frame)
                } else {
                    None
                };
                let frame = overlay_frame.as_deref().unwrap_or(&draw.frame);
                let result = runtime.render(frame, &passes, elapsed, delta);
                draw.runtime = Some(runtime);
                result.map_err(Error::RuntimeError)?;
                if let Some(terminal) = draw.terminal.as_mut()
                    && !terminal.present()
                {
                    return Ok(false);
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "close",
            lua.create_function(move |_, ()| {
                let mut draw = state.borrow_mut();
                restore_canvas(&mut draw);
                draw.closed = true;
                if let Some(mut terminal) = draw.terminal.take() {
                    terminal.stop();
                }
                draw.players.clear();
                draw.rumbles.clear();
                draw.timers.clear();
                draw.auto_click.clear();
                draw.events.clear();
                draw.physics.reset();
                draw.contact_start_callback = None;
                draw.contact_end_callback = None;
                draw.sensor_callback = None;
                draw.deferred.clear();
                clear_tilemap_body_ids(&mut draw, None);
                if let Some(runtime) = draw.runtime.as_mut() {
                    runtime.close();
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "term",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.is_empty() || args.iter().all(Value::is_nil) {
                    let mut draw = state.borrow_mut();
                    if let Some(mut terminal) = draw.terminal.take() {
                        return Ok(terminal.stop());
                    }
                    return Ok(true);
                }
                if args.len() < 2 {
                    return runtime("draw.term expects width, height or no arguments");
                }
                let width = (number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("draw.term expects numeric width".into()))?
                    .abs()
                    .round() as usize)
                    .clamp(1, 1000);
                let height = (number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("draw.term expects numeric height".into()))?
                    .abs()
                    .round() as usize)
                    .clamp(1, 1000);
                let mut draw = state.borrow_mut();
                if let Some(terminal) = draw.terminal.as_mut() {
                    terminal.resize(width, height, [255, 255, 255]);
                } else {
                    draw.terminal = Some(Terminal::new(width, height, [255, 255, 255]));
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "termclear",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let color = {
                    let draw = state.borrow();
                    match args.first() {
                        Some(value) if !value.is_nil() => {
                            rgb_from_color(color_value(&draw, value.clone())?)
                        }
                        _ => [255, 255, 255],
                    }
                };
                let mut draw = state.borrow_mut();
                let Some(terminal) = draw.terminal.as_mut() else {
                    return Ok(false);
                };
                terminal.clear(color);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "write",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 3 {
                    return runtime("draw.write expects x, y, text[, color]");
                }
                let x = number_f64(&args[0]).unwrap_or(0.0) as i64;
                let y = number_f64(&args[1]).unwrap_or(0.0) as i64;
                let text = String::from_lua(args[2].clone(), lua)?;
                let spec = {
                    let draw = state.borrow();
                    match args.get(3) {
                        Some(value) if !value.is_nil() => {
                            terminal_color_spec(&draw, value.clone(), GradientMode::Horizontal)?
                        }
                        _ => TerminalColorSpec::Solid([255, 255, 255]),
                    }
                };
                let mut positions = Vec::new();
                let mut cx = x;
                let mut cy = y;
                for ch in text.chars() {
                    if ch == '\n' {
                        cx = 0;
                        cy += 1;
                        continue;
                    }
                    if ch.is_control() {
                        continue;
                    }
                    positions.push((cx, cy, ch));
                    cx += 1;
                }
                if positions.is_empty() {
                    return Ok(true);
                }
                let min_x = positions.iter().map(|(x, _, _)| *x).min().unwrap_or(0);
                let max_x = positions.iter().map(|(x, _, _)| *x).max().unwrap_or(0);
                let min_y = positions.iter().map(|(_, y, _)| *y).min().unwrap_or(0);
                let max_y = positions.iter().map(|(_, y, _)| *y).max().unwrap_or(0);
                let box_width = (max_x - min_x + 1).max(1) as usize;
                let box_height = (max_y - min_y + 1).max(1) as usize;
                let mut draw = state.borrow_mut();
                let Some(terminal) = draw.terminal.as_mut() else {
                    return Ok(false);
                };
                let mut written = false;
                for (px, py, ch) in positions {
                    let color = match &spec {
                        TerminalColorSpec::Solid(color) => *color,
                        TerminalColorSpec::Gradient { from, to, mode } => {
                            let lx = (px - min_x).max(0) as usize;
                            let ly = (py - min_y).max(0) as usize;
                            mix_rgb(*from, *to, gradient_t(*mode, lx, ly, box_width, box_height))
                        }
                    };
                    let mut buffer = [0u8; 4];
                    let symbol = ch.encode_utf8(&mut buffer);
                    if terminal.set(px, py, symbol, color) {
                        written = true;
                    }
                }
                Ok(written)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "read",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 2 {
                    return runtime("draw.read expects x, y");
                }
                let x = number_f64(&args[0]).unwrap_or(0.0) as i64;
                let y = number_f64(&args[1]).unwrap_or(0.0) as i64;
                let draw = state.borrow();
                let Some(terminal) = draw.terminal.as_ref() else {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                };
                let Some((text, color)) = terminal.get(x, y) else {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                };
                Ok(MultiValue::from_vec(vec![
                    Value::String(lua.create_string(text)?),
                    Value::Integer(color[0] as i64),
                    Value::Integer(color[1] as i64),
                    Value::Integer(color[2] as i64),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "termgradient",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 6 {
                    return runtime(
                        "draw.termgradient expects x, y, width, height, color1, color2",
                    );
                }
                let x = number_f64(&args[0]).unwrap_or(0.0) as i64;
                let y = number_f64(&args[1]).unwrap_or(0.0) as i64;
                let width = (number_f64(&args[2]).unwrap_or(1.0).abs().round() as i64).max(1);
                let height = (number_f64(&args[3]).unwrap_or(1.0).abs().round() as i64).max(1);
                let (from, to) = {
                    let draw = state.borrow();
                    (
                        rgb_from_color(color_value(&draw, args[4].clone())?),
                        rgb_from_color(color_value(&draw, args[5].clone())?),
                    )
                };
                let mode = match args.get(6).and_then(|value| value.as_string()) {
                    Some(text) => {
                        let text = text.to_str()?.to_ascii_lowercase();
                        GradientMode::from_name(&text).ok_or_else(|| {
                            Error::RuntimeError(format!("unknown gradient mode '{}'", text))
                        })?
                    }
                    None => GradientMode::Vertical,
                };
                let symbol = args
                    .get(7)
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .and_then(|text| text.chars().find(|ch| !ch.is_control()))
                    .unwrap_or('█');
                let mut draw = state.borrow_mut();
                let Some(terminal) = draw.terminal.as_mut() else {
                    return Ok(false);
                };
                let mut written = false;
                for iy in 0..height {
                    for ix in 0..width {
                        let t = gradient_t(
                            mode,
                            ix as usize,
                            iy as usize,
                            width as usize,
                            height as usize,
                        );
                        let color = mix_rgb(from, to, t);
                        let mut buffer = [0u8; 4];
                        let text = symbol.encode_utf8(&mut buffer);
                        if terminal.set(x + ix, y + iy, text, color) {
                            written = true;
                        }
                    }
                }
                Ok(written)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "termphysics",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let scale = match args.first().and_then(number_f64) {
                    Some(value) => finite_number(value, "termphysics: scale must be finite")?
                        .abs()
                        .clamp(0.1, 1000.0),
                    None => 8.0,
                };
                let symbol = args
                    .get(2)
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .and_then(|text| text.chars().find(|ch| !ch.is_control()))
                    .unwrap_or('█');
                let default_color = {
                    let draw = state.borrow();
                    match args.get(1) {
                        Some(value) if !value.is_nil() => {
                            Some(rgb_from_color(color_value(&draw, value.clone())?))
                        }
                        _ => None,
                    }
                };
                let (bodies, palette, camera) = {
                    let draw = state.borrow();
                    (
                        draw.physics.bodies.clone(),
                        draw.palette.clone(),
                        draw.camera,
                    )
                };
                let mut draw = state.borrow_mut();
                let Some(terminal) = draw.terminal.as_mut() else {
                    return Ok(false);
                };
                let terminal_width = terminal.width() as i64;
                let terminal_height = terminal.height() as i64;
                let mut drawn = false;
                for body in bodies.iter().filter(|body| body.used) {
                    let color = if body.has_color {
                        palette
                            .get(&body.color)
                            .copied()
                            .map(rgb_from_color)
                            .unwrap_or(default_color.unwrap_or([255, 255, 255]))
                    } else {
                        default_color.unwrap_or([255, 255, 255])
                    };
                    let simple_circle = body.shape == ShapeKind::Circle
                        || !body.parts.is_empty()
                        || matches!(
                            body.shape,
                            ShapeKind::Capsule
                                | ShapeKind::Polygon
                                | ShapeKind::Edge
                                | ShapeKind::Polyline
                        );
                    let simple_radius = if body.shape == ShapeKind::Circle {
                        body.radius
                    } else {
                        physics::body_radius(body)
                    };
                    let (min_x, min_y, max_x, max_y, vertices, count) = if simple_circle {
                        (
                            body.x - simple_radius,
                            body.y - simple_radius,
                            body.x + simple_radius,
                            body.y + simple_radius,
                            [Vec2::new(0.0, 0.0); 4],
                            0,
                        )
                    } else {
                        let (vertices, count) = physics::body_vertices(body);
                        let mut min_x = vertices[0].x;
                        let mut min_y = vertices[0].y;
                        let mut max_x = vertices[0].x;
                        let mut max_y = vertices[0].y;
                        for point in vertices.iter().take(count).skip(1) {
                            min_x = min_x.min(point.x);
                            min_y = min_y.min(point.y);
                            max_x = max_x.max(point.x);
                            max_y = max_y.max(point.y);
                        }
                        (min_x, min_y, max_x, max_y, vertices, count)
                    };
                    let start_x = (((min_x - camera.0) / scale).floor() as i64).max(0);
                    let start_y = (((min_y - camera.1) / scale).floor() as i64).max(0);
                    let end_x = (((max_x - camera.0) / scale).ceil() as i64)
                        .min(terminal_width.saturating_sub(1));
                    let end_y = (((max_y - camera.1) / scale).ceil() as i64)
                        .min(terminal_height.saturating_sub(1));
                    if end_x < start_x || end_y < start_y {
                        continue;
                    }
                    for cy in start_y..=end_y {
                        for cx in start_x..=end_x {
                            let wx = camera.0 + (cx as f64 + 0.5) * scale;
                            let wy = camera.1 + (cy as f64 + 0.5) * scale;
                            let inside = if simple_circle {
                                (wx - body.x).powi(2) + (wy - body.y).powi(2)
                                    <= simple_radius.powi(2)
                            } else {
                                point_in_convex_polygon(wx, wy, &vertices[..count])
                            };
                            if inside {
                                let mut buffer = [0u8; 4];
                                let text = symbol.encode_utf8(&mut buffer);
                                if terminal.set(cx, cy, text, color) {
                                    drawn = true;
                                }
                            }
                        }
                    }
                }
                Ok(drawn)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "play",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let volume = args
                    .get(1)
                    .and_then(number_value)
                    .unwrap_or(100.0)
                    .clamp(0.0, 100.0)
                    / 100.0;
                let speed = args
                    .get(2)
                    .and_then(number_value)
                    .unwrap_or(2.0)
                    .abs()
                    .max(0.01);
                let wave = args
                    .get(3)
                    .and_then(|value| value.as_string())
                    .and_then(|string| string.to_str().ok())
                    .map(|string| string.as_ref().to_ascii_lowercase())
                    .unwrap_or_else(|| "sine".to_string());
                let notes = {
                    let draw = state.borrow();
                    draw.melodies
                        .get(&name)
                        .cloned()
                        .ok_or_else(|| Error::RuntimeError(format!("unknown melody '{}'", name)))?
                };
                let mut draw = state.borrow_mut();
                if draw.audio.is_none() {
                    let Ok(mut sink) = DeviceSinkBuilder::open_default_sink() else {
                        return Ok(false);
                    };
                    sink.log_on_drop(false);
                    draw.audio = Some(sink);
                }
                let player = Player::connect_new(draw.audio.as_ref().unwrap().mixer());
                for note in notes {
                    let duration = Duration::from_secs_f32(note.beats / speed);
                    append_note(&player, &wave, note.frequency, duration, volume);
                }
                draw.players.retain(|player| !player.empty());
                draw.players.push(player);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "stop",
            lua.create_function(move |_, ()| {
                state.borrow_mut().players.clear();
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gamepadcount",
            lua.create_function(move |_, ()| {
                let mut draw = state.borrow_mut();
                poll_gamepad(&mut draw);
                Ok(draw.gamepad_count)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gamepadbutton",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let index = parse_gamepad_index(&args, 1)?;
                let key = name.trim().to_ascii_lowercase();
                if gamepad_button(&key).is_none() && gamepad_axis(&key).is_none() {
                    return Ok(false);
                }
                let mut draw = state.borrow_mut();
                Ok(gamepad_value(&mut draw, &key, index).abs() >= 0.5)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gamepadpress",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let index = parse_gamepad_index(&args, 1)?;
                let key = gamepad_canonical_name(&name);
                let mut draw = state.borrow_mut();
                poll_gamepad(&mut draw);
                let pressed = if let Some(index) = index {
                    draw.gamepad_slots
                        .get_mut(index)
                        .is_some_and(|slot| slot.pressed.remove(&key))
                } else {
                    draw.gamepad_pressed.remove(&key)
                };
                Ok(pressed)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gamepadstick",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let index = parse_gamepad_index(&args, 1)?;
                let mut draw = state.borrow_mut();
                Ok(gamepad_value(&mut draw, &name, index) as f64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gamepadrumble",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let strong = args
                    .first()
                    .and_then(number_value)
                    .unwrap_or(0.5)
                    .clamp(0.0, 1.0);
                let weak = args
                    .get(1)
                    .and_then(number_value)
                    .unwrap_or(0.5)
                    .clamp(0.0, 1.0);
                let duration = args
                    .get(2)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(200)
                    .clamp(0, 60_000) as u32;
                let index = parse_gamepad_index(&args, 3)?;
                let mut draw = state.borrow_mut();
                Ok(start_rumble(&mut draw, strong, weak, duration, index))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsworld",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let mut draw = state.borrow_mut();
                if !args.is_empty() {
                    let x = number_f64(args.first().unwrap_or(&Value::Nil)).ok_or_else(|| {
                        Error::RuntimeError("physicsworld: gx must be a number".into())
                    })?;
                    let y = number_f64(args.get(1).unwrap_or(&Value::Nil)).ok_or_else(|| {
                        Error::RuntimeError("physicsworld: gy must be a number".into())
                    })?;
                    let x = finite_number(x, "physicsworld: gx must be finite")?;
                    let y = finite_number(y, "physicsworld: gy must be finite")?;
                    if x.abs() > 1e6 || y.abs() > 1e6 {
                        return runtime("physicsworld: gravity must be within +/-1e6");
                    }
                    draw.physics.gravity = Vec2::new(x, y);
                    draw.physics.wake_all();
                }
                Ok((draw.physics.gravity.x, draw.physics.gravity.y))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsclear",
            lua.create_function(move |_, ()| {
                let mut draw = state.borrow_mut();
                draw.physics.clear();
                clear_tilemap_body_ids(&mut draw, None);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsbody",
            lua.create_function(move |_, shape: Value| {
                let body = {
                    let draw = state.borrow();
                    parse_physics_body(&draw, shape)?
                };
                let id = state.borrow_mut().physics.add_body(body);
                id.map(|id| id as i64)
                    .ok_or_else(|| Error::RuntimeError("physics body limit reached".into()))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsstep",
            lua.create_function(move |lua, dt: Option<Value>| {
                let deferred = std::mem::take(&mut state.borrow_mut().deferred);
                for action in deferred {
                    action.call::<()>(())?;
                }
                let dt = match dt {
                    Some(value) if !matches!(value, Value::Nil) => {
                        let dt = number_f64(&value).ok_or_else(|| {
                            Error::RuntimeError("physicsstep: dt must be a number".into())
                        })?;
                        let dt = finite_number(dt, "physicsstep: dt must be finite")?;
                        if dt < 0.0 {
                            state.borrow().last.elapsed().as_secs_f64()
                        } else {
                            dt
                        }
                    }
                    _ => state.borrow().last.elapsed().as_secs_f64(),
                };
                if dt <= 0.0 {
                    return Ok(state.borrow().physics.contacts.len() as i64);
                }
                let (contacts, events) = {
                    let mut draw = state.borrow_mut();
                    draw.physics.step(dt);
                    (
                        draw.physics
                            .contacts
                            .iter()
                            .map(|contact| {
                                (
                                    contact.a as i64,
                                    contact.b as i64,
                                    contact.px,
                                    contact.py,
                                    contact.nx,
                                    contact.ny,
                                    contact.sensor,
                                )
                            })
                            .collect::<Vec<_>>(),
                        draw.physics.contact_events.clone(),
                    )
                };
                let count = contacts.len() as i64;
                let (callback, start_cb, end_cb, sensor_cb) = {
                    let draw = state.borrow();
                    (
                        draw.physics_callback.clone(),
                        draw.contact_start_callback.clone(),
                        draw.contact_end_callback.clone(),
                        draw.sensor_callback.clone(),
                    )
                };
                if let Some(function) = callback {
                    for contact in contacts {
                        function.call::<()>(contact)?;
                    }
                }
                for event in &events {
                    let target = match event.kind {
                        physics::ContactEventKind::Started => &start_cb,
                        physics::ContactEventKind::Ended => &end_cb,
                    };
                    if let Some(function) = target {
                        call_contact_event(lua, &state, function, event)?;
                    }
                    if event.sensor
                        && event.kind == physics::ContactEventKind::Started
                        && let Some(function) = &sensor_cb
                    {
                        call_contact_event(lua, &state, function, event)?;
                    }
                }
                let deferred = std::mem::take(&mut state.borrow_mut().deferred);
                for action in deferred {
                    action.call::<()>(())?;
                }
                Ok(count)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsdraw",
            lua.create_function(move |_, color: Option<Value>| {
                let default_color = {
                    let draw = state.borrow();
                    match color {
                        Some(value) if !matches!(value, Value::Nil) => {
                            Some(color_value(&draw, value)?)
                        }
                        _ => None,
                    }
                };
                let bodies = state.borrow().physics.bodies.clone();
                let mut draw = state.borrow_mut();
                for body in bodies.iter().filter(|body| body.used) {
                    let color = if body.has_color {
                        match draw.palette.get(&body.color).copied() {
                            Some(color) => color,
                            None => default_color.unwrap_or([1.0, 1.0, 1.0, 1.0]),
                        }
                    } else {
                        default_color.unwrap_or([1.0, 1.0, 1.0, 1.0])
                    };
                    let x = body.x;
                    let y = body.y;
                    let angle = physics::rad_to_deg(body.angle);
                    if body.has_sprite
                        && draw_sprite_at(
                            &mut draw,
                            x,
                            y,
                            &body.sprite,
                            body.sprite_scale.max(1.0) as usize,
                            angle,
                        )
                    {
                        continue;
                    }
                    if body.parts.is_empty() {
                        draw_physics_part(&mut draw, body, &BodyPart::from_body(body), color);
                    } else {
                        for part in &body.parts {
                            draw_physics_part(&mut draw, body, part, color);
                        }
                    }
                }
                draw_soft_bodies(&mut draw, default_color);
                draw_physics_particles(&mut draw, default_color);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsposition",
            lua.create_function(move |_, id: Value| {
                let id = physics_id(id)?;
                let draw = state.borrow();
                let body = draw.physics.body(id).ok_or_else(|| {
                    Error::RuntimeError(format!("draw.physics: body {} is not defined", id))
                })?;
                Ok((body.x, body.y, physics::rad_to_deg(body.angle)))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsvelocity",
            lua.create_function(move |_, id: Value| {
                let id = physics_id(id)?;
                let draw = state.borrow();
                let body = draw.physics.body(id).ok_or_else(|| {
                    Error::RuntimeError(format!("draw.physics: body {} is not defined", id))
                })?;
                Ok((body.vx, body.vy, physics::rad_to_deg(body.omega)))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicssetposition",
            lua.create_function(
                move |_, (id, x, y, angle): (Value, Value, Value, Option<Value>)| {
                    let id = physics_id(id)?;
                    let x = finite_number(
                        number_f64(&x).ok_or_else(|| {
                            Error::RuntimeError("physicssetposition: x must be a number".into())
                        })?,
                        "physicssetposition: x must be finite",
                    )?;
                    let y = finite_number(
                        number_f64(&y).ok_or_else(|| {
                            Error::RuntimeError("physicssetposition: y must be a number".into())
                        })?,
                        "physicssetposition: y must be finite",
                    )?;
                    let mut draw = state.borrow_mut();
                    let current_angle = {
                        let body = draw.physics.body(id).ok_or_else(|| {
                            Error::RuntimeError(format!("draw.physics: body {} is not defined", id))
                        })?;
                        physics::rad_to_deg(body.angle)
                    };
                    let angle = match angle {
                        Some(value) if !matches!(value, Value::Nil) => finite_number(
                            number_f64(&value).ok_or_else(|| {
                                Error::RuntimeError(
                                    "physicssetposition: angle must be a number".into(),
                                )
                            })?,
                            "physicssetposition: angle must be finite",
                        )?,
                        _ => current_angle,
                    };
                    if !draw
                        .physics
                        .set_position(id, x, y, physics::deg_to_rad(angle))
                    {
                        return runtime(format!("draw.physics: body {} is not defined", id));
                    }
                    Ok(true)
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicssetvelocity",
            lua.create_function(
                move |_, (id, vx, vy, omega): (Value, Value, Value, Option<Value>)| {
                    let id = physics_id(id)?;
                    let vx = finite_number(
                        number_f64(&vx).ok_or_else(|| {
                            Error::RuntimeError("physicssetvelocity: vx must be a number".into())
                        })?,
                        "physicssetvelocity: vx must be finite",
                    )?;
                    let vy = finite_number(
                        number_f64(&vy).ok_or_else(|| {
                            Error::RuntimeError("physicssetvelocity: vy must be a number".into())
                        })?,
                        "physicssetvelocity: vy must be finite",
                    )?;
                    let mut draw = state.borrow_mut();
                    let current_omega = {
                        let body = draw.physics.body(id).ok_or_else(|| {
                            Error::RuntimeError(format!("draw.physics: body {} is not defined", id))
                        })?;
                        physics::rad_to_deg(body.omega)
                    };
                    let omega = match omega {
                        Some(value) if !matches!(value, Value::Nil) => finite_number(
                            number_f64(&value).ok_or_else(|| {
                                Error::RuntimeError(
                                    "physicssetvelocity: omega must be a number".into(),
                                )
                            })?,
                            "physicssetvelocity: omega must be finite",
                        )?,
                        _ => current_omega,
                    };
                    if !draw
                        .physics
                        .set_velocity(id, vx, vy, physics::deg_to_rad(omega))
                    {
                        return runtime(format!("draw.physics: body {} is not defined", id));
                    }
                    Ok(true)
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsapplyforce",
            lua.create_function(move |_, (id, fx, fy): (Value, Value, Value)| {
                let id = physics_id(id)?;
                let fx = finite_number(
                    number_f64(&fx).ok_or_else(|| {
                        Error::RuntimeError("physicsapplyforce: fx must be a number".into())
                    })?,
                    "physicsapplyforce: fx must be finite",
                )?;
                let fy = finite_number(
                    number_f64(&fy).ok_or_else(|| {
                        Error::RuntimeError("physicsapplyforce: fy must be a number".into())
                    })?,
                    "physicsapplyforce: fy must be finite",
                )?;
                let mut draw = state.borrow_mut();
                if !draw.physics.apply_force(id, fx, fy) {
                    return runtime(format!("draw.physics: body {} is not defined", id));
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsapplyimpulse",
            lua.create_function(move |_, (id, ix, iy): (Value, Value, Value)| {
                let id = physics_id(id)?;
                let ix = finite_number(
                    number_f64(&ix).ok_or_else(|| {
                        Error::RuntimeError("physicsapplyimpulse: ix must be a number".into())
                    })?,
                    "physicsapplyimpulse: ix must be finite",
                )?;
                let iy = finite_number(
                    number_f64(&iy).ok_or_else(|| {
                        Error::RuntimeError("physicsapplyimpulse: iy must be a number".into())
                    })?,
                    "physicsapplyimpulse: iy must be finite",
                )?;
                let mut draw = state.borrow_mut();
                if !draw.physics.apply_impulse(id, ix, iy) {
                    return runtime(format!("draw.physics: body {} is not defined", id));
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsfilter",
            lua.create_function(
                move |_, (id, category, mask): (Value, Option<Value>, Option<Value>)| {
                    let id = physics_id(id)?;
                    let category = match category {
                        Some(value) if !matches!(value, Value::Nil) => {
                            Some(parse_u32_value(&value, "physicsfilter: category")?)
                        }
                        _ => None,
                    };
                    let mask = match mask {
                        Some(value) if !matches!(value, Value::Nil) => {
                            Some(parse_u32_value(&value, "physicsfilter: mask")?)
                        }
                        _ => None,
                    };
                    let mut draw = state.borrow_mut();
                    if !draw.physics.set_filter(id, category, mask) {
                        return runtime(format!("draw.physics: body {} is not defined", id));
                    }
                    let body = draw.physics.body(id).ok_or_else(|| {
                        Error::RuntimeError(format!("draw.physics: body {} is not defined", id))
                    })?;
                    Ok((body.category, body.mask))
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsremove",
            lua.create_function(move |_, id: Value| {
                let id = physics_id(id)?;
                Ok(state.borrow_mut().physics.remove_body(id))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicscontacts",
            lua.create_function(move |lua, ()| {
                let contacts = state
                    .borrow()
                    .physics
                    .contacts
                    .iter()
                    .map(|contact| {
                        lua.create_table_from([
                            ("a", Value::Integer(contact.a as i64)),
                            ("b", Value::Integer(contact.b as i64)),
                            ("x", Value::Number(contact.px)),
                            ("y", Value::Number(contact.py)),
                            ("nx", Value::Number(contact.nx)),
                            ("ny", Value::Number(contact.ny)),
                            ("sensor", Value::Boolean(contact.sensor)),
                        ])
                    })
                    .collect::<mlua::Result<Vec<_>>>()?;
                let table = lua.create_table()?;
                for contact in contacts {
                    table.raw_push(contact)?;
                }
                Ok(table)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicscallback",
            lua.create_function(move |_, function: Option<Function>| {
                let enabled = function.is_some();
                state.borrow_mut().physics_callback = function;
                Ok(enabled)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsjoint",
            lua.create_function(
                move |_, (kind, a, b, options): (String, Value, Value, Option<Value>)| {
                    let a = physics_id(a)?;
                    let b = physics_id(b)?;
                    let joint = {
                        let draw = state.borrow();
                        parse_physics_joint(&kind, a, b, &draw.physics, options)?
                    };
                    let id = state.borrow_mut().physics.add_joint(joint);
                    id.map(|id| id as i64)
                        .ok_or_else(|| Error::RuntimeError("physics joint limit reached".into()))
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsjointremove",
            lua.create_function(move |_, id: Value| {
                let id = physics_id(id)?;
                Ok(state.borrow_mut().physics.remove_joint(id))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsraycast",
            lua.create_function(
                move |_,
                      (x1, y1, x2, y2, category, mask): (
                    Value,
                    Value,
                    Value,
                    Value,
                    Option<Value>,
                    Option<Value>,
                )| {
                    let read = |value: &Value, label: &str| -> mlua::Result<f64> {
                        finite_number(
                            number_f64(value).ok_or_else(|| {
                                Error::RuntimeError(format!(
                                    "physicsraycast: {} must be a number",
                                    label
                                ))
                            })?,
                            &format!("physicsraycast: {} must be finite", label),
                        )
                    };
                    let origin = Vec2::new(read(&x1, "x1")?, read(&y1, "y1")?);
                    let end = Vec2::new(read(&x2, "x2")?, read(&y2, "y2")?);
                    let category = match category {
                        Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                            &value,
                            &state.borrow().physics,
                            "physicsraycast: category",
                        )?,
                        _ => u32::MAX,
                    };
                    let mask = match mask {
                        Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                            &value,
                            &state.borrow().physics,
                            "physicsraycast: mask",
                        )?,
                        _ => u32::MAX,
                    };
                    let mut draw = state.borrow_mut();
                    Ok(match draw.physics.raycast(origin, end, category, mask) {
                        Some(hit) => MultiValue::from_vec(vec![
                            Value::Integer(hit.id as i64),
                            Value::Number(hit.x),
                            Value::Number(hit.y),
                            Value::Number(hit.nx),
                            Value::Number(hit.ny),
                            Value::Number(hit.t),
                        ]),
                        None => MultiValue::from_vec(vec![Value::Nil]),
                    })
                },
            )?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsbodycount",
            lua.create_function(move |_, ()| Ok(state.borrow().physics.body_count()))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "physicsjointcount",
            lua.create_function(move |_, ()| Ok(state.borrow().physics.joint_count()))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "clear",
            lua.create_function(move |_, value: Value| {
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, value)?
                };
                let mut draw = state.borrow_mut();
                let alpha = draw.alpha as f32 / 255.0;
                let rgba = [
                    (color[0].clamp(0.0, 1.0) * 255.0) as u8,
                    (color[1].clamp(0.0, 1.0) * 255.0) as u8,
                    (color[2].clamp(0.0, 1.0) * 255.0) as u8,
                    (alpha.clamp(0.0, 1.0) * 255.0) as u8,
                ];
                for pixel in draw.frame.as_chunks_mut::<4>().0 {
                    pixel.copy_from_slice(&rgba);
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "pixel",
            lua.create_function(move |_, (x, y, value): (i64, i64, Value)| {
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, value)?
                };
                let mut draw = state.borrow_mut();
                put_pixel(&mut draw, x as i32, y as i32, color);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "getpixel",
            lua.create_function(move |_, (x, y): (i64, i64)| {
                let draw = state.borrow();
                if x < 0 || y < 0 || x as usize >= draw.width || y as usize >= draw.height {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                }
                let index = (y as usize * draw.width + x as usize) * 4;
                Ok(MultiValue::from_vec(vec![
                    Value::Number(draw.frame[index] as f64),
                    Value::Number(draw.frame[index + 1] as f64),
                    Value::Number(draw.frame[index + 2] as f64),
                    Value::Number(draw.frame[index + 3] as f64),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "width",
            lua.create_function(move |_, ()| Ok(state.borrow().width as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "height",
            lua.create_function(move |_, ()| Ok(state.borrow().height as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "title",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let mut draw = state.borrow_mut();
                let previous = draw.title.clone();
                if let Some(value) = args.first()
                    && !matches!(value, Value::Nil)
                {
                    let title = String::from_lua(value.clone(), lua)?;
                    draw.title = title.clone();
                    if let Some(runtime) = draw.runtime.as_mut() {
                        runtime.set_title(&title);
                    }
                }
                Ok(previous)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "resize",
            lua.create_function(move |_, (width, height): (i64, i64)| {
                let width = u32::try_from(width)
                    .ok()
                    .filter(|value| *value > 0)
                    .ok_or_else(|| {
                        Error::RuntimeError("draw.resize expects positive width".into())
                    })?;
                let height = u32::try_from(height)
                    .ok()
                    .filter(|value| *value > 0)
                    .ok_or_else(|| {
                        Error::RuntimeError("draw.resize expects positive height".into())
                    })?;
                let frame_len = (width as usize)
                    .checked_mul(height as usize)
                    .and_then(|pixels| pixels.checked_mul(4))
                    .ok_or_else(|| Error::RuntimeError("draw.resize is too large".into()))?;
                let mut draw = state.borrow_mut();
                restore_canvas(&mut draw);
                if let Some(runtime) = draw.runtime.as_mut() {
                    runtime.resize(width, height).map_err(Error::RuntimeError)?;
                }
                draw.width = width as usize;
                draw.height = height as usize;
                draw.frame = vec![0; frame_len];
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "fullscreen",
            lua.create_function(move |_, enabled: Option<bool>| {
                let mut draw = state.borrow_mut();
                if let Some(enabled) = enabled {
                    draw.fullscreen = enabled;
                    if let Some(runtime) = draw.runtime.as_mut() {
                        runtime.set_fullscreen(enabled);
                    }
                }
                Ok(draw.fullscreen)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "resizable",
            lua.create_function(move |_, enabled: Option<bool>| {
                let mut draw = state.borrow_mut();
                if let Some(enabled) = enabled {
                    draw.resizable = enabled;
                    if let Some(runtime) = draw.runtime.as_mut() {
                        runtime.set_resizable(enabled);
                    }
                }
                Ok(draw.resizable)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "cursor",
            lua.create_function(move |_, name: Option<String>| {
                let mut draw = state.borrow_mut();
                if let Some(name) = name {
                    let canonical = crate::runtime::cursor_name(&name)
                        .ok_or_else(|| Error::RuntimeError(format!("unknown cursor '{name}'")))?;
                    draw.cursor = canonical.to_string();
                    if let Some(runtime) = draw.runtime.as_mut() {
                        runtime.set_cursor(canonical).map_err(Error::RuntimeError)?;
                    }
                }
                Ok(draw.cursor.clone())
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "ime",
            lua.create_function(move |_, enabled: Option<bool>| {
                let mut draw = state.borrow_mut();
                if let Some(enabled) = enabled {
                    draw.ime = enabled;
                    if let Some(runtime) = draw.runtime.as_mut() {
                        runtime.set_ime_allowed(enabled);
                    }
                }
                Ok(draw.ime)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "alpha",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let mut draw = state.borrow_mut();
                let previous = draw.alpha;
                if let Some(value) = args.first()
                    && let Some(number) = number_f64(value)
                {
                    draw.alpha = (mixer_volume(number).round() as u8).clamp(0, 255);
                }
                Ok(previous as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mouse",
            lua.create_function(move |_, ()| {
                let draw = state.borrow();
                Ok(MultiValue::from_vec(vec![
                    Value::Integer(draw.mouse.dx as i64),
                    Value::Integer(draw.mouse.dy as i64),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mouseposition",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let draw = state.borrow();
                let axis = args
                    .first()
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .map(|text| text.to_ascii_lowercase());
                match axis.as_deref() {
                    None => Ok(MultiValue::from_vec(vec![
                        Value::Integer(draw.mouse.x as i64),
                        Value::Integer(draw.mouse.y as i64),
                    ])),
                    Some("x") => Ok(MultiValue::from_vec(vec![Value::Integer(
                        draw.mouse.x as i64,
                    )])),
                    Some("y") => Ok(MultiValue::from_vec(vec![Value::Integer(
                        draw.mouse.y as i64,
                    )])),
                    _ => runtime("draw.mouseposition expects [axis] with 'x' or 'y'"),
                }
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mousebutton",
            lua.create_function(move |lua, ()| {
                let draw = state.borrow();
                match &draw.mouse.button {
                    Some(button) => Ok(Value::String(lua.create_string(button)?)),
                    None => Ok(Value::Nil),
                }
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "lastkey",
            lua.create_function(move |lua, ()| {
                let draw = state.borrow();
                match &draw.mouse.last_key {
                    Some(key) => Ok(Value::String(lua.create_string(key)?)),
                    None => Ok(Value::Nil),
                }
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mousepress",
            lua.create_function(move |_, button: String| {
                Ok(state
                    .borrow_mut()
                    .mouse
                    .pressed
                    .remove(&button.to_ascii_lowercase()))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "wheel",
            lua.create_function(move |_, ()| {
                let draw = state.borrow();
                Ok(MultiValue::from_vec(vec![
                    Value::Integer(draw.mouse.wheel_x as i64),
                    Value::Integer(draw.mouse.wheel_y as i64),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "textInput",
            lua.create_function(move |lua, ()| {
                let text = std::mem::take(&mut state.borrow_mut().mouse.text);
                Ok(Value::String(lua.create_string(&text)?))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gamepadname",
            lua.create_function(move |lua, index: Option<i64>| {
                let index = index.unwrap_or(1);
                if !(1..=4).contains(&index) {
                    return runtime("gamepad index must be 1..4");
                }
                let mut draw = state.borrow_mut();
                poll_gamepad(&mut draw);
                let index = index as usize - 1;
                let Some(gilrs) = &draw.gamepad else {
                    return Ok(Value::Nil);
                };
                let Some((_, pad)) = gilrs.gamepads().nth(index) else {
                    return Ok(Value::Nil);
                };
                Ok(Value::String(lua.create_string(pad.name())?))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "square",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "square")? {
                    return Ok(object);
                }
                if args.len() < 5 {
                    return runtime("draw.square expects x, y, width, height, color");
                }
                let x = number_f64(&args[0])
                    .ok_or_else(|| Error::RuntimeError("x must be a number".into()))?;
                let y = number_f64(&args[1])
                    .ok_or_else(|| Error::RuntimeError("y must be a number".into()))?;
                let width = number_f64(&args[2])
                    .ok_or_else(|| Error::RuntimeError("width must be a number".into()))?;
                let height = number_f64(&args[3])
                    .ok_or_else(|| Error::RuntimeError("height must be a number".into()))?;
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[4].clone())?
                };
                let fill = args
                    .get(5)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(0);
                let angle = args.get(6).and_then(number_f64).unwrap_or(0.0);
                let mut draw = state.borrow_mut();
                if fill == 0 {
                    fill_rotated_rect(
                        &mut draw,
                        x + width * 0.5,
                        y + height * 0.5,
                        width,
                        height,
                        angle,
                        color,
                    );
                } else {
                    let center = (x + width * 0.5, y + height * 0.5);
                    let corners = [
                        (x, y),
                        (x + width, y),
                        (x + width, y + height),
                        (x, y + height),
                    ];
                    let points = rotate_points(&corners, center, angle);
                    let edges: Vec<[(f64, f64); 2]> = points
                        .windows(2)
                        .map(|pair| [pair[0], pair[1]])
                        .chain(std::iter::once([points[3], points[0]]))
                        .collect();
                    if fill < 0 {
                        for pair in &edges {
                            draw_line(
                                &mut draw,
                                pair[0].0 as i32,
                                pair[0].1 as i32,
                                pair[1].0 as i32,
                                pair[1].1 as i32,
                                color,
                            );
                        }
                    } else {
                        let thickness = fill as i32;
                        for pair in &edges {
                            draw_line(
                                &mut draw,
                                pair[0].0 as i32,
                                pair[0].1 as i32,
                                pair[1].0 as i32,
                                pair[1].1 as i32,
                                color,
                            );
                            for offset in 1..thickness {
                                draw_line(
                                    &mut draw,
                                    pair[0].0 as i32 + offset,
                                    pair[0].1 as i32,
                                    pair[1].0 as i32 + offset,
                                    pair[1].1 as i32,
                                    color,
                                );
                                draw_line(
                                    &mut draw,
                                    pair[0].0 as i32,
                                    pair[0].1 as i32 + offset,
                                    pair[1].0 as i32,
                                    pair[1].1 as i32 + offset,
                                    color,
                                );
                            }
                        }
                    }
                }
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "line",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "line")? {
                    return Ok(object);
                }
                if args.len() < 5 {
                    return runtime("draw.line expects x1, y1, x2, y2, color");
                }
                let x0 = number_f64(&args[0]).unwrap_or(0.0) as i32;
                let y0 = number_f64(&args[1]).unwrap_or(0.0) as i32;
                let x1 = number_f64(&args[2]).unwrap_or(0.0) as i32;
                let y1 = number_f64(&args[3]).unwrap_or(0.0) as i32;
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[4].clone())?
                };
                let width = args
                    .get(5)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1)
                    .max(1);
                let mut draw = state.borrow_mut();
                for offset in 0..width {
                    let offset = offset as i32;
                    draw_line(&mut draw, x0, y0 + offset, x1, y1 + offset, color);
                    if offset > 0 {
                        draw_line(&mut draw, x0 + offset, y0, x1 + offset, y1, color);
                    }
                }
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "gradient",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "gradient")? {
                    return Ok(object);
                }
                if args.len() < 6 {
                    return runtime("draw.gradient expects x, y, width, height, color1, color2");
                }
                let x = number_f64(&args[0]).unwrap_or(0.0) as i32;
                let y = number_f64(&args[1]).unwrap_or(0.0) as i32;
                let width = number_f64(&args[2]).unwrap_or(0.0).abs().max(1.0) as i32;
                let height = number_f64(&args[3]).unwrap_or(0.0).abs().max(1.0) as i32;
                let colors = {
                    let draw = state.borrow();
                    [
                        color_value(&draw, args[4].clone())?,
                        color_value(&draw, args[5].clone())?,
                    ]
                };
                let mode = args
                    .get(6)
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .map(|text| text.to_owned())
                    .unwrap_or_else(|| "vertical".to_string())
                    .to_ascii_lowercase();
                let mut draw = state.borrow_mut();
                let center_x = x as f64 + width as f64 * 0.5;
                let center_y = y as f64 + height as f64 * 0.5;
                let max_radius = (center_x.powi(2) + center_y.powi(2)).sqrt().max(1.0);
                for py in y..y + height {
                    for px in x..x + width {
                        let t = match mode.as_str() {
                            "horizontal" | "1" => (px - x) as f64 / (width - 1).max(1) as f64,
                            "diagonal" | "2" => {
                                ((px - x) as f64 / (width - 1).max(1) as f64
                                    + (py - y) as f64 / (height - 1).max(1) as f64)
                                    * 0.5
                            }
                            "radial" | "3" => {
                                let dx = px as f64 - center_x;
                                let dy = py as f64 - center_y;
                                (dx * dx + dy * dy).sqrt() / max_radius
                            }
                            _ => (py - y) as f64 / (height - 1).max(1) as f64,
                        };
                        let t = t.clamp(0.0, 1.0) as f32;
                        let color = [
                            colors[0][0] * (1.0 - t) + colors[1][0] * t,
                            colors[0][1] * (1.0 - t) + colors[1][1] * t,
                            colors[0][2] * (1.0 - t) + colors[1][2] * t,
                            colors[0][3] * (1.0 - t) + colors[1][3] * t,
                        ];
                        put_pixel(&mut draw, px, py, color);
                    }
                }
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "text",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if let Some(object) = object_form(&args, "text")? {
                    return Ok(object);
                }
                if args.len() < 3 {
                    return runtime("draw.text expects x, y, text");
                }
                let x = number_f64(&args[0]).unwrap_or(0.0) as i32;
                let y = number_f64(&args[1]).unwrap_or(0.0) as i32;
                let text = String::from_lua(args[2].clone(), lua)?;
                let color = {
                    let draw = state.borrow();
                    match args.get(4) {
                        Some(value) => color_value(&draw, value.clone())?,
                        None => [1.0, 1.0, 1.0, 1.0],
                    }
                };
                let mut draw = state.borrow_mut();
                let font = args
                    .get(3)
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .map(|text| text.to_owned());
                if let Some(font) = font {
                    return Ok(Value::Boolean(draw_bitmap_text(
                        &mut draw, x, y, &text, &font, color,
                    )));
                }
                let size = args
                    .get(3)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1) as i32;
                draw_text(&mut draw, x, y, &text, size, color);
                Ok(Value::Boolean(true))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "animation",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 2 {
                    return runtime("draw.animation expects name, frames, [fps]");
                }
                let name = String::from_lua(args[0].clone(), lua)?;
                let frames = {
                    let table = args[1].as_table().ok_or_else(|| {
                        Error::RuntimeError("animation frames must be a table".into())
                    })?;
                    let mut values = Vec::new();
                    for frame in table.clone().sequence_values::<Value>() {
                        values.push(String::from_lua(frame?, lua)?);
                    }
                    values
                };
                let fps = args.get(2).and_then(number_f64).unwrap_or(10.0);
                Ok(state.borrow_mut().animations.register(name, frames, fps))
            })?,
        )?;
    }

    {
        let frames_state = state.clone();
        table.set(
            "frames",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 2 || args.len() > 3 {
                    return runtime("draw.frames expects name, path, [opts]");
                }
                let name = String::from_lua(args[0].clone(), lua)?;
                let path = String::from_lua(args[1].clone(), lua)?;
                if name.is_empty() {
                    return runtime("draw.frames name must not be empty");
                }
                let opts_table = args.get(2).and_then(Value::as_table);
                let values = import_values(opts_table)?;
                let named = |key: &str, index: usize| {
                    import_named(opts_table, key).or_else(|| values.get(index).cloned())
                };
                let bytes = std::fs::read(&path).map_err(|_| {
                    Error::RuntimeError(format!("draw.frames: cannot open '{}'", path))
                })?;
                let decoded = image_gif::decode(&bytes).ok_or_else(|| {
                    Error::RuntimeError(format!("draw.frames: invalid GIF '{}'", path))
                })?;
                let max_colors = named("maxcolors", 1)
                    .and_then(|value| number_f64(&value))
                    .unwrap_or(256.0) as usize;
                let alpha = import_bool(named("alpha", 2).as_ref(), true);
                let palette_colors = {
                    let draw = frames_state.borrow();
                    import_palette(&draw, named("palette", 3).as_ref())?
                };
                let derived_fps = {
                    let total: f64 = decoded.iter().map(|frame| frame.delay_ms as f64).sum();
                    if total > 0.0 {
                        1000.0 / (total / decoded.len() as f64)
                    } else {
                        10.0
                    }
                };
                let fps = named("fps", 0)
                    .and_then(|value| number_f64(&value))
                    .filter(|fps| *fps > 0.0)
                    .unwrap_or(derived_fps);
                if !fps.is_finite() || fps <= 0.0 {
                    return runtime("draw.frames: fps must be positive");
                }
                let mut frame_names = Vec::with_capacity(decoded.len());
                {
                    let mut draw = frames_state.borrow_mut();
                    for (index, frame) in decoded.iter().enumerate() {
                        let frame_name = format!("{}_{}", name, index);
                        let Some(_) = register_image_sprite_data(
                            &mut draw,
                            &frame_name,
                            &frame.image,
                            max_colors,
                            alpha,
                            Some(&palette_colors),
                        ) else {
                            return runtime("draw.frames: too many sprites");
                        };
                        frame_names.push(frame_name);
                    }
                }
                let count = frames_state
                    .borrow_mut()
                    .animations
                    .register(name, frame_names, fps);
                Ok(MultiValue::from_vec(vec![
                    Value::Integer(count as i64),
                    Value::Integer(decoded.len() as i64),
                    Value::Number(fps),
                ]))
            })?,
        )?;
        let frames: Function = table.get("frames")?;
        import::register(lua, &table, &state, &frames)?;
    }

    {
        let state = state.clone();
        table.set(
            "shader",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 2 {
                    return runtime("draw.shader expects name, fragment_source, [vertex_source]");
                }
                let name = String::from_lua(args[0].clone(), lua)?;
                let mut compiled = if let Some(spec) = args[1].as_table() {
                    compile_shader(lua, name.clone(), spec.clone())?
                } else {
                    let source = String::from_lua(args[1].clone(), lua)?;
                    if source.trim_start().starts_with("#version") {
                        ShaderSpec::raw(name.clone(), source)
                    } else {
                        let spec = lua.create_table()?;
                        spec.set("frag", source)?;
                        compile_shader(lua, name.clone(), spec)?
                    }
                };
                let mut draw = state.borrow_mut();
                let existing_id = draw
                    .ids
                    .iter()
                    .find(|(_, stored)| *stored == &name)
                    .map(|(id, _)| *id);
                if let Some(old) = draw.shaders.get(&name) {
                    let preserved: Vec<(usize, usize)> = compiled
                        .uniforms()
                        .iter()
                        .enumerate()
                        .filter_map(|(slot, uniform)| {
                            old.uniforms()
                                .iter()
                                .position(|old| old.name == uniform.name)
                                .map(|old_slot| (slot, old_slot))
                        })
                        .collect();
                    for (slot, old_slot) in preserved {
                        compiled.values_mut()[slot] = old.values()[old_slot];
                    }
                    draw.shaders.insert(name.clone(), compiled);
                    return Ok(existing_id.unwrap_or(draw.ids.len()) as i64);
                }
                let id = draw.next_id;
                draw.next_id += 1;
                draw.shaders.insert(name.clone(), compiled);
                draw.ids.insert(id, name);
                Ok(id as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "canvas",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 2 {
                    return runtime("draw.canvas expects width, height, [color]");
                }
                let width = number_f64(&args[0]).unwrap_or(0.0).round();
                let height = number_f64(&args[1]).unwrap_or(0.0).round();
                if !width.is_finite() || !height.is_finite() || width < 1.0 || height < 1.0 {
                    return runtime("draw.canvas: size must be positive");
                }
                if width > usize::MAX as f64 || height > usize::MAX as f64 {
                    return runtime("draw.canvas: size is too large");
                }
                let color = {
                    let draw = state.borrow();
                    match args.get(2) {
                        Some(value) if !matches!(value, Value::Nil) => {
                            color_value(&draw, value.clone())?
                        }
                        _ => [0.0, 0.0, 0.0, 0.0],
                    }
                };
                Ok(state
                    .borrow_mut()
                    .canvases
                    .create(width as usize, height as usize, color) as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "setcanvas",
            lua.create_function(move |_, id: Option<i64>| {
                let id = id.unwrap_or(0).max(0) as usize;
                let mut draw = state.borrow_mut();
                Ok(select_canvas(&mut draw, id)? as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "canvasclear",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let color = {
                    let draw = state.borrow();
                    match args.first() {
                        Some(value) if !matches!(value, Value::Nil) => {
                            color_value(&draw, value.clone())?
                        }
                        _ => [0.0, 0.0, 0.0, 0.0],
                    }
                };
                let mut draw = state.borrow_mut();
                let alpha = draw.alpha as f32 / 255.0;
                for pixel in draw.frame.as_chunks_mut::<4>().0 {
                    pixel[0] = (color[0] * 255.0) as u8;
                    pixel[1] = (color[1] * 255.0) as u8;
                    pixel[2] = (color[2] * 255.0) as u8;
                    pixel[3] = (color[3] * alpha * 255.0) as u8;
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "canvassize",
            lua.create_function(move |_, id: i64| {
                let draw = state.borrow();
                let Some((width, height)) = draw.canvases.size(id.max(0) as usize) else {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                };
                Ok(MultiValue::from_vec(vec![
                    Value::Integer(width as i64),
                    Value::Integer(height as i64),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "canvasremove",
            lua.create_function(move |_, id: i64| {
                let id = id.max(0) as usize;
                let mut draw = state.borrow_mut();
                if draw.canvases.active_id() == id {
                    restore_canvas(&mut draw);
                }
                Ok(draw.canvases.remove(id))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "canvascount",
            lua.create_function(move |_, ()| Ok(state.borrow().canvases.count() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "canvasdraw",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 3 {
                    return runtime("draw.canvasdraw expects id, x, y");
                }
                let id = args[0].as_integer().unwrap_or(0).max(0) as usize;
                let x = number_f64(&args[1]).unwrap_or(0.0);
                let y = number_f64(&args[2]).unwrap_or(0.0);
                let scale = args
                    .get(3)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1)
                    .max(1) as f64;
                let angle = args.get(4).and_then(number_f64).unwrap_or(0.0);
                let flip = args.get(5).and_then(|value| value.as_table());
                let flip_x = flip
                    .and_then(|table| table.raw_get::<Value>(1).ok())
                    .and_then(|value| value.as_boolean())
                    .unwrap_or(false);
                let flip_y = flip
                    .and_then(|table| table.raw_get::<Value>(2).ok())
                    .and_then(|value| value.as_boolean())
                    .unwrap_or(false);
                let tint = {
                    let draw = state.borrow();
                    match args.get(6) {
                        Some(value) if !matches!(value, Value::Nil) => {
                            Some(color_value(&draw, value.clone())?)
                        }
                        _ => None,
                    }
                };
                let pivot_table = args.get(7).and_then(|value| value.as_table());
                let alpha = alpha_value(args.get(8).and_then(number_f64).unwrap_or(1.0));
                let canvas = {
                    let draw = state.borrow();
                    if draw.canvases.active_id() == id {
                        return runtime("draw.canvasdraw: cannot draw canvas into itself");
                    }
                    draw.canvases.get(id).cloned()
                };
                let Some(canvas) = canvas else {
                    return runtime("draw.canvasdraw: canvas is not defined");
                };
                let mut pivot_x = pivot_table
                    .and_then(|table| table.raw_get::<Value>(1).ok())
                    .and_then(|value| number_f64(&value))
                    .unwrap_or(0.0);
                let mut pivot_y = pivot_table
                    .and_then(|table| table.raw_get::<Value>(2).ok())
                    .and_then(|value| number_f64(&value))
                    .unwrap_or(0.0);
                if flip_x {
                    pivot_x = canvas.width as f64 - pivot_x;
                }
                if flip_y {
                    pivot_y = canvas.height as f64 - pivot_y;
                }
                let radians = angle.to_radians();
                let c = radians.cos();
                let s = radians.sin();
                let mut draw = state.borrow_mut();
                for sy in 0..canvas.height {
                    for sx in 0..canvas.width {
                        let index = (sy * canvas.width + sx) * 4;
                        let mut color = [
                            canvas.pixels[index] as f32 / 255.0,
                            canvas.pixels[index + 1] as f32 / 255.0,
                            canvas.pixels[index + 2] as f32 / 255.0,
                            canvas.pixels[index + 3] as f32 / 255.0,
                        ];
                        if let Some(tint) = tint {
                            color[0] *= tint[0];
                            color[1] *= tint[1];
                            color[2] *= tint[2];
                            color[3] *= tint[3];
                        }
                        color[3] *= alpha as f32;
                        let local_x = (sx as f64 + 0.5 - pivot_x) * scale;
                        let local_y = (sy as f64 + 0.5 - pivot_y) * scale;
                        let px = x + local_x * c - local_y * s;
                        let py = y + local_x * s + local_y * c;
                        put_pixel(&mut draw, px as i32, py as i32, color);
                    }
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "particle",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 6 {
                    return runtime("draw.particle expects x, y, vx, vy, life, color");
                }
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[5].clone())?
                };
                let mut draw = state.borrow_mut();
                let id = draw.particles.spawn(
                    number_f64(&args[0]).unwrap_or(0.0),
                    number_f64(&args[1]).unwrap_or(0.0),
                    number_f64(&args[2]).unwrap_or(0.0),
                    number_f64(&args[3]).unwrap_or(0.0),
                    number_f64(&args[4]).unwrap_or(1.0).max(0.0),
                    color,
                    args.get(6).and_then(number_f64).unwrap_or(1.0).max(0.0),
                    args.get(7).and_then(number_f64).unwrap_or(0.0),
                    args.get(8).and_then(number_f64).unwrap_or(0.0),
                );
                Ok((id + 1) as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "emit",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 6 {
                    return runtime("draw.emit expects x, y, count, speed, life, color");
                }
                let numeric = |index: usize, label: &str| {
                    number_f64(&args[index])
                        .filter(|value| value.is_finite())
                        .ok_or_else(|| {
                            Error::RuntimeError(format!("draw.emit expects numeric {}", label))
                        })
                };
                let optional = |index: usize, default: f64| -> mlua::Result<f64> {
                    match args.get(index) {
                        None | Some(Value::Nil) => Ok(default),
                        Some(value) => number_f64(value)
                            .filter(|value| value.is_finite())
                            .ok_or_else(|| {
                                Error::RuntimeError(format!(
                                    "draw.emit expects numeric argument {}",
                                    index + 1
                                ))
                            }),
                    }
                };
                let x = numeric(0, "x")?;
                let y = numeric(1, "y")?;
                let count = args[2]
                    .as_integer()
                    .ok_or_else(|| Error::RuntimeError("draw.emit expects numeric count".into()))?
                    .max(0) as usize;
                let speed = numeric(3, "speed")?;
                let life = numeric(4, "life")?.max(0.0);
                let size = optional(6, 1.0)?.max(0.0);
                let angle = optional(7, 0.0)?;
                let spread = optional(8, 360.0)?;
                let gravity = optional(9, 0.0)?;
                let drag = optional(10, 0.0)?;
                let color = {
                    let draw = state.borrow();
                    color_value(&draw, args[5].clone())?
                };
                let mut draw = state.borrow_mut();
                let mut created = 0;
                for index in 0..count {
                    let offset = if count <= 1 {
                        0.0
                    } else {
                        index as f64 / count as f64 - 0.5
                    };
                    let direction = (angle + offset * spread).to_radians();
                    draw.particles.spawn(
                        x,
                        y,
                        direction.cos() * speed,
                        direction.sin() * speed,
                        life,
                        color,
                        size,
                        gravity,
                        drag,
                    );
                    created += 1;
                }
                Ok(created as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "particleupdate",
            lua.create_function(move |_, dt: Option<f64>| {
                let dt = dt.unwrap_or_else(|| state.borrow().last.elapsed().as_secs_f64());
                Ok(state.borrow_mut().particles.update(dt.max(0.0)) as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "particledraw",
            lua.create_function(move |_, ()| {
                let mut draw = state.borrow_mut();
                let particles: Vec<_> = draw
                    .particles
                    .iter()
                    .map(|particle| {
                        (
                            particle.x,
                            particle.y,
                            particle.size,
                            particle.life / particle.max_life.max(f64::MIN_POSITIVE),
                            particle.color,
                        )
                    })
                    .collect();
                for (x, y, size, remaining, mut color) in particles {
                    color[3] *= remaining as f32;
                    let half = (size * 0.5).ceil() as i32;
                    let cx = x.round() as i32;
                    let cy = y.round() as i32;
                    for py in cy - half..=cy + half {
                        for px in cx - half..=cx + half {
                            put_pixel(&mut draw, px, py, color);
                        }
                    }
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "particleclear",
            lua.create_function(move |_, ()| {
                state.borrow_mut().particles.clear();
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "particlecount",
            lua.create_function(move |_, ()| Ok(state.borrow().particles.count() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tween",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 3 {
                    return runtime("draw.tween expects from, to, duration");
                }
                let from = number_f64(&args[0]).unwrap_or(0.0);
                let to = number_f64(&args[1]).unwrap_or(0.0);
                let duration = number_f64(&args[2]).unwrap_or(0.0);
                let easing = args
                    .get(3)
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .map(|text| text.to_owned())
                    .unwrap_or_else(|| "linear".to_string());
                let delay = args.get(4).and_then(number_f64).unwrap_or(0.0);
                let id = state
                    .borrow_mut()
                    .tweens
                    .create(from, to, duration, easing, delay);
                Ok((id + 1) as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tweenvalue",
            lua.create_function(move |_, id: i64| {
                let Some((value, done)) = state.borrow().tweens.value(id.max(1) as usize - 1)
                else {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                };
                Ok(MultiValue::from_vec(vec![
                    Value::Number(value),
                    Value::Boolean(done),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tweenupdate",
            lua.create_function(move |_, dt: Option<f64>| {
                let dt = dt.unwrap_or_else(|| state.borrow().last.elapsed().as_secs_f64());
                Ok(state.borrow_mut().tweens.update(dt.max(0.0)) as i64)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tweenremove",
            lua.create_function(move |_, id: i64| {
                let id = id.max(1) as usize - 1;
                Ok(state.borrow_mut().tweens.remove(id))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tweenclear",
            lua.create_function(move |_, ()| {
                state.borrow_mut().tweens.clear();
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tweencount",
            lua.create_function(move |_, ()| Ok(state.borrow().tweens.count() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "playsample",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let volume = args.get(1).and_then(number_f64).unwrap_or(255.0);
                let loops = args
                    .get(2)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1);
                if !(0..=1_000_000).contains(&loops) {
                    return runtime("draw.playsample: loops must be non-negative");
                }
                let loops = if loops == 0 { -1 } else { loops };
                let has_x = args
                    .get(3)
                    .is_some_and(|value| !matches!(value, Value::Nil));
                let has_y = args
                    .get(4)
                    .is_some_and(|value| !matches!(value, Value::Nil));
                let has_pan = args
                    .get(5)
                    .is_some_and(|value| !matches!(value, Value::Nil));
                let (listener_x, listener_y, spread) = {
                    let draw = state.borrow();
                    let position = draw.audio_extra.listener_position();
                    (position[0], position[1], draw.listener_spread)
                };
                let x = args.get(3).and_then(number_f64).unwrap_or(listener_x);
                let y = args.get(4).and_then(number_f64).unwrap_or(listener_y);
                let mut effective_volume = mixer_volume(volume);
                let mut pan = if has_pan {
                    args.get(5).and_then(number_f64).unwrap_or(0.0)
                } else {
                    0.0
                };
                if has_x || has_y {
                    let distance = ((x - listener_x).powi(2) + (y - listener_y).powi(2)).sqrt();
                    effective_volume *= (1.0 - distance / spread).max(0.0);
                    if !has_pan && spread > 0.0 {
                        pan = ((x - listener_x) / spread).clamp(-1.0, 1.0);
                    }
                }
                let position = if has_x || has_y {
                    Some([x, y, 0.0])
                } else {
                    None
                };
                let mut draw = state.borrow_mut();
                let channel = draw.audio_extra.playsample_ex(
                    &name,
                    extra_volume(effective_volume),
                    extra_pan(pan),
                    position,
                    loops as i32,
                );
                Ok(channel.map(|id| id - 1).unwrap_or(0))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "playmusic",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let loops = args
                    .get(1)
                    .and_then(|value| value.as_integer())
                    .unwrap_or(1);
                if !(0..=1_000_000).contains(&loops) {
                    return runtime("draw.playmusic: loops must be non-negative");
                }
                let loops = if loops == 0 { -1 } else { loops };
                let volume = args.get(2).and_then(number_f64).unwrap_or(255.0);
                let mut draw = state.borrow_mut();
                draw.audio_extra.musicvolume(extra_volume(volume));
                Ok(draw
                    .audio_extra
                    .playmusic_ex(&name, extra_volume(volume), 0.0, loops as i32))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "stopmusic",
            lua.create_function(move |_, ()| {
                state.borrow_mut().audio_extra.stopmusic();
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "musicpause",
            lua.create_function(move |_, pause: Option<bool>| {
                let mut draw = state.borrow_mut();
                let target = pause.unwrap_or_else(|| !draw.audio_extra.musicpaused());
                draw.audio_extra.musicpause(target);
                Ok(draw.audio_extra.musicpaused())
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "musicplaying",
            lua.create_function(move |_, ()| Ok(state.borrow().audio_extra.musicplaying()))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "musicvolume",
            lua.create_function(move |_, volume: Option<f64>| {
                let mut draw = state.borrow_mut();
                if let Some(volume) = volume {
                    draw.audio_extra.musicvolume(extra_volume(volume));
                }
                Ok(legacy_volume(draw.audio_extra.music_volume()))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mastervolume",
            lua.create_function(move |_, volume: Option<f64>| {
                let mut draw = state.borrow_mut();
                if let Some(volume) = volume {
                    draw.audio_extra.mastervolume(extra_volume(volume));
                    let gain = master_gain(draw.audio_extra.master_volume());
                    for player in &draw.players {
                        player.set_volume(gain);
                    }
                }
                Ok(legacy_volume(draw.audio_extra.master_volume()))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "channelvolume",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let channel = args
                    .first()
                    .and_then(|value| value.as_integer())
                    .unwrap_or(-1);
                if channel < 0 {
                    return runtime("draw.channelvolume: invalid channel");
                }
                let mut draw = state.borrow_mut();
                if let Some(volume) = args.get(1).and_then(number_f64) {
                    draw.audio_extra
                        .channelvolume(channel + 1, extra_volume(volume));
                }
                match draw.audio_extra.channel_volume(channel + 1) {
                    Some(volume) => Ok(legacy_volume(volume)),
                    None => Ok(0.0),
                }
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "channelpan",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let channel = args
                    .first()
                    .and_then(|value| value.as_integer())
                    .unwrap_or(-1);
                if channel < 0 {
                    return runtime("draw.channelpan: invalid channel");
                }
                let mut draw = state.borrow_mut();
                match args.get(1).and_then(number_f64) {
                    None => match draw.audio_extra.channel_pan(channel + 1) {
                        Some(pan) => Ok(Value::Number(legacy_pan(pan))),
                        None => Ok(Value::Nil),
                    },
                    Some(pan) => {
                        draw.audio_extra.channelpan(channel + 1, extra_pan(pan));
                        Ok(Value::Boolean(true))
                    }
                }
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "stopchannel",
            lua.create_function(move |_, channel: i64| {
                if channel < 0 {
                    return runtime("draw.stopchannel: invalid channel");
                }
                state.borrow_mut().audio_extra.stopchannel(channel + 1);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "listener",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let mut draw = state.borrow_mut();
                if !args.is_empty() && !matches!(args.first(), Some(Value::Nil)) {
                    let x = args.first().and_then(number_f64).unwrap_or(0.0);
                    let y = args.get(1).and_then(number_f64).unwrap_or(0.0);
                    let spread = args
                        .get(2)
                        .and_then(number_f64)
                        .unwrap_or(draw.listener_spread);
                    if !x.is_finite() || !y.is_finite() || !spread.is_finite() || spread <= 0.0 {
                        return runtime("draw.listener: invalid position or spread");
                    }
                    draw.listener_spread = spread;
                    draw.audio_extra.listener(x, y, 0.0);
                }
                let position = draw.audio_extra.listener_position();
                Ok(MultiValue::from_vec(vec![
                    Value::Number(position[0]),
                    Value::Number(position[1]),
                    Value::Number(draw.listener_spread),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mixerremove",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let mut draw = state.borrow_mut();
                Ok(draw.audio_extra.mixerremove(&name))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "mixercount",
            lua.create_function(move |_, ()| Ok(state.borrow().audio_extra.mixercount() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "play",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = String::from_lua(args.first().cloned().unwrap_or(Value::Nil), lua)?;
                let volume = args.get(1).and_then(number_f64).unwrap_or(100.0);
                let override_speed = args.get(2).and_then(number_f64);
                let wave = args
                    .get(3)
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .map(|text| text.to_owned())
                    .unwrap_or_else(|| "sine".to_string());
                let kind = state.borrow().audio_extra.assets().kind(&name);
                if kind.is_some() {
                    let mut draw = state.borrow_mut();
                    return Ok(draw
                        .audio_extra
                        .play(&name, extra_volume(volume), 0.0)
                        .is_some());
                }
                let (notes, speed) = {
                    let draw = state.borrow();
                    let notes =
                        draw.melodies.get(&name).cloned().ok_or_else(|| {
                            Error::RuntimeError(format!("unknown melody '{}'", name))
                        })?;
                    let speed = override_speed
                        .unwrap_or_else(|| draw.midi_speeds.get(&name).copied().unwrap_or(2.0));
                    (notes, speed.abs().max(0.01))
                };
                let mut draw = state.borrow_mut();
                if draw.audio.is_none() {
                    let Ok(mut sink) = DeviceSinkBuilder::open_default_sink() else {
                        return Ok(false);
                    };
                    sink.log_on_drop(false);
                    draw.audio = Some(sink);
                }
                let player = Player::connect_new(draw.audio.as_ref().unwrap().mixer());
                player.set_volume(master_gain(draw.audio_extra.master_volume()));
                let level = (volume / 255.0).clamp(0.0, 1.0) as f32;
                for note in notes {
                    let duration = Duration::from_secs_f32(note.beats / speed as f32);
                    append_note(&player, &wave, note.frequency, duration, level);
                }
                draw.players.retain(|player| !player.empty());
                draw.players.push(player);
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "stop",
            lua.create_function(move |_, ()| {
                let mut draw = state.borrow_mut();
                draw.players.clear();
                draw.audio_extra.stopall();
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "ttftext",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.len() < 4 {
                    return runtime("draw.ttftext expects x, y, font, text");
                }
                let x = number_f64(&args[0])
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| Error::RuntimeError("draw.ttftext expects numeric x".into()))?;
                let y = number_f64(&args[1])
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| Error::RuntimeError("draw.ttftext expects numeric y".into()))?;
                let font = {
                    let draw = state.borrow();
                    resolve_name(lua, &draw, args[2].clone())?
                };
                let text = String::from_lua(args[3].clone(), lua)?;
                let color = {
                    let draw = state.borrow();
                    match args.get(4) {
                        Some(value) => color_value(&draw, value.clone())?,
                        None => [1.0, 1.0, 1.0, 1.0],
                    }
                };
                let alpha = args
                    .get(5)
                    .and_then(number_f64)
                    .map(alpha_value)
                    .unwrap_or(1.0);
                let mut draw = state.borrow_mut();
                Ok(draw_ttf(&mut draw, &font, x, y, &text, color, alpha))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "ttfsize",
            lua.create_function(move |lua, (font, text): (Value, String)| {
                let name = {
                    let draw = state.borrow();
                    resolve_name(lua, &draw, font)?
                };
                let Some((width, height)) = ttf_metrics(&state.borrow(), &name, &text) else {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                };
                Ok(MultiValue::from_vec(vec![
                    Value::Number(width),
                    Value::Number(height),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "ttfremove",
            lua.create_function(move |lua, value: Value| {
                let name = {
                    let draw = state.borrow();
                    resolve_name(lua, &draw, value)?
                };
                let mut draw = state.borrow_mut();
                let removed = draw.ttf_fonts.remove(&name).is_some();
                draw.ttf_order.retain(|item| item != &name);
                draw.ids.retain(|_, stored| stored != &name);
                Ok(removed)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "ttfcount",
            lua.create_function(move |_, ()| Ok(state.borrow().ttf_fonts.len() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "drawtilemap",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let name = args
                    .first()
                    .and_then(|value| value.as_string())
                    .and_then(|text| text.to_str().ok())
                    .ok_or_else(|| Error::RuntimeError("draw.drawtilemap expects a name".into()))?
                    .to_string();
                let map = {
                    let draw = state.borrow();
                    draw.tilemaps.get(&name).cloned()
                };
                let Some(map) = map else {
                    return runtime(format!("draw.drawtilemap: '{}' is not defined", name));
                };
                let camera = state.borrow().camera;
                let cam_x = args.get(1).and_then(number_f64).unwrap_or(camera.0);
                let cam_y = args.get(2).and_then(number_f64).unwrap_or(camera.1);
                let size = map.size.max(1) as f64;
                let mut draw = state.borrow_mut();
                let (width, height) = (draw.width as f64, draw.height as f64);
                let first_col = (cam_x / size).floor().max(0.0) as usize;
                let first_row = (cam_y / size).floor().max(0.0) as usize;
                let last_col = (((cam_x + width - 1.0) / size).floor().max(0.0) as usize).min(
                    map.rows
                        .iter()
                        .map(Vec::len)
                        .max()
                        .unwrap_or(0)
                        .saturating_sub(1),
                );
                let last_row = (((cam_y + height - 1.0) / size).floor().max(0.0) as usize)
                    .min(map.rows.len().saturating_sub(1));
                for row in first_row..=last_row {
                    for col in first_col..=last_col {
                        let Some(tile) = map.rows.get(row).and_then(|row| row.get(col)).copied()
                        else {
                            continue;
                        };
                        if tile < 0 {
                            continue;
                        }
                        let Some(sprite_name) = map.tiles.get(tile as usize) else {
                            continue;
                        };
                        let Some(sprite) = draw.sprites.get(sprite_name).cloned() else {
                            continue;
                        };
                        let left = col as f64 * size - cam_x;
                        let top = row as f64 * size - cam_y;
                        for py in (top.floor() as i32)..((top + size).ceil() as i32) {
                            for px in (left.floor() as i32)..((left + size).ceil() as i32) {
                                let source_x =
                                    ((px as f64 - left) * sprite.width as f64 / size) as usize;
                                let source_y =
                                    ((py as f64 - top) * sprite.height as f64 / size) as usize;
                                let Some(index) = sprite
                                    .rows
                                    .get(source_y)
                                    .and_then(|row| row.get(source_x))
                                    .copied()
                                else {
                                    continue;
                                };
                                if let Some(color) = sprite.colors.get(index as usize).copied() {
                                    put_pixel(&mut draw, px, py, color);
                                }
                            }
                        }
                    }
                }
                Ok(true)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "saveimage",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.is_empty() || args.len() > 2 {
                    return runtime("draw.saveimage expects path, [source]");
                }
                let path = args[0]
                    .as_string()
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_string())
                    .ok_or_else(|| {
                        Error::RuntimeError("draw.saveimage: path must be a string".into())
                    })?;
                let mut draw = state.borrow_mut();
                restore_canvas(&mut draw);
                let image = if args.len() == 1 || matches!(args.get(1), Some(Value::Nil)) {
                    LoadedImage {
                        width: draw.width,
                        height: draw.height,
                        pixels: draw.frame.as_chunks::<4>().0.to_vec(),
                    }
                } else if let Some(source) = args
                    .get(1)
                    .and_then(|v| v.as_string())
                    .and_then(|s| s.to_str().ok())
                {
                    let source = source.to_string();
                    match source.to_ascii_lowercase().as_str() {
                        "screen" | "frame" | "window" => LoadedImage {
                            width: draw.width,
                            height: draw.height,
                            pixels: draw.frame.as_chunks::<4>().0.to_vec(),
                        },
                        _ => {
                            return runtime(format!("draw.saveimage: unknown source '{}'", source));
                        }
                    }
                } else if let Some(id) = args.get(1).and_then(|v| v.as_integer()) {
                    let id = id as usize;
                    let Some(canvas) = draw.canvases.get(id) else {
                        return runtime("draw.saveimage: unknown canvas id");
                    };
                    LoadedImage {
                        width: canvas.width,
                        height: canvas.height,
                        pixels: canvas.pixels.as_chunks::<4>().0.to_vec(),
                    }
                } else {
                    return runtime("draw.saveimage: source must be nil, 'screen', or canvas id");
                };
                Ok(save_image(&path, &image))
            })?,
        )?;
    }

    {
        table.set(
            "readfile",
            lua.create_function(move |lua, path: String| match std::fs::read(&path) {
                Ok(bytes) => Ok(Value::String(lua.create_string(bytes)?)),
                Err(_) => Ok(Value::Nil),
            })?,
        )?;
    }

    {
        table.set(
            "writefile",
            lua.create_function(move |_, (path, data): (String, mlua::LuaString)| {
                let bytes = data.as_bytes();
                Ok(std::fs::write(&path, bytes.as_ref()).is_ok())
            })?,
        )?;
    }

    {
        table.set(
            "exists",
            lua.create_function(move |_, path: String| Ok(std::path::Path::new(&path).exists()))?,
        )?;
    }

    {
        table.set(
            "listdir",
            lua.create_function(move |lua, path: Option<String>| {
                let path = path.unwrap_or_else(|| ".".to_string());
                let table = lua.create_table()?;
                let entries = std::fs::read_dir(&path).map_err(|err| {
                    Error::RuntimeError(format!("draw.listDir: cannot read '{}': {}", path, err))
                })?;
                let mut items = Vec::new();
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        items.push(name.to_string());
                    }
                }
                items.sort();
                for (index, name) in items.into_iter().enumerate() {
                    table.set(index + 1, name)?;
                }
                Ok(table)
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "camera",
            lua.create_function(move |_, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                let mut draw = state.borrow_mut();
                if let Some(x) = args.first().and_then(number_f64) {
                    draw.camera.0 = x;
                }
                if let Some(y) = args.get(1).and_then(number_f64) {
                    draw.camera.1 = y;
                }
                Ok(MultiValue::from_vec(vec![
                    Value::Number(draw.camera.0),
                    Value::Number(draw.camera.1),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "screentoworld",
            lua.create_function(move |_, (x, y): (f64, f64)| {
                let camera = state.borrow().camera;
                Ok(MultiValue::from_vec(vec![
                    Value::Number(x + camera.0),
                    Value::Number(y + camera.1),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tilemapremove",
            lua.create_function(move |_, name: String| {
                let mut draw = state.borrow_mut();
                if let Some(map) = draw.tilemaps.get(&name).cloned() {
                    for id in map.body_ids {
                        draw.physics.remove_body(id);
                    }
                }
                Ok(draw.tilemaps.remove(&name))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "tilemapcount",
            lua.create_function(move |_, ()| Ok(state.borrow().tilemaps.count() as i64))?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "collision",
            lua.create_function(move |lua, (a, b): (Value, Value)| {
                let (a, b) = {
                    let draw = state.borrow();
                    (
                        parse_legacy_shape(lua, &draw, a)?,
                        parse_legacy_shape(lua, &draw, b)?,
                    )
                };
                Ok(shapes_overlap(&a, &b))
            })?,
        )?;
    }

    {
        let state = state.clone();
        table.set(
            "contactangle",
            lua.create_function(move |lua, (a, b, old_b): (Value, Value, Value)| {
                let (a, b, old) = {
                    let draw = state.borrow();
                    (
                        parse_legacy_shape(lua, &draw, a)?,
                        parse_legacy_shape(lua, &draw, b)?,
                        parse_legacy_shape(lua, &draw, old_b)?,
                    )
                };
                if !legacy_shapes_same_kind(&b, &old) {
                    return runtime("draw.contactangle: b and old_b must describe the same shape");
                }
                let current = if shapes_overlap(&a, &old) {
                    old
                } else {
                    let mut lo = 0.0;
                    let mut hi = 1.0;
                    let mut found = false;
                    for step in 0..=16 {
                        let t = step as f64 / 16.0;
                        let Some(candidate) = interpolate_legacy_shape(&old, &b, t) else {
                            return runtime(
                                "draw.contactangle: b and old_b must describe the same shape",
                            );
                        };
                        if !shapes_overlap(&a, &candidate) {
                            continue;
                        }
                        lo = if step > 0 {
                            (step - 1) as f64 / 16.0
                        } else {
                            0.0
                        };
                        hi = t;
                        found = true;
                        break;
                    }
                    if !found {
                        return Ok(MultiValue::from_vec(vec![Value::Nil]));
                    }
                    for _ in 0..16 {
                        let t = (lo + hi) * 0.5;
                        let Some(candidate) = interpolate_legacy_shape(&old, &b, t) else {
                            return runtime(
                                "draw.contactangle: b and old_b must describe the same shape",
                            );
                        };
                        if shapes_overlap(&a, &candidate) {
                            hi = t;
                        } else {
                            lo = t;
                        }
                    }
                    let Some(current) = interpolate_legacy_shape(&old, &b, hi) else {
                        return runtime(
                            "draw.contactangle: b and old_b must describe the same shape",
                        );
                    };
                    current
                };
                if !shapes_overlap(&a, &current) {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                }
                let point = contact_point(&a, &current);
                let Some(angle) = legacy_surface_angle(&a, point, current.center) else {
                    return Ok(MultiValue::from_vec(vec![Value::Nil]));
                };
                Ok(MultiValue::from_vec(vec![
                    Value::Number(angle),
                    Value::Number(point.0.round()),
                    Value::Number(point.1.round()),
                ]))
            })?,
        )?;
    }

    {
        let state = state.clone();
        let legacy_line: Function = table.get("line")?;
        let line_table = lua.create_table()?;
        let line_meta = lua.create_table()?;
        let call_line = primitive_immediate(lua, &state, PrimitiveKind::LineSegment)?;
        line_meta.set(
            "__call",
            lua.create_function(move |_, args: MultiValue| {
                let args: Vec<Value> = args.into_iter().skip(1).collect();
                call_line.call::<Value>(MultiValue::from_vec(args))
            })?,
        )?;
        line_table.set_metatable(Some(line_meta))?;
        primitive_register_line(lua, &state, &line_table, true)?;
        table.set("line", line_table)?;

        let fill_table = lua.create_table()?;
        primitive_register_fill(lua, &state, &fill_table, true)?;
        table.set("fill", fill_table)?;

        let new_table = lua.create_table()?;
        let new_fill = lua.create_table()?;
        primitive_register_fill(lua, &state, &new_fill, false)?;
        new_table.set("fill", new_fill)?;
        let new_line = lua.create_table()?;
        primitive_register_line(lua, &state, &new_line, false)?;
        new_table.set("line", new_line)?;
        new_table.set(
            "segment",
            primitive_object(lua, &state, PrimitiveKind::LineSegment)?,
        )?;
        new_table.set("text", primitive_object(lua, &state, PrimitiveKind::Text)?)?;
        new_table.set(
            "sprite",
            primitive_object(lua, &state, PrimitiveKind::Sprite)?,
        )?;
        table.set("new", new_table)?;

        table.set(
            "rect",
            primitive_immediate(lua, &state, PrimitiveKind::FillRect)?,
        )?;
        table.set(
            "circle",
            primitive_immediate(lua, &state, PrimitiveKind::FillCircle)?,
        )?;
        table.set(
            "ellipse",
            primitive_immediate(lua, &state, PrimitiveKind::FillEllipse)?,
        )?;
        table.set(
            "triangle",
            primitive_immediate(lua, &state, PrimitiveKind::FillTriangle)?,
        )?;
        table.set(
            "polygon",
            primitive_immediate(lua, &state, PrimitiveKind::FillPolygon)?,
        )?;
        table.set(
            "roundRect",
            primitive_immediate(lua, &state, PrimitiveKind::FillRoundRect)?,
        )?;
        table.set(
            "gradient",
            primitive_immediate(lua, &state, PrimitiveKind::FillGradient)?,
        )?;
        table.set(
            "arc",
            primitive_immediate(lua, &state, PrimitiveKind::LineArc)?,
        )?;
        table.set(
            "text",
            primitive_immediate(lua, &state, PrimitiveKind::Text)?,
        )?;
        table.set(
            "sprite",
            primitive_immediate(lua, &state, PrimitiveKind::Sprite)?,
        )?;
        table.set("square", Value::Nil)?;
        table.set("roundrect", Value::Nil)?;
        let _ = legacy_line;

        table.set(
            "massive",
            lua.create_function(move |lua, input: Table| massive_build(lua, input))?,
        )?;

        let legacy_draw: Function = table.get("draw")?;
        let draw_state = state.clone();
        table.set(
            "draw",
            lua.create_function(move |lua, args: Variadic<Value>| {
                let args: Vec<Value> = args.into_iter().collect();
                if args.is_empty() {
                    return runtime(
                        "draw.draw expects an object, array, massive, or sprite arguments",
                    );
                }
                if let Some(table) = args[0].as_table() {
                    let massive: Value = table.get("__massive")?;
                    let primitive: Value = table.get("__primitive")?;
                    let first_primitive = table
                        .raw_get::<Value>(1)
                        .ok()
                        .and_then(|value| value.as_table().cloned())
                        .map(|value| value.get::<Value>("__primitive"))
                        .transpose()?
                        .is_some_and(|value| !value.is_nil());
                    if massive.as_boolean() == Some(true) || !primitive.is_nil() || first_primitive
                    {
                        let selection = args.get(1).cloned().unwrap_or(Value::Nil);
                        return Ok(Value::Integer(draw_primitive_value(
                            lua,
                            &draw_state,
                            args[0].clone(),
                            Some(selection),
                        )? as i64));
                    }
                }
                legacy_draw.call::<Value>(MultiValue::from_vec(args))
            })?,
        )?;
    }

    {
        let state = state.clone();
        let legacy_term: Function = table.get("term")?;
        let legacy_clear: Function = table.get("termclear")?;
        let legacy_write: Function = table.get("write")?;
        let legacy_read: Function = table.get("read")?;
        let legacy_gradient: Function = table.get("termgradient")?;
        let legacy_physics: Function = table.get("termphysics")?;
        let term = lua.create_table()?;
        term.set("open", legacy_term.clone())?;
        term.set(
            "close",
            lua.create_function(move |_, ()| legacy_term.call::<Value>(()))?,
        )?;
        term.set("clear", legacy_clear)?;
        term.set("write", legacy_write)?;
        term.set("read", legacy_read)?;
        term.set("gradient", legacy_gradient)?;
        term.set("physics", legacy_physics)?;
        table.set("term", term)?;
        for name in ["termclear", "write", "read", "termgradient", "termphysics"] {
            table.set(name, Value::Nil)?;
        }
        let _ = state;
    }

    {
        let state = state.clone();
        let legacy_shader: Function = table.get("shader")?;
        let legacy_source: Function = table.get("shadersource")?;
        let legacy_param: Function = table.get("shaderparam")?;
        let legacy_params: Function = table.get("shaderparams")?;
        let legacy_remove: Function = table.get("shaderremove")?;
        let legacy_use: Function = table.get("setshader")?;
        let legacy_postfx: Function = table.get("postfx")?;
        let legacy_postfx_count: Function = table.get("postfxcount")?;
        let legacy_count: Function = table.get("shadercount")?;
        let shader = lua.create_table()?;
        let source_new = legacy_source.clone();
        let param_new = legacy_param.clone();
        let params_new = legacy_params.clone();
        let remove_new = legacy_remove.clone();
        let use_new = legacy_use.clone();
        let new_shader = lua.create_function(move |lua, args: MultiValue| {
            if args.is_empty() {
                return runtime("draw.shader.new expects name, source");
            }
            let name = String::from_lua(args.front().cloned().unwrap_or(Value::Nil), lua)?;
            legacy_shader.call::<Value>(args)?;
            let handle = ShaderHandle {
                name,
                source: source_new.clone(),
                set_param: param_new.clone(),
                set_params: params_new.clone(),
                remove: remove_new.clone(),
                use_fn: use_new.clone(),
            };
            Ok(Value::UserData(lua.create_userdata(handle)?))
        })?;
        shader.set("new", new_shader)?;
        let source_get = legacy_source.clone();
        let param_get = legacy_param.clone();
        let params_get = legacy_params.clone();
        let remove_get = legacy_remove.clone();
        let use_get = legacy_use.clone();
        shader.set(
            "get",
            lua.create_function(move |lua, name: String| {
                let handle = ShaderHandle {
                    name: name.clone(),
                    source: source_get.clone(),
                    set_param: param_get.clone(),
                    set_params: params_get.clone(),
                    remove: remove_get.clone(),
                    use_fn: use_get.clone(),
                };
                if state.borrow().shaders.contains_key(&name) {
                    Ok(Value::UserData(lua.create_userdata(handle)?))
                } else {
                    Ok(Value::Nil)
                }
            })?,
        )?;
        shader.set("source", legacy_source)?;
        shader.set("param", legacy_param)?;
        shader.set("params", legacy_params)?;
        shader.set("remove", legacy_remove)?;
        shader.set("use", legacy_use)?;
        shader.set("postFx", legacy_postfx)?;
        shader.set("postFxCount", legacy_postfx_count)?;
        shader.set("count", legacy_count)?;
        table.set("shader", shader)?;
        for name in [
            "setshader",
            "postfx",
            "postfxcount",
            "shaderparam",
            "shaderparams",
            "shaderremove",
            "shadercount",
            "shadersource",
        ] {
            table.set(name, Value::Nil)?;
        }
    }

    {
        let state = state.clone();
        let physics = lua.create_table()?;
        let mappings = [
            ("world", "physicsworld"),
            ("clear", "physicsclear"),
            ("step", "physicsstep"),
            ("draw", "physicsdraw"),
            ("contacts", "physicscontacts"),
            ("callback", "physicscallback"),
            ("joint", "physicsjoint"),
            ("jointRemove", "physicsjointremove"),
            ("raycast", "physicsraycast"),
            ("bodyCount", "physicsbodycount"),
            ("jointCount", "physicsjointcount"),
        ];
        for (new_name, old_name) in mappings {
            if let Ok(function) = table.get::<Function>(old_name) {
                if new_name == "contacts" {
                    let state = state.clone();
                    physics.set(
                        new_name,
                        lua.create_function(move |lua, ()| {
                            let contacts = function.call::<Table>(())?;
                            let result = lua.create_table()?;
                            for contact in contacts.sequence_values::<Table>() {
                                let contact = contact?;
                                let a: i64 = contact.get("a")?;
                                let b: i64 = contact.get("b")?;
                                contact.set("a", body_userdata(lua, &state, a as usize)?)?;
                                contact.set("b", body_userdata(lua, &state, b as usize)?)?;
                                result.raw_push(contact)?;
                            }
                            Ok(result)
                        })?,
                    )?;
                } else if new_name == "draw" {
                    let state = state.clone();
                    physics.set(
                        new_name,
                        lua.create_function(move |_, args: MultiValue| {
                            let result = function.call::<MultiValue>(args)?;
                            draw_physics_effects(&mut state.borrow_mut());
                            Ok(result)
                        })?,
                    )?;
                } else if new_name == "raycast" {
                    let state = state.clone();
                    physics.set(
                        new_name,
                        lua.create_function(move |lua, args: MultiValue| {
                            let mut values = function.call::<MultiValue>(args)?;
                            if let Some(first) = values.get_mut(0)
                                && let Some(id) = first.as_integer()
                            {
                                *first = body_userdata(lua, &state, id as usize)?;
                            }
                            Ok(values)
                        })?,
                    )?;
                } else {
                    physics.set(new_name, function)?;
                }
            }
        }
        if let Ok(function) = table.get::<Function>("physicsbody") {
            let state = state.clone();
            physics.set(
                "body",
                lua.create_function(move |lua, args: MultiValue| {
                    let value = function.call::<Value>(args)?;
                    let id = value.as_integer().ok_or_else(|| {
                        Error::RuntimeError("physics.body: expected a body id".into())
                    })?;
                    body_userdata(lua, &state, id as usize)
                })?,
            )?;
        }
        if let Ok(world) = physics.get::<Function>("world") {
            physics.set("gravity", world)?;
        }
        {
            let base = state.clone();

            let state_circle = base.clone();
            physics.set(
                "circle",
                lua.create_function(move |lua, args: MultiValue| {
                    let args: Vec<Value> = args.into_iter().collect();
                    let options = lua.create_table()?;
                    if args.len() == 1 && args[0].as_table().is_some() {
                        merge_physics_options(&options, Some(args[0].clone()), "physics.circle")?;
                    } else {
                        if args.len() > 4 {
                            return runtime("physics.circle: expected (x, y, radius[, options])");
                        }
                        merge_physics_options(&options, args.get(3).cloned(), "physics.circle")?;
                        options.set("x", positional_number(args.first(), "physics.circle: x")?)?;
                        options.set("y", positional_number(args.get(1), "physics.circle: y")?)?;
                        options.set(
                            "radius",
                            positional_number(args.get(2), "physics.circle: radius")?,
                        )?;
                    }
                    spawn_shaped_body(lua, &state_circle, "circle", options)
                })?,
            )?;

            let state_box = base.clone();
            let box_function = lua.create_function(move |lua, args: MultiValue| {
                let args: Vec<Value> = args.into_iter().collect();
                let options = lua.create_table()?;
                if args.len() == 1 && args[0].as_table().is_some() {
                    merge_physics_options(&options, Some(args[0].clone()), "physics.box")?;
                } else {
                    if args.len() > 5 {
                        return runtime("physics.box: expected (x, y, width, height[, options])");
                    }
                    merge_physics_options(&options, args.get(4).cloned(), "physics.box")?;
                    options.set("x", positional_number(args.first(), "physics.box: x")?)?;
                    options.set("y", positional_number(args.get(1), "physics.box: y")?)?;
                    options.set(
                        "width",
                        positional_number(args.get(2), "physics.box: width")?,
                    )?;
                    options.set(
                        "height",
                        positional_number(args.get(3), "physics.box: height")?,
                    )?;
                }
                spawn_shaped_body(lua, &state_box, "box", options)
            })?;
            physics.set("box", box_function.clone())?;
            physics.set("rect", box_function.clone())?;
            physics.set("rectangle", box_function)?;

            let state_capsule = base.clone();
            physics.set(
                "capsule",
                lua.create_function(move |lua, args: MultiValue| {
                    let args: Vec<Value> = args.into_iter().collect();
                    let options = lua.create_table()?;
                    if args.len() == 1 && args[0].as_table().is_some() {
                        merge_physics_options(&options, Some(args[0].clone()), "physics.capsule")?;
                    } else {
                        if args.len() > 5 {
                            return runtime(
                                "physics.capsule: expected (x, y, radius, height[, options])",
                            );
                        }
                        merge_physics_options(&options, args.get(4).cloned(), "physics.capsule")?;
                        options.set("x", positional_number(args.first(), "physics.capsule: x")?)?;
                        options.set("y", positional_number(args.get(1), "physics.capsule: y")?)?;
                        options.set(
                            "radius",
                            positional_number(args.get(2), "physics.capsule: radius")?,
                        )?;
                        options.set(
                            "height",
                            positional_number(args.get(3), "physics.capsule: height")?,
                        )?;
                    }
                    spawn_shaped_body(lua, &state_capsule, "capsule", options)
                })?,
            )?;

            let state_polygon = base.clone();
            let polygon_function = lua.create_function(move |lua, args: MultiValue| {
                let args: Vec<Value> = args.into_iter().collect();
                let options = lua.create_table()?;
                if args.len() == 1 {
                    let spec = args[0].as_table().ok_or_else(|| {
                        Error::RuntimeError("physics.polygon: expected a table".into())
                    })?;
                    let points: Value = spec.raw_get("points")?;
                    if matches!(points, Value::Nil) && spec.raw_len() > 0 {
                        options.set("points", args[0].clone())?;
                    } else {
                        copy_table_entries(&options, spec)?;
                    }
                } else if args.len() == 2 {
                    let points = args[0].as_table().ok_or_else(|| {
                        Error::RuntimeError("physics.polygon: points must be a table".into())
                    })?;
                    merge_physics_options(
                        &options,
                        Some(args[1].clone()),
                        "physics.polygon",
                    )?;
                    options.set("points", Value::Table(points.clone()))?;
                } else {
                    if args.len() > 4 {
                        return runtime(
                            "physics.polygon: expected (x, y, points[, options]) or (points[, options])",
                        );
                    }
                    merge_physics_options(
                        &options,
                        args.get(3).cloned(),
                        "physics.polygon",
                    )?;
                    options.set(
                        "x",
                        positional_number(args.first(), "physics.polygon: x")?,
                    )?;
                    options.set(
                        "y",
                        positional_number(args.get(1), "physics.polygon: y")?,
                    )?;
                    let points = args[2].as_table().ok_or_else(|| {
                        Error::RuntimeError("physics.polygon: points must be a table".into())
                    })?;
                    options.set("points", Value::Table(points.clone()))?;
                }
                spawn_shaped_body(lua, &state_polygon, "polygon", options)
            })?;
            physics.set("polygon", polygon_function.clone())?;
            physics.set("poly", polygon_function)?;

            let state_edge = base;
            let edge_function = lua.create_function(move |lua, args: MultiValue| {
                let args: Vec<Value> = args.into_iter().collect();
                let options = lua.create_table()?;
                if args.len() == 1 && args[0].as_table().is_some() {
                    let spec = args[0].as_table().expect("checked above");
                    let points: Value = spec.raw_get("points")?;
                    copy_table_entries(&options, spec)?;
                    if matches!(points, Value::Nil) {
                        let x1: Value = spec.raw_get("x1")?;
                        let y1: Value = spec.raw_get("y1")?;
                        let x2: Value = spec.raw_get("x2")?;
                        let y2: Value = spec.raw_get("y2")?;
                        let x1 = positional_number(Some(&x1), "physics.edge: x1")?;
                        let y1 = positional_number(Some(&y1), "physics.edge: y1")?;
                        let x2 = positional_number(Some(&x2), "physics.edge: x2")?;
                        let y2 = positional_number(Some(&y2), "physics.edge: y2")?;
                        let cx = (x1 + x2) * 0.5;
                        let cy = (y1 + y2) * 0.5;
                        let points = lua.create_table()?;
                        points.raw_push(x1 - cx)?;
                        points.raw_push(y1 - cy)?;
                        points.raw_push(x2 - cx)?;
                        points.raw_push(y2 - cy)?;
                        options.set("x", cx)?;
                        options.set("y", cy)?;
                        options.set("points", points)?;
                    }
                } else {
                    if args.len() > 5 {
                        return runtime("physics.edge: expected (x1, y1, x2, y2[, options])");
                    }
                    merge_physics_options(&options, args.get(4).cloned(), "physics.edge")?;
                    let x1 = positional_number(args.first(), "physics.edge: x1")?;
                    let y1 = positional_number(args.get(1), "physics.edge: y1")?;
                    let x2 = positional_number(args.get(2), "physics.edge: x2")?;
                    let y2 = positional_number(args.get(3), "physics.edge: y2")?;
                    let cx = (x1 + x2) * 0.5;
                    let cy = (y1 + y2) * 0.5;
                    let points = lua.create_table()?;
                    points.raw_push(x1 - cx)?;
                    points.raw_push(y1 - cy)?;
                    points.raw_push(x2 - cx)?;
                    points.raw_push(y2 - cy)?;
                    options.set("x", cx)?;
                    options.set("y", cy)?;
                    options.set("points", points)?;
                }
                spawn_shaped_body(lua, &state_edge, "edge", options)
            })?;
            physics.set("edge", edge_function.clone())?;
            physics.set("line", edge_function.clone())?;
            physics.set("segment", edge_function)?;
        }
        {
            let base = state.clone();
            let state = base.clone();
            physics.set(
                "field",
                lua.create_function(move |lua, spec: Value| {
                    let (mut field, custom_fn) = parse_physics_field(spec)?;
                    let mut draw = state.borrow_mut();
                    if let Some(callback) = custom_fn {
                        field.fn_id = draw.physics.add_custom_field_fn(callback);
                    }
                    let id = draw
                        .physics
                        .add_field(field)
                        .ok_or_else(|| Error::RuntimeError("physics field limit reached".into()))?;
                    drop(draw);
                    field_userdata(lua, &state, id)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "fieldRemove",
                lua.create_function(move |_, value: Value| {
                    let id = field_id(value)?;
                    Ok(state.borrow_mut().physics.remove_field(id))
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "fieldCount",
                lua.create_function(move |_, ()| Ok(state.borrow().physics.field_count() as i64))?,
            )?;
            let state = base.clone();
            physics.set(
                "fieldClear",
                lua.create_function(move |_, ()| {
                    state.borrow_mut().physics.clear_fields();
                    Ok(true)
                })?,
            )?;
        }
        {
            let base = state.clone();
            let state = base.clone();
            physics.set(
                "applyTorque",
                lua.create_function(move |_, (body, torque): (Value, f64)| {
                    let id = body_id(body)?;
                    let mut draw = state.borrow_mut();
                    let torque = finite_number(torque, "torque must be finite")?;
                    if !draw.physics.apply_torque(id, torque) {
                        return runtime(format!("physics.applyTorque: body {} is not defined", id));
                    }
                    Ok(true)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "applyAngularImpulse",
                lua.create_function(move |_, (body, impulse): (Value, f64)| {
                    let id = body_id(body)?;
                    let mut draw = state.borrow_mut();
                    let impulse = finite_number(impulse, "angular impulse must be finite")?;
                    if !draw.physics.apply_torque_impulse(id, impulse) {
                        return runtime(format!(
                            "physics.applyAngularImpulse: body {} is not defined",
                            id
                        ));
                    }
                    Ok(true)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "applyForceAt",
                lua.create_function(
                    move |_, (body, fx, fy, px, py): (Value, f64, f64, f64, f64)| {
                        let id = body_id(body)?;
                        let mut draw = state.borrow_mut();
                        let fx = finite_number(fx, "fx must be finite")?;
                        let fy = finite_number(fy, "fy must be finite")?;
                        let px = finite_number(px, "px must be finite")?;
                        let py = finite_number(py, "py must be finite")?;
                        if !draw.physics.apply_force_at(id, fx, fy, px, py) {
                            return runtime(format!(
                                "physics.applyForceAt: body {} is not defined",
                                id
                            ));
                        }
                        Ok(true)
                    },
                )?,
            )?;
            let state = base.clone();
            physics.set(
                "applyImpulseAt",
                lua.create_function(
                    move |_, (body, ix, iy, px, py): (Value, f64, f64, f64, f64)| {
                        let id = body_id(body)?;
                        let mut draw = state.borrow_mut();
                        let ix = finite_number(ix, "ix must be finite")?;
                        let iy = finite_number(iy, "iy must be finite")?;
                        let px = finite_number(px, "px must be finite")?;
                        let py = finite_number(py, "py must be finite")?;
                        if !draw.physics.apply_impulse_at(id, ix, iy, px, py) {
                            return runtime(format!(
                                "physics.applyImpulseAt: body {} is not defined",
                                id
                            ));
                        }
                        Ok(true)
                    },
                )?,
            )?;
            let state = base.clone();
            physics.set(
                "gravityScale",
                lua.create_function(move |_, (body, scale): (Value, Option<f64>)| {
                    let id = body_id(body)?;
                    let mut draw = state.borrow_mut();
                    if let Some(scale) = scale {
                        let scale = finite_number(scale, "gravity scale must be finite")?;
                        if scale.abs() > 1000.0 {
                            return runtime("gravity scale must be within -1000..1000");
                        }
                        if !draw.physics.set_gravity_scale(id, scale) {
                            return runtime(format!(
                                "physics.gravityScale: body {} is not defined",
                                id
                            ));
                        }
                    }
                    draw.physics
                        .body(id)
                        .map(|body| body.gravity_scale)
                        .ok_or_else(|| {
                            Error::RuntimeError(format!(
                                "physics.gravityScale: body {} is not defined",
                                id
                            ))
                        })
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "wake",
                lua.create_function(move |_, body: Value| {
                    let id = body_id(body)?;
                    state.borrow_mut().physics.wake(id);
                    Ok(true)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "sleeping",
                lua.create_function(move |_, enabled: Option<bool>| {
                    let mut draw = state.borrow_mut();
                    if let Some(enabled) = enabled {
                        draw.physics.set_sleep_enabled(enabled);
                    }
                    Ok(draw.physics.sleep_enabled)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "stats",
                lua.create_function(move |lua, ()| {
                    let stats = state.borrow().physics.stats();
                    let table = lua.create_table()?;
                    table.set("bodies", stats.bodies)?;
                    table.set("activeBodies", stats.active_bodies)?;
                    table.set("sleepingBodies", stats.sleeping_bodies)?;
                    table.set("colliders", stats.colliders)?;
                    table.set("joints", stats.joints)?;
                    table.set("fields", stats.fields)?;
                    table.set("softBodies", stats.soft_bodies)?;
                    table.set("particles", stats.particles)?;
                    table.set("particleSystems", stats.particle_systems)?;
                    table.set("particlesMs", stats.particles_ms)?;
                    table.set("contacts", stats.contacts)?;
                    table.set("arcs", stats.arcs)?;
                    table.set("emPairs", stats.em_pairs)?;
                    table.set("emArcs", stats.em_arcs)?;
                    table.set("effects", stats.effects)?;
                    table.set("stepMs", stats.step_ms)?;
                    table.set("emMs", stats.em_ms)?;
                    table.set("syncMs", stats.sync_ms)?;
                    table.set("contactsMs", stats.contacts_ms)?;
                    Ok(table)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "ccd",
                lua.create_function(move |_, (body, enabled): (Value, Option<bool>)| {
                    let id = body_id(body)?;
                    let mut draw = state.borrow_mut();
                    if let Some(enabled) = enabled
                        && !draw.physics.set_ccd(id, enabled)
                    {
                        return runtime(format!("physics.ccd: body {} is not defined", id));
                    }
                    draw.physics.body(id).map(|body| body.ccd).ok_or_else(|| {
                        Error::RuntimeError(format!("physics.ccd: body {} is not defined", id))
                    })
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "sensor",
                lua.create_function(move |_, (body, enabled): (Value, Option<bool>)| {
                    let id = body_id(body)?;
                    let mut draw = state.borrow_mut();
                    if let Some(enabled) = enabled
                        && !draw.physics.set_sensor(id, enabled)
                    {
                        return runtime(format!("physics.sensor: body {} is not defined", id));
                    }
                    draw.physics
                        .body(id)
                        .map(|body| body.sensor)
                        .ok_or_else(|| {
                            Error::RuntimeError(format!(
                                "physics.sensor: body {} is not defined",
                                id
                            ))
                        })
                })?,
            )?;
            for (name, get, finite, range) in [
                (
                    "linearDamping",
                    (|body: &Body| body.linear_damping) as fn(&Body) -> f64,
                    "linear damping must be finite",
                    "linear damping must be within 0..1e9",
                ),
                (
                    "angularDamping",
                    (|body: &Body| body.angular_damping) as fn(&Body) -> f64,
                    "angular damping must be finite",
                    "angular damping must be within 0..1e9",
                ),
                (
                    "friction",
                    (|body: &Body| body.friction) as fn(&Body) -> f64,
                    "friction must be finite",
                    "friction must be within 0..1e9",
                ),
                (
                    "restitution",
                    (|body: &Body| body.restitution) as fn(&Body) -> f64,
                    "restitution must be finite",
                    "restitution must be within 0..1",
                ),
            ] {
                let state = base.clone();
                physics.set(
                    name,
                    lua.create_function(move |_, (body, value): (Value, Option<f64>)| {
                        let id = body_id(body)?;
                        let mut draw = state.borrow_mut();
                        if let Some(value) = value {
                            let value = finite_number(value, finite)?;
                            let max = if name == "restitution" {
                                1.0
                            } else {
                                1_000_000_000.0
                            };
                            if !(0.0..=max).contains(&value) {
                                return runtime(range);
                            }
                            let applied = match name {
                                "linearDamping" => draw.physics.set_linear_damping(id, value),
                                "angularDamping" => draw.physics.set_angular_damping(id, value),
                                "friction" => draw.physics.set_friction(id, value),
                                _ => draw.physics.set_restitution(id, value),
                            };
                            if !applied {
                                return runtime(format!(
                                    "physics.{}: body {} is not defined",
                                    name, id
                                ));
                            }
                        }
                        draw.physics.body(id).map(get).ok_or_else(|| {
                            Error::RuntimeError(format!(
                                "physics.{}: body {} is not defined",
                                name, id
                            ))
                        })
                    })?,
                )?;
            }
            for (name, get, set) in [
                (
                    "charge",
                    (|body: &Body| body.charge) as fn(&Body) -> f64,
                    "charge must be finite",
                ),
                (
                    "resistance",
                    (|body: &Body| body.resistance) as fn(&Body) -> f64,
                    "resistance must be finite",
                ),
                (
                    "pole",
                    (|body: &Body| body.pole) as fn(&Body) -> f64,
                    "magnetic pole must be finite",
                ),
            ] {
                let state = base.clone();
                physics.set(
                    name,
                    lua.create_function(move |_, (body, value): (Value, Option<f64>)| {
                        let id = body_id(body)?;
                        let mut draw = state.borrow_mut();
                        if let Some(value) = value {
                            let value = finite_number(value, set)?;
                            let applied = match name {
                                "charge" => {
                                    if value.abs() > 1_000_000_000_000.0 {
                                        return runtime("charge must be within -1e12..1e12");
                                    }
                                    draw.physics.set_charge(id, value)
                                }
                                "resistance" => {
                                    if !(0.0..=1_000_000_000_000.0).contains(&value) {
                                        return runtime("resistance must be within 0..1e12");
                                    }
                                    draw.physics.set_resistance(id, value)
                                }
                                _ => {
                                    if value.abs() > 1_000_000_000_000.0 {
                                        return runtime("magnetic pole must be within -1e12..1e12");
                                    }
                                    draw.physics.set_pole(id, value)
                                }
                            };
                            if !applied {
                                return runtime(format!(
                                    "physics.{}: body {} is not defined",
                                    name, id
                                ));
                            }
                        }
                        draw.physics.body(id).map(get).ok_or_else(|| {
                            Error::RuntimeError(format!(
                                "physics.{}: body {} is not defined",
                                name, id
                            ))
                        })
                    })?,
                )?;
            }
            let state = base.clone();
            physics.set(
                "breakdown",
                lua.create_function(move |_, value: Option<f64>| {
                    let mut draw = state.borrow_mut();
                    if let Some(value) = value {
                        let value = finite_number(value, "breakdown must be finite")?;
                        if !(0.0..=1_000_000_000_000.0).contains(&value) {
                            return runtime("breakdown must be within 0..1e12");
                        }
                        draw.physics.breakdown = value;
                    }
                    Ok(draw.physics.breakdown)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "limits",
                lua.create_function(move |_, args: MultiValue| {
                    let mut draw = state.borrow_mut();
                    if args.is_empty() {
                        let (bodies, particles, effects) = draw.physics.limits();
                        return Ok(MultiValue::from_vec(vec![
                            Value::Integer(bodies.min(i64::MAX as usize) as i64),
                            Value::Integer(particles.min(i64::MAX as usize) as i64),
                            Value::Integer(effects.min(i64::MAX as usize) as i64),
                        ]));
                    }
                    let (mut bodies, mut particles, mut effects) = draw.physics.limits();
                    if let Some(table) = args.front().and_then(Value::as_table) {
                        if let Some(v) = table.get::<Option<i64>>("bodies")? {
                            bodies = v.max(1) as usize;
                        }
                        if let Some(v) = table.get::<Option<i64>>("particles")? {
                            particles = v.max(1) as usize;
                        }
                        if let Some(v) = table.get::<Option<i64>>("effects")? {
                            effects = v.max(1) as usize;
                        }
                        if let Some(v) = table.get::<Option<i64>>("maxBodies")? {
                            bodies = v.max(1) as usize;
                        }
                        if let Some(v) = table.get::<Option<i64>>("maxParticles")? {
                            particles = v.max(1) as usize;
                        }
                        if let Some(v) = table.get::<Option<i64>>("maxEffects")? {
                            effects = v.max(1) as usize;
                        }
                    } else {
                        if let Some(v) = args.front().and_then(number_f64) {
                            bodies = (v as i64).max(1) as usize;
                        }
                        if let Some(v) = args.get(1).and_then(number_f64) {
                            particles = (v as i64).max(1) as usize;
                        }
                        if let Some(v) = args.get(2).and_then(number_f64) {
                            effects = (v as i64).max(1) as usize;
                        }
                    }
                    draw.physics.set_limits(bodies, particles, effects);
                    let (bodies, particles, effects) = draw.physics.limits();
                    Ok(MultiValue::from_vec(vec![
                        Value::Integer(bodies.min(i64::MAX as usize) as i64),
                        Value::Integer(particles.min(i64::MAX as usize) as i64),
                        Value::Integer(effects.min(i64::MAX as usize) as i64),
                    ]))
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "gc",
                lua.create_function(move |_, ()| {
                    let (systems, particles, effects) = state.borrow_mut().physics.gc();
                    Ok((systems as i64, particles as i64, effects as i64))
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "prune",
                lua.create_function(move |_, ()| {
                    Ok(state.borrow_mut().physics.prune_particles() as i64)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "effectsClear",
                lua.create_function(move |_, ()| {
                    state.borrow_mut().physics.effects.clear();
                    Ok(true)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "arcs",
                lua.create_function(move |lua, ()| {
                    let arcs = state.borrow().physics.arcs.clone();
                    let result = lua.create_table()?;
                    for arc in arcs {
                        let table = lua.create_table()?;
                        table.set("a", body_userdata(lua, &state, arc.a)?)?;
                        table.set("b", body_userdata(lua, &state, arc.b)?)?;
                        table.set("x1", arc.x1)?;
                        table.set("y1", arc.y1)?;
                        table.set("x2", arc.x2)?;
                        table.set("y2", arc.y2)?;
                        table.set("current", arc.current)?;
                        table.set("voltage", arc.voltage)?;
                        table.set("resistance", arc.resistance)?;
                        result.raw_push(table)?;
                    }
                    Ok(result)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "bounds",
                lua.create_function(move |_, args: MultiValue| {
                    let mut draw = state.borrow_mut();
                    if args.is_empty() {
                        if let Some((min_x, min_y, max_x, max_y)) = draw.physics.bounds {
                            return Ok(MultiValue::from_vec(vec![
                                Value::Number(min_x),
                                Value::Number(min_y),
                                Value::Number(max_x),
                                Value::Number(max_y),
                                Value::Boolean(draw.physics.auto_remove_out_of_bounds),
                            ]));
                        }
                        return Ok(MultiValue::new());
                    }
                    if args.len() == 1
                        && matches!(args.front(), Some(Value::Boolean(false)) | Some(Value::Nil))
                    {
                        draw.physics.clear_bounds();
                        return Ok(MultiValue::new());
                    }
                    let min_x = args.front().and_then(number_f64).ok_or_else(|| {
                        Error::RuntimeError("bounds: min_x must be number".into())
                    })?;
                    let min_y = args.get(1).and_then(number_f64).ok_or_else(|| {
                        Error::RuntimeError("bounds: min_y must be number".into())
                    })?;
                    let max_x = args.get(2).and_then(number_f64).ok_or_else(|| {
                        Error::RuntimeError("bounds: max_x must be number".into())
                    })?;
                    let max_y = args.get(3).and_then(number_f64).ok_or_else(|| {
                        Error::RuntimeError("bounds: max_y must be number".into())
                    })?;
                    if ![min_x, min_y, max_x, max_y].iter().all(|v| v.is_finite()) {
                        return runtime("bounds: coordinates must be finite");
                    }
                    let remove = args.get(4).and_then(|v| v.as_boolean()).unwrap_or(true);
                    draw.physics.set_bounds(min_x, min_y, max_x, max_y, remove);
                    Ok(MultiValue::from_vec(vec![Value::Boolean(true)]))
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "drawArcs",
                lua.create_function(move |_, color: Option<Value>| {
                    let mut draw = state.borrow_mut();
                    let color = match color {
                        Some(value) if !matches!(value, Value::Nil) => color_value(&draw, value)?,
                        _ => [0.65, 0.85, 1.0, 1.0],
                    };
                    draw_physics_arcs(&mut draw, color);
                    Ok(true)
                })?,
            )?;
        }
        {
            let base = state.clone();
            let state = base.clone();
            physics.set(
                "queryPoint",
                lua.create_function(
                    move |lua, (x, y, category, mask): (f64, f64, Option<Value>, Option<Value>)| {
                        let category = match category {
                            Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                                &value,
                                &state.borrow().physics,
                                "physics.queryPoint: category",
                            )?,
                            _ => u32::MAX,
                        };
                        let mask = match mask {
                            Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                                &value,
                                &state.borrow().physics,
                                "physics.queryPoint: mask",
                            )?,
                            _ => u32::MAX,
                        };
                        let ids =
                            state
                                .borrow_mut()
                                .physics
                                .query_point(Vec2::new(x, y), category, mask);
                        let result = lua.create_table()?;
                        for id in ids {
                            result.raw_push(body_userdata(lua, &state, id)?)?;
                        }
                        Ok(result)
                    },
                )?,
            )?;
            let state = base.clone();
            physics.set(
                "queryCircle",
                lua.create_function(
                    move |lua,
                          (x, y, radius, category, mask): (
                        f64,
                        f64,
                        f64,
                        Option<Value>,
                        Option<Value>,
                    )| {
                        let category = match category {
                            Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                                &value,
                                &state.borrow().physics,
                                "physics.queryCircle: category",
                            )?,
                            _ => u32::MAX,
                        };
                        let mask = match mask {
                            Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                                &value,
                                &state.borrow().physics,
                                "physics.queryCircle: mask",
                            )?,
                            _ => u32::MAX,
                        };
                        let ids = state.borrow_mut().physics.query_circle(
                            Vec2::new(x, y),
                            radius,
                            category,
                            mask,
                        );
                        let result = lua.create_table()?;
                        for id in ids {
                            result.raw_push(body_userdata(lua, &state, id)?)?;
                        }
                        Ok(result)
                    },
                )?,
            )?;
            let state = base.clone();
            physics.set(
                "queryBox",
                lua.create_function(
                    move |lua,
                          (x, y, width, height, angle, category, mask): (
                        f64,
                        f64,
                        f64,
                        f64,
                        Option<Value>,
                        Option<Value>,
                        Option<Value>,
                    )| {
                        let angle = match angle {
                            Some(value) if !matches!(value, Value::Nil) => {
                                let angle = number_f64(&value).ok_or_else(|| {
                                    Error::RuntimeError(
                                        "physics.queryBox: angle must be a number".into(),
                                    )
                                })?;
                                finite_number(angle, "physics.queryBox: angle must be finite")?
                            }
                            _ => 0.0,
                        };
                        let category = match category {
                            Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                                &value,
                                &state.borrow().physics,
                                "physics.queryBox: category",
                            )?,
                            _ => u32::MAX,
                        };
                        let mask = match mask {
                            Some(value) if !matches!(value, Value::Nil) => parse_layer_value(
                                &value,
                                &state.borrow().physics,
                                "physics.queryBox: mask",
                            )?,
                            _ => u32::MAX,
                        };
                        let ids = state.borrow_mut().physics.query_box(
                            Vec2::new(x, y),
                            width,
                            height,
                            physics::deg_to_rad(angle),
                            category,
                            mask,
                        );
                        let result = lua.create_table()?;
                        for id in ids {
                            result.raw_push(body_userdata(lua, &state, id)?)?;
                        }
                        Ok(result)
                    },
                )?,
            )?;
            let state = base.clone();
            physics.set(
                "raycastAll",
                lua.create_function(
                    move |lua,
                          (x1, y1, x2, y2, category, mask): (
                        f64,
                        f64,
                        f64,
                        f64,
                        Option<Value>,
                        Option<Value>,
                    )| {
                        let x1 = finite_number(x1, "physics.raycastAll: x1 must be finite")?;
                        let y1 = finite_number(y1, "physics.raycastAll: y1 must be finite")?;
                        let x2 = finite_number(x2, "physics.raycastAll: x2 must be finite")?;
                        let y2 = finite_number(y2, "physics.raycastAll: y2 must be finite")?;
                        let category = match category {
                            Some(value) if !matches!(value, Value::Nil) => {
                                parse_u32_value(&value, "physics.raycastAll: category")?
                            }
                            _ => u32::MAX,
                        };
                        let mask = match mask {
                            Some(value) if !matches!(value, Value::Nil) => {
                                parse_u32_value(&value, "physics.raycastAll: mask")?
                            }
                            _ => u32::MAX,
                        };
                        let hits = state.borrow_mut().physics.raycast_all(
                            Vec2::new(x1, y1),
                            Vec2::new(x2, y2),
                            category,
                            mask,
                        );
                        let result = lua.create_table()?;
                        for hit in &hits {
                            result.raw_push(ray_hit_table(lua, &state, hit)?)?;
                        }
                        Ok(result)
                    },
                )?,
            )?;
            let state = base.clone();
            physics.set(
                "raycastReflect",
                lua.create_function(
                    move |lua,
                          (x, y, dx, dy, length, bounces, category, mask): (
                        f64,
                        f64,
                        f64,
                        f64,
                        f64,
                        usize,
                        Option<Value>,
                        Option<Value>,
                    )| {
                        let x = finite_number(x, "physics.raycastReflect: x must be finite")?;
                        let y = finite_number(y, "physics.raycastReflect: y must be finite")?;
                        let dx = finite_number(dx, "physics.raycastReflect: dx must be finite")?;
                        let dy = finite_number(dy, "physics.raycastReflect: dy must be finite")?;
                        let length =
                            finite_number(length, "physics.raycastReflect: length must be finite")?;
                        let category = match category {
                            Some(value) if !matches!(value, Value::Nil) => {
                                parse_u32_value(&value, "physics.raycastReflect: category")?
                            }
                            _ => u32::MAX,
                        };
                        let mask = match mask {
                            Some(value) if !matches!(value, Value::Nil) => {
                                parse_u32_value(&value, "physics.raycastReflect: mask")?
                            }
                            _ => u32::MAX,
                        };
                        let hits = state.borrow_mut().physics.raycast_reflect(
                            Vec2::new(x, y),
                            Vec2::new(dx, dy),
                            length,
                            bounces,
                            category,
                            mask,
                        );
                        let result = lua.create_table()?;
                        for hit in &hits {
                            result.raw_push(ray_hit_table(lua, &state, hit)?)?;
                        }
                        Ok(result)
                    },
                )?,
            )?;
        }
        if let Ok(function) = table.get::<Function>("physicsjoint") {
            physics.set(
                "joint",
                lua.create_function(move |_, args: MultiValue| {
                    let mut values: Vec<Value> = args.into_iter().collect();
                    if values.len() >= 3 {
                        let a = body_id(values[1].clone())?;
                        let b = body_id(values[2].clone())?;
                        values[1] = Value::Integer(a as i64);
                        values[2] = Value::Integer(b as i64);
                    }
                    function.call::<MultiValue>(MultiValue::from_vec(values))
                })?,
            )?;
        }
        if let Ok(joint) = physics.get::<Function>("joint") {
            for (name, kind) in [
                ("distance", "distance"),
                ("spring", "spring"),
                ("pin", "pin"),
                ("prismatic", "prismatic"),
                ("pinSlot", "pinSlot"),
                ("rope", "rope"),
                ("weld", "weld"),
                ("motor", "motor"),
            ] {
                let joint = joint.clone();
                physics.set(
                    name,
                    lua.create_function(
                        move |lua, (a, b, options): (Value, Value, Option<Value>)| {
                            let mut args = vec![Value::String(lua.create_string(kind)?), a, b];
                            if let Some(options) = options
                                && !matches!(options, Value::Nil)
                            {
                                args.push(options);
                            }
                            joint.call::<MultiValue>(MultiValue::from_vec(args))
                        },
                    )?,
                )?;
            }
        }
        {
            let base = state.clone();
            let state = base.clone();
            physics.set(
                "softBody",
                lua.create_function(move |lua, (options, color): (Table, Option<Value>)| {
                    let (builder, line_width, filled) = parse_soft_body(&options)?;
                    let table_color: Value = options.get("color")?;
                    let color = {
                        let draw = state.borrow();
                        match (table_color, color) {
                            (Value::Nil, Some(value)) if !matches!(value, Value::Nil) => {
                                color_value(&draw, value)?
                            }
                            (Value::Nil, _) => [0.85, 0.9, 1.0, 1.0],
                            (value, _) => color_value(&draw, value)?,
                        }
                    };
                    let color = [
                        color[0] as f64,
                        color[1] as f64,
                        color[2] as f64,
                        color[3] as f64,
                    ];
                    let id = state
                        .borrow_mut()
                        .physics
                        .add_soft_body(builder, color, line_width, filled);
                    soft_body_userdata(lua, &state, id)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "softBodyRemove",
                lua.create_function(move |_, id: Value| {
                    let id = soft_body_id(id)?;
                    Ok(state.borrow_mut().physics.remove_soft_body(id))
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "softBodyCount",
                lua.create_function(move |_, ()| Ok(state.borrow().physics.soft_body_count()))?,
            )?;
            let state = base;
            physics.set(
                "softBodies",
                lua.create_function(move |lua, ()| {
                    let ids = state
                        .borrow()
                        .physics
                        .soft_body_entries
                        .iter()
                        .filter(|entry| entry.handle.is_some())
                        .map(|entry| entry.id)
                        .collect::<Vec<_>>();
                    let result = lua.create_table()?;
                    for id in ids {
                        result.raw_push(soft_body_userdata(lua, &state, id)?)?;
                    }
                    Ok(result)
                })?,
            )?;
        }
        {
            let base = state.clone();
            let particle_defaults: Rc<RefCell<Option<Table>>> = Rc::new(RefCell::new(None));
            {
                let defaults = particle_defaults.clone();
                physics.set(
                    "defaults",
                    lua.create_function(move |_, spec: Option<Table>| {
                        let mut defaults = defaults.borrow_mut();
                        if let Some(spec) = spec {
                            *defaults = Some(spec);
                        }
                        Ok(match defaults.as_ref() {
                            Some(table) => Value::Table(table.clone()),
                            None => Value::Nil,
                        })
                    })?,
                )?;
            }
            {
                physics.set(
                    "material",
                    lua.create_function(move |lua, (name, overrides): (String, Option<Table>)| {
                        physics_material(lua, &name.to_ascii_lowercase(), overrides)
                    })?,
                )?;
            }
            for (name, force_kind) in [
                ("particles", None),
                ("powder", Some(ParticleKind::Powder)),
                ("fluid", Some(ParticleKind::Fluid)),
            ] {
                let state = base.clone();
                let defaults = particle_defaults.clone();
                physics.set(
                    name,
                    lua.create_function(move |lua, options: Table| {
                        let spec = if let Some(kind) = force_kind {
                            let spec = lua.create_table()?;
                            for pair in options.pairs::<Value, Value>() {
                                let (key, value) = pair?;
                                spec.set(key, value)?;
                            }
                            spec.set(
                                "kind",
                                match kind {
                                    ParticleKind::Powder => "powder",
                                    ParticleKind::Fluid => "fluid",
                                },
                            )?;
                            spec
                        } else {
                            options
                        };
                        let spec = match defaults.borrow().as_ref() {
                            Some(defaults) => merge_spec_tables(lua, defaults, &spec)?,
                            None => spec,
                        };
                        let system = {
                            let draw = state.borrow();
                            parse_particle_system(&draw, &spec)?
                        };
                        let id = state.borrow_mut().physics.add_particle_system(system);
                        particle_system_userdata(lua, &state, id)
                    })?,
                )?;
            }
            let state = base.clone();
            physics.set(
                "particlesRemove",
                lua.create_function(move |_, id: Value| {
                    let id = particle_system_id(id)?;
                    Ok(state.borrow_mut().physics.remove_particle_system(id))
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "particlesCount",
                lua.create_function(move |_, ()| Ok(state.borrow().physics.particle_count()))?,
            )?;
            let state = base.clone();
            physics.set(
                "particleSystemCount",
                lua.create_function(move |_, ()| {
                    Ok(state.borrow().physics.particle_system_count())
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "particleSystems",
                lua.create_function(move |lua, ()| {
                    let ids = state
                        .borrow()
                        .physics
                        .particle_systems
                        .iter()
                        .filter(|system| system.used)
                        .map(|system| system.id)
                        .collect::<Vec<_>>();
                    let result = lua.create_table()?;
                    for id in ids {
                        result.raw_push(particle_system_userdata(lua, &state, id)?)?;
                    }
                    Ok(result)
                })?,
            )?;
            let state = base.clone();
            physics.set(
                "particlesClear",
                lua.create_function(move |_, ()| {
                    let mut draw = state.borrow_mut();
                    for system in &mut draw.physics.particle_systems {
                        if system.used {
                            system.clear();
                        }
                    }
                    Ok(true)
                })?,
            )?;
            let state = base;
            physics.set(
                "drawParticles",
                lua.create_function(move |_, color: Option<Value>| {
                    let default_color = match color {
                        Some(value) if !matches!(value, Value::Nil) => {
                            let draw = state.borrow();
                            Some(color_value(&draw, value)?)
                        }
                        _ => None,
                    };
                    let mut draw = state.borrow_mut();
                    draw_physics_particles(&mut draw, default_color);
                    Ok(true)
                })?,
            )?;
        }
        {
            let shared = state.clone();
            let step_fn: Function = physics.get("step")?;
            let draw_fn: Function = physics.get("draw")?;
            let draw_particles_fn: Function = physics.get("drawParticles")?;
            let draw_arcs_fn: Function = physics.get("drawArcs")?;
            physics.set(
                "update",
                lua.create_function(move |_, dt: Option<Value>| {
                    let contacts = match dt {
                        Some(value) if !matches!(value, Value::Nil) => {
                            step_fn.call::<i64>(value)?
                        }
                        _ => step_fn.call::<i64>(MultiValue::new())?,
                    };
                    draw_fn.call::<()>(MultiValue::new())?;
                    draw_particles_fn.call::<()>(MultiValue::new())?;
                    draw_arcs_fn.call::<()>(MultiValue::new())?;
                    Ok(contacts)
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "debug",
                lua.create_function(move |_, options: Option<Table>| {
                    let mut opts = PhysicsDebugOptions::default();
                    if let Some(options) = options {
                        opts.velocities = field_bool(&options, "velocities", false)?;
                        opts.grid = field_bool(&options, "grid", false)?;
                        opts.heat = field_bool(&options, "heat", false)?;
                        opts.bounds = field_bool(&options, "bounds", false)?;
                        opts.aabb = field_bool(&options, "aabb", false)?;
                        opts.joints = field_bool(&options, "joints", false)?;
                        opts.contacts = field_bool(&options, "contacts", false)?;
                    }
                    draw_physics_debug(&mut state.borrow_mut(), opts);
                    Ok(true)
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "explode",
                lua.create_function(
                    move |_,
                          (x, y, radius, power, heat, color): (
                        f64,
                        f64,
                        f64,
                        f64,
                        Option<f64>,
                        Option<Value>,
                    )| {
                        let x = finite_number(x, "explode x must be finite")?;
                        let y = finite_number(y, "explode y must be finite")?;
                        let radius = finite_number(radius, "explode radius must be finite")?;
                        let power = finite_number(power, "explode power must be finite")?;
                        let heat = heat.unwrap_or(0.0);
                        let heat = finite_number(heat, "explode heat must be finite")?;
                        if !(0.0..=10_000.0).contains(&radius) {
                            return runtime("explode radius must be 0..10000");
                        }
                        let tint = match color {
                            Some(value) if !matches!(value, Value::Nil) => {
                                let draw = state.borrow();
                                let color = color_value(&draw, value)?;
                                [
                                    color[0] as f64,
                                    color[1] as f64,
                                    color[2] as f64,
                                    color[3] as f64,
                                ]
                            }
                            _ => [1.0, 0.55, 0.15, 0.9],
                        };
                        Ok(state
                            .borrow_mut()
                            .physics
                            .explode(x, y, radius, power, heat, tint)
                            as i64)
                    },
                )?,
            )?;
            let state = shared.clone();
            physics.set(
                "model",
                lua.create_function(move |_, spec: Table| {
                    let force_value = table_value_ci(&spec, "fn")?
                        .or(table_value_ci(&spec, "force")?)
                        .unwrap_or(Value::Nil);
                    let body_force_value =
                        table_value_ci(&spec, "bodyForce")?.unwrap_or(Value::Nil);
                    let phase_value = table_value_ci(&spec, "phase")?.unwrap_or(Value::Nil);
                    let on_phase_value = table_value_ci(&spec, "onPhase")?.unwrap_or(Value::Nil);
                    let make_force = |function: Function| -> physics::ModelForceFn {
                        Rc::new(move |particle: &physics::Particle, dt: f64| {
                            let phase = match particle.phase {
                                physics::ParticlePhase::Solid => "solid",
                                physics::ParticlePhase::Liquid => "liquid",
                                physics::ParticlePhase::Gas => "gas",
                            };
                            match function.call::<(f64, f64, Option<f64>)>((
                                particle.x,
                                particle.y,
                                particle.vx,
                                particle.vy,
                                particle.temperature,
                                phase,
                                dt,
                            )) {
                                Ok((fx, fy, dtemp)) => (fx, fy, dtemp.unwrap_or(0.0)),
                                Err(_) => (0.0, 0.0, 0.0),
                            }
                        })
                    };
                    let force = force_value.as_function().cloned().map(make_force);
                    let body_force =
                        body_force_value
                            .as_function()
                            .cloned()
                            .map(|function: Function| {
                                let callback: physics::ModelBodyForceFn =
                                    Rc::new(move |body: &physics::Body, dt: f64| {
                                        match function.call::<(f64, f64, Option<f64>)>((
                                            body.x,
                                            body.y,
                                            body.vx,
                                            body.vy,
                                            body.mass,
                                            body.temperature,
                                            dt,
                                        )) {
                                            Ok((fx, fy, dtemp)) => (fx, fy, dtemp.unwrap_or(0.0)),
                                            Err(_) => (0.0, 0.0, 0.0),
                                        }
                                    });
                                callback
                            });
                    let phase = phase_value
                        .as_function()
                        .cloned()
                        .map(|function: Function| {
                            let callback: physics::ModelPhaseFn =
                                Rc::new(move |particle: &physics::Particle| {
                                    let current = match particle.phase {
                                        physics::ParticlePhase::Solid => "solid",
                                        physics::ParticlePhase::Liquid => "liquid",
                                        physics::ParticlePhase::Gas => "gas",
                                    };
                                    match function.call::<Option<String>>((
                                        particle.x,
                                        particle.y,
                                        particle.vx,
                                        particle.vy,
                                        particle.temperature,
                                        current,
                                    )) {
                                        Ok(Some(name)) => {
                                            match name.to_ascii_lowercase().as_str() {
                                                "solid" => Some(physics::ParticlePhase::Solid),
                                                "liquid" => Some(physics::ParticlePhase::Liquid),
                                                "gas" => Some(physics::ParticlePhase::Gas),
                                                _ => None,
                                            }
                                        }
                                        _ => None,
                                    }
                                });
                            callback
                        });
                    let on_phase =
                        on_phase_value
                            .as_function()
                            .cloned()
                            .map(|function: Function| {
                                let callback: physics::PhaseEventFn = Rc::new(
                                move |particle: &physics::Particle,
                                      from: physics::ParticlePhase,
                                      to: physics::ParticlePhase| {
                                    let from = match from {
                                        physics::ParticlePhase::Solid => "solid",
                                        physics::ParticlePhase::Liquid => "liquid",
                                        physics::ParticlePhase::Gas => "gas",
                                    };
                                    let to = match to {
                                        physics::ParticlePhase::Solid => "solid",
                                        physics::ParticlePhase::Liquid => "liquid",
                                        physics::ParticlePhase::Gas => "gas",
                                    };
                                    let _ = function.call::<()>((
                                        particle.x,
                                        particle.y,
                                        particle.temperature,
                                        from,
                                        to,
                                    ));
                                },
                            );
                                callback
                            });
                    if force.is_none()
                        && body_force.is_none()
                        && phase.is_none()
                        && on_phase.is_none()
                    {
                        return runtime(
                            "draw.physics.model: fn, bodyForce, phase, or onPhase required",
                        );
                    }
                    let model = physics::PhysicsModel {
                        category: field_u32(&spec, "category", u32::MAX)?,
                        mask: field_u32(&spec, "mask", u32::MAX)?,
                        force,
                        body_force,
                        phase,
                        on_phase,
                        ..physics::PhysicsModel::default()
                    };
                    Ok(state.borrow_mut().physics.add_model(model) as i64)
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "modelRemove",
                lua.create_function(move |_, id: Value| {
                    Ok(state.borrow_mut().physics.remove_model(physics_id(id)?))
                })?,
            )?;
        }
        {
            let shared = state.clone();
            let state = shared.clone();
            physics.set(
                "contactEvents",
                lua.create_function(move |lua, ()| {
                    let events = state.borrow().physics.contact_events.clone();
                    let result = lua.create_table()?;
                    for event in &events {
                        let entry = lua.create_table()?;
                        entry.set(
                            "kind",
                            match event.kind {
                                physics::ContactEventKind::Started => "start",
                                physics::ContactEventKind::Ended => "end",
                            },
                        )?;
                        entry.set("a", body_userdata(lua, &state, event.a)?)?;
                        entry.set("b", body_userdata(lua, &state, event.b)?)?;
                        entry.set("sensor", event.sensor)?;
                        entry.set("px", event.px)?;
                        entry.set("py", event.py)?;
                        entry.set("nx", event.nx)?;
                        entry.set("ny", event.ny)?;
                        result.raw_push(entry)?;
                    }
                    Ok(result)
                })?,
            )?;
            for (name, field) in [
                ("onContactStart", "contact_start_callback"),
                ("onContactEnd", "contact_end_callback"),
                ("onSensor", "sensor_callback"),
            ] {
                let state = shared.clone();
                physics.set(
                    name,
                    lua.create_function(move |_, callback: Option<Function>| {
                        let mut draw = state.borrow_mut();
                        let slot = match field {
                            "contact_start_callback" => &mut draw.contact_start_callback,
                            "contact_end_callback" => &mut draw.contact_end_callback,
                            _ => &mut draw.sensor_callback,
                        };
                        match callback {
                            Some(function) => {
                                *slot = Some(function);
                                Ok(true)
                            }
                            None => {
                                *slot = None;
                                Ok(false)
                            }
                        }
                    })?,
                )?;
            }
            let state = shared.clone();
            physics.set(
                "defer",
                lua.create_function(move |_, action: Function| {
                    state.borrow_mut().deferred.push(action);
                    Ok(true)
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "pause",
                lua.create_function(move |_, enabled: Option<bool>| {
                    let mut draw = state.borrow_mut();
                    Ok(match enabled {
                        Some(value) => draw.physics.set_paused(value),
                        None => draw.physics.paused,
                    })
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "timeScale",
                lua.create_function(move |_, scale: Option<f64>| {
                    let mut draw = state.borrow_mut();
                    match scale {
                        Some(scale) => draw.physics.set_time_scale(scale).ok_or_else(|| {
                            Error::RuntimeError("physics.timeScale: scale must be 0..100".into())
                        }),
                        None => Ok(draw.physics.time_scale),
                    }
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "substeps",
                lua.create_function(move |_, count: Option<i64>| {
                    let mut draw = state.borrow_mut();
                    Ok(match count {
                        Some(count) => {
                            if count < 1 {
                                return runtime("physics.substeps: count must be positive");
                            }
                            draw.physics.set_substeps(count as usize) as i64
                        }
                        None => draw.physics.substeps as i64,
                    })
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "fixedStep",
                lua.create_function(move |_, step: Option<Value>| {
                    let mut draw = state.borrow_mut();
                    match step {
                        None => Ok(draw.physics.fixed_step),
                        Some(Value::Boolean(false)) | Some(Value::Nil) => {
                            draw.physics.set_fixed_step(None);
                            Ok(None)
                        }
                        Some(value) => {
                            let step = number_f64(&value).ok_or_else(|| {
                                Error::RuntimeError(
                                    "physics.fixedStep: step must be a number".into(),
                                )
                            })?;
                            draw.physics
                                .set_fixed_step(Some(step))
                                .map(Some)
                                .ok_or_else(|| {
                                    Error::RuntimeError(
                                        "physics.fixedStep: step must be 1/240..0.25".into(),
                                    )
                                })
                        }
                    }
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "accumulator",
                lua.create_function(move |_, ()| Ok(state.borrow().physics.accumulator))?,
            )?;
            let state = shared.clone();
            physics.set(
                "save",
                lua.create_function(move |lua, ()| {
                    let snapshot = state.borrow().physics.snapshot();
                    Ok(Value::UserData(lua.create_userdata(PhysicsSnapshot {
                        snapshot: Rc::new(snapshot),
                    })?))
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "load",
                lua.create_function(move |_, snapshot: Value| {
                    let handle = snapshot.as_userdata().ok_or_else(|| {
                        Error::RuntimeError("physics.load: snapshot required".into())
                    })?;
                    let snapshot = handle.borrow::<PhysicsSnapshot>()?;
                    state
                        .borrow_mut()
                        .physics
                        .restore(&snapshot.snapshot)
                        .map_err(Error::RuntimeError)?;
                    Ok(true)
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "layer",
                lua.create_function(move |_, (name, slot): (String, Option<Value>)| {
                    let slot = match slot {
                        Some(value) if !matches!(value, Value::Nil) => {
                            Some(parse_u32_value(&value, "physics.layer: slot")?)
                        }
                        _ => None,
                    };
                    state
                        .borrow_mut()
                        .physics
                        .register_layer(&name, slot)
                        .map(|mask| mask as i64)
                        .ok_or_else(|| {
                            Error::RuntimeError("physics.layer: invalid or used slot".into())
                        })
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "layers",
                lua.create_function(move |lua, ()| {
                    let entries = state.borrow().physics.layer_names();
                    let named = lua.create_table()?;
                    let result = lua.create_table()?;
                    for (name, mask) in entries {
                        named.set(name.clone(), mask)?;
                        let entry = lua.create_table()?;
                        entry.set("name", name)?;
                        entry.set("bit", (mask.trailing_zeros() + 1) as i64)?;
                        entry.set("mask", mask)?;
                        result.raw_push(entry)?;
                    }
                    result.set("named", named)?;
                    Ok(result)
                })?,
            )?;
            let state = shared.clone();
            physics.set(
                "shapeCast",
                lua.create_function(
                    move |lua,
                          (shape, x1, y1, x2, y2, category, mask): (
                        Value,
                        f64,
                        f64,
                        f64,
                        f64,
                        Option<Value>,
                        Option<Value>,
                    )| {
                        let shape = parse_query_shape(shape)?;
                        let origin = physics::Vec2::new(
                            finite_number(x1, "physics.shapeCast: x1 must be finite")?,
                            finite_number(y1, "physics.shapeCast: y1 must be finite")?,
                        );
                        let end = physics::Vec2::new(
                            finite_number(x2, "physics.shapeCast: x2 must be finite")?,
                            finite_number(y2, "physics.shapeCast: y2 must be finite")?,
                        );
                        let (category, mask) = match category {
                            Some(value) if matches!(value, Value::Table(_)) => parse_query_filter(
                                &value,
                                &state.borrow().physics,
                                "physics.shapeCast",
                            )?,
                            Some(value) if !matches!(value, Value::Nil) => {
                                let category = parse_layer_value(
                                    &value,
                                    &state.borrow().physics,
                                    "physics.shapeCast: category",
                                )?;
                                let mask = match mask {
                                    Some(value) if !matches!(value, Value::Nil) => {
                                        parse_layer_value(
                                            &value,
                                            &state.borrow().physics,
                                            "physics.shapeCast: mask",
                                        )?
                                    }
                                    _ => u32::MAX,
                                };
                                (category, mask)
                            }
                            _ => (u32::MAX, u32::MAX),
                        };
                        let hit = state
                            .borrow_mut()
                            .physics
                            .shape_cast(shape, origin, end, category, mask);
                        let result: Value = if let Some(hit) = hit {
                            let entry = lua.create_table()?;
                            entry.set("body", body_userdata(lua, &state, hit.id)?)?;
                            entry.set("x", hit.x)?;
                            entry.set("y", hit.y)?;
                            entry.set("nx", hit.nx)?;
                            entry.set("ny", hit.ny)?;
                            entry.set("t", hit.t)?;
                            Value::Table(entry)
                        } else {
                            Value::Nil
                        };
                        Ok(result)
                    },
                )?,
            )?;
            let state = shared.clone();
            physics.set(
                "overlap",
                lua.create_function(
                    move |lua, (shape, x, y, filter): (Value, f64, f64, Option<Value>)| {
                        let shape = parse_query_shape(shape)?;
                        let center = physics::Vec2::new(
                            finite_number(x, "physics.overlap: x must be finite")?,
                            finite_number(y, "physics.overlap: y must be finite")?,
                        );
                        let (category, mask) = match filter {
                            Some(value) if !matches!(value, Value::Nil) => parse_query_filter(
                                &value,
                                &state.borrow().physics,
                                "physics.overlap",
                            )?,
                            _ => (u32::MAX, u32::MAX),
                        };
                        let ids = state
                            .borrow_mut()
                            .physics
                            .overlap_shape(shape, center, category, mask);
                        let result = lua.create_table()?;
                        for id in ids {
                            result.raw_push(body_userdata(lua, &state, id)?)?;
                        }
                        Ok(result)
                    },
                )?,
            )?;
        }
        if let Ok(function) = table.get::<Function>("physicscallback") {
            let state = state.clone();
            physics.set(
                "callback",
                lua.create_function(move |lua, callback: Option<Function>| {
                    let Some(callback) = callback else {
                        function.call::<Value>(Value::Nil)?;
                        return Ok(false);
                    };
                    let state = state.clone();
                    let wrapped = lua.create_function(move |lua, args: MultiValue| {
                        let mut values: Vec<Value> = args.into_iter().collect();
                        if values.len() >= 2 {
                            let a = body_id(values[0].clone())?;
                            let b = body_id(values[1].clone())?;
                            values[0] = body_userdata(lua, &state, a)?;
                            values[1] = body_userdata(lua, &state, b)?;
                        }
                        callback.call::<MultiValue>(MultiValue::from_vec(values))
                    })?;
                    function.call::<Value>(Value::Function(wrapped))?;
                    Ok(true)
                })?,
            )?;
        }
        for (name, old_name) in [
            ("position", "physicsposition"),
            ("velocity", "physicsvelocity"),
            ("setPosition", "physicssetposition"),
            ("setVelocity", "physicssetvelocity"),
            ("applyForce", "physicsapplyforce"),
            ("applyImpulse", "physicsapplyimpulse"),
            ("filter", "physicsfilter"),
            ("remove", "physicsremove"),
        ] {
            if let Ok(function) = table.get::<Function>(old_name) {
                let wrapped = lua.create_function(move |_, args: MultiValue| {
                    let mut values: Vec<Value> = args.into_iter().collect();
                    if let Some(first) = values.first_mut() {
                        let id = body_id(first.clone())?;
                        *first = Value::Integer(id as i64);
                    }
                    function.call::<MultiValue>(MultiValue::from_vec(values))
                })?;
                physics.set(name, wrapped)?;
            }
        }
        for old_name in [
            "physicsworld",
            "physicsclear",
            "physicsbody",
            "physicsstep",
            "physicsdraw",
            "physicsposition",
            "physicsvelocity",
            "physicssetposition",
            "physicssetvelocity",
            "physicsapplyforce",
            "physicsapplyimpulse",
            "physicsfilter",
            "physicsremove",
            "physicscontacts",
            "physicscallback",
            "physicsjoint",
            "physicsjointremove",
            "physicsraycast",
            "physicsbodycount",
            "physicsjointcount",
        ] {
            table.set(old_name, Value::Nil)?;
        }
        table.set("physics", physics)?;
    }

    {
        let state = state.clone();
        let audio = lua.create_table()?;
        for (new_name, old_name) in [
            ("playSample", "playsample"),
            ("playMusic", "playmusic"),
            ("stopMusic", "stopmusic"),
            ("musicPause", "musicpause"),
            ("musicPlaying", "musicplaying"),
            ("musicVolume", "musicvolume"),
            ("masterVolume", "mastervolume"),
            ("channelVolume", "channelvolume"),
            ("channelPan", "channelpan"),
            ("stopChannel", "stopchannel"),
            ("listener", "listener"),
            ("mixerRemove", "mixerremove"),
            ("mixerCount", "mixercount"),
        ] {
            if let Ok(function) = table.get::<Function>(old_name) {
                audio.set(new_name, function)?;
            }
        }
        table.set("audio", audio)?;
        for old_name in [
            "playsample",
            "playmusic",
            "stopmusic",
            "musicpause",
            "musicplaying",
            "musicvolume",
            "mastervolume",
            "channelvolume",
            "channelpan",
            "stopchannel",
            "listener",
            "mixerremove",
            "mixercount",
        ] {
            table.set(old_name, Value::Nil)?;
        }
        let _ = state;
    }

    {
        let state = state.clone();
        let legacy_animation: Function = table.get("animation")?;
        table.set(
            "animation",
            lua.create_function(move |lua, args: MultiValue| {
                if args.is_empty() {
                    return runtime("draw.animation expects name, frames, [fps]");
                }
                let name = String::from_lua(args.front().cloned().unwrap_or(Value::Nil), lua)?;
                legacy_animation.call::<Value>(args)?;
                Ok(Value::UserData(lua.create_userdata(AnimationHandle {
                    state: state.clone(),
                    name,
                })?))
            })?,
        )?;
    }

    {
        for (new_name, old_name) in [
            ("setCanvas", "setcanvas"),
            ("canvasClear", "canvasclear"),
            ("canvasSize", "canvassize"),
            ("canvasRemove", "canvasremove"),
            ("canvasCount", "canvascount"),
            ("canvasDraw", "canvasdraw"),
            ("particleUpdate", "particleupdate"),
            ("particleDraw", "particledraw"),
            ("particleClear", "particleclear"),
            ("particleCount", "particlecount"),
            ("tweenValue", "tweenvalue"),
            ("tweenUpdate", "tweenupdate"),
            ("tweenRemove", "tweenremove"),
            ("tweenClear", "tweenclear"),
            ("tweenCount", "tweencount"),
            ("drawTileMap", "drawtilemap"),
            ("tilemapRemove", "tilemapremove"),
            ("tilemapCount", "tilemapcount"),
            ("screenToWorld", "screentoworld"),
            ("saveImage", "saveimage"),
            ("readFile", "readfile"),
            ("writeFile", "writefile"),
            ("listDir", "listdir"),
            ("ttfText", "ttftext"),
            ("ttfSize", "ttfsize"),
            ("ttfRemove", "ttfremove"),
            ("ttfCount", "ttfcount"),
        ] {
            if let Ok(function) = table.get::<Function>(old_name) {
                table.set(new_name, function)?;
                table.set(old_name, Value::Nil)?;
            }
        }
    }

    {
        let canvas_create: Function = table.get("canvas")?;
        let canvas = callable_table(lua, canvas_create.clone())?;
        canvas.set("create", canvas_create)?;
        for (new_name, old_name) in [
            ("set", "setCanvas"),
            ("clear", "canvasClear"),
            ("size", "canvasSize"),
            ("remove", "canvasRemove"),
            ("count", "canvasCount"),
            ("draw", "canvasDraw"),
        ] {
            canvas.set(new_name, table.get::<Function>(old_name)?)?;
        }
        table.set("canvas", canvas)?;
    }

    {
        let particle_add: Function = table.get("particle")?;
        let particle = callable_table(lua, particle_add.clone())?;
        particle.set("add", particle_add)?;
        for (new_name, old_name) in [
            ("emit", "emit"),
            ("update", "particleUpdate"),
            ("draw", "particleDraw"),
            ("clear", "particleClear"),
            ("count", "particleCount"),
        ] {
            particle.set(new_name, table.get::<Function>(old_name)?)?;
        }
        table.set("particle", particle)?;
    }

    {
        let tween_create: Function = table.get("tween")?;
        let tween = callable_table(lua, tween_create.clone())?;
        tween.set("create", tween_create)?;
        for (new_name, old_name) in [
            ("value", "tweenValue"),
            ("update", "tweenUpdate"),
            ("remove", "tweenRemove"),
            ("clear", "tweenClear"),
            ("count", "tweenCount"),
        ] {
            tween.set(new_name, table.get::<Function>(old_name)?)?;
        }
        table.set("tween", tween)?;
    }

    {
        let tilemap = lua.create_table()?;
        for (new_name, old_name) in [
            ("draw", "drawTileMap"),
            ("remove", "tilemapRemove"),
            ("count", "tilemapCount"),
        ] {
            tilemap.set(new_name, table.get::<Function>(old_name)?)?;
        }
        table.set("tilemap", tilemap)?;
    }

    {
        table.set(
            "help",
            lua.create_function(move |lua, name: Option<String>| {
                let Some(name) = name else {
                    let text = help_overview();
                    let print: Function = lua.globals().get("print")?;
                    print.call::<()>(text)?;
                    return Ok(Value::Nil);
                };
                if let Some((_, text)) = MODULE_HELP.iter().find(|(entry, _)| *entry == name) {
                    return Ok(Value::String(lua.create_string(text)?));
                }
                match HELP.iter().find(|(entry, _)| *entry == name) {
                    Some((_, signature)) => Ok(Value::String(lua.create_string(signature)?)),
                    None => Ok(Value::Nil),
                }
            })?,
        )?;
    }

    Ok(table)
}

#[mlua::lua_module]
fn draw(lua: &Lua) -> mlua::Result<Table> {
    create_module(lua)
}

#[cfg(test)]
mod tests {
    use super::{Draw, color_value, create_module, note_frequency, parse_notes, support};
    use mlua::{Lua, Value};

    #[test]
    fn lua_dsl_compiles_to_glsl450() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local shader = draw.shader.new("crt", {
                uniforms = { barrel = 0.03, scan = 0.18, flash = 0.0 },
                frag = function(s, u)
                    local p = s.uv * 2 - 1
                    local c = s.tex(s.uv + p * s.dot(p, p) * u.barrel)
                    local line = 1 - u.scan * s.sin(s.uv.y * s.resolution.y * 3.14159)
                    return s.vec4(c.rgb * line + u.flash, c.a)
                end
            })
            assert(type(shader) == "userdata")
            assert(draw.shader.count() == 2)
            local src = shader:source()
            assert(src:find("#version 450", 1, true))
            assert(src:find("texture(sampler2D(u_frame, u_sampler_nearest)", 1, true))
            assert(src:find("out_color =", 1, true))
            assert(src:find("p_2", 1, true))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shader_globals_simplify_fragment_syntax() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("global", {
                uniforms = { flash = 0.25 },
                frag = function()
                    local c = tex()
                    local line = 1 - sat(uv.y) * 0.2
                    local tint = v3(c.rgb * line + flash)
                    return tint
                end
            })
            local src = draw.shader.source("global")
            assert(src:find("texture(sampler2D(u_frame, u_sampler_nearest)", 1, true))
            assert(src:find("in_uv", 1, true))
            assert(src:find("clamp(", 1, true))
            assert(src:find("out_color =", 1, true))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn autoclick_fires_repeat_for_held_button() {
        let mut draw = Draw::default();
        draw.auto_click.configure(
            "space".to_string(),
            Some(support::AutoClickConfig::new(0.1, 0.05)),
        );
        draw.auto_click.configure(
            "mouse:left".to_string(),
            Some(support::AutoClickConfig::new(0.1, 0.05)),
        );
        draw.held.insert("space".to_string());
        draw.mouse.held.insert("left".to_string());
        draw.update_timers(0.15);
        assert!(draw.pressed.contains("space"));
        assert!(draw.mouse.pressed.contains("left"));
        assert_eq!(draw.events.len(), 2);
        assert!(draw.events.iter().all(|event| event.0 == "autoclick"));
    }

    #[test]
    fn timer_controls_and_autoclick_config() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local a = draw.interval(0.1, "a")
            local b = draw.interval(0.2, "b")
            assert(#draw.timers() == 2, "two timers")
            assert(draw.timerInfo(b).name == "b", "info name")
            assert(draw.timerPause(a), "pause")
            assert(draw.timerInfo(a).paused == true, "paused flag")
            assert(draw.timerSpeed(2.0) == 2.0, "speed")
            assert(draw.timerSet(b, 0.5), "set")
            assert(math.abs(draw.timerRemaining(b) - 0.5) < 1e-9, "remaining")
            assert(draw.eventLimit(8) == 8, "event limit")
            assert(draw.autoClick("space", { delay = 0.2, interval = 0.05 }) == true, "key autoclick")
            assert(draw.autoClick("mouse:left", true) == true, "mouse autoclick")
            assert(draw.autoClick("space") == true, "autoclick query")
            assert(draw.autoClickClear() == true, "autoclick clear")
            assert(draw.autoClick("space") == nil, "autoclick cleared")
            assert(draw.timerCancel(a) and draw.timerCancel(b), "cancel")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn timers_events_bounds_lifetime_and_physics_sprite() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.import.sprite("box", { rows = { "1" }, palette = { { 255, 0, 0 } } })
            draw.physics.bounds(0, 0, 64, 64, true)
            local b = draw.physics.box(10, 10, 8, 8, { lifetime = 0.2 })
            assert(b:lifetime() > 0, "lifetime")
            assert(b:sprite("box"), "sprite set")
            assert(b:sprite() == "box", "sprite")
            local t = draw.timer(0.1, "ping")
            assert(draw.timerCancel(t), "cancel")
            for _ = 1, 10 do draw.physics.step(0.05) end
            assert(not b:alive(), "ttl")
            assert(draw.pollEvent() == nil, "poll")
            local far = draw.physics.box(1000, 1000, 4, 4)
            draw.physics.step(1 / 60)
            assert(not far:alive(), "bounds")
            draw.timerClear()
            draw.physics.bounds(false)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shader_textures_and_postfx_chain() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("mix", {
                textures = { original = "source" },
                uniforms = { strength = 0.5 },
                frag = function(s, u)
                    local a = s.tex(s.uv)
                    local b = s.tex("original", s.uv)
                    local c = s.texlinear("original", s.uv)
                    return s.vec4(a.rgb * b.rgb * c.rgb * u.strength, a.a)
                end
            })
            local src = draw.shader.source("mix")
            assert(src:find("binding = 5", 1, true))
            assert(src:find("u_tex0", 1, true))
            assert(src:find("u_sampler_linear", 1, true))
            assert(src:find("texture(sampler2D(u_tex0", 1, true))
            assert(draw.shader.postFx("mix") == 1)
            assert(draw.shader.postFxCount() == 1)
            assert(draw.shader.postFx({ "soft", "mix" }) == 2)
            assert(draw.shader.postFxCount() == 2)
            assert(draw.shader.postFx(nil) == 0)
            assert(draw.shader.postFxCount() == 0)
            assert(not pcall(draw.shader.postFx, "missing"))
            assert(not pcall(function()
                draw.shader.new("bad", {
                    textures = { frame = "frame" },
                    frag = function(s) return s.tex("frame", s.uv) end
                })
            end))
            assert(not pcall(function()
                draw.shader.new("bad", {
                    textures = { original = "source" },
                    frag = function(s) return s.tex("missing", s.uv) end
                })
            end))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shaderparam_updates_uniform() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local shader = draw.shader.new("flash", {
                uniforms = { flash = 0.0 },
                frag = function(s, u)
                    local c = s.tex(s.uv)
                    return s.vec4(c.rgb + u.flash, c.a)
                end
            })
            assert(shader:setParam("flash", 0.5))
            assert(not shader:setParam("missing", 1.0))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn sdf_shader_helpers_compile_and_validate() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("sdf", {
                uniforms = { soft = 1.5 },
                frag = function(s, u)
                    local p = s.pixel
                    local d = s.sdfcircle(p, {100, 80}, 40)
                    d = s.smin(d, s.sdfbox(p, {160, 80}, {30, 20}), 12)
                    d = s.smin(d, s.sdfroundbox(p, {80, 140}, {24, 16}, 6), 8)
                    d = s.smin(d, s.sdfsegment(p, {20, 20}, {60, 60}), 4)
                    d = s.smin(d, s.sdfcapsule(p, {20, 100}, {60, 140}, 3), 4)
                    d = s.smin(d, s.sdfring(p, {200, 140}, 24, 6), 4)
                    d = s.smin(d, s.sdfellipse(p, {260, 40}, {36, 18}), 6)
                    d = s.smin(d, s.sdftriangle(p, {40, 180}, {70, 150}, {20, 140}), 5)
                    d = s.smin(d, s.sdfhexagon(p, {250, 180}, 24), 5)
                    d = s.smin(d, s.sdfstar(p, {300, 60}, 26, 12), 5)
                    d = s.smin(d, s.sdfrhombus(p, {100, 40}, 20), 5)
                    d = s.smax(d, -s.sdfcircle(p, {150, 60}, 12), u.soft)
                    local fill = s.sdffill(d, u.soft)
                    local edge = s.sdfoutline(d, 3, u.soft)
                    return s.vec4(fill + edge, fill, edge, 1)
                end
            })
            local src = draw.shader.source("sdf")
            assert(src:find("float sd_circle", 1, true))
            assert(src:find("float sd_box", 1, true))
            assert(src:find("float sd_round_box", 1, true))
            assert(src:find("float sd_segment", 1, true))
            assert(src:find("float sd_capsule", 1, true))
            assert(src:find("float sd_ring", 1, true))
            assert(src:find("float sd_ellipse", 1, true))
            assert(src:find("float sd_triangle", 1, true))
            assert(src:find("float sd_hexagon", 1, true))
            assert(src:find("float sd_star5", 1, true))
            assert(src:find("float sd_rhombus", 1, true))
            assert(src:find("float sd_smin", 1, true))
            assert(src:find("float sd_smax", 1, true))
            assert(src:find("float sd_fill", 1, true))
            assert(src:find("float sd_outline", 1, true))
            assert(src:find("sd_smax(", 1, true))
            assert(not pcall(function()
                draw.shader.new("bad_arity", {
                    frag = function(s) return s.sdfcircle(s.pixel, 4) end
                })
            end))
            assert(not pcall(function()
                draw.shader.new("bad_type", {
                    frag = function(s) return s.sdfbox(s.pixel, {0, 0}, 4) end
                })
            end))
            assert(not pcall(function()
                draw.shader.new("bad_ellipse", {
                    frag = function(s) return s.sdfellipse(s.pixel, {0, 0}, 4) end
                })
            end))
            assert(not pcall(function()
                draw.shader.new("bad_fill", {
                    frag = function(s) return s.sdfoutline(1, 2) end
                })
            end))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn comparison_functions_generate_glsl() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("cmp", {
                frag = function(s, u)
                    local side = s.select(s.gt(s.uv.x, 0.5), 1, 0)
                    return s.vec4(side, 0, 0, 1)
                end
            })
            local src = draw.shader.source("cmp")
            assert(src:find(" > ", 1, true))
            assert(not src:find("bool t0 = true", 1, true))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shadran_if_without_underscores() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("flow2", {
                uniforms = { cutoff = 0.5 },
                frag = function(s, u)
                    local color = s.var(s.vec4(0, 0, 0, 1))
                    local i = s.var(0)
                    s.when(s.lt(s.uv.x, u.cutoff), function()
                        color:set(s.vec4(1, 0, 0, 1))
                    end, s.lt(s.uv.y, 0.5), function()
                        color:set(s.vec4(0, 1, 0, 1))
                    end, function()
                        color:set(s.vec4(0, 0, 1, 1))
                    end)
                    s.loop(3, function(n)
                        color:set(s.vec4(color.r + n * 0.1, color.g, color.b, color.a))
                    end)
                    s.loop_while(s.lt(i, 2), function()
                        i:set(i + 1)
                    end)
                    return color
                end
            })
            local src = draw.shader.source("flow2")
            assert(src:find("if (", 1, true), "missing if")
            assert(src:find("} else {", 1, true), "missing else")
            assert(src:find("for (float ", 1, true), "missing for")
            assert(src:find("while (", 1, true), "missing while")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shadran_lua_syntax_has_zero_boilerplate() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("plain", [[
                local c = v4(0, 0, 0, 1)
                local i = 0
                if uv.x < 0.5 and uv.y >= 0.2 then
                    c = v4(1, 0, 0, 1)
                elseif not (uv.x > 0.8) or uv.y ~= 0.0 then
                    c = v4(0, 1, 0, 1)
                else
                    c = v4(0, 0, 1, 1)
                end
                while i < 3 do
                    i = i + 1
                end
                for n = 0, 4, 0.5 do
                    c = c + v4(n * 0.01, 0, 0, 0)
                end
                return c
            ]])
            local src = draw.shader.source("plain")
            assert(src:find("#version 450", 1, true), "missing version")
            assert(src:find("if (", 1, true), "missing if")
            assert(src:find("&&", 1, true), "missing and")
            assert(src:find("||", 1, true), "missing or")
            assert(src:find("! (", 1, true) or src:find("(!", 1, true), "missing not")
            assert(src:find("!=", 1, true), "missing ne")
            assert(src:find("} else {", 1, true), "missing else")
            assert(src:find("for (float ", 1, true), "missing for")
            assert(src:find("+= 0.5)", 1, true), "missing step")
            assert(src:find("while (", 1, true), "missing while")

            draw.shader.new("returns", {
                uniforms = { tint = { 1.0, 0.5, 0.0 } },
                frag = [[
                    if uv.x < 0.5 then
                        return v3(1, 0, 0)
                    else
                        return v3(0, 0, 1)
                    end
                ]]
            })
            local rsrc = draw.shader.source("returns")
            assert(rsrc:find("if (", 1, true), "missing return if")
            assert(rsrc:find("vec4(", 1, true), "missing vec4 coercion")
            assert(rsrc:find("out_color = ", 1, true), "missing output")

            assert(not pcall(function()
                draw.shader.new("bad_generic", "for k, v in pairs({1}) do end")
            end))
            assert(not pcall(function()
                draw.shader.new("bad_local", "local a, b = 1, 2 return v4(a, b, 0, 1)")
            end))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shadran_lua_syntax_supports_prefixes_compound_and_repeat() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("modern", {
                uniforms = { tint = { 1, 0.5, 0.25 } },
                frag = [[
                    local c = s.tex(s.uv)
                    c += vec4(u.tint, 0)
                    local n = 3
                    n %= 4
                    for k = 3, 0, -1 do
                        c *= vec4(1.0 + 0.01 * k, 1, 1, 1)
                    end
                    repeat
                        n -= 1
                    until n <= 0
                    return c
                ]],
            })
            local src = draw.shader.source("modern")
            assert(src:find("p_0", 1, true), "missing uniform")
            assert(src:find("> 0.0;", 1, true), "missing descending for")
            assert(src:find("while (", 1, true), "missing repeat-until")
            assert(src:find("mod(", 1, true), "missing modulo")

            assert(not pcall(function()
                draw.shader.new("bad_zero_step", "for i = 0, 2, 0 do end return v4(0, 0, 0, 1)")
            end), "zero step should fail")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shadran_supports_loop_break_and_continue() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("loops_break", [[
                local c = v4(0, 0, 0, 1)
                local i = 0
                while i < 20 do
                    i += 1
                    if i % 2 == 0 then
                        continue
                    end
                    if i > 10 then
                        break
                        i = 999
                    end
                    c += v4(0.01 * i, 0, 0, 0)
                end
                for k = 0, 10 do
                    if k == 3 then break end
                    c += v4(0, 0.01 * k, 0, 0)
                end
                repeat
                    i -= 1
                    if i == 5 then continue end
                    if i <= 0 then break end
                until i < -100
                return c
            ]])
            local src = draw.shader.source("loops_break")
            assert(select(2, src:gsub("break;", "")) >= 3, "missing break in GLSL:\n" .. src)
            assert(select(2, src:gsub("continue;", "")) >= 2, "missing continue in GLSL:\n" .. src)
            assert(not src:find("999", 1, true), "unreachable code emitted")

            draw.shader.new("dsl_break", {
                frag = function(s, u)
                    local c = s.var(s.v4(0, 0, 0, 1))
                    s.loop_while(s.lt(c.r, 5.0), function()
                        c:set(c + s.v4(0.1, 0, 0, 0))
                        s.when(s.lt(c.r, 1.0), function()
                            s.loop_continue()
                        end)
                        s.loop_break()
                    end)
                    return c
                end,
            })
            local dsrc = draw.shader.source("dsl_break")
            assert(dsrc:find("continue;", 1, true) and dsrc:find("break;", 1, true))
            assert(not dsrc:find("loop_continue();", 1, true) and not dsrc:find("loop_break();", 1, true))

            for _, src_bad in ipairs({
                "break return v4(1, 0, 0, 1)",
                "continue return v4(1, 0, 0, 1)",
                "if uv.x > 0.5 then break end return v4(1, 0, 0, 1)",
                "for k, v in pairs({1}) do break end",
            }) do
                local ok, err = pcall(function() draw.shader.new("bad_loop", src_bad) end)
                assert(not ok, "expected failure for: " .. src_bad)
            end
            local ok_dsl = pcall(function()
                draw.shader.new("bad_dsl_break", {
                    frag = function(s, u)
                        s.loop_break()
                        return s.v4(1, 0, 0, 1)
                    end,
                })
            end)
            assert(not ok_dsl, "loop_break outside loop must fail")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn shadran_control_flow_compiles_to_glsl() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.shader.new("flow", {
                uniforms = { cutoff = 0.5 },
                frag = function(s, u)
                    local color = s.var(s.vec4(0, 0, 0, 1))
                    local i = s.var(0)
                    s.if_(s.lt(s.uv.x, u.cutoff), function()
                        color:set(s.vec4(1, 0, 0, 1))
                    end, s.elif(s.lt(s.uv.y, 0.5), function()
                        color:set(s.vec4(0, 1, 0, 1))
                    end, s.else_(function()
                        color:set(s.vec4(0, 0, 1, 1))
                    end)))
                    s.for_(0, 3, function(n)
                        color:set(s.vec4(color.r + n * 0.1, color.g, color.b, color.a))
                    end)
                    s.while_(s.lt(i, 2), function()
                        i:set(i + 1)
                    end)
                    return color
                end
            })
            local src = draw.shader.source("flow")
            assert(src:find("if (", 1, true), "missing if")
            assert(src:find("} else {", 1, true), "missing else")
            assert(src:find("for (float v2 = 0.0; v2 < 3.0; v2 += 1.0)", 1, true), "missing for")
            assert(src:find("while (", 1, true), "missing while")
            assert(src:find("v1 < 2.0", 1, true), "missing while condition")
            assert(src:find("v0 = t", 1, true), "missing v0 assign")
            assert(src:find("v1 = t", 1, true), "missing v1 assign")
            draw.shader.new("reserved", {
                frag = function(s)
                    local value = s.var(0)
                    s["while"](s.lt(value, 2), function()
                        value:set(value + 1)
                    end)
                    s["if"](s.gt(value, 1), function()
                        value:set(3)
                    end, s["elif"](s.eq(value, 1), function()
                        value:set(2)
                    end, s["else"](function()
                        value:set(0)
                    end)))
                    s["for"](0, 2, 0.5, function(n)
                        value:set(value + n)
                    end)
                    return s.vec4(value, value, value, 1)
                end
            })
            local reserved = draw.shader.source("reserved")
            assert(reserved:find("while (", 1, true), "missing reserved while")
            assert(reserved:find("for (float", 1, true), "missing reserved for")
            assert(reserved:find("+= 0.5)", 1, true), "missing for step")
            assert(not pcall(function()
                draw.shader.new("bad_step", {
                    frag = function(s)
                        s.for_(0, 1, 0, function() end)
                        return s.vec4(0, 0, 0, 1)
                    end
                })
            end), "bad_step should fail")
            assert(not pcall(function()
                draw.shader.new("bad_flow", {
                    frag = function(s)
                        s.if_(1, function() end)
                        return s.vec4(0, 0, 0, 1)
                    end
                })
            end), "bad_flow should fail")
            assert(not pcall(function()
                draw.shader.new("bad_set", {
                    frag = function(s)
                        local value = s.var(1)
                        value:set(s.vec2(0))
                        return s.vec4(0, 0, 0, 1)
                    end
                })
            end), "bad_set should fail")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn note_frequency_parses_music_notation() {
        assert!((note_frequency("A4").unwrap() - 440.0).abs() < 0.001);
        assert!((note_frequency("C4").unwrap() - 261.63).abs() < 0.01);
        assert!((note_frequency("G#5").unwrap() - 830.61).abs() < 0.01);
        assert!(note_frequency("rest").is_none());
    }

    #[test]
    fn melody_notes_parse_pairs_and_named_fields() -> mlua::Result<()> {
        let lua = Lua::new();
        let value: Value = lua
            .load("return {{ 'A4', 2 }, { note = 'C5', duration = 0.5 }, 'E4'}")
            .eval()?;
        let notes = parse_notes(value)?;
        assert_eq!(notes.len(), 3);
        assert!((notes[0].frequency - 440.0).abs() < 0.001);
        assert!((notes[0].beats - 2.0).abs() < 0.001);
        assert!((notes[1].frequency - 523.25).abs() < 0.01);
        assert!((notes[1].beats - 0.5).abs() < 0.001);
        assert!((notes[2].frequency - 329.63).abs() < 0.01);
        assert!((notes[2].beats - 1.0).abs() < 0.001);
        Ok(())
    }

    #[test]
    fn audio_and_gamepad_api_is_available() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            assert(type(draw.import) == "table")
            assert(type(draw.play) == "function")
            assert(type(draw.stop) == "function")
            local count = draw.import.melody("scale", {notes = {"C4", {"E4", 0.5}, {"G4", 0.5}}})
            assert(count == 3)
            assert(draw.stop())
            assert(type(draw.gamepadcount()) == "number")
            assert(type(draw.gamepadbutton("a")) == "boolean")
            assert(type(draw.gamepadpress("a")) == "boolean")
            assert(type(draw.gamepadstick("leftx")) == "number")
            assert(type(draw.gamepadrumble(0.5, 0.5, 50)) == "boolean")
            assert(type(draw.gamepadbutton("a", 1)) == "boolean")
            assert(type(draw.gamepadstick("lefttrigger", 1)) == "number")
            assert(not pcall(draw.gamepadbutton, "a", 5))
            assert(not pcall(draw.gamepadname, 0))
            assert(type(draw.key("esc")) == "boolean")
            assert(type(draw.keypress("control")) == "boolean")
            assert(not pcall(draw.playmusic, "missing", -2))
            assert(not pcall(draw.playsample, "missing", 255, -2))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_api_uses_legacy_draw_syntax() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("floor", 80, 80, 90)
            draw.palette("red", 255, 60, 40)
            local gx, gy = draw.physics.world()
            assert(gx == 0 and gy == 0)
            gx, gy = draw.physics.world(0, 600)
            assert(gx == 0 and gy == 600)

            local floor = draw.physics.body({
                box = { width = 200, height = 10 },
                x = 100, y = 100, type = "static", color = "floor"
            })
            local ball = draw.physics.body({
                circle = { radius = 5 },
                x = 100, y = 91, restitution = 0.4, friction = 0.6, color = "red"
            })
            assert(type(floor) == "userdata" and type(ball) == "userdata")
            assert(tostring(ball) == "Body(2)")
            assert(draw.physics.bodyCount() == 2)

            local category, mask = draw.physics.filter(ball)
            assert(category == 0xffffffff and mask == 0xffffffff)
            category, mask = draw.physics.filter(ball, 2, 4)
            assert(category == 2 and mask == 4)
            draw.physics.filter(ball, 0xffffffff, 0xffffffff)

            local joint = draw.physics.joint("spring", ball, floor, {
                rest = 20, stiffness = 10, damping = 1
            })
            assert(joint == 1)
            assert(draw.physics.jointCount() == 1)

            local hits = 0
            assert(draw.physics.callback(function(a, b, x, y, nx, ny, sensor)
                assert(type(a) == "userdata" and type(b) == "userdata")
                assert(type(x) == "number" and type(y) == "number")
                assert(type(nx) == "number" and type(ny) == "number")
                assert(type(sensor) == "boolean")
                hits = hits + 1
            end))

            local contacts = draw.physics.step(1 / 60)
            assert(type(contacts) == "number")
            assert(hits > 0)
            local list = draw.physics.contacts()
            assert(#list > 0)
            assert(type(list[1].a) == "userdata" and type(list[1].b) == "userdata")

            local x, y, angle = ball:position()
            assert(x > 90 and x < 110 and y > 70 and y < 120)
            assert(type(angle) == "number")
            local vx, vy, omega = ball:velocity()
            assert(type(vx) == "number" and type(vy) == "number")
            assert(type(omega) == "number")
            ball:setPosition(100, 50)
            ball:setVelocity(0, 10)
            ball:applyForce(0, 100)
            ball:applyImpulse(0, -20)
            assert(ball:draw())

            local hit, hx, hy, nx, ny, t = draw.physics.raycast(100, 0, 100, 120)
            assert(type(hit) == "userdata")
            assert(type(hx) == "number" and type(hy) == "number")
            assert(type(nx) == "number" and type(ny) == "number")
            assert(type(t) == "number")

            assert(draw.physics.jointRemove(joint))
            assert(draw.physics.jointCount() == 0)
            assert(ball:remove())
            assert(draw.physics.bodyCount() == 1)
            assert(not draw.physics.callback(nil))
            assert(draw.physics.clear())
            assert(draw.physics.bodyCount() == 0)

            draw.palette("green", 80, 255, 120)
            local sprite = draw.import.sprite("box", { "1,1", "1,1" }, { "green" })
            assert(sprite == 0)
            assert(draw.draw(10, 10, "box", 2))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_fields_forces_joints_queries_and_sleeping() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)

            local body = draw.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
            local field = draw.physics.field({
                kind = "magnet", x = 100, y = 0, radius = 200,
                strength = 100, falloff = "constant"
            })
            assert(type(field) == "userdata")
            assert(tostring(field) == "Field(1)")
            assert(field:id() == 1)
            assert(field:alive())
            assert(draw.physics.fieldCount() == 1)
            local fx, fy = field:position()
            assert(fx == 100 and fy == 0)
            draw.physics.step(1 / 60)
            local x, y = body:position()
            assert(x > 0.1 and math.abs(y) < 0.01)

            body:setPosition(0, 0)
            body:setVelocity(0, 0)
            assert(field:strength(-100) == -100)
            draw.physics.step(1 / 60)
            x, y = body:position()
            assert(x < -0.1)

            body:setPosition(0, 0)
            body:setVelocity(0, 0)
            assert(field:enabled(false) == false)
            draw.physics.step(1 / 60)
            x, y = body:position()
            assert(math.abs(x) < 1e-9 and math.abs(y) < 1e-9)
            assert(field:enabled(true))
            assert(draw.physics.fieldRemove(field))
            assert(not field:alive())
            assert(draw.physics.fieldCount() == 0)

            local wind = draw.physics.field({
                kind = "wind", x = 0, y = 0, radius = 50, strength = 10, direction = 0
            })
            body:setPosition(0, 0)
            body:setVelocity(0, 0)
            draw.physics.step(1 / 60)
            x, y = body:position()
            assert(x > 0.01)
            assert(wind:remove())

            local box_wind = draw.physics.field({
                kind = "wind", shape = "box", x = 0, y = 0, width = 100, height = 20,
                strength = 10, direction = 90
            })
            body:setPosition(0, 0)
            body:setVelocity(0, 0)
            draw.physics.step(1 / 60)
            x, y = body:position()
            assert(y > 0.01)
            assert(box_wind:remove())

            local vortex = draw.physics.field({
                kind = "vortex", x = 0, y = 0, radius = 50, strength = 10
            })
            body:setPosition(10, 0)
            body:setVelocity(0, 0)
            draw.physics.step(1 / 60)
            x, y = body:position()
            assert(y > 0.01)
            assert(vortex:remove())

            local drag = draw.physics.field({
                kind = "drag", x = 0, y = 0, radius = 50, strength = 1
            })
            body:setPosition(0, 0)
            body:setVelocity(10, 0)
            draw.physics.step(1 / 60)
            local vx, vy = body:velocity()
            assert(vx < 10)
            assert(drag:remove())

            draw.physics.world(0, 600)
            local buoyancy = draw.physics.field({
                kind = "buoyancy", x = 0, y = 0, radius = 50, strength = 1
            })
            body:setPosition(0, 0)
            body:setVelocity(0, 0)
            draw.physics.step(1 / 60)
            vx, vy = body:velocity()
            assert(vy < 0)
            assert(buoyancy:remove())
            draw.physics.world(0, 0)

            local force_body = draw.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
            assert(force_body:gravityScale() == 1)
            assert(force_body:gravityScale(0) == 0)
            assert(draw.physics.gravityScale(force_body, 1) == 1)
            assert(draw.physics.applyTorque(force_body, 100))
            assert(draw.physics.applyForceAt(force_body, 0, 10, 10, 0))
            assert(draw.physics.applyImpulseAt(force_body, 0, 10, 10, 0))
            assert(force_body:applyTorque(10))
            assert(force_body:applyForceAt(0, 10, 10, 0))
            assert(force_body:applyImpulseAt(0, 10, 10, 0))
            draw.physics.step(1 / 60)
            vx, vy, omega = force_body:velocity()
            assert(vy > 0 and omega > 0)

            local tuned = draw.physics.body({ circle = { radius = 5 }, x = 40, y = 0 })
            assert(tuned:linearDamping(2) == 2)
            assert(tuned:angularDamping(0) == 0)
            assert(tuned:friction(0.25) == 0.25)
            assert(tuned:restitution(0.5) == 0.5)
            assert(tuned:sensor(true))
            assert(draw.physics.linearDamping(tuned, 1) == 1)
            assert(draw.physics.angularDamping(tuned, 0) == 0)
            assert(draw.physics.friction(tuned, 0.5) == 0.5)
            assert(draw.physics.restitution(tuned, 0.25) == 0.25)
            assert(draw.physics.sensor(tuned, false) == false)
            assert(not pcall(function() tuned:restitution(2) end))
            assert(tuned:applyAngularImpulse(10))
            assert(draw.physics.applyAngularImpulse(tuned, 10))
            draw.physics.step(1 / 60)
            local _, _, tuned_omega = tuned:velocity()
            assert(tuned_omega > 0)

            draw.physics.clear()
            draw.physics.world(0, 0)
            local sleeper = draw.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
            for _ = 1, 40 do draw.physics.step(1 / 60) end
            assert(not sleeper:sleeping())
            assert(draw.physics.sleeping(true))
            for _ = 1, 40 do draw.physics.step(1 / 60) end
            assert(sleeper:sleeping())
            assert(draw.physics.wake(sleeper))
            assert(not sleeper:sleeping())
            local insomniac = draw.physics.body({
                circle = { radius = 5 }, x = 200, y = 0, sleep = false
            })
            assert(draw.physics.sleeping(true))
            for _ = 1, 40 do draw.physics.step(1 / 60) end
            assert(not insomniac:sleeping())
            assert(not draw.physics.sleeping(false))

            local anchor = draw.physics.body({
                circle = { radius = 1 }, x = 0, y = 0, type = "static"
            })
            local rope_body = draw.physics.body({ circle = { radius = 1 }, x = 10, y = 0 })
            draw.physics.joint("rope", anchor, rope_body, { length = 5 })
            for _ = 1, 10 do draw.physics.step(1 / 60) end
            x, y = rope_body:position()
            assert(math.sqrt(x * x + y * y) <= 6)

            local weld_anchor = draw.physics.body({
                circle = { radius = 1 }, x = 20, y = 0,
                type = "static", sensor = true
            })
            local weld_body = draw.physics.body({ circle = { radius = 1 }, x = 23, y = 0 })
            draw.physics.joint("weld", weld_anchor, weld_body, { angle = 45 })
            for _ = 1, 10 do draw.physics.step(1 / 60) end
            x, y, weld_angle = weld_body:position()
            assert(math.abs(x - 20) < 0.5 and math.abs(y) < 0.5)
            assert(weld_angle > 10)

            local motor_anchor = draw.physics.body({
                circle = { radius = 1 }, x = 40, y = 0,
                type = "static", sensor = true
            })
            local motor_body = draw.physics.body({ circle = { radius = 1 }, x = 50, y = 0 })
            draw.physics.joint("motor", motor_anchor, motor_body, { speed = 90, torque = 100 })
            draw.physics.step(1 / 60)
            vx, vy, omega = motor_body:velocity()
            assert(omega > 80 and omega < 100)

            draw.physics.clear()
            local left = draw.physics.body({
                circle = { radius = 5 }, x = -20, y = 0, category = 2
            })
            local right = draw.physics.body({
                circle = { radius = 5 }, x = 20, y = 0, category = 4
            })
            local hits = draw.physics.queryCircle(0, 0, 30)
            assert(#hits == 2)
            hits = draw.physics.queryCircle(0, 0, 30, 0xffffffff, 4)
            assert(#hits == 1 and tostring(hits[1]) == "Body(2)")
            hits = draw.physics.queryBox(0, 0, 100, 20, 0)
            assert(#hits == 2)
            hits = draw.physics.queryBox(0, 0, 10, 10, 0)
            assert(#hits == 0)
            assert(left:remove() and right:remove())
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_contacts_cover_sensors_and_resting_sleeping_bodies() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 600)
            local floor = draw.physics.body({
                box = { width = 100, height = 10 }, x = 0, y = 20, type = "static"
            })
            local ball = draw.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
            draw.physics.sleeping(true)
            for _ = 1, 120 do draw.physics.step(1 / 60) end
            assert(ball:sleeping())
            local list = draw.physics.contacts()
            assert(#list >= 1)
            assert(list[1].sensor == false)
            assert(math.abs(list[1].ny + 1) < 0.2)
            assert(math.abs(list[1].y - 15) < 1)

            draw.physics.clear()
            draw.physics.world(0, 0)
            local zone = draw.physics.body({
                box = { width = 100, height = 100 }, x = 0, y = 0,
                type = "static", sensor = true
            })
            local solid = draw.physics.body({
                box = { width = 100, height = 100 }, x = 0, y = 0, type = "static"
            })
            assert(draw.physics.step(1 / 60) == 1)
            list = draw.physics.contacts()
            assert(#list == 1 and list[1].sensor == true)

            draw.physics.clear()
            local sensor_a = draw.physics.body({
                circle = { radius = 10 }, x = 0, y = 0, type = "static", sensor = true
            })
            local sensor_b = draw.physics.body({
                circle = { radius = 10 }, x = 5, y = 0, type = "static", sensor = true
            })
            assert(draw.physics.step(1 / 60) == 1)
            list = draw.physics.contacts()
            assert(#list == 1 and list[1].sensor == true)
            assert(tostring(list[1].a) == "Body(1)" and tostring(list[1].b) == "Body(2)")

            draw.physics.clear()
            local removed = draw.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
            removed:remove()
            draw.physics.step(1 / 60)
            local kept = draw.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
            local hits = draw.physics.queryCircle(0, 0, 20)
            assert(#hits == 1 and tostring(hits[1]) == "Body(2)")
            draw.physics.step(1 / 60)
            assert(#draw.physics.contacts() == 0)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_electricity_magnetism_and_raycast_variants() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)
            local a = draw.physics.body({
                circle = { radius = 2 }, x = 0, y = 0, charge = 10, resistance = 0
            })
            local b = draw.physics.body({
                circle = { radius = 2 }, x = 10, y = 0, charge = -10
            })
            assert(a:charge() == 10)
            assert(a:resistance() == 0)
            assert(b:resistance() == 1)
            assert(a:charge(8) == 8)
            assert(a:resistance(0.25) == 0.25)
            assert(a:pole(-1) == -1)
            assert(draw.physics.charge(a, 10) == 10)
            assert(draw.physics.resistance(a, 0) == 0)
            assert(draw.physics.pole(a, 0) == 0)
            assert(draw.physics.breakdown(1) == 1)
            assert(#draw.physics.arcs() == 0)
            draw.physics.step(1 / 60)
            local arcs = draw.physics.arcs()
            assert(#arcs == 1)
            assert(tostring(arcs[1].a) == "Body(1)")
            assert(tostring(arcs[1].b) == "Body(2)")
            assert(arcs[1].voltage > 0 and arcs[1].current > 0)
            assert(math.abs(a:charge()) < 10)

            draw.physics.clear()
            draw.physics.world(0, 0)
            local source = draw.physics.body({
                circle = { radius = 2 }, x = 0, y = 0, charge = 10, resistance = 0
            })
            local target = draw.physics.body({
                circle = { radius = 2 }, x = 10, y = 0, type = "static"
            })
            draw.physics.breakdown(1)
            draw.physics.step(1 / 60)
            local neutral_arcs = draw.physics.arcs()
            assert(#neutral_arcs == 1)
            assert(target:charge() > 0)
            assert(source:charge() < 10)

            draw.physics.clear()
            draw.physics.world(0, 0)
            local charged = draw.physics.body({
                circle = { radius = 2 }, x = 0, y = 0, charge = 1
            })
            local electric = draw.physics.field({
                kind = "electric", x = 100, y = 0, radius = 200,
                strength = 100, falloff = "constant"
            })
            draw.physics.step(1 / 60)
            local x, y = charged:position()
            assert(x < -0.1 and math.abs(y) < 0.01)
            assert(electric:remove())

            draw.physics.clear()
            draw.physics.world(0, 0)
            local magnet = draw.physics.body({
                circle = { radius = 2 }, x = 0, y = 0, magneticPole = 1
            })
            local magnetic = draw.physics.field({
                kind = "magnetic", x = 100, y = 0, radius = 200,
                strength = 100, falloff = "constant"
            })
            draw.physics.step(1 / 60)
            x, y = magnet:position()
            assert(x < -0.1 and math.abs(y) < 0.01)
            assert(magnetic:remove())

            draw.physics.clear()
            draw.physics.world(0, 0)
            local near = draw.physics.body({
                circle = { radius = 2 }, x = 0, y = 0, type = "static"
            })
            local far = draw.physics.body({
                circle = { radius = 2 }, x = 20, y = 0, type = "static"
            })
            local hits = draw.physics.raycastAll(-20, 0, 40, 0)
            assert(#hits == 2)
            assert(tostring(hits[1].body) == "Body(1)")
            assert(tostring(hits[2].body) == "Body(2)")
            assert(hits[1].x < hits[2].x)
            assert(hits[1].t <= hits[2].t)

            draw.physics.clear()
            local floor = draw.physics.body({
                box = { width = 100, height = 4 }, x = 0, y = 20, type = "static"
            })
            local ceiling = draw.physics.body({
                box = { width = 100, height = 4 }, x = 0, y = -10, type = "static"
            })
            hits = draw.physics.raycastReflect(0, 0, 0, 1, 50, 1)
            assert(#hits == 2)
            assert(tostring(hits[1].body) == "Body(1)")
            assert(tostring(hits[2].body) == "Body(2)")
            assert(hits[1].t < hits[2].t)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn solid_tilemaps_and_contactangle_match_legacy_semantics() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            assert(draw.physics.bodyCount() == 0)
            draw.import.tilemap("map", {rows = {{0, 1}, {1, 0}}, tiles = {}, size = 16, solid = {1}})
            assert(draw.physics.bodyCount() == 2)
            assert(draw.tilemapRemove("map"))
            assert(draw.physics.bodyCount() == 0)

            local floor = { square = { x = 0, y = 100, width = 100, height = 10 } }
            local old = { square = { x = 40, y = 80, width = 10, height = 10 } }
            local current = { square = { x = 40, y = 95, width = 10, height = 10 } }
            local angle, x, y = draw.contactangle(floor, current, old)
            assert(angle == 270)
            assert(type(x) == "number" and type(y) == "number")
            assert(draw.contactangle(floor, current, old) ~= nil)
            assert(not pcall(draw.contactangle, floor, current, { point = { x = 1, y = 2 } }))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_shapes_ccd_and_compound_bodies() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)

            local capsule = draw.physics.body({
                shape = "capsule", radius = 2, height = 10, x = 0, y = 0,
                ccd = true
            })
            assert(capsule:ccd())
            assert(draw.physics.ccd(capsule))
            assert(capsule:ccd(false) == false)
            assert(draw.physics.ccd(capsule, true) == true)

            local polygon = draw.physics.body({
                polygon = { points = { -5, -5, 5, -5, 5, 5, -5, 5 } },
                x = 30, y = 0, type = "static"
            })
            local edge = draw.physics.body({
                edge = { points = { { -10, 0 }, { 10, 0 } } },
                x = 0, y = 40, type = "static"
            })
            local polyline = draw.physics.body({
                polyline = { points = { { -10, 0 }, { 0, 5 }, { 10, 0 } } },
                x = 0, y = 60, type = "static"
            })

            local compound = draw.physics.body({
                parts = {
                    { circle = { radius = 3 } },
                    { circle = { radius = 3 }, x = 2 },
                    { box = { width = 4, height = 2 }, x = 8 },
                    { shape = "triangle", x1 = 0, y1 = 0, x2 = 3, y2 = 0, x3 = 0, y3 = 3, x = 12 },
                    { shape = "capsule", radius = 1, height = 4, x = -8 }
                },
                x = 100, y = 0
            })
            local hits = draw.physics.queryCircle(100, 0, 10)
            assert(#hits == 1 and tostring(hits[1]) == "Body(5)")

            assert(capsule:remove())
            assert(polygon:remove())
            assert(edge:remove())
            assert(polyline:remove())
            assert(compound:remove())

            draw.physics.clear()
            draw.physics.world(0, 0)
            local wall = draw.physics.body({
                box = { width = 2, height = 100 }, x = 0, y = 0, type = "static"
            })
            local bullet = draw.physics.body({
                circle = { radius = 1 }, x = -10, y = 0, vx = 1000, bullet = true
            })
            draw.physics.step(1 / 60)
            local x, y = bullet:position()
            assert(x < 2)
            assert(wall:remove())
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_shape_helpers_and_joint_shortcuts() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)

            local ball = draw.physics.circle(10, 20, 3, { mass = 1 })
            assert(tostring(ball) == "Body(1)")
            assert(ball:containsPoint(10, 20))

            local floor = draw.physics.box(0, 50, 100, 4, { static = true })
            local rect = draw.physics.rect(40, 0, 10, 6)
            local rectangle = draw.physics.rectangle({
                x = 60, y = 0, width = 10, height = 6
            })
            local cap = draw.physics.capsule(80, 0, 2, 10)
            local poly = draw.physics.polygon(100, 0, {
                -5, -5, 5, -5, 5, 5, -5, 5
            })
            local poly2 = draw.physics.polygon(
                { -5, -5, 5, -5, 5, 5, -5, 5 },
                { x = 120, y = 0 }
            )
            local poly3 = draw.physics.poly({
                x = 140, y = 0,
                points = { -5, -5, 5, -5, 5, 5, -5, 5 },
            })
            local line = draw.physics.line(0, 80, 100, 80, { static = true })
            local segment = draw.physics.segment({
                x1 = 0, y1 = 90, x2 = 100, y2 = 90, static = true
            })
            local lx, ly = line:position()
            assert(lx == 50 and ly == 80)
            assert(draw.physics.bodyCount() == 10)

            local distance = draw.physics.distance(ball, rect, { length = 10 })
            local spring = draw.physics.spring(ball, rect, { rest = 10 })
            local pin = draw.physics.pin(ball, rect)
            local prismatic = draw.physics.prismatic(ball, rect, {
                axis = "x", min = 0, max = 10,
            })
            local slot = draw.physics.pinSlot(ball, rect, {
                axis = "y", min = -5, max = 5,
            })
            local rope = draw.physics.rope(ball, rect, { length = 20 })
            local weld = draw.physics.weld(ball, rect)
            local motor = draw.physics.motor(ball, rect, { speed = 10, torque = 5 })
            assert(distance and spring and pin and prismatic)
            assert(slot and rope and weld and motor)
            assert(draw.physics.jointCount() == 8)

            draw.physics.gravity(0, 10)
            local gx, gy = draw.physics.gravity()
            assert(gx == 0 and gy == 10)
            draw.physics.step(1 / 60)

            assert(ball:remove())
            assert(floor:remove())
            assert(rect:remove())
            assert(rectangle:remove())
            assert(cap:remove())
            assert(poly:remove())
            assert(poly2:remove())
            assert(poly3:remove())
            assert(line:remove())
            assert(segment:remove())
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_stats_queries_joints_and_soft_bodies() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)
            local anchor = draw.physics.body({
                box = { width = 2, height = 2 }, x = 0, y = 0, type = "static"
            })
            local slider = draw.physics.body({
                box = { width = 2, height = 2 }, x = 10, y = 0
            })
            local prismatic = draw.physics.joint("prismatic", anchor, slider, {
                axis = "x", limits = true, min = 0, max = 5, speed = 1, force = 20
            })
            assert(prismatic, "check 1")

            local hinge = draw.physics.body({
                box = { width = 1, height = 4 }, x = 30, y = 0
            })
            local pin = draw.physics.joint("pin", anchor, hinge, {
                min = -45, max = 45, speed = 30, torque = 10
            })
            assert(pin, "check 2")

            local slot = draw.physics.body({
                circle = { radius = 1 }, x = 50, y = 0
            })
            assert(draw.physics.joint("pinSlot", anchor, slot, { axis = "y", min = -3, max = 3 }), "check 3")

            local hits = draw.physics.queryPoint(10, 0)
            assert(#hits == 1 and tostring(hits[1]) == "Body(2)", "check 4")
            assert(slider:containsPoint(10, 0), "check 5")
            assert(not slider:containsPoint(100, 0), "check 6")
            assert(slider:mass() > 0, "check 7")
            assert(slider:inertia() > 0, "check 8")
            assert(slider:energy() >= 0, "check 9")

            local rope = draw.physics.softBody({
                kind = "rope", x1 = 0, y1 = 100, x2 = 20, y2 = 100,
                segments = 8, pinned = "start", collision = false
            })
            assert(tostring(rope) == "SoftBody(1)", "check 10")
            assert(rope:alive(), "check 11")
            assert(rope:particleCount() == 8, "check 12")
            local x1, y1 = rope:particle(1)
            local x2, y2 = rope:particle(8)
            assert(x1 == 0 and y1 == 100 and x2 == 20 and y2 == 100, "check 13")
            rope:setParticle(8, 21, 100)
            local moved_x, moved_y = rope:particle(8)
            assert(moved_x == 21 and moved_y == 100, "check 14")
            local disk = draw.physics.softBody({
                kind = "disk", x = 60, y = 100, radius = 5, segments = 12,
                collision = false
            })
            assert(disk:volume() > 0, "check 15")
            assert(draw.physics.softBodyCount() == 2, "check 16")
            assert(#draw.physics.softBodies() == 2, "check 17")

            draw.physics.step(1 / 60)
            local stats = draw.physics.stats()
            assert(stats.bodies == 4, "check 18")
            assert(stats.joints == 3, "check 19")
            assert(stats.softBodies == 2, "check 20")
            assert(stats.contacts >= 0, "check 21")
            assert(stats.stepMs >= 0, "check 22")
            assert(draw.physics.softBodyRemove(rope), "check 23")
            assert(draw.physics.softBodyCount() == 1, "check 24")
            local removed_again = rope:remove()
            assert(removed_again == false, "check 25 got " .. tostring(removed_again))
            assert(disk:remove(), "check 26")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_particles_and_weight() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 10)

            local ball = draw.physics.body({
                circle = { radius = 1 }, x = -100, y = 0, weight = 2
            })
            assert(ball:mass() == 2, "mass")
            assert(ball:weight() == 20, "weight")

            local sand = draw.physics.particles({
                kind = "powder", x = 0, y = 0, count = 100,
                radius = 1, spacing = 2.1, mass = 1,
            })
            assert(tostring(sand) == "Particles(1)", "tostring")
            assert(sand:alive(), "alive")
            assert(sand:count() == 100, "count")
            assert(sand:kind() == "powder", "kind")
            assert(sand:kind("fluid") == "fluid", "setkind")
            assert(sand:radius() == 1, "radius")
            assert(sand:viscosity(0.5) == 0.5, "viscosity")
            assert(sand:friction(0.5) == 0.5, "friction")
            assert(sand:cohesion(2) == 2, "cohesion")
            assert(sand:gravityScale(1) == 1, "gravityScale")
            local r, g, b, a = sand:color()
            assert(r >= 0 and g >= 0 and b >= 0 and a == 1, "color")

            local px, py, pvx, pvy, pm = sand:particle(1)
            assert(math.abs(px + 9.45) < 1e-9 and py == 0 and pvx == 0 and pvy == 0 and pm == 1, "particle1 "..tostring(px)..","..tostring(py)..","..tostring(pm))
            assert(sand:setParticle(1, 5, 6, 10, 20), "setParticle")
            local x, y, vx, vy = sand:particle(1)
            assert(x == 5 and y == 6 and vx == 10 and vy == 20, "getParticle")

            local water = draw.physics.fluid({
                x = 100, y = 0, count = 50, radius = 1, collision = false
            })
            assert(water:kind() == "fluid", "waterKind")
            assert(draw.physics.particleSystemCount() == 2, "systemCount")
            assert(draw.physics.particlesCount() == 150, "particlesCount")
            assert(#draw.physics.particleSystems() == 2, "systems")

            local stats = draw.physics.stats()
            assert(stats.particles == 150, "statsParticlesAfter")
            assert(stats.particleSystems == 2, "statsSystems")
            assert(stats.particlesMs >= 0, "statsMs")
            draw.physics.step(1 / 60)
            stats = draw.physics.stats()
            assert(stats.particles == 150, "statsParticlesAfter")

            local motes = draw.physics.particles({
                kind = "powder", x = 1000, y = 1000, count = 1,
                radius = 1, spacing = 2.1, damping = 0, gravityScale = 0,
                pressure = 0, viscosity = 0, cohesion = 0, collision = false,
                maxVelocity = 1000, category = 4, mask = 4,
            })
            local motes_category, motes_mask = motes:filter()
            assert(motes_category == 4 and motes_mask == 4, "particleFilter")
            assert(motes:maxVelocity() == 1000, "particleMaxVelocity")
            local wind = draw.physics.field({
                kind = "wind", x = 1000, y = 1000, radius = 100,
                strength = 600, direction = 0, falloff = "constant",
                category = 4, mask = 4,
            })
            local _, _, mvx, mvy = motes:particle(1)
            assert(mvx == 0 and mvy == 0, "moteStart")
            draw.physics.step(1 / 60)
            _, _, mvx, mvy = motes:particle(1)
            assert(math.abs(mvx - 10) < 1e-6, "particleFieldVx "..tostring(mvx))
            assert(math.abs(mvy) < 1e-9, "particleFieldVy")

            local skip_category, skip_mask = motes:filter(8, 8)
            assert(skip_category == 8 and skip_mask == 8, "particleFilterSet")
            draw.physics.step(1 / 60)
            _, _, mvx, mvy = motes:particle(1)
            assert(math.abs(mvx - 10) < 1e-6, "particleFilterSkip")
            assert(math.abs(mvy) < 1e-9, "particleFilterSkipVy")

            motes:setParticle(1, 1000, 1000, 99999, 0)
            draw.physics.step(1 / 60)
            _, _, mvx, mvy = motes:particle(1)
            assert(mvx <= 1000.0001, "particleMaxSpeed "..tostring(mvx))
            assert(wind:remove() and motes:remove(), "particleFieldRemove")

            assert(draw.physics.particlesClear(), "clear")
            assert(sand:count() == 0 and water:count() == 0, "clearCount")
            assert(sand:remove(), "remove")
            assert(not sand:remove(), "removeAgain")
            assert(not sand:alive(), "notAlive")
            assert(ball:remove(), "ballRemove")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_bugfixes_filters_inertia_queries_clear_and_joints() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)

            local wall = draw.physics.body({
                shape = "box", width = 40, height = 20,
                x = 0, y = 0, type = "static", category = 2, mask = 2
            })
            local blocked = draw.physics.particles({
                kind = "powder", x = 0, y = -20, count = 1, radius = 1,
                gravityScale = 0, pressure = 0, viscosity = 0, cohesion = 0,
                damping = 0, restitution = 0, collision = true,
                category = 2, mask = 2, maxVelocity = 0
            })
            blocked:setParticle(1, 0, -20, 0, 200)
            for i = 1, 12 do draw.physics.step(1 / 60) end
            local _, by = blocked:particle(1)
            assert(by <= -10.5, "particleBlocked "..tostring(by))

            blocked:filter(4, 4)
            blocked:setParticle(1, 0, -20, 0, 200)
            for i = 1, 12 do draw.physics.step(1 / 60) end
            _, by = blocked:particle(1)
            assert(by > 1, "particleFilterIgnored "..tostring(by))
            assert(blocked:remove() and wall:remove())

            draw.physics.clear()
            local single = draw.physics.body({
                circle = { radius = 5 }, x = 0, y = 0, mass = 1
            })
            local compound = draw.physics.body({
                parts = {
                    { circle = { radius = 5 }, x = -20 },
                    { circle = { radius = 5 }, x = 20 },
                },
                mass = 2, x = 0, y = 0
            })
            local expected = 2 * (single:inertia() + 400)
            assert(math.abs(compound:inertia() - expected) < 1e-3,
                "compoundInertia "..tostring(compound:inertia()).." vs "..tostring(expected))
            assert(compound:remove() and single:remove())

            draw.physics.clear()
            draw.physics.world(100, 200)
            assert(draw.physics.sleeping(true))
            assert(draw.physics.breakdown(0.25) == 0.25)
            local probe = draw.physics.body({
                circle = { radius = 5 }, x = 0, y = 0
            })
            assert(#draw.physics.queryCircle(0, 0, 10, 2, 2) == 1, "filterQueryBefore")
            assert(probe:filter(4, 4))
            assert(#draw.physics.queryCircle(0, 0, 10, 2, 2) == 0, "filterQueryAfter")
            assert(probe:sensor(true))
            assert(draw.physics.stats().contacts == 0)
            draw.physics.clear()
            local gx, gy = draw.physics.gravity()
            assert(gx == 100 and gy == 200, "clearGravity")
            assert(draw.physics.sleeping() == true, "clearSleeping")
            assert(draw.physics.breakdown() == 0.25, "clearBreakdown")
            assert(draw.physics.stats().bodies == 0 and draw.physics.stats().stepMs == 0)

            draw.physics.world(0, 0)
            local soft = draw.physics.softBody({
                kind = "disk", x = 0, y = 0, radius = 8, segments = 8, collision = true
            })
            draw.physics.step(1 / 60)
            assert(draw.physics.softBodyRemove(soft), "softRemove")
            local soft_hits = draw.physics.raycastAll(-50, 0, 50, 0)
            assert(#soft_hits == 0, "softRemovedQueries "..tostring(#soft_hits))

            local a = draw.physics.body({ circle = { radius = 2 }, x = 0, y = 0 })
            local b = draw.physics.body({ circle = { radius = 2 }, x = 60, y = 0 })
            local ok, err = pcall(function()
                return draw.physics.joint("weld", a, b, { stiffness = 0.5 })
            end)
            assert(not ok and tostring(err):find("stiffness is not supported", 1, true))
            ok, err = pcall(function()
                return draw.physics.joint("pin", a, b, { damping = 2 })
            end)
            assert(not ok and tostring(err):find("damping must be 0..1", 1, true))
            local soft_rope = draw.physics.rope(a, b, { length = 20, stiffness = 0.5, damping = 1 })
            assert(soft_rope, "softRope")
            for i = 1, 5 do draw.physics.step(1 / 60) end
            local ax, ay = a:position()
            local bx, by = b:position()
            local dist = math.sqrt((bx - ax) ^ 2 + (by - ay) ^ 2)
            assert(dist < 60 and dist >= 19.9, "softRopeDist "..tostring(dist))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_particle_charge_pole_and_swept_collisions() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)

            local electric = draw.physics.field({
                kind = "electric", x = 0, y = 0, radius = 200,
                strength = 100, falloff = "constant"
            })
            local base = {
                kind = "powder", y = 0, count = 1, radius = 1, spacing = 2.1,
                damping = 0, gravityScale = 0, pressure = 0, viscosity = 0,
                cohesion = 0, collision = false
            }
            base.x = 100
            base.charge = 1
            local positive = draw.physics.particles(base)
            base.charge = -1
            local negative = draw.physics.particles(base)
            assert(positive:charge() == 1 and negative:charge() == -1)
            draw.physics.step(1 / 120)
            local _, _, pvx = positive:particle(1)
            local _, _, nvx = negative:particle(1)
            assert(pvx > 0 and nvx < 0, "electricParticles "..tostring(pvx).." "..tostring(nvx))
            assert(positive:charge(0) == 0)
            draw.physics.step(1 / 120)
            local _, _, idle = positive:particle(1)
            assert(math.abs(idle - pvx) < 1e-9, "electricChargeDisabled")
            assert(electric:remove() and positive:remove() and negative:remove())

            local magnetic = draw.physics.field({
                kind = "magnetic", x = 0, y = 0, radius = 200,
                strength = 100, falloff = "constant"
            })
            base.charge = 0
            base.magneticPole = -1
            local polarized = draw.physics.particles(base)
            assert(polarized:pole() == -1 and polarized:pole(2) == 2)
            assert(polarized:pole(-1) == -1)
            draw.physics.step(1 / 120)
            local _, _, mpvx = polarized:particle(1)
            assert(mpvx < 0, "magneticParticles "..tostring(mpvx))
            local ok = pcall(function() return polarized:charge(1e13) end)
            assert(not ok, "particleChargeRange")
            assert(magnetic:remove() and polarized:remove())

            draw.physics.clear()
            local wall = draw.physics.body({
                shape = "box", width = 2, height = 400,
                x = 300, y = 0, type = "static", category = 2, mask = 2
            })
            assert(#draw.physics.queryCircle(300, 0, 5, 2, 2) == 1, "wallQuery")
            assert(draw.physics.raycast(100, 0, 400, 0, 2, 2) ~= nil, "wallRay")
            local fast = draw.physics.particles({
                kind = "powder", x = 100, y = 0, count = 1, radius = 2,
                spacing = 4.1, damping = 0, gravityScale = 0,
                pressure = 0, viscosity = 0, cohesion = 0,
                restitution = 0, collision = true,
                category = 2, mask = 2, maxVelocity = 0
            })
            fast:setParticle(1, 100, 0, 3000, 0)
            for i = 1, 2 do draw.physics.step(1 / 30) end
            local fx, _, fvx = fast:particle(1)
            assert(fx < 299 and fvx <= 0, "sweptWall "..tostring(fx).." "..tostring(fvx))

            fast:filter(4, 4)
            fast:setParticle(1, 100, 0, 3000, 0)
            for i = 1, 4 do draw.physics.step(1 / 30) end
            fx, _, fvx = fast:particle(1)
            assert(fx > 301 and fvx > 0, "sweptFilter "..tostring(fx))
            assert(fast:remove() and wall:remove())
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn fluid_levels_out_unlike_powder() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local function settle(kind, params)
                draw.physics.clear()
                draw.physics.world(0, 600)
                draw.physics.body({ shape = "box", width = 500, height = 20, x = 0, y = 200, type = "static" })
                draw.physics.body({ shape = "box", width = 20, height = 200, x = -250, y = 100, type = "static" })
                draw.physics.body({ shape = "box", width = 20, height = 200, x = 250, y = 100, type = "static" })
                local opts = {
                    kind = kind, x = 0, y = 0, count = 144, radius = 2.5, spacing = 5.2,
                    collision = true, maxVelocity = 2000
                }
                for k, v in pairs(params or {}) do opts[k] = v end
                local sys = draw.physics.particles(opts)
                for _ = 1, 180 do draw.physics.step(1 / 60) end
                local minx, maxx, miny, maxy = 1e9, -1e9, 1e9, -1e9
                for i = 1, sys:count() do
                    local x, y = sys:particle(i)
                    minx = math.min(minx, x)
                    maxx = math.max(maxx, x)
                    miny = math.min(miny, y)
                    maxy = math.max(maxy, y)
                end
                sys:remove()
                return { width = maxx - minx, height = maxy - miny, miny = miny, maxy = maxy }
            end
            local water = settle("fluid", {})
            local sand = settle("powder", {})
            assert(water.width > sand.width * 2.0, "fluidSpread "..tostring(water.width).." vs "..tostring(sand.width))
            assert(water.height < sand.height * 0.85, "fluidFlat "..tostring(water.height).." vs "..tostring(sand.height))
            assert(water.miny > 100 and water.miny < 190, "fluidFloor "..tostring(water.miny))
            assert(sand.miny > 140 and sand.maxy < 200, "powderFloor "..tostring(sand.miny)..".."..tostring(sand.maxy))
            local stiff = settle("fluid", { pressure = 100, viscosity = 0.1 })
            assert(stiff.miny > 0 and stiff.maxy < 195, "fluidStiffBounds "..tostring(stiff.miny)..".."..tostring(stiff.maxy))
            assert(stiff.width > 300, "fluidStiffSpread "..tostring(stiff.width))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn fluid_holds_droplets_and_splashes_inelastically() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local function bounds(sys)
                local minx, maxx, miny, maxy = 1e9, -1e9, 1e9, -1e9
                for i = 1, sys:count() do
                    local x, y = sys:particle(i)
                    minx = math.min(minx, x)
                    maxx = math.max(maxx, x)
                    miny = math.min(miny, y)
                    maxy = math.max(maxy, y)
                end
                return { width = maxx - minx, height = maxy - miny, miny = miny }
            end
            draw.physics.clear()
            draw.physics.world(0, 600)
            local drop = draw.physics.particles({
                kind = "fluid", x = 0, y = 0, count = 25,
                radius = 2.5, spacing = 5.2, collision = false, maxVelocity = 2000
            })
            for _ = 1, 60 do draw.physics.step(1 / 60) end
            local held = bounds(drop)
            assert(held.width < 40 and held.height < 40, "dropCohesion "..tostring(held.width).."x"..tostring(held.height))
            drop:remove()

            draw.physics.clear()
            draw.physics.world(0, 600)
            draw.physics.body({ shape = "box", width = 500, height = 20, x = 0, y = 200, type = "static" })
            draw.physics.body({ shape = "box", width = 20, height = 200, x = -250, y = 100, type = "static" })
            draw.physics.body({ shape = "box", width = 20, height = 200, x = 250, y = 100, type = "static" })
            local splash = draw.physics.particles({
                kind = "fluid", x = 0, y = -100, vx = 120, count = 80,
                radius = 2.5, spacing = 5.2, maxVelocity = 2000
            })
            local rebound = 1e9
            for i = 1, 180 do
                draw.physics.step(1 / 60)
                if i > 55 then rebound = math.min(rebound, bounds(splash).miny) end
            end
            assert(rebound > 100, "splashRebound "..tostring(rebound))
            local settled = bounds(splash)
            assert(settled.miny > 160 and settled.height < 30, "splashSettle "..tostring(settled.miny).." h="..tostring(settled.height))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn fluid_splash_damping_follows_viscosity_independently_of_cohesion() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local function splash(viscosity)
                draw.physics.clear()
                draw.physics.world(0, 600)
                draw.physics.body({ shape = "box", width = 500, height = 20, x = 0, y = 200, type = "static" })
                draw.physics.body({ shape = "box", width = 20, height = 200, x = -250, y = 100, type = "static" })
                draw.physics.body({ shape = "box", width = 20, height = 200, x = 250, y = 100, type = "static" })
                local sys = draw.physics.particles({
                    kind = "fluid", x = 0, y = -100, vx = 120, count = 80,
                    radius = 2.5, spacing = 5.2, cohesion = 0,
                    viscosity = viscosity, maxVelocity = 2000
                })
                local rebound = 1e9
                for i = 1, 180 do
                    draw.physics.step(1 / 60)
                    if i > 55 then
                        for j = 1, sys:count() do
                            local _, y = sys:particle(j)
                            rebound = math.min(rebound, y)
                        end
                    end
                end
                local miny, maxy = 1e9, -1e9
                for j = 1, sys:count() do
                    local _, y = sys:particle(j)
                    miny = math.min(miny, y)
                    maxy = math.max(maxy, y)
                end
                return { rebound = rebound, miny = miny, height = maxy - miny }
            end
            local damped = splash(0.3)
            local elastic = splash(0)
            assert(damped.rebound > elastic.rebound + 40,
                "viscosityDamping "..tostring(damped.rebound).." vs "..tostring(elastic.rebound))
            assert(damped.miny > 160 and damped.height < 30,
                "viscositySettle "..tostring(damped.miny).." h="..tostring(damped.height))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn fluid_walls_contain_extreme_impact() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 1200)
            draw.physics.body({ shape = "box", width = 200, height = 1.5, x = 0, y = 100, type = "static" })
            draw.physics.body({ shape = "box", width = 2, height = 260, x = -70, y = -20, type = "static" })
            draw.physics.body({ shape = "box", width = 2, height = 260, x = 70, y = -20, type = "static" })
            draw.physics.body({ shape = "circle", radius = 12, x = 0, y = 70, type = "static" })
            local s = draw.physics.fluid({
                x = 0, y = -200, count = 160, radius = 2, spacing = 4.1,
                vy = 2500, pressure = 150, maxVelocity = 6000, friction = 0.05,
            })
            for _ = 1, 180 do draw.physics.step(1 / 60) end
            for i = 1, s:count() do
                local x, y = s:particle(i)
                assert(x == x and y == y, "nan particle " .. i)
                assert(y < 99.25, "escaped floor at " .. tostring(y) .. " particle " .. i)
                assert(x > -69 and x < 69, "escaped side wall x=" .. tostring(x) .. " particle " .. i)
            end
            draw.physics.clear()
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn particle_coupling_and_sleep_behavior() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local function stream_hit(coupling)
                draw.physics.clear()
                draw.physics.world(0, 0)
                local box = draw.physics.body({ shape = "box", width = 20, height = 20, x = 0, y = 0 })
                draw.physics.fluid({
                    x = -80, y = 0, count = 81, radius = 2, spacing = 4.1,
                    vx = 400, gravityScale = 0, coupling = coupling, damping = 0,
                    cohesion = 0, viscosity = 0.2,
                })
                for _ = 1, 60 do draw.physics.step(1 / 60) end
                local vx = box:velocity()
                box:remove()
                return vx
            end
            local vx0 = stream_hit(0)
            local vx1 = stream_hit(1)
            local vx2 = stream_hit(2)
            assert(math.abs(vx0) < 1e-3, "coupling=0 velocity " .. tostring(vx0))
            assert(vx1 > 100 and math.abs(vx2 - 2 * vx1) < vx1 * 0.1,
                "coupling scale " .. tostring(vx1) .. " " .. tostring(vx2))

            draw.physics.clear()
            draw.physics.world(0, 600)
            draw.physics.sleeping(true)
            draw.physics.body({ shape = "box", width = 200, height = 20, x = 0, y = 20, type = "static" })
            local sleeper = draw.physics.body({ shape = "circle", radius = 10, x = 0, y = -5 })
            for _ = 1, 120 do draw.physics.step(1 / 60) end
            assert(sleeper:sleeping(), "sleeper did not fall asleep")
            local sx0, sy0 = sleeper:position()
            draw.physics.fluid({
                x = 0, y = -40, count = 30, radius = 2, spacing = 4.1,
                collision = true, coupling = 0,
            })
            for _ = 1, 90 do draw.physics.step(1 / 60) end
            local sx1, sy1 = sleeper:position()
            assert(sleeper:sleeping(), "coupling=0 particles woke sleeping body")
            assert(math.abs(sx1 - sx0) < 1e-3 and math.abs(sy1 - sy0) < 1e-3,
                "coupling=0 particles moved sleeping body")
            draw.physics.clear()
            draw.physics.sleeping(true)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn fluid_buoyancy_floats_light_body_more_than_without_coupling() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local function buoy(mass, coupling)
                draw.physics.clear()
                draw.physics.world(0, 600)
                draw.physics.body({ shape = "box", width = 260, height = 20, x = 0, y = 200, type = "static" })
                draw.physics.body({ shape = "box", width = 20, height = 400, x = -120, y = 0, type = "static" })
                draw.physics.body({ shape = "box", width = 20, height = 400, x = 120, y = 0, type = "static" })
                local w = draw.physics.fluid({
                    x = 0, y = 40, count = 400, radius = 2, spacing = 4.1, coupling = coupling,
                })
                for _ = 1, 100 do draw.physics.step(1 / 60) end
                local miny = 1e9
                for i = 1, w:count() do local _, y = w:particle(i); miny = math.min(miny, y) end
                local b = draw.physics.body({
                    shape = "box", width = 30, height = 30, x = 0, y = miny - 35, mass = mass,
                })
                for _ = 1, 200 do draw.physics.step(1 / 60) end
                local _, by = b:position()
                b:remove()
                return by
            end
            local floating = buoy(6, 1)
            local sunk = buoy(6, 0)
            assert(floating < sunk - 10,
                "buoyancy float " .. tostring(floating) .. " sunk " .. tostring(sunk))
            assert(floating < 178 and sunk > 168,
                "buoyancy bounds float " .. tostring(floating) .. " sunk " .. tostring(sunk))
            draw.physics.clear()
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn fluid_metaballs_render_smooth_connected_water() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("mb_bg", 10, 20, 30)
            local canvas = draw.canvas(160, 120, "mb_bg")
            draw.setCanvas(canvas)
            draw.physics.clear()
            draw.physics.world(0, 0)

            local water = draw.physics.fluid({
                x = 0, y = 0, count = 4, radius = 3, spacing = 6.15,
                gravityScale = 0, collision = false, color = { 200, 40, 60 },
            })
            assert(water:metaballs() == true, "fluid metaballs default")
            water:setParticle(1, 40, 40)
            water:setParticle(2, 48, 40)
            water:setParticle(3, 120, 20)
            water:setParticle(4, 120, 95)

            local function is_water(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r > 180 and g < 70 and b < 90
            end
            local function is_solid_water(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r == 200 and g == 40 and b == 60
            end
            local function is_bg(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r < 20 and g > 10 and g < 30 and b > 20 and b < 40
            end

            draw.clear("mb_bg")
            draw.physics.drawParticles()
            assert(is_solid_water(40, 40) and is_solid_water(48, 40), "droplet centers missing")
            assert(is_solid_water(44, 40), "metaballs did not bridge close droplets")
            assert(is_bg(80, 40) and is_bg(20, 40), "metaballs leaked into empty space")

            assert(water:metaballs(false) == false and water:metaballs() == false)
            draw.clear("mb_bg")
            draw.physics.drawParticles()
            local c1r = select(1, draw.getpixel(40, 40))
            local c2r = select(1, draw.getpixel(48, 40))
            local bridger = select(1, draw.getpixel(44, 40))
            assert(c1r > 170 and c2r > 170, "circle fallback centers missing: " .. tostring(c1r))
            assert(bridger < c1r - 20, "metaballs=false still drew solid bridge: " .. tostring(bridger))

            water:remove()
            local sand = draw.physics.powder({
                x = 0, y = 0, count = 2, radius = 3, spacing = 8,
                gravityScale = 0, collision = false, metaballs = true, color = { 40, 200, 60 },
            })
            sand:setParticle(1, 40, 80)
            sand:setParticle(2, 48, 80)
            draw.clear("mb_bg")
            draw.physics.drawParticles()
            local r = select(1, draw.getpixel(40, 80))
            assert(r < 100 and select(2, draw.getpixel(40, 80)) > 180, "powder missing")
            assert(is_bg(44, 80), "powder used metaballs")
            sand:remove()
            draw.physics.clear()
            draw.setCanvas(nil)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn particle_temperature_freezes_ice_and_boils_steam() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 600)
            local water = draw.physics.fluid({
                x = 0, y = 0, count = 64, radius = 2.5, spacing = 5.2,
                freeze = 0, boil = 100, temperature = 20, cooling = 0, conduction = 0,
                collision = false, metaballs = false, maxVelocity = 2000,
            })
            assert(water:temperature() == 20 and water:ambient() == 20, "defaultTemp")
            assert(water:phase(1) == "liquid", "initialLiquid")

            water:temperature(-10)
            draw.physics.step(1 / 60)
            assert(water:phase(1) == "solid" and water:heat(1) == -10, "iceFroze")

            water:temperature(150)
            draw.physics.step(1 / 60)
            assert(water:phase(1) == "gas", "steamBoiled")
            local before = select(2, water:particle(1))
            for _ = 1, 45 do draw.physics.step(1 / 60) end
            local after = select(2, water:particle(1))
            assert(after < before - 20, "steamRises "..tostring(before).." -> "..tostring(after))

            water:temperature(20)
            draw.physics.step(1 / 60)
            assert(water:phase(1) == "liquid", "steamCondensed")

            water:temperature(-20)
            draw.physics.step(1 / 60)
            assert(water:phase(1) == "solid", "waterRefroze")
            water:temperature(5)
            draw.physics.step(1 / 60)
            assert(water:phase(1) == "liquid", "iceMelted")
            water:remove()
            draw.physics.clear()
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn sand_melts_to_lava_and_resolidifies() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("thermal_bg", 10, 20, 30)
            local canvas = draw.canvas(240, 180, "thermal_bg")
            draw.setCanvas(canvas)
            draw.physics.clear()
            draw.physics.world(0, 600)
            draw.physics.body({ shape = "box", width = 300, height = 20, x = 120, y = 160, type = "static" })
            local sand = draw.physics.powder({
                x = 120, y = 30, count = 120, radius = 2.5, spacing = 5.2,
                freeze = 1500, temperature = 20, cooling = 0, conduction = 0,
                collision = true, metaballs = false, maxVelocity = 2000,
                color = { 210, 180, 120 }, liquidColor = { 255, 80, 20 },
            })
            local function bounds()
                local minx, maxx = 1e9, -1e9
                for i = 1, sand:count() do
                    local x = select(1, sand:particle(i))
                    minx = math.min(minx, x)
                    maxx = math.max(maxx, x)
                end
                return maxx - minx
            end
            for _ = 1, 120 do draw.physics.step(1 / 60) end
            local cold = bounds()
            assert(sand:phase(1) == "solid", "coldSand")

            sand:temperature(1600)
            draw.physics.step(1 / 60)
            assert(sand:phase(1) == "liquid", "sandMelted")
            for _ = 1, 120 do draw.physics.step(1 / 60) end
            local hot = bounds()
            assert(hot > cold * 1.3, "lavaFlows "..tostring(cold).." -> "..tostring(hot))

            local px = math.floor(select(1, sand:particle(1)) + 0.5)
            local py = math.floor(select(2, sand:particle(1)) + 0.5)
            draw.clear("thermal_bg")
            draw.physics.drawParticles()
            local r, g, b = draw.getpixel(px, py)
            assert(r > 200 and g < 120 and b < 70, "lavaColor "..tostring(r)..","..tostring(g))

            sand:temperature(20)
            draw.physics.step(1 / 60)
            assert(sand:phase(1) == "solid", "lavaSolidified")
            draw.clear("thermal_bg")
            draw.physics.drawParticles()
            local r2, g2, b2 = draw.getpixel(px, py)
            assert(r2 > 170 and g2 > 140 and b2 > 90, "sandColor "..tostring(r2)..","..tostring(g2))
            sand:remove()
            draw.physics.clear()
            draw.setCanvas(nil)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn heat_fields_heat_and_cool_particles_without_moving_bodies() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)
            local water = draw.physics.fluid({
                x = 100, y = 100, count = 16, radius = 2.5, spacing = 5.2,
                freeze = 0, boil = 100, temperature = 20, cooling = 0, conduction = 0,
                collision = false, gravityScale = 0,
            })
            local heater = draw.physics.field({
                kind = "heat", x = 100, y = 100, radius = 60,
                strength = 400, falloff = "constant",
            })
            local body = draw.physics.body({
                shape = "circle", radius = 10, x = 100, y = 100, type = "dynamic",
            })
            for _ = 1, 15 do draw.physics.step(1 / 60) end
            assert(water:heat(1) > 100 and water:phase(1) == "gas", "heater "..tostring(water:heat(1)))
            local bx, by = body:position()
            assert(math.abs(bx - 100) < 0.01 and math.abs(by - 100) < 0.01, "heatMovedBody")

            heater:strength(-600)
            for _ = 1, 30 do draw.physics.step(1 / 60) end
            assert(water:heat(1) < 0 and water:phase(1) == "solid", "cooler "..tostring(water:heat(1)))
            heater:remove()
            water:remove()
            body:remove()
            draw.physics.clear()
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn particle_conduction_spreads_heat_and_validates_temperature() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)
            local pair = draw.physics.fluid({
                x = 100, y = 100, count = 2, radius = 2, spacing = 4.1,
                temperature = 20, cooling = 0, conduction = 10,
                collision = false, gravityScale = 0,
            })
            pair:heat(1, 200)
            for _ = 1, 10 do draw.physics.step(1 / 60) end
            assert(pair:heat(1) < 200 and pair:heat(2) > 25, "conduction "..tostring(pair:heat(1)).." "..tostring(pair:heat(2)))
            assert(not pcall(function() return pair:temperature(1e9) end), "tempRange")
            assert(not pcall(function() return pair:freeze("cold") end), "freezeType")
            assert(pair:freeze(0) == 0, "freezeSet")
            assert(not pcall(function() return pair:boil(-500) end), "boilOrder")
            assert(pair:freeze(false) == nil and pair:boil(false) == nil, "thresholdClear")
            assert(pair:cooling(0.5) == 0.5 and pair:conduction(1.5) == 1.5, "rates")
            pair:remove()
            draw.physics.clear()
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn api_contracts_match_help_and_docs() -> mlua::Result<()> {
        let lua = Lua::new();
        let help = super::MODULE_HELP
            .iter()
            .find(|(name, _)| *name == "shader")
            .expect("shader help")
            .1;
        let start = help.find("[[").expect("shader example") + 2;
        let end = help[start..].find("]]").expect("shader example end") + start;
        lua.globals()
            .set("HELP_FRAG", help[start..end].to_string())?;
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local sh = draw.shader.new("help_example", HELP_FRAG)
            assert(sh:source():find("v3 += 0.5", 1, true))
            sh:remove()
            assert(draw.help("open") == "draw.open(width, height) -> boolean")
            assert(draw.help("title") == "draw.title([text]) -> string")
            local previous_title = draw.title("Contract test")
            assert(type(previous_title) == "string")
            assert(draw.title() == "Contract test")
            local previous_alpha = draw.alpha(128)
            assert(type(previous_alpha) == "number")
            assert(draw.alpha(255) == 128)
            assert(draw.term.open(2000, 2000))
            draw.term.close()
            local ok, err = pcall(draw.term.open, "bad", 10)
            assert(not ok and tostring(err):find("numeric width"))
            local ok2, err2 = pcall(draw.listDir, "/nonexistent/draw_test_dir")
            assert(not ok2 and tostring(err2):find("draw.listDir"))
            local ok3, err3 = pcall(draw.emit, "bad", 0, 1, 1, 1, "white")
            assert(not ok3 and tostring(err3):find("numeric x"))
            local ok4, err4 = pcall(draw.ttfText, "bad", 0, "ui", "A")
            assert(not ok4 and tostring(err4):find("numeric x"))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn legacy_api_surface_is_complete() -> mlua::Result<()> {
        let lua = Lua::new();
        let draw = create_module(&lua)?;
        assert!(super::HELP.len() > 50);
        for (name, _) in super::HELP {
            assert!(!draw.get::<Value>(*name)?.is_nil(), "missing draw.{}", name);
        }
        for name in [
            "fill", "new", "line", "physics", "audio", "shader", "term", "import",
        ] {
            assert!(
                draw.get::<mlua::Table>(name).is_ok(),
                "missing module draw.{}",
                name
            );
        }
        for &(_, names) in super::HELP_GROUPS {
            for &name in names {
                assert!(
                    super::HELP.iter().any(|(entry, _)| *entry == name),
                    "help group references unknown draw.{}",
                    name
                );
            }
        }
        for &(name, _) in super::HELP {
            assert!(
                super::HELP_GROUPS
                    .iter()
                    .any(|&(_, names)| names.contains(&name)),
                "draw.{} is missing from help groups",
                name
            );
        }
        assert!(draw.get::<Value>("square")?.is_nil());
        assert!(draw.get::<Value>("roundrect")?.is_nil());
        assert!(draw.get::<Value>("physicsworld")?.is_nil());
        Ok(())
    }

    #[test]
    fn help_is_grouped_and_module_specific() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            local lines = {}
            local saved = print
            print = function(message) lines[#lines + 1] = message end
            local result = draw.help()
            print = saved
            assert(result == nil)
            assert(#lines == 1)
            local overview = lines[1]
            assert(overview:find("Примитивы", 1, true))
            assert(overview:find("draw.circle", 1, true))
            assert(overview:find("draw.physics.*", 1, true))
            assert(draw.help("pixel") == "draw.pixel(x, y, color)")
            assert(draw.help("physics"):find("draw.physics.body", 1, true))
            assert(draw.help("physics"):find("draw.physics.field", 1, true))
            assert(draw.help("physics"):find("draw.physics.queryCircle", 1, true))
            assert(draw.help("physics"):find("draw.physics.queryPoint", 1, true))
            assert(draw.help("physics"):find("draw.physics.circle", 1, true))
            assert(draw.help("physics"):find("draw.physics.spring", 1, true))
            assert(draw.help("physics"):find("draw.physics.softBody", 1, true))
            assert(draw.help("physics"):find("draw.physics.particles", 1, true))
            assert(draw.help("physics"):find("body:weight", 1, true))
            assert(draw.help("physics"):find("draw.physics.stats", 1, true))
            assert(draw.help("physics"):find("draw.physics.sleeping", 1, true))
            assert(draw.help("shader"):find("Shadran", 1, true))
            assert(draw.help("shader"):find("s.if_", 1, true))
            assert(draw.help("shader"):find("s.while_", 1, true))
            assert(draw.help("shader"):find("s.for_", 1, true))
            assert(draw.help("shader"):find("shader:setParam", 1, true))
            assert(draw.help("audio"):find("draw.audio.playSample", 1, true))
            assert(draw.help("import"):find("draw.import.image", 1, true))
            assert(draw.help("import"):find("draw.import.gif", 1, true))
            assert(draw.help("canvas"):find("draw.canvas.create", 1, true))
            assert(draw.help("particle"):find("draw.particle.add", 1, true))
            assert(draw.help("tween"):find("draw.tween.create", 1, true))
            assert(draw.help("tilemap"):find("draw.tilemap.draw", 1, true))
            assert(draw.help("setCanvas"):find("deprecated", 1, true))
            assert(draw.help("missing") == nil)
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn window_and_text_input_api_is_available() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            assert(draw.fullscreen() == false)
            assert(draw.fullscreen(true) == true)
            assert(draw.resizable() == true)
            assert(draw.resizable(false) == false)
            assert(draw.cursor() == "default")
            assert(draw.cursor("text") == "text")
            assert(draw.cursor("not-allowed") == "notAllowed")
            assert(not pcall(draw.cursor, "bogus"))
            assert(draw.ime() == true)
            assert(draw.ime(false) == false)
            assert(draw.textInput() == "")
            assert(draw.resize(64, 32))
            assert(draw.width() == 64 and draw.height() == 32)
            assert(not pcall(draw.resize, 0, 10))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn modules_named_fields_flat_bodies_and_dynamic_limits() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("red", 255, 0, 0)
            draw.palette("blue", 0, 0, 255)

            local canvas = draw.canvas.create(4, 4, "red")
            assert(canvas == 1)
            assert(draw.canvas(2, 2, "blue") == 2)
            assert(draw.canvas.size(canvas) == 4)
            assert(draw.canvas.count() == 2)
            assert(draw.canvas.remove(canvas))
            assert(draw.canvas.count() == 1)

            local particle = draw.particle.add(0, 0, 1, 1, 1, "red")
            assert(particle == 1)
            assert(draw.particle(0, 0, 1, 1, 1, "blue") == 2)
            assert(draw.particle.emit(0, 0, 1, 1, 1, "red") == 1)
            assert(draw.particle.count() == 3)
            draw.particle.update(1 / 60)
            assert(draw.particle.draw())
            assert(draw.particle.clear())

            local tween = draw.tween.create(0, 10, 1)
            assert(tween == 1)
            assert(draw.tween(0, 10, 1) == 2)
            assert(draw.tween.count() == 2)
            local value, done = draw.tween.value(tween)
            assert(value == 0 and done == false)
            draw.tween.update(0.5)
            assert(draw.tween.remove(tween))
            assert(draw.tween.count() == 1)
            assert(draw.tween.clear())

            draw.import.tilemap("level", {rows = {{0}}, tiles = {}, size = 5000})
            assert(draw.tilemap.count() == 1)
            assert(draw.tilemap.draw("level"))
            assert(draw.tilemap.remove("level"))

            local rect = draw.new.fill.rect({x = 1, y = 2, width = 10, height = 20, color = "red"})
            assert(rect.x == 1 and rect.y == 2 and rect.width == 10 and rect.height == 20)
            rect.x = 7
            rect.width = 30
            assert(rect.args[1] == 7 and rect.args[3] == 30)
            assert(draw.draw(rect))
            local segment = draw.new.line.segment(1, 2, 3, 4, "red", 2)
            assert(segment.x1 == 1 and segment.x2 == 3 and segment.lineWidth == 2)
            segment.x2 = 9
            assert(segment.args[3] == 9)
            local label = draw.new.text({x = 1, y = 2, text = "hi", size = 2, color = "red"})
            assert(label.text == "hi" and label.size == 2 and label.color == "red")

            local box = draw.physics.body({shape = "box", width = 20, height = 10, x = 1, y = 2})
            local bx, by = box:position()
            assert(bx == 1 and by == 2)
            local circle = draw.physics.body({shape = "circle", radius = 5, x = 3, y = 4})
            local cx, cy = circle:position()
            assert(cx == 3 and cy == 4)
            for index = 1, 520 do
                draw.physics.body({shape = "circle", radius = 1, x = index, y = 0})
            end
            assert(draw.physics.bodyCount() == 522)
            for index = 1, 300 do
                draw.physics.joint("distance", index, index + 1)
            end
            assert(draw.physics.jointCount() == 300)
            assert(draw.physics.clear())
            assert(draw.physics.bodyCount() == 0)
            assert(draw.physics.jointCount() == 0)

            for index = 1, 1100 do
                draw.palette("color_" .. index, index % 256, 0, 0)
            end
            local long_name = "long_" .. string.rep("x", 100)
            assert(draw.palette(long_name, 1, 2, 3) >= 0)
            assert(draw.palette(1500, 4, 5, 6) == 1500)
            local huge = draw.canvas.create(4097, 1, "red")
            local width = draw.canvas.size(huge)
            assert(width == 4097)
            assert(draw.canvas.remove(huge))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn image_and_file_helpers_work() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        let dir = std::env::temp_dir().join(format!("draw_rs_files_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let base = dir.to_string_lossy().to_string();
        lua.globals().set("BASE", base.clone())?;
        lua.load(
            r##"
            local base = BASE
            local txt = base .. "/hello.txt"
            assert(draw.writeFile(txt, "hello"))
            assert(draw.exists(txt))
            assert(draw.readFile(txt) == "hello")
            local list = draw.listDir(base)
            assert(type(list) == "table")
            local found = false
            for _, name in ipairs(list) do if name == "hello.txt" then found = true end end
            assert(found)

            draw.palette("bg", 0, 0, 0)
            draw.palette("fg", 255, 0, 0)
            local c = draw.canvas(2, 2, "bg")
            draw.setCanvas(c)
            draw.clear("bg")
            draw.pixel(0, 0, "fg")
            local png = base .. "/a.png"
            local bmp = base .. "/a.bmp"
            local qoi = base .. "/a.qoi"
            local ppm = base .. "/a.ppm"
            local pgm = base .. "/a.pgm"
            local pbm = base .. "/a.pbm"
            assert(draw.saveImage(png, c))
            assert(draw.saveImage(bmp, c))
            assert(draw.saveImage(qoi, c))
            assert(draw.saveImage(ppm, c))
            assert(draw.writeFile(pgm, "P2\n2 2\n255\n0 128 255 64\n"))
            assert(draw.writeFile(pbm, "P1\n2 2\n0 1 1 0\n"))
            assert(draw.exists(png))
            local i1 = draw.import.image("p1", png)
            local i2 = draw.import.image("p2", bmp)
            local i3 = draw.import.image("p3", qoi)
            local i4 = draw.import.image("p4", ppm)
            local i5 = draw.import.image("p5", pgm)
            local i6 = draw.import.image("p6", pbm)
            assert(i1 >= 0 and i2 >= 0 and i3 >= 0 and i4 >= 0 and i5 >= 0 and i6 >= 0)
            draw.setCanvas(nil)
            assert(draw.saveImage(base .. "/screen.png"))
            assert(draw.exists(base .. "/screen.png"))
            "##,
        )
        .exec()?;
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn canvas_shape_primitives_rasterize() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("shape_bg", 0, 0, 0)
            draw.palette("shape_fg", 255, 255, 255)
            local canvas = draw.canvas(64, 64, "shape_bg")
            draw.setCanvas(canvas)

            local function white(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r > 200 and g > 200 and b > 200
            end
            local function black(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r < 50 and g < 50 and b < 50
            end

            draw.clear("shape_bg")
            assert(draw.line(0, 32, 63, 32, "shape_fg", 2))
            assert(white(10, 32))
            assert(black(10, 42))
            draw.clear("shape_bg")
            assert(draw.fill.ellipse(32, 32, 20, 10, "shape_fg"))
            assert(white(32, 32))
            assert(black(32, 45))
            draw.clear("shape_bg")
            assert(draw.line.ellipse(32, 32, 20, 10, "shape_fg"))
            assert(black(32, 32))
            assert(white(52, 32))

            draw.clear("shape_bg")
            assert(draw.fill.polygon({
                { x = 10, y = 10 },
                { x = 54, y = 10 },
                { x = 32, y = 54 },
            }, "shape_fg"))
            assert(white(32, 20))
            assert(black(10, 50))
            draw.clear("shape_bg")
            assert(draw.line.polygon({{ 10, 10 }, { 54, 10 }, { 32, 54 }}, "shape_fg"))
            assert(black(32, 30))
            assert(white(32, 10))

            draw.clear("shape_bg")
            assert(draw.fill.roundRect(8, 8, 48, 48, 10, "shape_fg"))
            assert(white(32, 32))
            assert(black(8, 8))
            draw.clear("shape_bg")
            assert(draw.line.roundRect(8, 8, 48, 48, 10, "shape_fg", 2))
            assert(black(32, 32))
            assert(white(8, 32))

            draw.clear("shape_bg")
            assert(draw.arc(32, 32, 20, 0, 180, "shape_fg", 2))
            assert(white(52, 32))
            assert(white(12, 32))
            assert(black(32, 32))

            assert(not pcall(draw.fill.ellipse, 32, 32, -1, 10, "shape_fg"))
            assert(not pcall(draw.fill.polygon, {{ 0, 0 }, { 1, 1 }}, "shape_fg"))
            assert(not pcall(draw.line.arc, 32, 32, -1, 0, 90, "shape_fg"))
            assert(not pcall(draw.fill.roundRect, 8, 8, 48, 48, -1, "shape_fg"))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn object_api_renders() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("obj_bg", 0, 0, 0)
            draw.palette("obj_red", 255, 0, 0)
            draw.palette("obj_green", 0, 255, 0)
            local canvas = draw.canvas(64, 64, "obj_bg")
            draw.setCanvas(canvas)

            local function red(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r > 200 and g < 50 and b < 50
            end
            local function green(x, y)
                local r, g, b = draw.getpixel(x, y)
                return r < 50 and g > 200 and b < 50
            end

            local ball = draw.new.fill.circle({x = 4, y = 4, radius = 3, color = "obj_red"})
            assert(type(ball) == "table")
            assert(ball.__primitive == "fill.circle")
            assert(not red(4, 4))
            assert(draw.draw(ball) == 1)
            assert(red(4, 4))

            draw.clear("obj_bg")
            ball.args[1] = 8
            assert(draw.draw(ball) == 1)
            assert(red(8, 4))
            assert(not red(4, 4))

            draw.clear("obj_bg")
            local immediate = draw.fill.circle(4, 4, 3, "obj_red")
            assert(immediate.__primitive == "fill.circle")
            assert(red(4, 4))

            local index = draw.import.sprite("obj_spr", {"0,0", "0,0"}, {"obj_green"})
            assert(index >= 0)
            local spr = draw.new.sprite({sprite = index, x = 20, y = 16, scale = 2})
            assert(spr.__primitive == "sprite")
            draw.clear("obj_bg")
            assert(draw.draw(spr) == 1)
            assert(green(20, 16))

            draw.clear("obj_bg")
            local mass = draw.massive{ball = ball, hero = spr}
            assert(mass.__massive == true and mass.count == 2)
            assert(draw.draw(mass) == 2)
            assert(red(8, 4))
            assert(green(20, 16))
            draw.clear("obj_bg")
            assert(draw.draw(mass, {"ball"}) == 1)
            assert(red(8, 4))
            assert(not green(20, 16))
            draw.clear("obj_bg")
            assert(draw.draw(mass, {"-ball"}) == 1)
            assert(green(20, 16))
            assert(not red(8, 4))
            draw.clear("obj_bg")
            assert(draw.draw(mass, {}) == 2)
            draw.clear("obj_bg")
            assert(draw.draw(mass, {only = {"hero"}}) == 1)
            draw.clear("obj_bg")
            assert(draw.draw(mass, {except = {"hero"}, "ball"}) == 1)

            local shapes = {
                draw.new.line.segment({x1 = 0, y1 = 0, x2 = 12, y2 = 12, color = "obj_red", width = 1}),
                draw.new.fill.ellipse({x = 16, y = 16, radiusX = 4, radiusY = 2, color = "obj_red"}),
                draw.new.fill.rect({x = 0, y = 0, width = 4, height = 4, color = "obj_red"}),
                draw.new.fill.roundRect({x = 0, y = 0, width = 6, height = 6, radius = 2, color = "obj_red"}),
                draw.new.fill.gradient({x = 0, y = 0, width = 4, height = 4, color1 = "obj_bg", color2 = "obj_red", mode = "horizontal"}),
                draw.new.fill.triangle({x1 = 0, y1 = 0, x2 = 4, y2 = 0, x3 = 0, y3 = 4, color = "obj_red"}),
                draw.new.fill.polygon({points = {{0, 0}, {4, 0}, {0, 4}}, color = "obj_red"}),
                draw.new.line.arc({x = 16, y = 16, radius = 4, startAngle = 0, endAngle = 180, color = "obj_red", lineWidth = 1}),
                draw.new.text({x = 0, y = 0, text = "A", size = 1, color = "obj_red"}),
            }
            draw.clear("obj_bg")
            assert(draw.draw(shapes) == 9)

            assert(not pcall(draw.draw, {{__primitive = "bad"}}))
            assert(not pcall(draw.draw, {draw.new.fill.circle({x = 1, y = 1, radius = -1, color = "obj_red"})}))
            assert(not pcall(draw.sprite, 1))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn canvas_particles_tweens_tilemaps_and_legacy_helpers() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("red", 255, 0, 0)
            draw.palette("blue", 0, 0, 255)
            draw.palette("white", 255, 255, 255)
            assert(type(draw.help) == "function")
            assert(draw.help("pixel"):find("draw.pixel", 1, true))

            local canvas = draw.canvas(4, 4, "red")
            assert(canvas == 1)
            assert(draw.canvasSize(canvas) == 4)
            assert(draw.canvasCount() == 1)
            draw.setCanvas(canvas)
            draw.clear("blue")
            draw.present()
            assert(draw.canvasRemove(canvas))

            local particle = draw.particle(0, 0, 1, 1, 1, "white")
            assert(particle == 1)
            draw.emit(0, 0, 1, 1, 1, "white")
            draw.particleUpdate(1 / 60)
            assert(draw.particleCount() == 2)

            local tween = draw.tween(0, 10, 1, "linear")
            assert(tween == 1)
            assert(draw.tweenUpdate(1 / 60) ~= nil)
            assert(draw.tweenCount() == 1)
            draw.tweenClear()

            draw.palette("gray", 100, 100, 100)
            local index = draw.import.tilemap("level", {rows = {{0}}, tiles = {"gray"}, size = 4, solid = true})
            assert(index == 0)
            assert(draw.tilemapCount() == 1)
            local x, y = draw.camera(10, 20)
            assert(x == 10 and y == 20)
            local wx, wy = draw.screenToWorld(5, 6)
            assert(wx == 15 and wy == 26)
            assert(draw.tilemapRemove("level"))

            local rect = {square = {x = 0, y = 0, width = 10, height = 10}}
            local circle = {circle = {x = 14, y = 5, radius = 5}}
            assert(draw.collision(rect, circle))
            local angle = draw.contactangle(rect, circle, circle)
            assert(type(angle) == "number")

            assert(type(draw.audio.masterVolume(128)) == "number")
            assert(type(draw.audio.musicVolume(128)) == "number")
            assert(type(draw.audio.listener(0, 0, 100)) == "number")
            assert(type(draw.audio.mixerCount()) == "number")
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn import_and_frames_load_png_and_gif() -> mlua::Result<()> {
        let png_path =
            std::env::temp_dir().join(format!("draw_test_{}_hero.png", std::process::id()));
        let gif_path =
            std::env::temp_dir().join(format!("draw_test_{}_hero.gif", std::process::id()));
        std::fs::write(
            &png_path,
            [
                137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0,
                1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248,
                207, 192, 240, 31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68,
                174, 66, 96, 130,
            ],
        )
        .expect("write png");
        std::fs::write(
            &gif_path,
            [
                71, 73, 70, 56, 57, 97, 2, 0, 1, 0, 129, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 33, 255, 11, 78, 69, 84, 83, 67, 65, 80, 69, 50, 46, 48, 3, 1, 0, 0, 0, 33, 249,
                4, 8, 10, 0, 0, 0, 44, 0, 0, 0, 0, 2, 0, 1, 0, 0, 8, 5, 0, 1, 0, 8, 8, 0, 33, 249,
                4, 8, 10, 0, 0, 0, 44, 0, 0, 0, 0, 2, 0, 1, 0, 129, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 8, 5, 0, 1, 0, 8, 8, 0, 59,
            ],
        )
        .expect("write gif");
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.globals()
            .set("png_path", png_path.to_string_lossy().to_string())?;
        lua.globals()
            .set("gif_path", gif_path.to_string_lossy().to_string())?;
        lua.load(
            r##"
            assert(type(draw.import) == "table")
            assert(type(draw.frames) == "function")
            assert(type(draw.sprite) == "function")
            assert(type(draw.draw) == "function")
            assert(draw.spriteimage == nil)
            assert(type(draw.tilemap) == "table")
            local index = draw.import.image(png_path, {256, 1, {}})
            assert(index == 0)
            draw.palette("green", 0, 255, 0)
            local named = draw.import.sprite("box", {"2,2"}, {"green"})
            assert(named == 1)
            assert(draw.draw(0, 0, "box", 2))
            local anim, count, fps = draw.frames("walk", gif_path, {})
            assert(anim == 1)
            assert(count == 2)
            assert(fps == 10)
            assert(draw.draw(0, 0, "walk_0"))
            local gif_anim, gif_count, gif_fps = draw.import.gif("walk2", gif_path, {})
            assert(gif_anim == 2)
            assert(gif_count == 2)
            assert(gif_fps == 10)
            assert(draw.draw(0, 0, "walk2_1"))
            local old_ok = pcall(draw.import, png_path)
            assert(not old_ok)
            "##,
        )
        .exec()?;
        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(gif_path);
        Ok(())
    }

    #[test]
    fn import_namespace_validates_and_dispatches_types() -> mlua::Result<()> {
        let png_path =
            std::env::temp_dir().join(format!("draw_test_{}_import.png", std::process::id()));
        let midi_path =
            std::env::temp_dir().join(format!("draw_test_{}_import.mid", std::process::id()));
        let wav_path =
            std::env::temp_dir().join(format!("draw_test_{}_import.wav", std::process::id()));
        std::fs::write(
            &png_path,
            [
                137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0,
                1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248,
                207, 192, 240, 31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68,
                174, 66, 96, 130,
            ],
        )
        .expect("write png");
        std::fs::write(
            &midi_path,
            [
                77, 84, 104, 100, 0, 0, 0, 6, 0, 0, 0, 1, 0, 96, 77, 84, 114, 107, 0, 0, 0, 19, 0,
                255, 81, 3, 7, 161, 32, 0, 144, 60, 64, 96, 128, 60, 0, 0, 255, 47, 0,
            ],
        )
        .expect("write midi");
        std::fs::write(
            &wav_path,
            [
                82, 73, 70, 70, 37, 0, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0,
                1, 0, 64, 31, 0, 0, 64, 31, 0, 0, 1, 0, 8, 0, 100, 97, 116, 97, 1, 0, 0, 0, 128,
            ],
        )
        .expect("write wav");
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.globals()
            .set("png_path", png_path.to_string_lossy().to_string())?;
        lua.globals()
            .set("midi_path", midi_path.to_string_lossy().to_string())?;
        lua.globals()
            .set("wav_path", wav_path.to_string_lossy().to_string())?;
        lua.load(
            r##"
            assert(type(draw.import) == "table")
            for _, method in ipairs({"image", "sprite", "font", "ttf", "audio", "midi", "melody", "tilemap", "gif"}) do
                assert(type(draw.import[method]) == "function")
            end

            local ok, err = pcall(draw.import, png_path)
            assert(not ok)
            assert(tostring(err):find("namespace", 1, true))

            local image = draw.import.image("img", png_path)
            assert(image == 0)
            local font = draw.import.font("pix", png_path, {cellw = 1, cellh = 1, first = 65})
            assert(font == 1)
            local sprite = draw.import.sprite("box", {rows = {"1,1"}, palette = {{255, 255, 255}}})
            assert(sprite == 2)

            local midi, speed = draw.import.midi("song", midi_path)
            assert(midi == 0)
            assert(speed > 0)
            assert(draw.import.melody("mel", {"C4"}) == 1)

            local sound = draw.import.audio("beep", wav_path, {mode = "sample"})
            assert(type(sound) == "userdata")
            assert(sound:name() == "beep")
            assert(sound:kind() == "sample")

            local bad_audio, audio_err = pcall(draw.import.audio, "bad", png_path, {mode = "broken"})
            assert(not bad_audio)
            assert(tostring(audio_err):find("unknown mode", 1, true))

            local bad_ttf, ttf_err = pcall(draw.import.ttf, png_path)
            assert(not bad_ttf)
            assert(tostring(ttf_err):find("invalid font", 1, true))

            local bad_gif, gif_err = pcall(draw.import.gif, png_path)
            assert(not bad_gif)
            assert(tostring(gif_err):find("GIF", 1, true))

            local bad_map, map_err = pcall(draw.import.tilemap, "bad", {rows = {{0}}, tiles = {}, size = 0})
            assert(not bad_map)
            assert(tostring(map_err):find("size", 1, true))
            "##,
        )
        .exec()?;
        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(midi_path);
        let _ = std::fs::remove_file(wav_path);
        Ok(())
    }

    #[test]
    fn ttf_styles_and_outline_render() -> mlua::Result<()> {
        let font_path =
            std::env::temp_dir().join(format!("draw_test_{}_style.ttf", std::process::id()));
        std::fs::write(
            &font_path,
            include_bytes!("../tests/fixtures/Cantarell-Regular.ttf"),
        )
        .expect("write ttf");
        let font_path_str = font_path.to_string_lossy().to_string();
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.globals().set("FONT_PATH", font_path_str)?;
        lua.load(
            r##"
            draw.palette("ttf_bg", 0, 0, 0)
            draw.palette("ttf_fg", 255, 255, 255)
            local canvas = draw.canvas(200, 100, "ttf_bg")
            draw.setCanvas(canvas)

            local function render(name, style, outline, alpha)
                local id = draw.import.ttf(name, FONT_PATH, { size = 36, style = style, outline = outline })
                assert(id)
                draw.clear("ttf_bg")
                assert(draw.ttfText(10, 10, name, "Ag", "ttf_fg", alpha))
                local count, minx, maxx, miny, maxy, peak = 0, 999, 0, 999, 0, 0
                for y = 0, 99 do
                    for x = 0, 199 do
                        local r = draw.getpixel(x, y)
                        if r and r > 20 then
                            count = count + 1
                            minx = math.min(minx, x)
                            maxx = math.max(maxx, x)
                            miny = math.min(miny, y)
                            maxy = math.max(maxy, y)
                            peak = math.max(peak, r)
                        end
                    end
                end
                local w, h = draw.ttfSize(name, "Ag\nHi")
                return { px = count, minx = minx, maxx = maxx, miny = miny, maxy = maxy, peak = peak, w = w, h = h }
            end

            local normal = render("ttf_normal", "normal", 0)
            local bold = render("ttf_bold", "bold", 0)
            local italic = render("ttf_italic", "italic", 0)
            local bold_italic = render("ttf_bolditalic", "bold italic", 0)
            local outlined = render("ttf_outlined", "normal", 2)
            local bold_outlined = render("ttf_bold_outlined", "bolditalic", 2)
            local faded = render("ttf_faded", "normal", 0, 0.5)

            assert(bold.px > normal.px * 1.4, "bold did not thicken glyphs")
            assert(outlined.px > normal.px * 1.8, "outline did not expand glyphs")
            assert(bold_outlined.px > outlined.px * 1.1, "bold + outline did not expand")
            assert(italic.px > 0 and bold_italic.px > italic.px * 1.4)
            assert(italic.maxx > normal.maxx + 1 and italic.minx >= normal.minx,
                "italic did not slant right")
            assert(outlined.miny <= normal.miny - 2 and outlined.maxy >= normal.maxy + 2,
                "outline did not expand vertically")
            assert(italic.w > normal.w and outlined.h > normal.h)
            assert(faded.peak < normal.peak * 0.7, "alpha not applied")

            local bad_style, style_err = pcall(draw.import.ttf, "bad", FONT_PATH, { style = "underline" })
            assert(not bad_style and tostring(style_err):find("is not supported", 1, true))
            local bad_outline, outline_err = pcall(draw.import.ttf, "bad", FONT_PATH, { outline = -1 })
            assert(not bad_outline and tostring(outline_err):find("0..32", 1, true))

            for _, name in ipairs({"ttf_normal", "ttf_bold", "ttf_italic", "ttf_bolditalic",
                "ttf_outlined", "ttf_bold_outlined", "ttf_faded"}) do
                assert(draw.ttfRemove(name))
            end
            draw.setCanvas(nil)
            "##,
        )
        .exec()?;
        let _ = std::fs::remove_file(font_path);
        Ok(())
    }

    #[test]
    fn terminal_api_writes_reads_gradients_and_palette() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.palette("red", 255, 0, 0)
            draw.palette("blue", 0, 0, 255)
            assert(draw.term.open(6, 3))
            assert(draw.term.write(0, 0, "ab", "red"))
            local text, r, g, b = draw.term.read(0, 0)
            assert(text == "a" and r == 255 and g == 0 and b == 0)
            assert(draw.term.gradient(0, 1, 6, 1, "red", "blue", "horizontal", "#"))
            local _, r1 = draw.term.read(0, 1)
            local _, r2 = draw.term.read(5, 1)
            assert(r1 == 255 and r2 == 0)
            assert(draw.term.write(1, 2, "xyz", { from = "red", to = "blue", mode = "horizontal" }))
            local _, r3 = draw.term.read(1, 2)
            local _, r4 = draw.term.read(3, 2)
            assert(r3 == 255 and r4 == 0)
            assert(draw.term.write(0, 0, "a\nb", "red"))
            assert(draw.term.read(0, 0) == "a" and draw.term.read(0, 1) == "b")
            assert(not draw.term.write(99, 99, "x"))
            assert(draw.term.read(-1, 0) == nil)
            draw.physics.world(0, 0)
            draw.physics.body({ circle = { radius = 2 }, x = 2, y = 2, color = "red" })
            assert(draw.term.physics(1, "blue", "#"))
            local mark, pr, pg, pb = draw.term.read(2, 2)
            assert(mark == "#" and pr == 255 and pg == 0 and pb == 0)
            assert(draw.term.clear("blue"))
            local blank, r5, g5, b5 = draw.term.read(0, 0)
            assert(blank == " " and r5 == 0 and g5 == 0 and b5 == 255)
            assert(draw.term.close())
            assert(draw.term.read(0, 0) == nil)
            assert(not draw.term.write(0, 0, "x"))
            assert(not draw.term.clear())
            assert(not draw.term.physics())
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn physics_materials_defaults_models_and_effects_api() -> mlua::Result<()> {
        let lua = Lua::new();
        lua.globals().set("draw", create_module(&lua)?)?;
        lua.load(
            r##"
            draw.physics.clear()
            draw.physics.world(0, 0)

            local water_spec = draw.physics.material("water", { count = 3, x = 100, y = 40 })
            assert(water_spec.kind == "fluid" and water_spec.density == 1)
            assert(water_spec.count == 3 and water_spec.x == 100)
            assert(draw.physics.defaults({ radius = 2.5, damping = 0.1 }) ~= nil)
            local water = draw.physics.fluid({
                count = 3, x = 100, y = 40, temperature = 20, density = 1,
            })
            assert(water:count() == 3)
            assert(math.abs(water:density() - 1) < 0.001)
            assert(water:radius() == 2.5)
            assert(#water:queryCircle(100, 40, 50) == 3)
            local index, distance = water:nearest(100, 40)
            assert(index >= 1 and index <= 3 and distance >= 0)
            assert(draw.physics.defaults(nil).radius == 2.5)
            draw.physics.defaults({})

            local fuel = draw.physics.powder({
                count = 2, x = 100, y = 40, temperature = 400,
                ignition = 200, burnHeat = 800, fuel = 1,
            })
            assert(fuel:ignition() == 200)
            assert(fuel:burnHeat() == 800)
            draw.physics.step(1 / 60)
            assert(fuel:heat(1) > 400)

            local body = draw.physics.body({
                circle = { radius = 5 }, x = 100, y = 80,
                temperature = 30, thermalConductivity = 2,
            })
            assert(body:temperature() == 30)
            assert(body:thermalConductivity() == 2)
            assert(body:temperature(45) == 45)

            local hits = draw.physics.explode(100, 80, 60, 600, 120)
            assert(hits >= 1)
            assert(body:temperature() > 45)

            local anchor = draw.physics.body({ circle = { radius = 5 }, x = 100, y = 80 })
            local hanging = draw.physics.body({ circle = { radius = 5 }, x = 100, y = 90 })
            draw.physics.joint("distance", anchor, hanging, { breakForce = 0.001 })
            assert(draw.physics.jointCount() == 1)
            hanging:setVelocity(0, 500)
            draw.physics.step(1 / 60)
            assert(draw.physics.jointCount() == 0)

            local fired = 0
            local model = draw.physics.model({
                fn = function(x, y, vx, vy, temp, phase, dt)
                    return 0, 200, 0
                end,
                bodyForce = function(x, y, vx, vy, mass, temp, dt)
                    return 0, 0, 10
                end,
                onPhase = function(x, y, temp, from, to)
                    fired = fired + 1
                end,
            })
            assert(type(model) == "number")
            draw.physics.field({
                kind = "custom", x = 100, y = 40, radius = 100,
                strength = 100, falloff = "smooth",
                fn = function(x, y, vx, vy, temp, weight)
                    return 50, 0, 5
                end,
            })
            local before_temp = body:temperature()
            draw.physics.update(1 / 60)
            assert(water:heat(1) > 20)
            assert(body:temperature() > before_temp)
            assert(draw.physics.debug({ heat = true, velocities = true, grid = true }))
            assert(draw.physics.modelRemove(model))
            assert(not draw.physics.modelRemove(model))
            "##,
        )
        .exec()?;
        Ok(())
    }

    #[test]
    fn rgb_color_is_opaque() -> mlua::Result<()> {
        let lua = Lua::new();
        let color = lua.load("return {255, 128, 64}").eval()?;
        let draw = Draw::default();
        let values = color_value(&draw, color)?;
        assert_eq!(values[3], 1.0);
        Ok(())
    }

    #[test]
    fn l5_physics_contacts_controls_snapshot_layers_and_queries() -> mlua::Result<()> {
        let lua = Lua::new();
        let draw = create_module(&lua)?;
        lua.globals().set("draw", draw)?;
        lua.load(
            r##"
            local started, ended, sensors, deferred = 0, 0, 0, 0
            draw.physics.world(0, 0)
            assert(draw.physics.onContactStart(function(a, b, px, py, nx, ny, sensor)
                assert(type(a:id()) == "number" and type(b:id()) == "number")
                assert(type(px) == "number" and type(ny) == "number")
                started = started + 1
                assert(draw.physics.defer(function() deferred = deferred + 1 end))
            end))
            assert(draw.physics.onContactEnd(function(a, b, px, py, nx, ny, sensor)
                ended = ended + 1
            end))
            assert(draw.physics.onSensor(function(a, b, px, py, nx, ny, sensor)
                assert(sensor == true)
                sensors = sensors + 1
            end))

            local a = draw.physics.body({ circle = { radius = 10 }, x = 0, y = 0 })
            local b = draw.physics.body({ circle = { radius = 10 }, x = 5, y = 0 })
            local s = draw.physics.body({ circle = { radius = 10 }, x = 0, y = 0, sensor = true })
            draw.physics.step(1 / 60)
            assert(started >= 2, "started")
            assert(sensors >= 1, "sensors")
            assert(deferred == started, "deferred")
            assert(#draw.physics.contactEvents() == started, "contactEvents")
            assert(draw.physics.contactEvents()[1].kind == "start")

            b:setPosition(200, 0)
            draw.physics.step(1 / 60)
            assert(ended >= 2, "ended")
            assert(draw.physics.contactEvents()[1].kind == "end")
            assert(draw.physics.onContactStart(nil) == false)
            assert(draw.physics.onContactEnd(nil) == false)
            assert(draw.physics.onSensor(nil) == false)

            assert(draw.physics.pause(true) == true)
            assert(draw.physics.step(1 / 60) == 0)
            assert(draw.physics.pause(false) == false)
            assert(draw.physics.timeScale(1.5) == 1.5)
            assert(draw.physics.substeps(3) == 3)
            assert(draw.physics.fixedStep(1 / 60) == 1 / 60)
            draw.physics.step(1 / 60)
            assert(type(draw.physics.accumulator()) == "number")
            assert(draw.physics.fixedStep(false) == nil)
            assert(draw.physics.timeScale(1.0) == 1.0)
            assert(draw.physics.substeps(1) == 1)

            assert(draw.physics.layer("player") == 1)
            assert(draw.physics.layer("enemy") == 2)
            assert(draw.physics.layer("pickup", 4) == 8)
            assert(#draw.physics.layers() == 3)
            assert(draw.physics.layers().named.enemy == 2)

            local e = draw.physics.body({
                circle = { radius = 10 }, x = 60, y = 0,
                category = "enemy", mask = "player|enemy",
            })
            local p = draw.physics.body({
                circle = { radius = 10 }, x = 60, y = 40,
                category = "player", mask = "enemy",
            })
            local hit = draw.physics.shapeCast(
                { shape = "circle", radius = 5 }, 0, 0, 100, 0, "player|enemy"
            )
            assert(hit ~= nil and hit.body:id() == e:id(), "shapeCast")
            assert(#draw.physics.overlap({ shape = "circle", radius = 12 }, 60, 0, "enemy") == 1)
            assert(#draw.physics.overlap("point", 60, 0, { category = "player", mask = "enemy" }) == 1)
            assert(#draw.physics.queryCircle(60, 0, 12, "player", "enemy") == 1)
            local ray_body = draw.physics.raycast(40, 0, 100, 0, "player", "enemy")
            assert(ray_body ~= nil and ray_body:id() == e:id(), "raycast layer")

            local snap = draw.physics.save()
            local counts = snap:counts()
            assert(counts.bodies >= 5)
            assert(snap:settings().gravityY == 0)
            assert(snap:bodies()[a:id()].shape == "Circle")
            local clone = a:clone(0, 30)
            assert(clone:alive() and clone:id() ~= a:id())
            local ax, ay = a:position()
            local cx, cy = clone:position()
            assert(math.abs(cx - ax) < 1e-6 and math.abs(cy - (ay + 30)) < 1e-6)

            draw.physics.clear()
            assert(draw.physics.bodyCount() == 0)
            assert(draw.physics.load(snap) == true)
            assert(draw.physics.bodyCount() == counts.bodies)
            assert(a:alive() and e:alive() and p:alive())

            assert(draw.physics.debug({
                velocities = true, grid = true, heat = true,
                bounds = true, aabb = true, joints = true, contacts = true,
            }))
            draw.physics.onContactStart(nil)
            "##,
        )
        .exec()?;
        Ok(())
    }
}
