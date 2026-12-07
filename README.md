# Drawa

**Drawa** — Lua-модуль на Rust для небольших 2D-программ и игр. Он предоставляет окно и графический вывод, ввод с клавиатуры/мыши/геймпада, звук, спрайты, шейдеры и простую физику. Для эффектов можно описывать fragment shader на Lua DSL: Drawa проверяет выражения и генерирует GLSL 450 для `wgpu`.

> Проект находится в активной разработке. API расширяется; актуальный список команд доступен прямо из Lua через `draw.help()`.

## Содержание

- [Возможности](#возможности)
- [Сборка и запуск](#сборка-и-запуск)
- [Быстрый старт](#быстрый-старт)
- [Основной цикл и ввод](#основной-цикл-и-ввод)
- [Шейдеры и постобработка](#шейдеры-и-постобработка)
- [Терминальный режим](#терминальный-режим)
- [Физика](#физика)
- [Справочник команд](#справочник-команд)
- [Проверки проекта](#проверки-проекта)

## Возможности

- Оконный рендеринг на `wgpu`: пиксели, линии, фигуры, текст, спрайты и canvas.
- Палитра цветов, анимации, tilemap, камера, частицы и tween-анимации.
- Ввод с клавиатуры, мыши и геймпада.
- Воспроизведение звуковых файлов, музыки и процедурных мелодий.
- Физический мир с телами, контактами, фильтрами столкновений, соединениями и raycast. Физика реализована внутри Drawa, внешняя физическая библиотека не используется.
- Терминальный буфер с цветом 24-bit ANSI, градиентами и визуализацией физики.
- Шейдеры на Lua DSL или GLSL, uniform-параметры и цепочки post-processing.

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

Cargo создаст `target/release/libdraw.so`. Чтобы Lua смог загрузить файл как `require("draw")`, создайте рядом имя, ожидаемое Lua loader, и добавьте каталог в `LUA_CPATH`:

```sh
ln -sf libdraw.so target/release/draw.so
LUA_CPATH="./target/release/?.so;;" lua5.4 example.lua
```

Команда запускает демонстрацию из корня репозитория. Она открывает графическое окно; для выхода используйте `Esc`.

> Пример команды выше предназначен для Linux. Имя динамической библиотеки и переменная поиска модулей могут отличаться в других ОС.

## Быстрый старт

Минимальный Lua-скрипт, который открывает окно, рисует прямоугольник и корректно завершает работу:

```lua
local draw = require("draw")

draw.open(640, 360)
draw.title("Моя первая сцена")

while true do
    draw.clear({ 18, 20, 28 })
    draw.square(80, 70, 160, 90, { 90, 190, 255 }, 1)
    draw.text(80, 190, "Привет, Drawa!", 1, { 240, 240, 250 })

    -- present() показывает кадр и возвращает false, когда окно закрыто.
    if not draw.present() then
        break
    end
end

draw.close()
```

Цвет можно задавать RGB/RGBA-таблицей или зарегистрировать имя в палитре с помощью `draw.palette`. Геометрические команды принимают координаты в пикселях. Более полный интерактивный пример есть в [`example.lua`](example.lua); тестовый скрипт — [`test.lua`](test.lua).

## Основной цикл и ввод

Обычно каждый кадр состоит из четырёх шагов: обработать ввод, обновить состояние игры, очистить и нарисовать кадр, вызвать `draw.present()`.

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

`draw.key(name)` проверяет, удерживается ли клавиша, а `draw.keypress(name)` — новое нажатие. Для прочих устройств есть `draw.mouse`, `draw.mouseposition`, `draw.mousepress`, `draw.wheel` и семейство `draw.gamepad*`.

## Шейдеры и постобработка

Шейдер можно задать таблицей `spec`, где `frag` — Lua-функция, строящая граф выражений. Она вызывается **один раз при регистрации**; функции `s.*` не выполняют обычные Lua-вычисления над пикселями, а записывают операции для GLSL.

```lua
local draw = require("draw")

draw.shader("crt", {
    uniforms = { barrel = 0.03, scan = 0.18, tint = { 1.0, 0.95, 0.9 } },
    frag = function(s, u)
        local p = s.uv * 2 - 1
        local color = s.tex(s.uv + p * s.dot(p, p) * u.barrel)
        local line = 1 - u.scan * s.sin(s.uv.y * s.resolution.y * 3.14159)
        return s.vec4(color.rgb * u.tint * line, color.a)
    end,
})

draw.shaderparam("crt", "scan", 0.3)
draw.setshader("crt")
```

Сравнения нельзя писать обычными Lua-операторами (`<`, `==` и т. п.): Lua сразу превращает результат в boolean. Используйте `s.eq/ne/lt/lte/gt/gte`, `s.select` и `s.sum`.

### Значения, функции и формы

Встроенные значения:

- `s.uv` — `vec2` координат кадра от `(0, 0)` в левом верхнем углу до `(1, 1)` в правом нижнем;
- `s.pixel` — координаты в пикселях; `s.resolution` — размер кадра;
- `s.time` и `s.delta` — время и длительность кадра;
- `s.tex(uv)` / `s.texlinear(uv)` — выборка входной текстуры nearest/linear-фильтром;
- `s.tex(name, uv)` / `s.texlinear(name, uv)` — выборка именованной текстуры.

Доступны конструкторы `s.vec2/vec3/vec4` и математические функции: `sin`, `cos`, `tan`, `abs`, `sign`, `floor`, `ceil`, `fract`, `sqrt`, `exp`, `log`, `pow`, `min`, `max`, `clamp`, `mix`, `smoothstep`, `step`, `dot`, `cross`, `length`, `distance`, `normalize`, `reflect`. Также доступны `s.select(cond, a, b)` и `s.sum(n, function(i) ... end)` (цикл разворачивается максимум до 64 итераций).

SDF-функции возвращают знаковое расстояние: отрицательное внутри фигуры, положительное снаружи. Положение и размер задавайте в согласованных единицах — например, `s.pixel` для пикселей или `s.uv` для нормализованных координат.

- Примитивы: `s.sdfcircle`, `s.sdfbox`, `s.sdfroundbox`, `s.sdfsegment`, `s.sdfcapsule`, `s.sdfring`, `s.sdfellipse`, `s.sdftriangle`, `s.sdfhexagon`, `s.sdfstar`, `s.sdfrhombus`.
- Операции: `s.smin(a, b, k)` / `s.smax(a, b, k)` для плавного объединения/пересечения, `s.sdffill(d, softness)` для заливки и `s.sdfoutline(d, width, softness)` для контура.

Пример комбинирования SDF:

```lua
draw.shader("sdf", {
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

- `uniforms = { name = number | {x, y} | {x, y, z} | {x, y, z, w} }` задаёт `float` или вектор от `vec2` до `vec4`. Каждый uniform занимает один `vec4` слот в GLSL.
- `draw.shaderparam(shader, name, x[, y[, z[, w]]])` обновляет первые 1–4 компонента; неуказанные компоненты сохраняют значение. `draw.shaderparams(shader, table)` позволяет задать несколько uniform (см. пример вышеуказанного DSL).
- Swizzle-компоненты: `.x/.y/.z/.w`, `.r/.g/.b/.a`, `.s/.t/.p/.q` и комбинации длиной до 4 символов.
- `textures = { original = "source" }` объявляет именованную текстуру. Сейчас поддерживаемый источник — `"source"`, исходный кадр до post-processing.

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

draw.postfx({ "crt", "glow" }) -- цепочка эффектов
-- draw.postfx(nil)             -- выключить цепочку
```

`draw.postfx(shader | list | nil)` задаёт список проходов. Если цепочка задана, она имеет приоритет над `draw.setshader`; каждый проход получает результат предыдущего через `s.tex(uv)`. Промежуточные проходы используют `Rgba8Unorm`, итог выводится в окно.

Для исходного GLSL доступна форма `draw.shader(name, fragment_source[, vertex_source])`. Полный список команд шейдеров: `draw.help("shader")`, `draw.help("postfx")`, `draw.help("shaderparam")`.

## Терминальный режим

Терминальный буфер работает отдельно от графического окна. `draw.present()` выводит изменения в stdout; после первого кадра печатаются только изменившиеся ячейки. При включении режима терминал переключается в alternate screen, а `draw.term()` восстанавливает его.

```lua
draw.term(40, 12)
draw.termclear()
draw.write(2, 1, "Цветной текст", {
    from = "red",
    to = "blue",
    mode = "horizontal",
})
draw.termgradient(2, 3, 20, 4, "red", "blue", "diagonal", "█")
local char, r, g, b = draw.read(2, 1)
draw.present()
draw.term() -- остановить режим и восстановить терминал
```

- `draw.term(width, height)` создаёт буфер или меняет его размер; `draw.term()` завершает режим.
- `draw.termclear([color])` очищает буфер.
- `draw.write(x, y, text, [color])` пишет текст, поддерживает `\n` и градиент.
- `draw.read(x, y)` возвращает символ и разрешённые компоненты `r, g, b`.
- `draw.termgradient(x, y, w, h, color1, color2, [mode], [symbol])` заливает прямоугольник. Режимы: `vertical`, `horizontal`, `diagonal`, `radial`; символ по умолчанию — `█`.
- `draw.termphysics([scale], [color], [symbol])` выводит физические тела в терминал. `scale` — размер world-пикселей на ячейку (по умолчанию `8`); `color` — цвет тел без собственного цвета; `symbol` — символ заливки (по умолчанию `█`).

Цвет можно передать именем, индексом палитры или таблицей `{r, g, b}`. Поддерживаются 24-bit ANSI-цвета.

## Физика

Единицы измерения — пиксели и секунды, углы — градусы. `draw.physicsbody` возвращает целочисленный `id`. `draw.open` и `draw.close` очищают физический мир; палитра и спрайты сохраняются.

```lua
draw.physicsworld(0, 600) -- гравитация по X и Y
local floor = draw.physicsbody({
    box = { width = 320, height = 20 }, x = 160, y = 220,
    type = "static", color = "gray",
})
local ball = draw.physicsbody({
    circle = { radius = 10 }, x = 40, y = 20,
    restitution = 0.4, friction = 0.6, color = "orange",
})

draw.physicscallback(function(a, b, x, y, nx, ny, sensor)
    if not sensor then draw.play("hit") end
end)

while true do
    if draw.keypress("space") then
        draw.physicsapplyimpulse(ball, 0, -180)
    end
    draw.clear({ 18, 18, 24 })
    draw.physicsstep()
    draw.physicsdraw()
    if not draw.present() then break end
end
```

Формы: `{ circle = { radius = 10 } }`, `{ box = { width = 20, height = 12 } }`, `{ sprite = "hero", scale = 2 }` и `{ triangle = { x1=0, y1=-8, x2=8, y2=8, x3=-8, y3=8 } }`. Общие поля тела: `x`, `y`, `angle`, `vx`, `vy`, `omega`, `type`, `mass`, `density`, `restitution`, `friction`, `lineardamping`, `angulardamping`, `sensor`, `category`, `mask`, `color`.

Основные команды:

- Мир и тела: `draw.physicsworld([gx, gy]) -> gx, gy`, `draw.physicsclear() -> boolean`, `draw.physicsbody(shape) -> id`, `draw.physicsremove(id) -> boolean`, `draw.physicsbodycount() -> number`.
- Шаг и состояние: `draw.physicsstep([dt]) -> contacts`, `draw.physicsdraw([color])`, `draw.physicsposition(id) -> x, y, angle`, `draw.physicsvelocity(id) -> vx, vy, omega`, `draw.physicscontacts() -> table`.
- Управление телом: `draw.physicssetposition(id, x, y[, angle])`, `draw.physicssetvelocity(id, vx, vy[, omega])`, `draw.physicsapplyforce(id, fx, fy)`, `draw.physicsapplyimpulse(id, ix, iy)`.
- Столкновения: `draw.physicsfilter(id[, category[, mask]]) -> category, mask`, `draw.physicscallback([fn]) -> boolean`, `draw.physicsraycast(x1, y1, x2, y2[, cat[, mask]]) -> id, x, y, nx, ny, t` или `nil`.
- Соединения: `draw.physicsjoint(kind, a, b[, options]) -> id` (типы `distance`, `spring`, `pin`), `draw.physicsjointremove(id) -> boolean`, `draw.physicsjointcount() -> number`.

## Справочник команд

Модуль экспортирует команды для окна и рисования, ввода, спрайтов и canvas, анимации, шейдеров, звука, шрифтов, tilemap, частиц, tween, терминала и физики. Необязательно запоминать все имена: запустите `draw.help()` для списка или `draw.help("pixel")` для сигнатуры одной команды. Неизвестная команда справки возвращает `nil`.

Группы для ориентира:

- Окно/кадр: `open`, `close`, `present`, `title`, `width`, `height`, `clear`, `delta`, `mode`, `vsync`.
- Рисование и цвета: `pixel`, `getpixel`, `line`, `circle`, `square`, `gradient`, `triangle`, `text`, `palette`.
- Ввод: `key`, `keypress`, `lastkey`, `mouse`, `mouseposition`, `mousebutton`, `mousepress`, `wheel`, `gamepad*`.
- Ресурсы и сцена: `import`, `frames`, `sprite`, `spriteimage`, `draw`, `animation`, `canvas*`, `camera`, `tilemap*`.
- Эффекты и анимации: `shader*`, `setshader`, `postfx`, `particle*`, `emit`, `tween*`.
- Звук: `sample`, `music`, `playsample`, `playmusic`, `stopmusic`, `music*`, `mastervolume`, `channel*`, `listener`, `mixer*`, `melody`, `midi`, `sound`, `play`, `stop`.
- Дополнительно: `ttf*`, `collision`, `contactangle`, `term*`, `write`, `read`, `physics*`.

Для ресурсов `draw.import` распознаёт PNG, PPM (`P3`/`P6`), BMP, GIF (через `draw.frames`), шрифты TTF/OTF, MIDI и аудиофайлы WAV/OGG/MP3/FLAC/M4A. GIF-анимации загружайте через `draw.frames`; `draw.spriteimage` и встроенный `draw.font` используют PPM (`P3`/`P6`) и 24/32-bit BMP. JPEG не поддерживается.

Для `draw.playsample`/`draw.playmusic`: `loops = 0` означает бесконечное повторение, положительное значение — число повторов; по умолчанию — `1`. При ошибке запуска канала возвращается `0`. Для `draw.circle`/`draw.triangle` `fill = 0` рисует контур; положительное значение заполняет фигуру. У круга значение `fill` меньше радиуса задаёт толщину кольца.

## Проверки проекта

```sh
# Lua-символы нужны линковщику тестов.
RUSTFLAGS="-C link-arg=-llua5.4" cargo test
RUSTFLAGS="-C link-arg=-llua5.4" cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
