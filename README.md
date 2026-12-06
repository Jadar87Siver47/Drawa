# Drawa

написанный на Rust Lua-модуль `drawa`: окно, кадр, ввод, шейдеры, звук и геймпад.
Lua DSL шейдеров компилируется в GLSL 450 и используется wgpu-рендером.

## Состояние

Реализовано:

- `cdylib` с экспортом `luaopen_draw`;
- `draw.open`, `draw.title`, `draw.clear`, `draw.square`, `draw.line`, `draw.text`, `draw.present`, `draw.close`;
- палитра `draw.palette` и клавиатура `draw.key`, `draw.keypress`, `draw.delta`;
- `draw.shader(name, spec)` с Lua function + proxy DSL;
- expression graph, проверка типов и генерация GLSL 450;
- `uniforms` с значениями по умолчанию;
- `draw.shaderparam`, `draw.shaderparams`, `draw.shadersource`, `draw.shaderremove`, `draw.shadercount`, `draw.setshader`;
- сохранение текущих значений uniform при повторной регистрации шейдера с тем же именем;
- процедурный звук `draw.melody`, `draw.play`, `draw.stop`;
- геймпад `draw.gamepadcount`, `draw.gamepadbutton`, `draw.gamepadpress`, `draw.gamepadstick`, `draw.gamepadrumble`;
- спрайты `draw.sprite`, `draw.draw`, `draw.circle`, `draw.triangle` и палитра с индексами/альфой;
- физика `draw.physics*`: тело, шаг, контакты, колбэк, фильтры, соединения, луч и отладка.

Физика портирована как Rust-реализация старого синтаксиса Drawa; внешние физические библиотеки не используются.

## Сборка

```sh
source "$HOME/.cargo/env"
cargo build --release
```

Готовый модуль: `target/release/libdraw.so`.

`mlua` не позволяет совмещать `vendored` и `module`, поэтому Rust-модуль использует системную
Lua 5.4 и подключается через `require("draw")`. Для тестов Lua-символы нужно линковать явно:

```sh
source "$HOME/.cargo/env"
RUSTFLAGS="-C link-arg=-llua5.4" cargo test
RUSTFLAGS="-C link-arg=-llua5.4" cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Lua DSL

```lua
local draw = require("draw")

local id = draw.shader("crt", {
    uniforms = {
        barrel = 0.03,
        scan = 0.18,
        flash = 0.0,
        tint = { 1.0, 0.95, 0.9 },
    },
    frag = function(s, u)
        local p = s.uv * 2 - 1
        local c = s.tex(s.uv + p * s.dot(p, p) * u.barrel)
        local line = 1 - u.scan * s.sin(s.uv.y * s.resolution.y * 3.14159)
        return s.vec4(c.rgb * u.tint * line + u.flash, c.a)
    end,
})

draw.shaderparam("crt", "flash", 0.25)
draw.shaderparams("crt", { scan = 0.3, tint = { 1.0, 0.8, 0.6 } })
```

`frag` вызывается один раз при регистрации шейдера. Lua-операторы собирают выражение, а Rust
генерирует финальный GLSL. Обычные Lua `if`, `for` и операторы сравнения в DSL не поддерживаются:
Lua превращает результат comparison metamethod в `boolean`. Вместо этого используйте
`s.eq/ne/lt/lte/gt/gte`, `s.select` и `s.sum`.

### Встроенные значения

- `s.uv` — `vec2`, координаты кадра от `(0,0)` слева сверху до `(1,1)` справа снизу;
- `s.pixel` — `vec2`, координаты в пикселях;
- `s.resolution` — `vec2`, размер кадра;
- `s.time` — `float`, время;
- `s.delta` — `float`, длительность кадра;
- `s.tex(uv)` — выборка текущего входа nearest-сэмплером;
- `s.texlinear(uv)` — выборка текущего входа linear-сэмплером;
- `s.tex(name, uv)` / `s.texlinear(name, uv)` — выборка именованной текстуры из `textures`.

### Конструкторы и функции

- `s.vec2`, `s.vec3`, `s.vec4`;
- `s.sin`, `s.cos`, `s.tan`, `s.abs`, `s.sign`, `s.floor`, `s.ceil`, `s.fract`, `s.sqrt`, `s.exp`, `s.log`;
- `s.pow`, `s.min`, `s.max`, `s.clamp`, `s.mix`, `s.smoothstep`, `s.step`;
- `s.dot`, `s.cross`, `s.length`, `s.distance`, `s.normalize`, `s.reflect`;
- `s.eq`, `s.ne`, `s.lt`, `s.lte`, `s.gt`, `s.gte`;
- `s.select(cond, a, b)`;
- `s.sum(n, function(i) ... end)` — unroll до 64 итераций.

### SDF

SDF-функции возвращают знаковое расстояние: отрицательное внутри фигуры, положительное
снаружи. Координаты и размеры задаются в одних и тех же единицах: используйте `s.pixel`
для пиксельных фигур или `s.uv` для нормализованных.

- `s.sdfcircle(p, center, radius)`;
- `s.sdfbox(p, center, half_size)`;
- `s.sdfroundbox(p, center, half_size, radius)`;
- `s.sdfsegment(p, a, b)`;
- `s.sdfcapsule(p, a, b, radius)`;
- `s.sdfring(p, center, radius, thickness)`;
- `s.sdfellipse(p, center, radii)`;
- `s.sdftriangle(p, a, b, c)`;
- `s.sdfhexagon(p, center, radius)`;
- `s.sdfstar(p, center, radius, inner_radius)`;
- `s.sdfrhombus(p, center, radius)`;
- `s.smin(a, b, k)` / `s.smax(a, b, k)` — плавное объединение/пересечение;
- `s.sdffill(d, softness)` — маска заливки;
- `s.sdfoutline(d, width, softness)` — контур шириной `width`.

```lua
draw.shader("sdf", {
    uniforms = { softness = 1.5 },
    frag = function(s, u)
        local p = s.pixel
        local d = s.sdfcircle(p, { 160, 120 }, 48)
        d = s.smin(d, s.sdfbox(p, { 240, 120 }, { 56, 32 }), 18)
        d = s.smin(d, s.sdfring(p, { 320, 120 }, 44, 6), 10)
        d = s.smin(d, s.sdfstar(p, { 420, 120 }, 38, 17), 12)
        local fill = s.sdffill(d, u.softness)
        local edge = s.sdfoutline(d, 3, u.softness)
        local tint = s.mix(s.vec3(0.2, 0.6, 1.0), s.vec3(1.0, 0.35, 0.5), s.uv.x)
        return s.vec4(tint * fill + edge, 1)
    end,
})
```

### Uniforms

`uniforms` задаются таблицей `имя = число | {x,y} | {x,y,z} | {x,y,z,w}`. Число создаёт `float`,
таблица создаёт `vec2`, `vec3` или `vec4`. В GLSL каждый uniform занимает один `vec4` слот.
`draw.shaderparam` обновляет первые `1..4` компонента, остальные сохраняются.

Допустимые swizzles: `.x/.y/.z/.w`, `.r/.g/.b/.a`, `.s/.t/.p/.q` и их комбинации до 4 компонентов.

`textures = { original = "source" }` добавляет именованные сэмплеры. Сейчас поддерживается
только источник `"source"`: это исходный кадр до цепочки постобработки.

### Постобработка

```lua
draw.shader("glow", {
    textures = { original = "source" },
    uniforms = { amount = 0.25 },
    frag = function(s, u)
        local base = s.tex(s.uv)
        local original = s.texlinear("original", s.uv)
        return s.vec4(base.rgb + original.rgb * u.amount, base.a)
    end,
})

draw.postfx({ "crt", "glow" })
draw.postfxcount()
draw.postfx(nil)
```

`draw.postfx(name | list | nil)` задаёт цепочку пассов. Цепочка имеет приоритет над
`draw.setshader`; каждый следующий пасс получает результат предыдущего в `s.tex(uv)`.
Промежуточные пассы идут в `Rgba8Unorm`, финальный результат блитится в окно.

## Команды Lua

Модуль экспортирует 117 команд: `draw.help()` печатает список,
`draw.help("pixel")` возвращает сигнатуру конкретной команды.

`draw.open`, `draw.present`, `draw.close`, `draw.term`, `draw.termclear`, `draw.write`,
`draw.read`, `draw.termgradient`, `draw.termphysics`, `draw.clear`, `draw.pixel`, `draw.getpixel`,
`draw.width`, `draw.height`, `draw.title`, `draw.delta`, `draw.alpha`, `draw.mouse`,
`draw.mouseposition`, `draw.mousebutton`, `draw.lastkey`, `draw.key`, `draw.keypress`,
`draw.mousepress`, `draw.wheel`, `draw.gamepadcount`, `draw.gamepadname`,
`draw.gamepadbutton`, `draw.gamepadpress`, `draw.gamepadstick`, `draw.gamepadrumble`,
`draw.line`, `draw.circle`, `draw.square`, `draw.gradient`, `draw.triangle`, `draw.text`,
`draw.palette`, `draw.sprite`, `draw.spriteimage`, `draw.font`, `draw.animation`, `draw.draw`,
`draw.canvas`, `draw.setcanvas`, `draw.canvasclear`, `draw.canvassize`, `draw.canvasremove`,
`draw.canvascount`, `draw.canvasdraw`, `draw.shader`, `draw.setshader`, `draw.postfx`,
`draw.postfxcount`, `draw.shaderparam`, `draw.shaderremove`, `draw.shadercount`,
`draw.particle`, `draw.emit`, `draw.particleupdate`,
`draw.particledraw`, `draw.particleclear`, `draw.particlecount`, `draw.tween`,
`draw.tweenvalue`, `draw.tweenupdate`, `draw.tweenremove`, `draw.tweenclear`,
`draw.tweencount`, `draw.sample`, `draw.music`, `draw.playsample`, `draw.playmusic`,
`draw.stopmusic`, `draw.musicpause`, `draw.musicplaying`, `draw.musicvolume`,
`draw.mastervolume`, `draw.channelvolume`, `draw.channelpan`, `draw.stopchannel`,
`draw.listener`, `draw.mixerremove`, `draw.mixercount`, `draw.ttf`, `draw.ttftext`,
`draw.ttfsize`, `draw.ttfremove`, `draw.ttfcount`, `draw.tilemap`, `draw.drawtilemap`,
`draw.camera`, `draw.screentoworld`, `draw.tilemapremove`, `draw.tilemapcount`,
`draw.collision`, `draw.contactangle`, `draw.melody`, `draw.midi`, `draw.sound`,
`draw.play`, `draw.stop`, `draw.help`.

Физический API перечислен в разделе «Физика». `draw.shader(name, fragment_source[, vertex_source])`
принимает строку GLSL или Lua DSL spec. `draw.spriteimage` и `draw.font` читают PPM (`P3`/`P6`)
и 24/32-bit BMP; PNG/JPEG не поддерживаются.

В командах больше нет значения `-1`: для `draw.playsample`/`draw.playmusic` `loops = 0`
означает бесконечный повтор, положительное число — число повторов, по умолчанию `1`.
При ошибке запуска канала возвращается `0`. Для `draw.circle`/`draw.triangle` `fill = 0`
рисует контур, положительное значение заполняет фигуру; у круга значение меньше радиуса задаёт
толщину кольца.

## Терминал

Терминальный буфер работает независимо от окна: `draw.present()` выводит его напрямую
в stdout и переключает alternate screen при первом кадре. После первого кадра выводятся
только изменённые ячейки. Цвета поддерживают 24-bit ANSI и разрешаются через палитру:
имя, индекс или `{r, g, b}`.

```lua
draw.term(40, 12)
draw.termclear()
draw.write(2, 1, "terminal gradient", {
    from = "red",
    to = "blue",
    mode = "horizontal",
})
draw.termgradient(2, 3, 20, 4, "red", "blue", "diagonal", "█")
draw.physicsworld(0, 600)
draw.physicsbody({ circle = { radius = 10 }, x = 120, y = 20, color = "red" })
local text, r, g, b = draw.read(2, 1)
draw.present()

draw.physicsstep(draw.delta())
draw.termclear()
draw.termphysics(8)
draw.present()
draw.term()
```

- `draw.term(width, height)` создаёт или меняет размер сетки;
- `draw.term()` останавливает режим и восстанавливает терминал;
- `draw.termclear([color])` очищает буфер;
- `draw.write(x, y, text, [color])` пишет текст, поддерживает `\n` и цвет-градиент;
- `draw.read(x, y)` возвращает символ и разрешённые `r, g, b`;
- `draw.termgradient(x, y, w, h, color1, color2, [mode], [symbol])` заполняет
  прямоугольник градиентом; режимы: `vertical`, `horizontal`, `diagonal`, `radial`,
  символ по умолчанию `█`.
- `draw.termphysics([scale], [color], [symbol])` рисует тела физического мира в
  терминальную сетку. `scale` — размер world-пикселя в ячейке (по умолчанию `8`),
  `color` — цвет тел без собственного цвета, `symbol` — заполняющий символ (`█`).
  Круги и выпуклые тела заливаются по проверке точки внутри фигуры.

## Физика

Единицы — пиксели и секунды, углы — градусы. Тела возвращают целые `id`.
`draw.open` и `draw.close` очищают физический мир; палитра и спрайты сохраняются.

```lua
draw.physicsworld(0, 600)
local floor = draw.physicsbody({
    box = { width = 320, height = 20 }, x = 160, y = 220,
    type = "static", color = "gray"
})
local ball = draw.physicsbody({
    circle = { radius = 10 }, x = 40, y = 20,
    restitution = 0.4, friction = 0.6, color = "orange"
})

draw.physicscallback(function(a, b, x, y, nx, ny, sensor)
    if not sensor then draw.play("hit") end
end)

while true do
    draw.clear({18, 18, 24, 1})
    if draw.keypress("space") then
        draw.physicsapplyimpulse(ball, 0, -180)
    end
    draw.physicsstep()
    draw.physicsdraw()
    if not draw.present() then break end
end
draw.close()
```

Формы тела: `{circle={radius=10}}`, `{box={width=20,height=12}}`, `{sprite="hero",scale=2}` и
`{triangle={x1=0,y1=-8,x2=8,y2=8,x3=-8,y3=8}}`. Общие поля: `x`, `y`, `angle`, `vx`, `vy`,
`omega`, `type`, `mass`, `density`, `restitution`, `friction`, `lineardamping`, `angulardamping`,
`sensor`, `category`, `mask`, `color`.

Команды:

- `draw.physicsworld([gx, gy]) -> gx, gy`;
- `draw.physicsclear() -> boolean`;
- `draw.physicsbody(shape) -> id`;
- `draw.physicsstep([dt]) -> contacts`;
- `draw.physicsdraw([color])`;
- `draw.physicsposition(id) -> x, y, angle`;
- `draw.physicsvelocity(id) -> vx, vy, omega`;
- `draw.physicssetposition(id, x, y[, angle])`;
- `draw.physicssetvelocity(id, vx, vy[, omega])`;
- `draw.physicsapplyforce(id, fx, fy)`;
- `draw.physicsapplyimpulse(id, ix, iy)`;
- `draw.physicsfilter(id[, category[, mask]]) -> category, mask`;
- `draw.physicsremove(id) -> boolean`;
- `draw.physicscontacts() -> table`;
- `draw.physicscallback([fn]) -> boolean`;
- `draw.physicsjoint(kind, a, b[, options]) -> id` — `distance`, `spring`, `pin`;
- `draw.physicsjointremove(id) -> boolean`;
- `draw.physicsraycast(x1, y1, x2, y2[, cat[, mask]]) -> id, x, y, nx, ny, t` или `nil`;
- `draw.physicsbodycount() -> number`;
- `draw.physicsjointcount() -> number`.

## Пример

```sh
cd /home/ilmar
lua5.4 example.lua
```
