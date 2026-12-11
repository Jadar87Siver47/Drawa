# Drawa

**Drawa** — Lua-модуль на Rust для небольших 2D-программ и игр. Он предоставляет окно и графический вывод, ввод с клавиатуры/мыши/геймпада, звук, спрайты, шейдеры и простую физику. Для эффектов можно описывать fragment shader на Lua DSL: Drawa проверяет выражения и генерирует GLSL 450 для `wgpu`.

> Проект находится в активной разработке. API расширяется; актуальный список команд доступен прямо из Lua через `draw.help()`.

## Содержание

- [Возможности](#возможности)
- [Сборка и запуск](#сборка-и-запуск)
- [Быстрый старт](#быстрый-старт)
- [Основной цикл и ввод](#основной-цикл-и-ввод)
- [Примитивы и объекты](#примитивы-и-объекты)
- [Шейдеры и постобработка](#шейдеры-и-постобработка)
- [Терминальный режим](#терминальный-режим)
- [Физика](#физика)
- [Звук](#звук)
- [Справочник команд](#справочник-команд)
- [Проверки проекта](#проверки-проекта)

## Возможности

- Оконный рендеринг на `wgpu`: пиксели, линии, фигуры, текст, спрайты и canvas.
- Палитра цветов, анимации, tilemap, камера, частицы и tween-анимации.
- Ввод с клавиатуры, мыши и геймпада, Unicode-текст и IME.
- Управление окном: изменение размера, fullscreen, resizable и курсоры.
- Воспроизведение звуковых файлов, музыки и процедурных мелодий.
- Физический мир с телами, контактами, фильтрами столкновений, соединениями и raycast. Физика реализована внутри Drawa, внешняя физическая библиотека не используется.
- Терминальный буфер с цветом 24-bit ANSI, градиентами и визуализацией физики.
- Шейдеры на Lua DSL или GLSL, uniform-параметры и цепочки post-processing.
- Импорт PNG, BMP, PPM, PGM, PBM, TGA, QOI и JPEG; экспорт PNG, BMP, PPM и QOI.

Старые слитные имена (`draw.physicsbody`, `draw.musicvolume`, `draw.termclear`,
`draw.setcanvas` и т.п.) удалены: используйте подмодули и camelCase.

## Сборка и запуск

### Требования

- Rust и Cargo;
- Lua 5.4 (в том числе системная библиотека для сборки/линковки модуля);
- Linux-окружение с доступным графическим backend для оконного рендеринга;
- системная библиотека zlib (`libz.so.1`).

Соберите библиотеку в корне репозитория:

```sh
cargo build --release
```

Cargo создаст `target/release/libdraw.so`. Чтобы Lua смог загрузить файл как `require("draw")`,
создайте рядом имя, ожидаемое Lua loader, и добавьте каталог в `LUA_CPATH`:

```sh
ln -sf libdraw.so target/release/draw.so
LUA_CPATH="./target/release/?.so;;" lua5.4 example.lua
```

Команда запускает демонстрацию из корня репозитория. Она открывает графическое окно; для выхода
используйте `Esc`.

> Пример команды выше предназначен для Linux. Имя динамической библиотеки и переменная поиска
> модулей могут отличаться в других ОС.

`mlua` не позволяет совмещать `vendored` и `module`, поэтому Rust-модуль использует системную
Lua 5.4. Для тестов Lua-символы нужно линковать явно:

```sh
RUSTFLAGS="-C link-arg=-llua5.4" cargo test
RUSTFLAGS="-C link-arg=-llua5.4" cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Быстрый старт

Минимальный Lua-скрипт, который открывает окно, рисует прямоугольник и корректно завершает работу:

```lua
local draw = require("draw")

draw.open(640, 360)
draw.title("Моя первая сцена")

while true do
    draw.clear({ 18, 20, 28 })
    draw.rect(80, 70, 160, 90, { 90, 190, 255 })
    draw.text(80, 190, "Привет, Drawa!", 1, { 240, 240, 250 })

    -- present() показывает кадр и возвращает false, когда окно закрыто.
    if not draw.present() then
        break
    end
end

draw.close()
```

Цвет можно задавать RGB/RGBA-таблицей или зарегистрировать имя в палитре с помощью
`draw.palette`. Геометрические команды принимают координаты в пикселях. Более полный
интерактивный пример есть в [`example.lua`](example.lua); тестовый скрипт — [`test.lua`](test.lua).

## Основной цикл и ввод

Обычно каждый кадр состоит из четырёх шагов: обработать ввод, обновить состояние игры,
очистить и нарисовать кадр, вызвать `draw.present()`.

```lua
while true do
    local dt = draw.delta()

    if draw.keypress("space") then
        -- одноразовое действие при нажатии
    end
    if draw.key("right") then
        -- удерживаемая клавиша
    end

    draw.clear({ 18, 20, 28 })
    draw.text(20, 20, string.format("dt: %.3f", dt), 1, { 255, 255, 255 })
    if not draw.present() then break end
end
```

`draw.key(name)` проверяет, удерживается ли клавиша, а `draw.keypress(name)` — новое нажатие.
Для прочих устройств есть `draw.mouse`, `draw.mouseposition`, `draw.mousepress`, `draw.wheel`
и семейство `draw.gamepad*`. Координаты и дельты мыши возвращаются в пикселях framebuffer,
поэтому они совпадают с системой координат `draw.width()`/`draw.height()` и на HiDPI.

### Окно

```lua
draw.resize(1280, 720)          -- меняет framebuffer и размер окна
draw.resizable(false)           -- запретить ручное изменение размера
draw.fullscreen(true)           -- borderless fullscreen
draw.cursor("crosshair")        -- default, pointer, text, move, wait, none, ...
```

- `draw.resize(width, height) -> boolean` пересоздаёт framebuffer и обновляет
  `draw.width()`/`draw.height()`;
- `draw.fullscreen([enabled]) -> boolean` включает или выключает borderless fullscreen;
- `draw.resizable([enabled]) -> boolean` управляет изменением размера окна вручную;
- `draw.cursor([name]) -> string` задаёт курсор: `default`, `crosshair`, `pointer`, `text`,
  `move`, `wait`, `progress`, `notAllowed`, `grab`, `grabbing`, `none`;
- настройки окна, заданные до `draw.open`, применяются при создании окна.

### Ввод текста

`draw.textInput()` возвращает весь Unicode-текст, введённый с прошлого вызова, и очищает буфер.
IME-подтверждения попадают в тот же буфер; управляющие символы отфильтровываются. IME включён
по умолчанию, переключить можно через `draw.ime([enabled])`.

```lua
local typed = ""
local chunk = draw.textInput()
if chunk ~= "" then
    typed = typed .. chunk
end
if draw.keypress("backspace") then
    typed = typed:sub(1, -2)
end
if draw.keypress("f11") then
    draw.fullscreen(not draw.fullscreen())
end
```

## Примитивы и объекты

Immediate-формы рисуют сразу и возвращают обычную таблицу-объект:

```lua
draw.fill.circle(100, 80, 12, "red")
draw.line.circle(160, 80, 12, "gold", 2)
draw.rect(20, 20, 120, 40, "blue", 10)
draw.text(24, 100, "hello", 2, "white")
```

- `draw.circle(x, y, radius, color)`;
- `draw.ellipse(x, y, radiusX, radiusY, color)`;
- `draw.rect(x, y, width, height, color, [angle])`;
- `draw.roundRect(x, y, width, height, radius, color, [angle])`;
- `draw.triangle(x1, y1, x2, y2, x3, y3, color)`;
- `draw.polygon(points, color)`;
- `draw.gradient(x, y, width, height, color1, color2, [mode])`;
- `draw.arc(x, y, radius, startAngle, endAngle, color, [width])`;
- `draw.text(x, y, text, [font], [color])`;
- `draw.sprite(spec)`.

`draw.line` — вызываемая таблица: `draw.line(x1, y1, x2, y2, color, [width])` рисует отрезок.
Отдельные методы: `draw.line.segment`, `draw.line.rect`, `draw.line.circle`,
`draw.line.ellipse`, `draw.line.triangle`, `draw.line.polygon`, `draw.line.roundRect`,
`draw.line.arc`. Параметр толщины — `width`/`lineWidth`/`stroke`.

`draw.fill` содержит `rect`, `circle`, `ellipse`, `triangle`, `polygon`, `roundRect`, `gradient`.

Отложенные объекты создаются через `draw.new`:

```lua
local ball = draw.new.fill.circle({ x = 100, y = 80, radius = 12, color = "red" })
local hero = draw.new.sprite({ sprite = "hero", x = 200, y = 100, scale = 2 })
local line = draw.new.line.segment({ x1 = 0, y1 = 0, x2 = 200, y2 = 80, color = "gold", width = 2 })

draw.draw({ ball, hero, line })
ball.args[1] = 120
draw.draw(ball)
```

Доступны `draw.new.fill.*`, `draw.new.line.*`, `draw.new.segment`, `draw.new.text`,
`draw.new.sprite`. Именованные поля те же, что у позиционных аргументов. У объектов линий
толщина задаётся через `lineWidth` или `stroke`.

### Группы и массовое рисование

```lua
local group = draw.massive{
    ball = draw.new.fill.circle({ x = 40, y = 40, radius = 8, color = "red" }),
    hero = draw.new.sprite({ sprite = "hero", x = 120, y = 40, scale = 2 }),
    line = draw.new.line.segment({ x1 = 0, y1 = 0, x2 = 200, y2 = 80, color = "gold" }),
}

draw.draw(group)                         -- все объекты
draw.draw(group, { "ball", "hero" })     -- только выбранные
draw.draw(group, { "-hero" })            -- все кроме hero
draw.draw(group, {})                     -- пусто
draw.draw(group, { only = { "ball" }, except = { "line" } })
```

`draw.draw(object)`, `draw.draw({ objects })`, `draw.draw(massive[, selection])` возвращают
количество нарисованных объектов. Legacy-вызов `draw.draw(x, y, name, ...)` сохранён.

## Шейдеры и постобработка

Шейдер можно задать таблицей `spec`, где `frag` — Lua-функция, строящая граф выражений.
Она вызывается **один раз при регистрации**; функции `s.*` не выполняют обычные Lua-вычисления
над пикселями, а записывают операции для GLSL.

```lua
local draw = require("draw")

local shader = draw.shader.new("crt", {
    uniforms = { barrel = 0.03, scan = 0.18, tint = { 1.0, 0.95, 0.9 } },
    frag = function(s, u)
        local p = s.uv * 2 - 1
        local color = s.tex(s.uv + p * s.dot(p, p) * u.barrel)
        local line = 1 - u.scan * s.sin(s.uv.y * s.resolution.y * 3.14159)
        return s.vec4(color.rgb * u.tint * line, color.a)
    end,
})

shader:setParam("scan", 0.3)
shader:setParams({ barrel = 0.05 })
shader:use()
```

Сравнения нельзя писать обычными Lua-операторами (`<`, `==` и т. п.): Lua сразу превращает
результат в boolean. Используйте `s.eq/ne/lt/lte/gt/gte`, `s.select` и `s.sum`.

### Значения, функции и формы

Встроенные значения:

- `s.uv` — `vec2` координат кадра от `(0, 0)` в левом верхнем углу до `(1, 1)` в правом нижнем;
- `s.pixel` — координаты в пикселях; `s.resolution` — размер кадра;
- `s.time` и `s.delta` — время и длительность кадра;
- `s.tex(uv)` / `s.texlinear(uv)` — выборка входной текстуры nearest/linear-фильтром;
- `s.tex(name, uv)` / `s.texlinear(name, uv)` — выборка именованной текстуры.

Доступны конструкторы `s.vec2/vec3/vec4` и математические функции: `sin`, `cos`, `tan`, `abs`,
`sign`, `floor`, `ceil`, `fract`, `sqrt`, `exp`, `log`, `pow`, `min`, `max`, `clamp`, `mix`,
`smoothstep`, `step`, `dot`, `cross`, `length`, `distance`, `normalize`, `reflect`. Также доступны
`s.select(cond, a, b)` и `s.sum(n, function(i) ... end)` (цикл разворачивается максимум до 64 итераций).

SDF-функции возвращают знаковое расстояние: отрицательное внутри фигуры, положительное снаружи.
Положение и размер задавайте в согласованных единицах — например, `s.pixel` для пикселей или
`s.uv` для нормализованных координат.

- Примитивы: `s.sdfcircle`, `s.sdfbox`, `s.sdfroundbox`, `s.sdfsegment`, `s.sdfcapsule`,
  `s.sdfring`, `s.sdfellipse`, `s.sdftriangle`, `s.sdfhexagon`, `s.sdfstar`, `s.sdfrhombus`.
- Операции: `s.smin(a, b, k)` / `s.smax(a, b, k)` для плавного объединения/пересечения,
  `s.sdffill(d, softness)` для заливки и `s.sdfoutline(d, width, softness)` для контура.

```lua
draw.shader.new("sdf", {
    uniforms = { softness = 1.5 },
    frag = function(s, u)
        local p = s.pixel
        local d = s.sdfcircle(p, { 160, 120 }, 48)
        d = s.smin(d, s.sdfbox(p, { 240, 120 }, { 56, 32 }), 18)
        local fill = s.sdffill(d, u.softness)
        local edge = s.sdfoutline(d, 3, u.softness)
        local tint = s.mix(s.vec3(0.2, 0.6, 1.0), s.vec3(1.0, 0.35, 0.5), s.uv.x)
        return s.vec4(tint * fill + edge, 1)
    end,
})
```

### Uniforms, текстуры и цепочки

- `uniforms = { name = number | {x, y} | {x, y, z} | {x, y, z, w} }` задаёт `float` или вектор
  от `vec2` до `vec4`. Каждый uniform занимает один `vec4` слот в GLSL.
- `shader:setParam(uniform, x[, y[, z[, w]]])` обновляет первые 1–4 компонента; неуказанные
  компоненты сохраняют значение. `shader:setParams(table)` задаёт несколько uniform.
- Swizzle-компоненты: `.x/.y/.z/.w`, `.r/.g/.b/.a`, `.s/.t/.p/.q` и комбинации длиной до 4 символов.
- `textures = { original = "source" }` объявляет именованную текстуру. Сейчас поддерживаемый
  источник — `"source"`, исходный кадр до post-processing.

```lua
draw.shader.new("glow", {
    textures = { original = "source" },
    uniforms = { amount = 0.25 },
    frag = function(s, u)
        local base = s.tex(s.uv)
        local original = s.texlinear("original", s.uv)
        return s.vec4(base.rgb + original.rgb * u.amount, base.a)
    end,
})

draw.shader.postFx({ "crt", "glow" }) -- цепочка эффектов
draw.shader.postFx(nil)               -- выключить цепочку
```

`draw.shader.postFx(shader | list | nil)` задаёт список проходов. Если цепочка задана, она имеет
приоритет над `draw.shader.use(name)`; каждый проход получает результат предыдущего через
`s.tex(uv)`. Промежуточные проходы используют `Rgba8Unorm`, итог выводится в окно.

Модуль `draw.shader`: `new`, `get`, `source`, `param`, `params`, `remove`, `use`, `postFx`,
`postFxCount`, `count`.

## Терминальный режим

Терминальный буфер работает отдельно от графического окна. `draw.present()` выводит изменения
в stdout; после первого кадра печатаются только изменившиеся ячейки. При включении режима
терминал переключается в alternate screen, а `draw.term.close()` восстанавливает его.

```lua
draw.term.open(40, 12)
draw.term.clear()
draw.term.write(2, 1, "Цветной текст", {
    from = "red",
    to = "blue",
    mode = "horizontal",
})
draw.term.gradient(2, 3, 20, 4, "red", "blue", "diagonal", "█")
local char, r, g, b = draw.term.read(2, 1)
draw.present()
draw.term.close()
```

- `draw.term.open(width, height)` создаёт буфер или меняет его размер;
  `draw.term.close()` завершает режим.
- `draw.term.clear([color])` очищает буфер.
- `draw.term.write(x, y, text, [color])` пишет текст, поддерживает `\n` и градиент.
- `draw.term.read(x, y)` возвращает символ и разрешённые компоненты `r, g, b`.
- `draw.term.gradient(x, y, w, h, color1, color2, [mode], [symbol])` заливает прямоугольник.
  Режимы: `vertical`, `horizontal`, `diagonal`, `radial`; символ по умолчанию — `█`.
- `draw.term.physics([scale], [color], [symbol])` выводит физические тела в терминал.
  `scale` — размер world-пикселей на ячейку (по умолчанию `8`); `color` — цвет тел без
  собственного цвета; `symbol` — символ заливки (по умолчанию `█`).

Цвет можно передать именем, индексом палитры или таблицей `{r, g, b}`. Поддерживаются
24-bit ANSI-цвета.

## Физика

Единицы измерения — пиксели и секунды, углы — градусы. Тела имеют целочисленный `id` (1-based),
`draw.physics.body` возвращает userdata `Body`; функции принимают и `Body`, и числовой `id`.
`draw.open` и `draw.close` очищают физический мир; палитра и спрайты сохраняются.

```lua
draw.physics.world(0, 600) -- гравитация по X и Y
local floor = draw.physics.body({
    box = { width = 320, height = 20 }, x = 160, y = 220,
    type = "static", color = "gray"
})
local ball = draw.physics.body({
    circle = { radius = 10 }, x = 40, y = 20,
    restitution = 0.4, friction = 0.6, color = "orange"
})

draw.physics.callback(function(a, b, x, y, nx, ny, sensor)
    if not sensor then draw.play("hit") end
end)

while true do
    draw.clear({ 18, 18, 24, 1 })
    if draw.keypress("space") then
        ball:applyImpulse(0, -180)
    end
    draw.physics.step()
    draw.physics.draw()
    if not draw.present() then break end
end
draw.close()
```

Формы тела: `{circle={radius=10}}`, `{box={width=20,height=12}}`, `{sprite="hero",scale=2}` и
`{triangle={x1=0,y1=-8,x2=8,y2=8,x3=-8,y3=8}}`. Общие поля: `x`, `y`, `angle`, `vx`, `vy`,
`omega`, `type`, `mass`, `density`, `restitution`, `friction`, `lineardamping`, `angulardamping`,
`sensor`, `category`, `mask`, `color`.

`Body`:

- `body:id() -> number`, `body:alive() -> boolean`;
- `body:position() -> x, y, angle`;
- `body:velocity() -> vx, vy, omega`;
- `body:setPosition(x, y[, angle])`;
- `body:setVelocity(vx, vy[, omega])`;
- `body:applyForce(fx, fy)`;
- `body:applyImpulse(ix, iy)`;
- `body:filter([category[, mask]]) -> category, mask`;
- `body:draw([color])`;
- `body:remove() -> boolean`.

Модуль `draw.physics`:

- `draw.physics.world([gx, gy]) -> gx, gy`;
- `draw.physics.clear() -> boolean`;
- `draw.physics.body(shape) -> Body`;
- `draw.physics.step([dt]) -> contacts`;
- `draw.physics.draw([color])`;
- `draw.physics.position(body) -> x, y, angle`;
- `draw.physics.velocity(body) -> vx, vy, omega`;
- `draw.physics.setPosition(body, x, y[, angle])`;
- `draw.physics.setVelocity(body, vx, vy[, omega])`;
- `draw.physics.applyForce(body, fx, fy)`;
- `draw.physics.applyImpulse(body, ix, iy)`;
- `draw.physics.filter(body[, category[, mask]]) -> category, mask`;
- `draw.physics.remove(body) -> boolean`;
- `draw.physics.contacts() -> table`;
- `draw.physics.callback([fn]) -> boolean` — аргументы колбэка `Body`;
- `draw.physics.joint(kind, a, b[, options]) -> id` — `distance`, `spring`, `pin`;
- `draw.physics.jointRemove(id) -> boolean`;
- `draw.physics.raycast(x1, y1, x2, y2[, cat[, mask]]) -> Body, x, y, nx, ny, t` или `nil`;
- `draw.physics.bodyCount() -> number`;
- `draw.physics.jointCount() -> number`.

## Звук

`draw.audio` группирует микшер, музыку и каналы:

- `draw.audio.playSample(name, [volume], [loops], [x], [y], [pan])` — `loops = 0` означает
  бесконечный повтор;
- `draw.audio.playMusic(name, [loops], [volume])`;
- `draw.audio.stopMusic()`, `draw.audio.musicPause([paused])`,
  `draw.audio.musicPlaying()`, `draw.audio.musicVolume([volume])`;
- `draw.audio.masterVolume([volume])`;
- `draw.audio.channelVolume(channel[, volume])`, `draw.audio.channelPan(channel[, pan])`,
  `draw.audio.stopChannel(channel)`;
- `draw.audio.listener([x, y, spread])`;
- `draw.audio.mixerRemove(name)`, `draw.audio.mixerCount()`.

Импорт с `notes`/`melody`/`midi`/`audio` возвращает userdata `Sound`. Методы:
`sound:play([volume], [loops], [x], [y], [pan])`, `sound:stop()`, `sound:volume([value])`,
`sound:name()`, `sound:kind()`, `sound:remove()`. Для музыки `loops = 0` означает бесконечный
повтор, положительное число — число повторов, по умолчанию `1`.

## Справочник команд

Модуль экспортирует команды для окна и рисования, ввода, спрайтов и canvas, анимации,
шейдеров, звука, шрифтов, tilemap, частиц, tween, терминала и физики. Необязательно запоминать
все имена. `draw.help()` печатает сгруппированный список с сигнатурами и возвращает `nil`;
`draw.help("pixel")` возвращает сигнатуру одной команды; `draw.help("physics")`, `"shader"`,
`"term"`, `"audio"`, `"fill"`, `"line"` и `"new"` возвращают подробную справку по модулю.
Неизвестное имя возвращает `nil`.

Группы для ориентира:

- окно: `open`, `mode`, `vsync`, `present`, `close`, `clear`, `pixel`, `getpixel`, `width`,
  `height`, `title`, `delta`, `alpha`;
- ввод: `key`, `keypress`, `lastkey`, `mouse`, `mouseposition`, `mousebutton`, `mousepress`,
  `wheel`, `gamepad*`;
- примитивы: `fill.*`, `line.*`, `rect`, `circle`, `ellipse`, `triangle`, `polygon`,
  `roundRect`, `gradient`, `arc`, `text`, `sprite`, `massive`, `draw`;
- ресурсы: `palette`, `import`, `frames`, `animation`, `sprite`;
- изображения и файлы: `saveImage`, `readFile`, `writeFile`, `exists`, `listDir`;
- канвасы: `canvas`, `setCanvas`, `canvasClear`, `canvasSize`, `canvasRemove`, `canvasCount`,
  `canvasDraw`;
- частицы и tweens: `particle`, `emit`, `particleUpdate`, `particleDraw`, `particleClear`,
  `particleCount`, `tween`, `tweenValue`, `tweenUpdate`, `tweenRemove`, `tweenClear`, `tweenCount`;
- терминал: `term.*`;
- шейдеры: `shader.*`;
- физика: `physics.*`;
- звук: `audio.*`, а также процедурные `melody`, `play`, `stop`;
- шрифты и tilemaps: `ttf`, `ttfText`, `ttfSize`, `ttfRemove`, `ttfCount`, `tilemap`,
  `drawTileMap`, `camera`, `screenToWorld`, `tilemapRemove`, `tilemapCount`, `collision`,
  `contactangle`.

Импорт ресурсов распознаёт PNG, BMP, PPM (`P3`/`P6`), PGM (`P2`/`P5`), PBM (`P1`/`P4`),
TGA, QOI, JPEG, GIF (через `draw.frames`), шрифты TTF/OTF, MIDI и аудиофайлы
WAV/OGG/MP3/FLAC/M4A. `draw.saveImage(path, [source])` сохраняет PNG, BMP, PPM или QOI;
`source` — `nil`/`"screen"` для текущего кадра или id canvas. `draw.readFile`,
`draw.writeFile`, `draw.exists`, `draw.listDir` дают базовый доступ к файлам без shell.

## Проверки проекта

```sh
# Lua-символы нужны линковщику тестов.
RUSTFLAGS="-C link-arg=-llua5.4" cargo test
RUSTFLAGS="-C link-arg=-llua5.4" cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
