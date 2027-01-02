# Drawa — полный справочник API

> **Новенький в проекте?** Начните не здесь, а с [главной страницы](../README.md):
> там — установка за 3 шага, первая программа и дорожная карта обучения.
> Этот файл — глубокий справочник: здесь собраны все таблицы команд,
> редкие параметры, ограничения и старые имена. Читать его подряд не нужно —
> открывайте нужный раздел, когда понадобится конкретная возможность.
>
> Простые пошаговые примеры лежат рядом:
> [«С нуля до первой игры»](getting-started.md) ·
> [учебник с готовыми программами](tutorial.md) ·
> [справочник команд](commands.md) ·
> [пример для каждой команды](command-examples.md).

**Drawa** — Lua-модуль на Rust для небольших 2D-программ, демо и игр. Он открывает окно,
рисует пиксели, линии, фигуры, текст и спрайты, принимает ввод с клавиатуры, мыши и геймпада,
проигрывает звук и музыку, содержит встроенную физику, canvas, tilemap, частицы и tween-анимации.
Постобработка описывается fragment shader'ом на Shadran (обычный Lua или Lua DSL): Drawa проверяет
типы выражений и генерирует GLSL 450 для `wgpu`.

> Проект в активной разработке: API расширяется. Всегда актуальный список команд доступен из
> Lua через `draw.help()`, а справку по модулю — через `draw.help("physics")`, `draw.help("shader")`,
> `draw.help("audio")`, `draw.help("term")`, `draw.help("fill")`, `draw.help("line")`,
> `draw.help("new")`, `draw.help("canvas")`, `draw.help("particle")`, `draw.help("tween")` и
> `draw.help("tilemap")`.

> **Нужны понятные объяснения команд?** Откройте [справочник команд с примерами](commands.md):
> в нём показано, какие аргументы передавать, что возвращают функции и где вызывать их в цикле.
> Если проще заходить с самого элементарного — по одной команде на раздел, с готовым
> примером у каждой, — есть файл [«Каждая команда с примером»](command-examples.md).

## Содержание

**Начало работы**

- [С чего начать](#с-чего-начать) — как читать документацию
- [Возможности](#возможности) — что умеет Drawa
- [Сборка и запуск](#сборка-и-запуск)
  - [Требования и установка зависимостей](#требования)
  - [Необязательный framebuffer backend](#необязательный-framebuffer-backend)
- [Устройство репозитория](#устройство-репозитория)
- [Быстрый старт](#быстрый-старт) — первое окно
- [Как устроена программа](#как-устроена-программа)
  - [Жизненный цикл кадра](#жизненный-цикл-кадра)
  - [Координаты и порядок рисования](#координаты-и-порядок-рисования)
- [Ресурсы и пути](#ресурсы-и-пути)
- [Если что-то не работает](#если-что-то-не-работает)

**Рисование и взаимодействие**

- [Цвет и палитра](#цвет-и-палитра)
- [Основной цикл и ввод](#основной-цикл-и-ввод) — клавиатура, мышь, текст и геймпад
- [Окно и кадр](#окно-и-кадр)
- [Текст и шрифты](#текст-и-шрифты)
  - [Встроенный пиксельный шрифт](#встроенный-пиксельный-шрифт)
  - [TTF и Unicode](#ttf-и-unicode) — в том числе кириллица
  - [Bitmap-шрифт](#bitmap-шрифт)
- [Примитивы](#примитивы) — фигуры, заливки и контуры
- [Отложенные объекты и группы](#отложенные-объекты-и-группы)
- [Спрайты, анимации и tilemap](#спрайты-анимации-и-tilemap)
  - [Процедурный спрайт](#процедурный-спрайт)
  - [Загрузка изображения](#изображение)
  - [GIF и анимация](#gif-и-анимация)
  - [Tilemap](#tilemap) — карта из тайлов
- [Canvas](#canvas) — рисование на отдельной поверхности
- [Частицы и tween](#частицы-и-tween)

**Дополнительные возможности**

- [Шейдеры и постобработка (Shadran)](#шейдеры-и-постобработка-shadran)
  - [Управление в Shadran](#шейдеры-и-постобработка-shadran)
  - [Значения и функции Shadran](#значения-и-функции-shadran)
  - [SDF-функции](#sdf-функции)
  - [Uniforms, текстуры и цепочки](#uniforms-текстуры-и-цепочки)
- [Терминальный режим](#терминальный-режим)
- [Физика](#физика)
  - [Тела и команды физики](#тела)
  - [Порошки и жидкости](#порошки-и-жидкости)
- [Звук](#звук)

**Справочная информация**

- [Понятный справочник команд с примерами](commands.md)
  - [Интерактивный учебный пример](commands.md#учебный-пример-целиком)
  - [Частые вопросы по командам](commands.md#частые-вопросы)
- [Справочник API](#справочник-api)
  - [Ресурсы и файлы](#ресурсы-и-файлы)
  - [Остальные группы команд](#остальные-группы)
- [Ограничения](#ограничения)
- [Старые имена и миграция](#старые-имена-и-миграция)
- [Проверки проекта](#проверки-проекта)

## С чего начать

Drawa — это не отдельная программа и не движок с редактором, а нативный модуль для Lua 5.4.
Вы пишете Lua-скрипт, подключаете его через `require("draw")` и сами управляете циклом кадра.

1. Впервые работаете с проектом? Начните с [установки](#сборка-и-запуск) и
   [первого окна](#быстрый-старт).
2. Для пошагового знакомства с командами откройте [понятный справочник команд](commands.md).
3. Для интерактивной сцены изучите [цикл и ввод](#основной-цикл-и-ввод), затем
   [примитивы](#примитивы) и [спрайты](#спрайты-анимации-и-tilemap).
4. Нужна конкретная возможность? Переходите к разделам [физика](#физика), [звук](#звук),
   [canvas](#canvas) или [шейдеры](#шейдеры-и-постобработка-shadran).
5. Для краткой справки во время работы вызовите `draw.help()` или
   `print(draw.help("physics"))`; подробности и примеры приведены ниже.

**Как читать сигнатуры:** `[]` обозначают необязательный аргумент, `->` — возвращаемые
значения, `nil` — отсутствие значения. Это обозначения в документации: квадратные скобки
в вызов Lua вводить не нужно. Примеры с пометкой «В цикле» — фрагменты, а не самостоятельные
программы: сначала создайте окно и необходимые ресурсы.

## Возможности

- Оконный рендеринг через `winit` + `wgpu`: пиксели, линии, заливки, текст, спрайты и canvas.
- Оптимизация вывода: быстрая заливка `draw.clear` и загрузка в GPU только изменённых областей кадра.
- Цветовая палитра, глобальная прозрачность, камера, анимации, tilemap, частицы и tween.
- Ввод с клавиатуры, мыши и геймпада; Unicode-ввод и IME; изменение размера окна, fullscreen,
  курсоры.
- Звук: WAV/OGG/MP3/FLAC/M4A/Opus, музыка, микшер, панорама и listener; процедурные мелодии из нот.
- Физика на Rapier2D: тела, составные формы, CCD, контакты и сенсоры, фильтры, соединения, поля, электричество, магнетизм и raycast.
- Терминальный буфер с 24-bit ANSI-цветом, градиентами, alternate screen и визуализацией физики.
- Шейдеры на Shadran (Lua DSL), компилируемые в GLSL 450; uniform-параметры и цепочки post-processing.
- Импорт PNG, BMP, PPM (`P3`/`P6`), PGM (`P2`/`P5`), PBM (`P1`/`P4`), TGA, QOI и JPEG;
  GIF — через `draw.frames`; экспорт PNG, BMP, PPM и QOI.
- Базовый доступ к файлам (`readFile`, `writeFile`, `exists`, `listDir`) без shell.

## Сборка и запуск

### Требования

- актуальная стабильная версия Rust и Cargo (проект использует `edition = "2024"`;
  минимальная версия Rust для всех зависимостей отдельно не зафиксирована);
- Lua 5.4 для запуска скриптов и системная библиотека Lua для линковки тестов;
- Linux с рабочим графическим backend (X11 или Wayland) для оконного рендеринга;
- системная библиотека zlib (`libz.so`, линкуется как `-lz` через `build.rs`);
- на Linux — инструменты сборки и заголовки ALSA и udev для зависимостей звука и геймпада.

Например, в Debian/Ubuntu можно установить системные зависимости так:

```sh
sudo apt update
sudo apt install build-essential pkg-config lua5.4 liblua5.4-dev libasound2-dev libudev-dev zlib1g-dev
```

Установите Rust через [rustup](https://rustup.rs/), если `cargo` ещё недоступен. Для окна
нужны работающая графическая сессия и поддерживаемый `wgpu` графический адаптер/драйвер;
для воспроизведения звука — доступное аудиоустройство.

Выполните команды из корня репозитория (каталога с `Cargo.toml`). Сборка:

```sh
cargo build --release
```

Cargo создаст `target/release/libdraw.so`. Чтобы Lua мог загрузить файл как `require("draw")`,
создайте имя, которое ожидает Lua loader, и добавьте каталог в `LUA_CPATH`:

```sh
ln -sf libdraw.so target/release/draw.so
LUA_CPATH="./target/release/?.so;;" lua5.4 example.lua
```

`;;` в `LUA_CPATH` сохраняет стандартные пути поиска Lua. Для своего проекта укажите
абсолютный путь к `target/release/?.so`, если запускаете скрипт из другого каталога.
После изменения Rust-кода пересоберите библиотеку.

`example.lua` — большая демонстрация: физика, музыка, геймпад, шейдеры и HUD. Для выхода
используйте `Esc`. Тестовый сценарий терминала и SDF-шейдера — `test.lua`:

```sh
LUA_CPATH="./target/release/?.so;;" lua5.4 test.lua
```

> `test.lua` тоже открывает графическое окно: это интерактивная демонстрация, а не
> автоматический набор тестов. Команды выше рассчитаны на Linux. Имя динамической
> библиотеки и переменная поиска модулей отличаются в других ОС. `mlua` собран с features `lua54` + `module`, поэтому Rust-модуль не
> содержит собственный Lua: его символы предоставляет `lua5.4`.

Для тестов Lua-символы нужно линковать явно:

```sh
RUSTFLAGS="-C link-arg=-llua5.4" cargo test
RUSTFLAGS="-C link-arg=-llua5.4" cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Если библиотека Lua называется иначе, замените `-llua5.4` на своё имя.

### Необязательный framebuffer backend

По умолчанию используется оконный backend. Сборка с `cargo build --release --features framebuffer`
вместо него включает Linux framebuffer backend. Это отдельный вариант для устройств с доступом
на запись к `/dev/fb0`: он поддерживает 16-битный RGB565 и использует OpenGL backend `wgpu`.
Он использует тот же пиксельный буфер кадра, что и оконный backend.

В этом backend нет обычной обработки событий окна для клавиатуры и мыши, `draw.resize` не
поддерживается, а заголовок, fullscreen, курсор и vsync не управляют окном. Поэтому
интерактивные оконные примеры выше не являются полноценной проверкой framebuffer backend.
Для возврата к стандартному варианту пересоберите проект без `--features framebuffer`.

## Устройство репозитория

| Путь | Содержимое |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Метаданные Rust-крейта, зависимости и их зафиксированные версии. |
| `src/lib.rs` | Lua API и регистрация команд; здесь же расположена часть тестов. |
| `src/runtime.rs`, `src/runtime_fb.rs` | Оконный и необязательный framebuffer backend. |
| `src/physics.rs`, `src/shader/`, `src/font.rs` | Реализация физики, шейдерного DSL и шрифтов. |
| `example.lua`, `test.lua` | Интерактивные демонстрации. |

## Быстрый старт

Создайте в корне репозитория файл `main.lua` с кодом ниже. Программа откроет окно с голубым
прямоугольником и надписью; закройте окно обычным способом:

```lua
local draw = require("draw")

draw.open(640, 360)
draw.title("Моя первая сцена")

local bg     = { 18, 20, 28 }      -- RGB, компоненты 0..255
local accent = { 90, 190, 255 }
local ink    = { 240, 240, 250 }

while true do
    draw.clear(bg)
    draw.rect(80, 70, 160, 90, accent)
    draw.text(80, 190, "Hello, Drawa!", 1, ink)

    -- present() показывает кадр и возвращает false, когда окно закрыто.
    if not draw.present() then
        break
    end
end

draw.close()
```

Запустите программу после сборки и создания ссылки `draw.so` из предыдущего раздела:

```sh
LUA_CPATH="./target/release/?.so;;" lua5.4 main.lua
```

Что происходит: `require` загружает модуль, `open` создаёт окно; каждый проход цикла
очищает и заново рисует кадр. `present` показывает результат и обрабатывает события.
После закрытия окна цикл заканчивается и `close` освобождает ресурсы окна.

Важно: встроенный шрифт `draw.text` содержит только ASCII (`0x20..0x7E`), поэтому строка
`"Привет"` в нём не отрисуется. Для кириллицы и любого Unicode используйте TTF-шрифт и
`draw.ttfText` — см. [Текст и шрифты](#текст-и-шрифты).

## Как устроена программа

### Жизненный цикл кадра

1. Один раз подключите модуль, задайте настройки окна и вызовите `draw.open(width, height)`.
2. Один раз создайте палитру и загрузите ресурсы: изображения, шрифты, звук и т. д.
3. В цикле прочитайте ввод, обновите состояние, очистите цель через `draw.clear(color)` и
   нарисуйте сцену. Рисование на экран накапливается до `draw.present()`.
4. Вызовите `draw.present()` **один раз за кадр** и завершите цикл, если он вернул `false`.
   Именно при этом вызове опрашиваются события окна: введённые события доступны на следующей
   итерации цикла. Без регулярного `present()` окно не будет нормально реагировать на ввод.
5. После цикла остановите нужное аудио и вызовите `draw.close()`.

Для изменения состояния по времени не предполагайте фиксированную частоту кадров. Пример с
перемещением и особенностями `draw.delta()` приведён в разделе [«Основной цикл и ввод»](#основной-цикл-и-ввод).
Для физики длительные паузы полезно ограничивать; более устойчивую симуляцию обычно строят
на фиксированном шаге с аккумулятором времени.

### Координаты и порядок рисования

Для обычного экрана начало координат `(0, 0)` находится в левом верхнем углу: X растёт вправо,
Y — вниз. Размеры окна и фигур задаются в пикселях. Например, у `draw.rect(x, y, w, h, color)`
точка `(x, y)` — верхний левый угол, а у `draw.circle(x, y, radius, color)` — центр.
Углы фигур задаются в градусах. Рисуйте фон первым, а объекты переднего плана — позже.

`draw.fill.*` и обычные вызовы вроде `draw.rect(...)` рисуют сразу. `draw.new.*` только создаёт
изменяемое описание; чтобы увидеть его, вызовите `draw.draw(object)` в нужном кадре. Подробный
пример — в разделе [«Отложенные объекты и группы»](#отложенные-объекты-и-группы).

## Ресурсы и пути

Файловые пути в примерах, например `assets/hero.png`, относительны к **текущему рабочему
каталогу процесса**, а не обязательно к расположению Lua-файла. Запускайте команды из корня
проекта либо явно используйте подходящий абсолютный путь. Изображения и шрифты в примерах ниже
не входят в репозиторий: замените пути на свои файлы.

Загружайте ресурсы до цикла, а не при каждом кадре. После загрузки используйте имя или
возвращённый идентификатор согласно соответствующему API: например, методы `draw.import.*` возвращают
разные типы в зависимости от ресурса. Индексы палитры и спрайтов начинаются с **0**, хотя
обычные последовательности Lua начинаются с **1**. В процедурном спрайте `0` в строке означает
первый цвет переданной таблицы `palette`, `1` — второй, а `-1` — прозрачность.

`draw.open()` и `draw.close()` очищают физический мир; палитра и спрайты сохраняются. Canvas
нужно явно удалить через `draw.canvas.remove(id)`, когда он больше не нужен. Для выбранного
canvas размеры `draw.width()` и `draw.height()` относятся к нему, а не к окну; возвращайтесь к
окну через `draw.canvas.set(nil)` перед рисованием на экран. Об управлении звуком и очистке
остальных ресурсов см. соответствующие разделы справочника.

## Если что-то не работает

- **`module 'draw' not found`**: проверьте сборку, ссылку `draw.so` и `LUA_CPATH`.
  Команда `lua5.4 -e 'print(package.cpath)'` покажет пути поиска. Относительный путь
  `./target/release/?.so` зависит от текущего каталога запуска.
- **Ошибка сборки ALSA или udev / `pkg-config`**: установите пакеты разработки из раздела
  [«Требования»](#требования). Ошибки `lua_*` при тестах обычно означают, что библиотека Lua
  5.4 не установлена или линковщику нужно другое имя вместо `-llua5.4`.
- **Окно не открывается**: проверьте графическую сессию, драйвер и доступность GPU для `wgpu`.
  Обычный запуск примеров не рассчитан на окружение без графической сессии.
- **Нет звука**: проверьте аудиоустройство и настройки системы; графика и звук используют
  разные системные подсистемы.
- **`unknown palette`**: зарегистрируйте цвет через `draw.palette` до использования имени.

## Цвет и палитра

Цвет в Drawa задаётся одним из трёх способов:

1. **Таблицей** `{r, g, b}` или `{r, g, b, a}`. Компоненты RGB — `0..255`. Альфа — `0..1`;
   если четвёртое число больше `1`, оно тоже трактуется как `0..255`.
2. **Именем в палитре**. Имена **не встроены**: `"red"`, `"white"` и т. п. появятся только после
   `draw.palette(...)`.
3. **Индексом палитры** (числом), который вернул `draw.palette(...)`.

```lua
local red    = draw.palette("red", 235, 70, 80)        -- 0 в пустой палитре
local gold   = draw.palette("gold", 255, 210, 90)      -- 1
local shadow = draw.palette("shadow", 10, 12, 18, 180) -- RGBA, альфа 180/255

draw.circle(80, 80, 24, red)                  -- по индексу
draw.circle(140, 80, 24, "gold")              -- по имени
draw.circle(200, 80, 24, { 120, 200, 255 })   -- напрямую RGB
draw.circle(260, 80, 24, shadow)              -- полупрозрачный
```

- `draw.palette(name_or_index, r, g, b[, a]) -> index` — регистрирует или обновляет цвет и
  возвращает **0-based** индекс. Имя не может быть пустым. Повторная регистрация имени обновляет его цвет.
- Если передать числовой индекс первым аргументом, слот создаётся или перезаписывается;
  ранее связанное с этим слотом имя удаляется. В `draw.palette` все компоненты, включая
  альфу, задаются в диапазоне `0..255` (в отличие от альфы в таблице цвета).
- `draw.alpha([0..255])` задаёт глобальную прозрачность для последующих примитивов и возвращает
  предыдущее значение. Значения `<= 1` трактуются как доля (`0.5` = 128). Сброс — `draw.alpha(255)`.
- В физике поле `color` у тела — **только имя в палитре** (строка), не таблица и не индекс.

Попытка использовать незарегистрированное имя даёт ошибку `unknown palette 'red'`. Это самая
частая причина падений примеров, скопированных из старых версий документации.

## Основной цикл и ввод

Обычный кадр: обработать ввод, обновить состояние, очистить экран, нарисовать сцену и вызвать
`draw.present()`.

```lua
local draw = require("draw")

draw.open(640, 360)
local bg  = draw.palette("bg", 18, 20, 28)
local ink = draw.palette("ink", 235, 240, 255)

local x, y = 320, 180
local dt = 0

while true do
    if draw.key("left")  then x = x - 180 * dt end
    if draw.key("right") then x = x + 180 * dt end
    if draw.key("up")    then y = y - 180 * dt end
    if draw.key("down")  then y = y + 180 * dt end
    if draw.keypress("escape") then break end

    draw.clear(bg)
    draw.fill.circle(x, y, 12, ink)
    draw.text(16, 16, string.format("dt %.3f  x %.0f  y %.0f", dt, x, y), 1, ink)

    -- Измеряем перед present: время с начала предыдущего present.
    dt = math.min(draw.delta(), 0.05)
    if not draw.present() then break end
end

draw.close()
```

`draw.delta()` измеряет время с начала последнего вызова `present()`, а не хранит
готовую длительность предыдущего кадра. Поэтому в примере значение измеряется перед
`present()` и применяется на следующей итерации; первый шаг равен нулю.

- `draw.key(name)` — клавиша удерживается; `draw.keypress(name)` — новое нажатие (событие
  «съедается» после `true`). Имена: `left`, `right`, `up`, `down`, `space`, `enter`, `escape`,
  `tab`, `backspace`, `delete`, `shift`, `rshift`, `ctrl`, `rctrl`, `alt`, `ralt`, буквы `a`..`z`,
  цифры `0`..`9`, `f1`..`f12`. Алиасы: `esc`, `control`, `return`, `del`.
- `draw.lastkey()` — последняя нажатая клавиша или `nil`.

Мышь:

```lua
local mx, my = draw.mouseposition()      -- пиксели окна
local only_x = draw.mouseposition("x")   -- одна координата
local dx, dy = draw.mouse()              -- дельта за последний кадр
local wheel_x, wheel_y = draw.wheel()

if draw.mousepress("left") then          -- "left", "middle", "right"
    -- клик
end

local last_button = draw.mousebutton()   -- последняя нажатая кнопка или nil
```

Координаты и дельты мыши пересчитываются в пиксели окна, поэтому на HiDPI они совпадают с
размером окна. Если выбран canvas, `draw.width()`/`draw.height()` относятся к canvas, а
координаты мыши по-прежнему относятся к окну.

Текст и IME:

```lua
local typed = ""

-- В цикле:
local chunk = draw.textInput()           -- весь Unicode-текст с прошлого вызова
if chunk ~= "" then
    typed = typed .. chunk
end
if draw.keypress("backspace") then
    local start = utf8.offset(typed, -1)
    if start then typed = typed:sub(1, start - 1) end
end
```

Удаление выше работает по UTF-8-кодовым точкам, а не по байтам; составные символы
могут состоять из нескольких кодовых точек.

IME включён по умолчанию; переключение — `draw.ime([enabled])`. Управляющие символы
отфильтровываются.

Геймпад:

```lua
if draw.gamepadcount() > 0 then
    local lx  = draw.gamepadstick("leftx")       -- -1..1
    local ly  = draw.gamepadstick("lefty")
    local rt  = draw.gamepadstick("triggerright")-- 0..1

    if draw.gamepadpress("a") then                -- новое нажатие
        -- действие
    end
    if draw.gamepadbutton("start") then           -- удержание
        -- пауза
    end

    draw.gamepadrumble(0.6, 0.2, 120)             -- силы 0..1, 120 мс
end
```

Кнопки: `a`, `b`, `x`, `y`, `lb`, `rb`, `lt2`, `rt2`, `back`, `start`, `mode`, `l3`, `r3`,
`dpadup`, `dpaddown`, `dpadleft`, `dpadright`. Оси: `leftx`, `lefty`, `rightx`, `righty`,
`triggerleft`, `triggerright`, `dpadx`, `dpady`. Необязательный `index` — `1..4`.
Имя подключённого геймпада возвращает `draw.gamepadname([index])`.

## Окно и кадр

Настройки окна можно задавать до `draw.open`: они применятся при создании окна.

```lua
draw.title("Моя игра")
draw.vsync(true)
draw.resizable(true)
draw.cursor("crosshair")

draw.open(1280, 720)

draw.fullscreen(true)       -- borderless fullscreen
draw.resize(960, 540)       -- меняет окно и framebuffer
draw.fullscreen(false)
```

| Команда | Возврат | Описание |
|---|---|---|
| `draw.open(width, height)` | boolean | Создаёт окно и framebuffer, очищает физический мир. Третий аргумент из старых примеров принимается, но сейчас **игнорируется**; темп задаёт `draw.vsync`. |
| `draw.close()` | boolean | Закрывает окно/терминал, очищает физику и процедурные проигрыватели. Музыку/сэмплы микшера остановите отдельно (`draw.audio.stopMusic`, `draw.stop`). Палитра и спрайты сохраняются. |
| `draw.present()` | boolean | Опрашивает события, рисует кадр; `false`, когда окно закрыто. Обновляет `draw.delta()`. |
| `draw.clear(color)` | boolean | Заливает текущую цель (framebuffer или canvas). Цвет обязателен. |
| `draw.width()` / `draw.height()` | number | Размер текущей цели: окно или активный canvas. |
| `draw.delta()` | number | Секунды с начала последнего вызова `present()`; значение растёт до следующего вызова. |
| `draw.title([text])` | string | Задаёт заголовок окна и возвращает предыдущий заголовок; без аргумента работает как getter. |
| `draw.resize(width, height)` | boolean | Меняет размер окна и framebuffer. |
| `draw.fullscreen([enabled])` | boolean | Включает/выключает borderless fullscreen и возвращает состояние. |
| `draw.resizable([enabled])` | boolean | Разрешает/запрещает ручное изменение размера. |
| `draw.cursor([name])` | string | `default`, `crosshair`, `pointer`, `text`, `move`, `wait`, `progress`, `notAllowed`, `grab`, `grabbing`, `none`. Алиасы: `arrow`, `hand`, `not-allowed`. |
| `draw.vsync([enabled])` | boolean | Вертикальная синхронизация. |
| `draw.alpha([0..255])` | number | Глобальная прозрачность; возвращает предыдущее значение. |
| `draw.pixel(x, y, color)` | boolean | Один пиксель текущей цели. |
| `draw.getpixel(x, y)` | `r, g, b, a` или `nil` | Компоненты `0..255`; `nil` за границами текущей цели. |
| `draw.fps()` | number | Текущий FPS (скользящее окно). |
| `draw.frameMs()` | number | Длительность последнего кадра в миллисекундах. |
| `draw.overlay([enabled])` | boolean | Включает/выключает perf-overlay (FPS, ms, счётчики физики); без аргумента возвращает состояние. |
| `draw.timer(seconds[, name])` | id | Одноразовый таймер; срабатывает в `present()`, добавляя событие `{type="timer", id, name}`. |
| `draw.interval(seconds[, name])` | id | Повторяющийся таймер. |
| `draw.timerCancel(id)` | boolean | Отменяет таймер. |
| `draw.timerClear()` | true | Удаляет все таймеры. |
| `draw.timerPause(id)` | boolean | Приостанавливает таймер. |
| `draw.timerResume(id)` | boolean | Продолжает таймер. |
| `draw.timerRemaining(id)` | number или `nil` | Остаток времени до срабатывания. |
| `draw.timerSet(id, seconds)` | boolean | Задаёт новый остаток. |
| `draw.timerInfo(id)` | table или `nil` | `{id, name, remaining, interval, repeat, paused}`. |
| `draw.timers()` | table | Массив id всех активных таймеров. |
| `draw.timerSpeed([scale])` | number | Масштаб времени таймеров (`1` по умолчанию, `0` — стоп). |
| `draw.eventLimit([limit])` | number | Лимит очереди событий (по умолчанию `256`, `0` — без лимита); при переполнении старые события отбрасываются. |
| `draw.autoClick(name, [opts])` | boolean или `nil` | Автоповтор удерживаемой клавиши (`"space"`, `"*"`) или кнопки мыши (`"mouse:left"`); `opts`: `true`, `false` или `{enabled, delay, interval}` (по умолчанию `delay=0.3`, `interval=0.08`). Повторы добавляют событие `{type="autoclick", id=0, name}` и срабатывают в `draw.keypress` / `draw.mousepress`. |
| `draw.autoClickClear()` | true | Удаляет все настройки автоповтора. |
| `draw.pollEvent()` | event или `nil` | Забирает одно событие из очереди. |
| `draw.events()` | table | Забирает все события из очереди. |

Таймеры отсчитывают время в `draw.present()` без накопления дрейфа и не теряют тики при лагах
(до 32 срабатываний за кадр на таймер); несколько таймеров работают независимо. События
забираются `draw.pollEvent()` или `draw.events()`.

> `draw.present()` возвращает `false` не только при закрытии окна, но и когда терминальный вывод
> завершился. В цикле всегда проверяйте результат.

## Текст и шрифты

### Встроенный пиксельный шрифт

```text
draw.text(x, y, text, [size], [color])
```

- `size` — **индекс**, а не размер в пикселях: `0` → 4 px, `1` → 8 px, `2` → 16 px, `3` → 24 px.
  По умолчанию `1`.
- Поддерживается только ASCII `0x20..0x7E`; байты вне диапазона пропускаются. Перенос строки —
  `\n`.
- Цвет по умолчанию — белый.
- Если вместо `size` передать строку, это имя bitmap-шрифта, загруженного через
  `draw.import.font` (см. ниже).

```lua
local ink = draw.palette("ink", 235, 240, 255)

draw.text(20, 20, "HELLO", 1, ink)   -- 8 px
draw.text(20, 40, "HELLO", 3, ink)   -- 24 px
draw.text(20, 80, "LINE 1\nLINE 2", 1, ink)
```

### TTF и Unicode

Для кириллицы и произвольного Unicode нужен TTF-шрифт (OTF поддерживается, если его понимает
`ab_glyph`):

```lua
local ink = draw.palette("ink", 235, 240, 255)

-- name, path, options
draw.import.ttf("ui", "assets/Inter.ttf", { size = 24 })

draw.ttfText(24, 24, "ui", "Привет, Drawa!", ink)
local width, height = draw.ttfSize("ui", "Привет, Drawa!")
```

- `draw.ttfText(x, y, font, text, [color], [alpha])` — `alpha` `0..1` или `0..255`.
- `draw.ttfSize(font, text) -> width, height`.
- `draw.ttfRemove(font) -> boolean`, `draw.ttfCount() -> number`.
- `draw.import.ttf(name, path, [opts])` создаёт TTF/OTF-шрифт (`size`, по умолчанию `24`;
  `style`: `"normal"`, `"bold"`, `"italic"`, `"bold italic"`; `outline`: толщина контура
  `0..32` px в цвете текста). Одноаргументная форма `draw.import.ttf("assets/Inter.ttf")`
  берёт имя из имени файла (`Inter`). Стили и контур реализованы синтетически при
  растеризации глифов, `draw.ttfSize` учитывает наклон и контур.

### Bitmap-шрифт

```lua
local ink = draw.palette("ink", 235, 240, 255)

draw.import.font("pixel", "assets/font.png", {
    cellw = 8, cellh = 8, first = 32, scale = 1,
    palette = { ink },
})

draw.text(20, 20, "HELLO", "pixel", ink)
```

## Примитивы

Immediate-примитивы рисуют сразу и возвращают таблицу-объект (её можно передать в `draw.draw`).

```lua
local red  = draw.palette("red", 235, 70, 80)
local gold = draw.palette("gold", 255, 210, 90)
local ink  = draw.palette("ink", 235, 240, 255)

draw.fill.circle(100, 80, 20, red)
draw.line.circle(160, 80, 20, gold, 3)
draw.rect(20, 20, 120, 40, red, 10)      -- 10° поворот
draw.text(24, 120, "HELLO", 2, ink)      -- 16 px
```

| Команда | Описание |
|---|---|
| `draw.circle(x, y, radius, color)` | Заливка круга. |
| `draw.ellipse(x, y, radiusX, radiusY, color)` | Заливка эллипса. |
| `draw.rect(x, y, width, height, color, [angle])` | Прямоугольник; `angle` в градусах. |
| `draw.roundRect(x, y, width, height, radius, color, [angle])` | Скруглённый прямоугольник. |
| `draw.triangle(x1, y1, x2, y2, x3, y3, color)` | Треугольник. |
| `draw.polygon(points, color)` | Выпуклый/простой многоугольник; точки — `{x=, y=}` или `{x, y}`. |
| `draw.gradient(x, y, width, height, color1, color2, [mode])` | Градиент: `vertical`, `horizontal`, `diagonal`, `radial`. |
| `draw.arc(x, y, radius, startAngle, endAngle, color, [width])` | Дуга; углы в градусах. |
| `draw.text(x, y, text, [size], [color])` | Встроенный ASCII-шрифт. |
| `draw.sprite(spec)` | Спрайт из таблицы `{sprite=, x=, y=, ...}`. |

`draw.line` — вызываемая таблица:

```text
draw.line(x1, y1, x2, y2, color, [width])  -- отрезок

draw.line.segment(x1, y1, x2, y2, color, [width])
draw.line.rect(x, y, width, height, color, [lineWidth], [angle])
draw.line.circle(x, y, radius, color, [lineWidth])
draw.line.ellipse(x, y, radiusX, radiusY, color, [lineWidth])
draw.line.triangle(x1, y1, x2, y2, x3, y3, color, [lineWidth])
draw.line.polygon(points, color, [lineWidth])
draw.line.roundRect(x, y, width, height, radius, color, [lineWidth], [angle])
draw.line.arc(x, y, radius, startAngle, endAngle, color, [lineWidth])
```

`draw.fill` содержит `rect`, `circle`, `ellipse`, `triangle`, `polygon`, `roundRect`, `gradient`.

## Отложенные объекты и группы

`draw.new` создаёт объект без немедленного рисования. Именованные поля соответствуют позиционным
аргументам и доступны для чтения и записи; изменения синхронизируются с `obj.args`.

```lua
local red  = draw.palette("red", 235, 70, 80)
local gold = draw.palette("gold", 255, 210, 90)

local ball = draw.new.fill.circle{
    x = 100, y = 80, radius = 12, color = red,
}
local line = draw.new.line.segment{
    x1 = 0, y1 = 0, x2 = 200, y2 = 80, color = gold, width = 2,
}
local label = draw.new.text{
    x = 24, y = 140, text = "HI", size = 2, color = red,
}

draw.draw({ ball, line, label })

ball.x = 120                -- то же, что ball.args[1] = 120
draw.draw(ball)             -- вернёт 1
```

Доступны `draw.new.fill.*`, `draw.new.line.*`, `draw.new.segment`, `draw.new.text`,
`draw.new.sprite`. У объектов линий толщина задаётся по-разному:

- `draw.new.line.segment` — поле `width`;
- остальные `draw.new.line.*` — `lineWidth` или `stroke`.

Группы:

```lua
local red  = draw.palette("red", 235, 70, 80)
local gold = draw.palette("gold", 255, 210, 90)

local dot = draw.new.fill.circle{ x = 40, y = 40, radius = 8, color = red }
local box = draw.new.fill.rect{ x = 100, y = 20, width = 40, height = 40, color = gold }

local group = draw.massive{
    dot = dot,
    box = box,
}

draw.draw(group)                                  -- все объекты, вернёт 2
draw.draw(group, { "dot" })                       -- только dot
draw.draw(group, { "-dot" })                      -- все кроме dot
draw.draw(group, { only = { "box" } })            -- только box
draw.draw(group, { except = { "box" }, "dot" })   -- dot, но не box
draw.draw(group, {})                              -- пустой выбор = все объекты
```

> Пустая таблица выбора **не** означает «ничего не рисовать»: это отсутствие фильтра.
> `draw.draw` возвращает количество нарисованных объектов. Старый вызов
> `draw.draw(x, y, name, [scale], [angle], [flip], [tint], [pivot])` сохранён.

## Спрайты, анимации и tilemap

### Процедурный спрайт

Спрайт задаётся строками индексов палитры; `-1` — прозрачная ячейка.

```lua
local ink   = draw.palette("ink", 235, 240, 255)
local skin  = draw.palette("skin", 255, 190, 130)
local shine = draw.palette("shine", 255, 230, 200)

local index = draw.import.sprite("hero", {
    rows = {
        "0,0,1,1,1,1,0,0",
        "0,0,1,2,2,1,0,0",
        "0,0,1,2,2,1,0,0",
        "0,0,0,1,1,0,0,0",
    },
    palette = { ink, skin, shine },
})
print(index) -- 0-based индекс спрайта

draw.draw(320, 180, "hero", 4)          -- x, y, name, scale
draw.sprite{ sprite = "hero", x = 100, y = 100, scale = 2 }
```

`draw.import.sprite("hero", ...)` возвращает 0-based индекс спрайта. Обращаться к спрайту можно по имени
или по этому индексу.

### Изображение

```lua
draw.import.image("hero", "assets/hero.png", { maxcolors = 32, alpha = true })
draw.import.image("assets/hero.png") -- имя "hero" из имени файла
```

Поддерживаются PNG, BMP, PPM/PGM/PBM, TGA, QOI и JPEG. Для GIF используйте `draw.import.gif`
или `draw.frames`.

### GIF и анимация

```lua
local index, frames, fps = draw.import.gif("walk", "assets/walk.gif", { fps = 8 })
print(index, frames, fps)          -- кадры называются walk_0, walk_1, ...

local walk = draw.animation("walk_loop", { "walk_0", "walk_1" }, 8)

-- В цикле:
local frame = walk:frame()
if frame then
    draw.draw(100, 100, frame, 4)
end
```

- `draw.import.gif(name, path, [opts]) -> index, count, fps`; `draw.frames` — прежний алиас.
  Если `fps` не задан, он вычисляется по задержкам GIF (по умолчанию 10).
- `draw.animation(name, frames, [fps]) -> animation`; методы: `frame()`, `sprite()`, `setFps(fps)`,
  `count()`, `remove()`. `fps` по умолчанию `10`.

### Tilemap

```lua
local grass = draw.palette("grass", 70, 160, 90)
local dirt  = draw.palette("dirt", 140, 100, 60)

-- Тайлы tilemap — это обычные спрайты; здесь 1x1 спрайты нужных цветов.
draw.import.sprite("grass", { rows = { "0" }, palette = { grass } })
draw.import.sprite("dirt",  { rows = { "0" }, palette = { dirt } })

draw.import.tilemap("level", {
    rows = {
        "000000",
        "011110",
        "011110",
    },
    tiles = { "grass", "dirt" }, -- индекс 0 -> спрайт grass, 1 -> спрайт dirt
    size = 32,
    solid = { 1 },               -- тайлы с индексом 1 создают статические тела
})

draw.camera(0, 0)
draw.tilemap.draw("level", 0, 0)
```

В строках `rows`: `0..9` — индексы `0..9`, `a..z` — `10..35`, `A..Z` — `36..61`,
`.` и пробел — пустая ячейка. `size` — положительный размер тайла в пикселях; верхнего предела
нет. `solid` — `true`
(все тайлы) или таблица индексов тайлов. Список `tiles` содержит **имена спрайтов**; тайл
масштабируется до `size`.

- `draw.tilemap.draw(name, [camx], [camy])` — рисует карту; без координат использует камеру.
- `draw.camera([x], [y]) -> x, y` — задаёт/возвращает смещение камеры.
- `draw.screenToWorld(x, y) -> worldX, worldY`.
- `draw.tilemap.remove(name) -> boolean`, `draw.tilemap.count() -> number`.

Старые `draw.drawTileMap`, `draw.tilemapRemove` и `draw.tilemapCount` работают как
deprecated-алиасы.

## Canvas

Canvas — отдельный RGBA-буфер. Рисование идёт в него, пока он выбран через `draw.canvas.set`.

```lua
local bg  = draw.palette("bg", 15, 18, 26)
local ink = draw.palette("ink", 235, 240, 255)

local canvas = draw.canvas.create(160, 90, bg) -- id canvas (1-based)
draw.canvas.set(canvas)
draw.clear(bg)
draw.text(8, 8, "CANVAS", 2, ink)
draw.canvas.set(nil)                           -- вернуться в окно

draw.canvas.draw(canvas, 32, 32, 2)            -- id, x, y, scale
draw.saveImage("canvas.png", canvas)

local width, height = draw.canvas.size(canvas)
draw.canvas.remove(canvas)
```

- `draw.canvas.create(width, height, [color]) -> id`; допустимы любые положительные размеры,
  искусственного верхнего предела и ограничения площади нет.
- `draw.canvas.set([id]) -> previous`; `nil` — вернуться в окно.
- `draw.canvas.clear([color])` — прозрачный цвет по умолчанию.
- `draw.canvas.draw(id, x, y, [scale], [angle], [flip], [tint], [pivot], [alpha])`.
- `draw.canvas.size(id) -> width, height`; `draw.canvas.remove(id) -> boolean`;
  `draw.canvas.count() -> number`.

Корневые `draw.canvas`, `draw.setCanvas`, `draw.canvasClear`, `draw.canvasSize`,
`draw.canvasRemove`, `draw.canvasCount` и `draw.canvasDraw` сохранены как deprecated-алиасы.

## Частицы и tween

```lua
local gold = draw.palette("gold", 255, 210, 90)

-- x, y, vx, vy, life, color, size, gravity, drag
draw.particle.add(320, 180, 40, -80, 1.0, gold, 3, 200, 0.5)

-- x, y, count, speed, life, color, size, angle, spread, gravity, drag
draw.particle.emit(320, 240, 24, 90, 0.8, gold, 3, -90, 60, 120, 0.2)

-- В цикле:
draw.particle.update(dt)
draw.particle.draw()
```

- `draw.particle.add(...) -> id`, `draw.particle.emit(...) -> count`.
- `draw.particle.count() -> number`, `draw.particle.clear() -> boolean`.

Корневые `draw.particle`, `draw.emit`, `draw.particleUpdate`, `draw.particleDraw`,
`draw.particleClear` и `draw.particleCount` сохранены как deprecated-алиасы.

```lua
local id = draw.tween.create(0, 1, 0.6, "cubicout") -- from, to, duration, easing
local value, done = draw.tween.value(id)

-- В цикле:
draw.tween.update(dt)                        -- возвращает число активных tween
```

Easing: `linear`, `quadin`, `quadout`, `quadinout`, `cubicout`, `sineinout`, `backout`,
`elasticout`. `draw.tween.remove(id)`, `draw.tween.clear()`, `draw.tween.count()`.

Корневые `draw.tween`, `draw.tweenValue`, `draw.tweenUpdate`, `draw.tweenRemove`,
`draw.tweenClear` и `draw.tweenCount` сохранены как deprecated-алиасы.

## Шейдеры и постобработка (Shadran)

`frag` — Lua-функция, которая **один раз при регистрации** строит граф выражений Shadran. Функции `s.*`
не считают пиксели в Lua, а записывают операции для GLSL.

```lua
local draw = require("draw")
draw.open(640, 360)

local crt = draw.shader.new("crt", {
    uniforms = {
        barrel = 0.03,
        scan   = 0.18,
        tint   = { 1.0, 0.95, 0.9 },
    },
    frag = function(s, u)
        local p = s.uv * 2 - 1
        local warped = s.uv + p * s.dot(p, p) * u.barrel
        local color = s.tex(warped)
        local line = 1 - u.scan * s.sin(s.uv.y * s.resolution.y * 3.14159)
        return s.vec4(color.rgb * u.tint * line, color.a)
    end,
})

crt:setParam("scan", 0.3)
crt:setParams({ barrel = 0.05 })
crt:use()

local blue = draw.palette("blue", 80, 180, 255)
while true do
    draw.clear({ 10, 12, 18 })
    draw.fill.circle(320, 180, 48, blue)
    if not draw.present() then break end
end
```

### Управление в Shadran: обычный Lua

Нулевой порог входа: `draw.shader.new(name, source)` принимает строку Lua-кода и один раз при
создании транспилирует её в тот же Shadran IR → GLSL 450. Работают `if/elseif/else`, `while`,
`repeat/until`, числовой `for` (в том числе с отрицательным шагом), `break` и `continue`
внутри циклов, операторы
`< <= > >= == ~=`, `and/or/not`, `+= -= *= /= %=`, `local`, присваивания и `return`.
Глобальные имена (`uv`, `tex`, `v4`, имена `uniforms`) можно смешивать с `s.*` и `u.*`:

```lua
draw.shader.new("plain", {
    uniforms = { tint = { 1, 0.5, 0.25 } },
    frag = [[
        local c = s.tex(uv)
        c += vec4(u.tint, 0)
        local i = 0
        if uv.x < 0.5 and uv.y >= 0.2 then
            c += v4(1, 0, 0, 0)
        elseif not (uv.x > 0.8) or uv.y ~= 0.0 then
            c += v4(0, 1, 0, 0)
        else
            c += v4(0, 0, 1, 0)
        end
        while i < 3 do
            i += 1
        end
        repeat
            i -= 1
        until i <= 0
        for n = 4, 0, -0.5 do
            c += v4(n * 0.01, 0, 0, 0)
        end
        return c
    ]],
})
```

Ограничения транспайлера: `for ... in`, `break`/`continue` вне цикла, несколько переменных в
`local`/присваивании/return, изменение счётчика цикла и mutable `local` без начального
значения не поддерживаются. Строка, начинающаяся с `#version`, передаётся как raw GLSL
без транспайлинга.

### Управление в Shadran: DSL-функция

В `function(s, u)` сравнения обычными операторами Lua писать нельзя (`==` вернёт `boolean`,
`<` вызовет ошибку сравнения userdata): используйте `s.eq`, `s.ne`, `s.lt`, `s.lte`, `s.gt`,
`s.gte` и `s.select`. Переменные создаются через `var(value)` (или `s.var`) и меняются
методом `:set(expr)`. Для точки есть безопасные имена `s.when`, `s.loop_while`, `s.loop`
(а также `s["if"]` / старые `s.if_`).

Внутри `frag` доступны глобальные имена DSL (`when`, `loop`, `uv`, `v4`, `lt`, ...):

```lua
frag = function()
    local color = var(v4(0, 0, 0, 1))
    local i = var(0)

    when(lt(uv.x, 0.5), function()
        color:set(v4(1, 0, 0, 1))
    end, lt(uv.y, 0.5), function()          -- else-if
        color:set(v4(0, 1, 0, 1))
    end, function()                         -- else
        color:set(v4(0, 0, 1, 1))
    end)

    loop_while(lt(i, 3), function()
        i:set(i + 1)
    end)

    loop(0, 4, 0.5, function(n)            -- start, stop, step, body
        color:set(color + v4(n * 0.01, 0, 0, 0))
    end)

    return color
end
```

- `s.when(cond, body, [cond2, body2, ...], [else_body])` — цепочка условий; `else` можно передать
  просто функцией последним аргументом. Старый вариант `s.if_(..., s.elif(..., s.else_(...)))` тоже работает.
- `s.loop_while(cond, body)` создаёт GLSL `while`.
- `s.loop_break()` (`loop_break()`) и `s.loop_continue()` (`loop_continue()`) вставляют `break;` и
  `continue;` внутри активного цикла (`s.loop_while` / `s.loop`); вне цикла вызывают ошибку.
- `s.loop(stop, body)`, `s.loop(start, stop, body)` или `s.loop(start, stop, step, body)` создаёт
  цикл с float-переменной: от `start` (по умолчанию `0`), пока `i < stop`, с шагом `step` (по умолчанию `1`).
- `s.var(value)` возвращает типизированную переменную; `var:set(expr)` проверяет тип и
  записывает новое значение. Тело `frag` в итоге возвращает финальный `vec4`.

### Значения и функции Shadran

- `s.uv` — `vec2` от `(0,0)` в левом верхнем углу до `(1,1)` в правом нижнем;
- `s.pixel` — координаты в пикселях; `s.resolution` — размер кадра;
- `s.time` — секунды с открытия; `s.delta` — длительность кадра;
- `s.tex([uv])` / `s.texlinear([uv])` — выборка входной текстуры nearest/linear; без `uv`
  используется `s.uv`;
- `s.tex(name[, uv])` / `s.texlinear(name[, uv])` — выборка именованной текстуры;
- конструкторы `s.vec2/vec3/vec4` (алиасы `v2/v3/v4`);
- математика: `sin`, `cos`, `tan`, `atan2`, `abs`, `sign`, `floor`, `ceil`, `fract`, `sqrt`,
  `exp`, `log`, `pow`, `min`, `max`, `clamp`, `mix`/`lerp`, `smoothstep`, `step`, `dot`, `cross`,
  `length`, `distance`, `normalize`, `reflect`, `sat`/`saturate`;
- `s.select(cond, a, b)`;
- `s.sum(n, function(i) ... end)` — разворачивает цикл, `i` = `0..n-1`, максимум 64 итерации;
- `s.range(start, stop[, step])` — таблица констант (до 64 значений);
- `s.range(n, function(i) ... end)` — свёртка, как `s.sum`.

Цвет и векторы можно передавать таблицами: `{x, y}` автоматически станет `vec2`.

### SDF-функции

SDF возвращают знаковое расстояние: отрицательное внутри фигуры, положительное снаружи.
Положение задавайте в тех же единицах, что и точку: обычно `s.pixel`.

```lua
local sdf = draw.shader.new("sdf", {
    uniforms = { softness = 1.5, edge = 2.0 },
    frag = function(s, u)
        local p = s.pixel
        local d = s.sdfcircle(p, { 180, 120 }, 56)
        d = s.smin(d, s.sdfbox(p, { 320, 120 }, { 64, 40 }), 20)

        local fill = s.sdffill(d, u.softness)
        local outline = s.sdfoutline(d, 3, u.edge)
        local tint = s.mix(
            s.vec3(0.15, 0.65, 1.0),
            s.vec3(1.0, 0.3, 0.5),
            s.uv.x
        )
        return s.vec4(tint * fill + outline, 1)
    end,
})
```

- `s.sdfcircle(p, center, r)`, `s.sdfbox(p, center, halfSize)`,
  `s.sdfroundbox(p, center, halfSize, r)`, `s.sdfsegment(p, a, b)`,
  `s.sdfcapsule(p, a, b, r)`, `s.sdfring(p, center, r, thickness)`,
  `s.sdfellipse(p, center, radii)`, `s.sdftriangle(p, a, b, c)`,
  `s.sdfhexagon(p, center, r)`, `s.sdfstar(p, center, r, inner)`,
  `s.sdfrhombus(p, center, r)`;
- `s.smin(a, b, k)` / `s.smax(a, b, k)` — плавное объединение/пересечение;
- `s.sdffill(d, softness)` — заливка; `s.sdfoutline(d, width, softness)` — контур.

`frag` обязан вернуть `vec4`; другой тип даёт ошибку `fragment shader must return vec4`.

### Uniforms, текстуры и цепочки

- `uniforms = { name = number | {x, y} | {x, y, z} | {x, y, z, w} }` — `float` или вектор
  `vec2..vec4`. Каждый uniform занимает один `vec4`-слот; максимум 32 uniform и 8 текстур.
- `shader:setParam(uniform, x[, y[, z[, w]]])` обновляет 1–4 компонента; остальные сохраняются.
- `shader:setParams(table)` задаёт несколько uniform. Неизвестное имя — ошибка.
- Swizzle: `.x/.y/.z/.w`, `.r/.g/.b/.a`, `.s/.t/.p/.q`, до 4 компонентов.
- `textures = { original = "source" }` — единственный поддерживаемый источник сейчас `"source"`,
  то есть кадр до постобработки.

```lua
draw.shader.new("bloom", {
    textures = { original = "source" },
    uniforms = { amount = 0.35 },
    frag = function(s, u)
        local base = s.tex(s.uv)
        local original = s.texlinear("original", s.uv)
        return s.vec4(base.rgb + original.rgb * u.amount, base.a)
    end,
})

draw.shader.postFx("bloom")            -- один эффект
-- или цепочка: draw.shader.postFx({ "crt", "bloom" })
draw.shader.postFx(nil)                -- выключить
```

- `draw.shader.new(name, source_or_spec) -> shader`; строка — Lua-код Shadran (или raw GLSL
  с `#version`), таблица — `frag` (функция Shadran или Lua-строка), необязательные `uniforms`
  и `textures`.
- `draw.shader.get(name) -> shader | nil`, `draw.shader.source(name)`, `draw.shader.param(...)`,
  `draw.shader.params(...)`, `draw.shader.remove(name)`, `draw.shader.use([name])`,
  `draw.shader.postFx([name | list | nil]) -> count`, `draw.shader.postFxCount()`,
  `draw.shader.count()`.
- `shader:name()`, `shader:source()`, `shader:setParam(...)`, `shader:setParams(table)`,
  `shader:use()`, `shader:remove()`.
- `draw.shader.postFx(name)` принимает имя или индекс шейдера, таблицу имён или `nil`. Цепочка
  имеет приоритет над `draw.shader.use(name)`; каждый проход получает результат предыдущего через
  `s.tex(uv)`. Промежуточные проходы — `Rgba8Unorm`, итог выводится в окно.
- Встроенный шейдер `soft` доступен сразу: `draw.shader.use("soft")`. `draw.shader.count()`
  включает его.

## Терминальный режим

Терминальный буфер работает независимо от окна. При первом `draw.present()` включается
alternate screen, курсор скрывается; `draw.term.close()` восстанавливает терминал. После первого
кадра печатаются только изменившиеся ячейки — это дешёвый способ сделать текстовый интерфейс.

```lua
local draw = require("draw")

local red  = draw.palette("red", 255, 80, 90)
local blue = draw.palette("blue", 80, 160, 255)
local ink  = draw.palette("ink", 235, 240, 255)

draw.term.open(48, 12)
draw.term.clear(blue)
draw.term.write(2, 1, "Drawa terminal", {
    from = "red",
    to = "blue",
    mode = "horizontal",
})
draw.term.write(2, 3, "24-bit ANSI color", ink)
draw.term.gradient(2, 5, 20, 3, "red", "blue", "diagonal", "█")

local ch, r, g, b = draw.term.read(2, 1)
print(ch, r, g, b)

draw.present()
draw.term.close()
```

- `draw.term.open(width, height)` — создаёт буфер или меняет размер (`1..1000` по каждой оси).
- `draw.term.close()` — завершает режим и восстанавливает экран.
- `draw.term.clear([color])` — очищает буфер (по умолчанию белым).
- `draw.term.write(x, y, text, [color])` — пишет текст; поддерживает `\n` и градиент
  `{from=, to=, mode=}`. Координаты 0-based.
- `draw.term.read(x, y)` — возвращает `char, r, g, b` (`0..255`) или `nil`.
- `draw.term.gradient(x, y, w, h, color1, color2, [mode], [symbol])` — заливает прямоугольник.
  Режимы: `vertical`, `horizontal`, `diagonal`, `radial`; символ по умолчанию `█`.
- `draw.term.physics([scale], [color], [symbol])` — рисует физические тела. `scale` — мировых
  пикселей на ячейку (по умолчанию `8`), `color` — цвет тел без своего цвета, `symbol` — символ
  заливки (`█`).

Цвета терминала подчиняются тем же правилам, что и остальная графика: это имя из палитры, индекс
или таблица `{r, g, b}`. ANSI-вывод — 24-bit truecolor, но **имена ANSI вроде `"red"` сами по себе
не работают** — сначала вызовите `draw.palette("red", ...)`.

## Физика

Единицы — пиксели и секунды; углы — градусы; ось Y направлена вниз. Тела имеют целочисленный
`id` (1-based). `draw.physics.body` возвращает userdata `Body`; функции принимают и `Body`, и
числовой id. `draw.open` и `draw.close` очищают физический мир; палитра и спрайты сохраняются.
Симуляция выполняется на Rapier2D (`rapier2d`), а Lua API `draw.physics.*` и стабильные id
сохраняют совместимость со старыми скриптами.

```lua
local draw = require("draw")

draw.open(640, 360)
draw.title("Physics")

local bg    = draw.palette("bg", 18, 20, 28)
local ink   = draw.palette("ink", 235, 240, 255)
local floor_color = draw.palette("floor", 90, 110, 140)
local ball_color  = draw.palette("ball", 255, 170, 70)

draw.physics.world(0, 900) -- гравитация: X = 0, Y = 900 (вниз)

local floor = draw.physics.body({
    shape = "box", width = 480, height = 24,
    x = 320, y = 330,
    type = "static",
    color = "floor",       -- только имя из палитры
})

local ball = draw.physics.body({
    shape = "circle", radius = 16,
    x = 320, y = 100,
    mass = 1,
    restitution = 0.6,
    friction = 0.4,
    color = "ball",
})

draw.physics.callback(function(a, b, x, y, nx, ny, sensor)
    if sensor then return end
    -- a и b — userdata Body; (x, y) — точка контакта, (nx, ny) — нормаль
end)

local dt = 0
while true do
    if draw.keypress("space") then
        ball:applyImpulse(0, -420) -- импульс, а не скорость
    end
    if draw.keypress("r") then
        ball:setPosition(320, 100)
        ball:setVelocity(0, 0, 0)
    end

    local contacts = draw.physics.step(dt) -- количество контактов на шаге

    draw.clear(bg)
    draw.physics.draw()
    draw.text(16, 16, string.format("bodies %d  contacts %d",
        draw.physics.bodyCount(), contacts), 1, ink)

    dt = math.min(draw.delta(), 1 / 30)
    if not draw.present() then break end
end

draw.close()
```

### Тела

Короткие конструкторы создают тело без вложенных `shape`/`circle`/`box`-таблиц. Позиционные
аргументы задают положение и размеры, последний аргумент — обычные параметры тела:

```lua
local ball  = draw.physics.circle(320, 100, 16, { mass = 1, restitution = 0.6 })
local floor = draw.physics.box(320, 330, 480, 24, { static = true })
local ramp  = draw.physics.polygon(420, 260, { -40, 0, 40, 0, 40, 20, -40, 20 })
local wall  = draw.physics.capsule(40, 180, 8, 120, { static = true })
local rail  = draw.physics.line(80, 220, 560, 220, { static = true })
```

Те же функции принимают одну таблицу: `draw.physics.circle({ x = 320, y = 100, radius = 16 })`.
Для `polygon` можно передать только точки и отдельные параметры:
`draw.physics.polygon(points, { x = 320, y = 180 })`. Алиасы: `rect`/`rectangle`,
`poly`, `line`/`segment`. В параметрах доступны `static = true` и `kinematic = true`.

Формы:

```lua
local forms = {
    { shape = "circle", radius = 10 },
    { shape = "box", width = 20, height = 12 },
    { shape = "sprite", sprite = "hero", scale = 2 },
    { shape = "triangle", x1 = 0, y1 = -8, x2 = 8, y2 = 8, x3 = -8, y3 = 8 },
    { shape = "capsule", radius = 6, height = 30, axis = "vertical" },
    { shape = "polygon", points = { -10, -6, 10, -6, 12, 6, -12, 6 } },
    { shape = "edge", points = { { -20, 0 }, { 20, 0 } } },
    { shape = "polyline", points = { { -20, 0 }, { 0, 10 }, { 20, 0 } } },
}
```

`polygon` выпуклый (Rapier строит convex hull), `edge` — один отрезок, `polyline` — цепочка
отрезков. Для `capsule` `height` — полная высота вместе с полукругами, `axis` — `vertical`
(по умолчанию) или `horizontal`. `points` принимает плоский список `x, y, ...` или таблицы
`{x, y}` / `{x = , y = }`.

Составное тело задаётся через `parts`; у каждой части локальные `x`, `y`, `angle`, а форма —
такая же, как у обычного тела:

```lua
local ship = draw.physics.body({
    parts = {
        { shape = "polygon", points = { -12, -8, 12, -8, 0, 16 } },
        { shape = "box", width = 8, height = 6, x = 0, y = -12 },
        { circle = { radius = 4 }, x = -16, y = 0 },
    },
    x = 320, y = 180,
    bullet = true, -- CCD
})
```

Старые вложенные формы `{ circle = { radius = 10 } }`, `{ box = { width = 20, height = 12 } }`,
`{ sprite = "hero", scale = 2 }` и `{ triangle = { ... } }` тоже поддерживаются; так же можно
задавать `capsule`, `polygon`, `edge`, `polyline` и `parts`.

Общие поля: `x`, `y`, `angle`, `vx`, `vy`, `omega`, `type` (`dynamic` по умолчанию, `static`,
`kinematic`), `mass` (алиас `weight`), `density`, `restitution`, `friction`,
`linearDamping` (или `lineardamping`), `angularDamping` (или `angulardamping`),
`gravityScale` (или `gravityscale`), `sleep` (`false` запрещает телу засыпать), `sensor`,
`ccd` (или `bullet`), `category`, `mask`, `charge`, `resistance`, `pole` (или `magneticPole`),
`color`. Вместо `type = "static"` можно указать `static = true`, вместо
`type = "kinematic"` — `kinematic = true`.

`Body`:

| Метод | Возврат | Описание |
|---|---|---|
| `body:id()` | number | Идентификатор. |
| `body:alive()` | boolean | Тело ещё существует. |
| `body:position()` | `x, y, angle` | Угол в градусах. |
| `body:velocity()` | `vx, vy, omega` | `omega` в градусах/с. |
| `body:mass()` | number | Масса тела. |
| `body:weight()` | number | Вес: `mass * gravity_length` при текущей гравитации мира. |
| `body:inertia()` | number | Момент инерции. |
| `body:energy()` | number | Кинетическая энергия. |
| `body:containsPoint(x, y)` | boolean | Точка внутри любого collider тела. |
| `body:setPosition(x, y[, angle])` | boolean | |
| `body:setVelocity(vx, vy[, omega])` | boolean | |
| `body:applyForce(fx, fy)` | boolean | Сила суммируется до следующего шага. |
| `body:applyImpulse(ix, iy)` | boolean | Импульс меняет скорость на `impulse / mass`. |
| `body:applyTorque(torque)` | boolean | Добавляет угловой момент до следующего шага. |
| `body:applyAngularImpulse(impulse)` | boolean | Мгновенно меняет `omega`. |
| `body:applyForceAt(fx, fy, px, py)` | boolean | Сила в мировой точке `(px, py)`, создаёт момент `r × F`. |
| `body:applyImpulseAt(ix, iy, px, py)` | boolean | Импульс в мировой точке, сразу меняет скорость и `omega`. |
| `body:gravityScale([scale])` | number | Множитель гравитации; без аргумента возвращает текущий. |
| `body:linearDamping([v])`, `body:angularDamping([v])` | number | Замедление линейной/угловой скорости (`>= 0`). |
| `body:friction([v])`, `body:restitution([v])` | number | Трение (`>= 0`) и упругость (`0..1`). |
| `body:sensor([enabled])` | boolean | Включает/выключает sensor без пересоздания collider. |
| `body:charge([value])` | number | Электрический заряд; без аргумента возвращает текущий. |
| `body:resistance([value])` | number | Сопротивление `>= 0`; влияет на разряд дуги. |
| `body:pole([value])` | number | Магнитный полюс (знак задаёт полярность). |
| `body:ccd([enabled])` | boolean | Включает/выключает continuous collision detection; без аргумента возвращает состояние. |
| `body:sleeping()` | boolean | Тело спит. |
| `body:wake()` | boolean | Будит тело. |
| `body:filter([category[, mask]])` | `category, mask` | Без аргументов возвращает текущие значения; поддерживает именованные слои. |
| `body:clone([dx, dy])` | Body | Копия тела со смещением (по умолчанию `0, 0`). |
| `body:draw([color])` | boolean | Рисует тело. |
| `body:remove()` | boolean | Удаляет тело и связанные соединения. |

Модуль `draw.physics`:

| Команда | Возврат | Описание |
|---|---|---|
| `draw.physics.world([gx, gy])` | `gx, gy` | Задаёт/возвращает гравитацию. |
| `draw.physics.gravity([gx, gy])` | `gx, gy` | Алиас `world`. |
| `draw.physics.clear()` | boolean | Удаляет все тела, соединения, поля сил и системы частиц; гравитация, автосон и `breakdown` сохраняются (полный сброс при `draw.open`/`draw.close`). |
| `draw.physics.sleeping([enabled])` | boolean | Включает/выключает автосон; без аргумента возвращает состояние. |
| `draw.physics.body(shape)` | Body | Создаёт тело. |
| `draw.physics.circle(x, y, radius[, opts])` | Body | Круг; также форма-таблица. |
| `draw.physics.box(x, y, width, height[, opts])` | Body | Прямоугольник; алиасы `rect`, `rectangle`. |
| `draw.physics.capsule(x, y, radius, height[, opts])` | Body | Капсула. |
| `draw.physics.polygon(x, y, points[, opts])` | Body | Выпуклый полигон; алиас `poly`. |
| `draw.physics.edge(x1, y1, x2, y2[, opts])` | Body | Отрезок по мировым концам; алиасы `line`, `segment`. |
| `draw.physics.step([dt])` | number | Шаг физики; возвращает **количество контактов**, не таблицу. `dt` в секундах; без аргумента — время с прошлого `present()`. |
| `draw.physics.update([dt])` | number | `step` + отрисовка тел, частиц, дуг и эффектов одним вызовом. |
| `draw.physics.debug([opts])` | boolean | Отладочные слои `{ velocities, grid, heat, bounds, aabb, joints, contacts }`. |
| `draw.physics.pause([enabled])` | boolean | Пауза симуляции; без аргумента возвращает состояние. |
| `draw.physics.timeScale([scale])` | number | Масштаб времени `0..100`; без аргумента возвращает текущий. |
| `draw.physics.substeps([count])` | number | Число подшагов `1..16`; без аргумента возвращает текущее. |
| `draw.physics.fixedStep([seconds|false])` | number или `nil` | Фиксированный шаг `1/240..0.25` с аккумулятором; `false` отключает, без аргумента возвращает значение. |
| `draw.physics.accumulator()` | number | Накопленное время для `fixedStep`. |
| `draw.physics.save()` | snapshot | Снимок мира (тела, соединения, поля, системы частиц, настройки); методы `settings()`, `counts()`, `bodies()`. |
| `draw.physics.load(snapshot)` | boolean | Восстанавливает мир из снимка после `clear()`/`reset()`. |
| `draw.physics.explode(x, y, radius, power[, heat[, color]])` | number | Радиальный импульс + нагрев тел и частиц, ударная волна. |
| `draw.physics.draw([color])` | boolean | Рисует тела (своим цветом или заданным). |
| `draw.physics.position(body)` | `x, y, angle` | |
| `draw.physics.velocity(body)` | `vx, vy, omega` | |
| `draw.physics.setPosition(body, x, y[, angle])` | boolean | |
| `draw.physics.setVelocity(body, vx, vy[, omega])` | boolean | |
| `draw.physics.applyForce(body, fx, fy)` | boolean | |
| `draw.physics.applyImpulse(body, ix, iy)` | boolean | |
| `draw.physics.applyTorque(body, torque)` | boolean | |
| `draw.physics.applyAngularImpulse(body, impulse)` | boolean | |
| `draw.physics.applyForceAt(body, fx, fy, px, py)` | boolean | |
| `draw.physics.applyImpulseAt(body, ix, iy, px, py)` | boolean | |
| `draw.physics.gravityScale(body[, scale])` | number | |
| `draw.physics.linearDamping(body[, v])`, `draw.physics.angularDamping(body[, v])` | number | |
| `draw.physics.friction(body[, v])`, `draw.physics.restitution(body[, v])` | number | |
| `draw.physics.sensor(body[, enabled])` | boolean | |
| `draw.physics.charge(body[, value])` | number | |
| `draw.physics.resistance(body[, value])` | number | |
| `draw.physics.pole(body[, value])` | number | |
| `draw.physics.ccd(body[, enabled])` | boolean | CCD для тела. |
| `draw.physics.bounds(minX, minY, maxX, maxY[, remove])` | `minX, minY, maxX, maxY, remove` | Границы мира; `remove=true` (по умолчанию) удаляет тела и частицы вне границ с запасом 256 px. `bounds(false)` сбрасывает. Без аргументов возвращает текущие границы. |
| `draw.physics.limits([bodies, particles, effects] \| spec)` | `bodies, particles, effects` | Лимиты симуляции (`maxBodies`, `maxParticles`, `maxEffects`); без аргументов возвращает текущие. |
| `draw.physics.gc()` | `systems, particles, effects` | Удаляет пустые системы частиц, невалидные частицы и устаревшие эффекты. |
| `draw.physics.prune()` | number | Удаляет только невалидные частицы. |
| `draw.physics.effectsClear()` | boolean | Очищает визуальные эффекты физики. |
| `body:lifetime([seconds])` | number | Время жизни тела в секундах; `<= 0` отключает. То же задаётся полями `lifetime`/`ttl` в spec тела. |
| `body:sprite([name])` | boolean или string или `nil` | Привязать спрайт из `draw.import.sprite` к телу или получить его имя; спрайт проходит через активный шейдер/postFx. |
| `draw.physics.stats()` | table | Счётчики и тайминги последнего шага: `bodies`, `activeBodies`, `sleepingBodies`, `colliders`, `joints`, `fields`, `softBodies`, `particles`, `particleSystems`, `contacts`, `arcs`, `effects`, `emPairs`, `emArcs`, `stepMs`, `emMs`, `syncMs`, `contactsMs`, `particlesMs`. |
| `draw.physics.breakdown([value])` | number | Порог пробоя воздуха; без аргумента возвращает текущий. |
| `draw.physics.arcs()` | table | Дуги последнего шага: `{a=Body, b=Body, x1=, y1=, x2=, y2=, current=, voltage=, resistance=}`. |
| `draw.physics.drawArcs([color])` | boolean | Рисует дуги последнего шага. |
| `draw.physics.wake(body)` | boolean | |
| `draw.physics.filter(body[, category[, mask]])` | `category, mask` | |
| `draw.physics.remove(body)` | boolean | |
| `draw.physics.field(spec)` | Field | Создаёт поле сил. |
| `draw.physics.fieldRemove(field_or_id)` | boolean | |
| `draw.physics.fieldCount()` | number | |
| `draw.physics.fieldClear()` | boolean | |
| `draw.physics.contacts()` | table | Контакты последнего шага: `{a=Body, b=Body, x=, y=, nx=, ny=, sensor=}`. |
| `draw.physics.callback([fn])` | boolean | Колбэк на каждый контакт; `nil` отключает. Аргументы: `Body a, Body b, x, y, nx, ny, sensor`. |
| `draw.physics.contactEvents()` | table | События последнего шага: `{kind="start"|"end", a=Body, b=Body, sensor, x, y, nx, ny}`. |
| `draw.physics.onContactStart([fn])` | boolean | Колбэк на начало контакта; `nil` отключает. Аргументы: `Body a, Body b, x, y, nx, ny, sensor`. |
| `draw.physics.onContactEnd([fn])` | boolean | Колбэк на окончание контакта; `nil` отключает. Аргументы те же. |
| `draw.physics.onSensor([fn])` | boolean | Колбэк на начало пересечения сенсора; `nil` отключает. |
| `draw.physics.defer(fn)` | boolean | Отложить мутации мира до окончания шага Rapier (безопасно из контактных колбэков). |
| `draw.physics.joint(kind, a, b[, opts])` | id | Соединение `distance`, `spring`, `pin`, `prismatic`, `pinSlot`, `rope`, `weld` или `motor`. |
| `draw.physics.spring(a, b[, opts])` | id | Короткие формы: `distance`, `spring`, `pin`, `prismatic`, `pinSlot`, `rope`, `weld`, `motor`. |
| `draw.physics.jointRemove(id)` | boolean | |
| `draw.physics.layer(name[, slot])` | number | Регистрирует именованный слой (бит `1..32`); без `slot` выбирает свободный. |
| `draw.physics.layers()` | table | Список слоёв `{name, bit, mask}` и таблица `named`. |
| `draw.physics.shapeCast(shape, x1, y1, x2, y2[, cat[, mask]|filter])` | hit или `nil` | Промат фигуры: `{body, x, y, nx, ny, t}`. `shape`: `"point"`, `{shape="circle", radius}`, `{shape="box", width, height[, angle]}`. |
| `draw.physics.overlap(shape, x, y[, cat[, mask]|filter])` | table<Body> | Тела, пересекающие фигуру. |
| `draw.physics.queryPoint(x, y[, cat[, mask]])` | table<Body> | Тела, содержащие точку; включает `sensor`. |
| `draw.physics.queryCircle(x, y, radius[, cat[, mask]])` | table<Body> | Точный overlap-запрос; включает `sensor`. |
| `draw.physics.queryBox(x, y, width, height[, angle[, cat[, mask]]])` | table<Body> | `angle` в градусах; `cat`/`mask` принимают числа, выражения слоёв (`"player|enemy"`, `"~player"`, `0x4`) или таблицу `{category=..., mask=...}`. |
| `draw.physics.raycast(x1, y1, x2, y2[, cat[, mask]])` | `Body, x, y, nx, ny, t` или `nil` | Ближайшее попадание. |
| `draw.physics.raycastAll(x1, y1, x2, y2[, cat[, mask]])` | table | Все попадания по пути, отсортированы по `t`. |
| `draw.physics.raycastReflect(x, y, dx, dy, length, bounces[, cat[, mask]])` | table | Луч с отражениями; `t` — доля пройденного пути. |
| `draw.physics.bodyCount()` | number | |
| `draw.physics.jointCount()` | number | |
| `draw.physics.softBody(spec[, color])` | SoftBody | Создаёт мягкое тело `rope`, `disk`, `grid` или `polygon`. |
| `draw.physics.softBodyRemove(body_or_id)` | boolean | |
| `draw.physics.softBodyCount()` | number | |
| `draw.physics.softBodies()` | table<SoftBody> | |
| `draw.physics.particles(spec)` | Particles | Создаёт систему порошка или жидкости. |
| `draw.physics.powder(spec)` | Particles | То же, но `kind = "powder"` принудительно. |
| `draw.physics.fluid(spec)` | Particles | То же, но `kind = "fluid"` принудительно. |
| `draw.physics.particlesRemove(sys_or_id)` | boolean | Удаляет систему частиц. |
| `draw.physics.particlesCount()` | number | Общее число частиц. |
| `draw.physics.particleSystemCount()` | number | Число систем частиц. |
| `draw.physics.particleSystems()` | table<Particles> | Все живые системы. |
| `draw.physics.particlesClear()` | boolean | Удаляет все частицы, сохраняя системы. |
| `draw.physics.drawParticles([color])` | boolean | Рисует только частицы. |

Сенсорные тела дают контакты с `sensor=true`, в том числе пары сенсор-сенсор и
сенсор-статическое тело. Для сенсоров `nx` и `ny` в таблице контакта равны нулю.

### Поля сил

`draw.physics.field(spec)` создаёт поле и возвращает userdata `Field`. Поле действует на центры
динамических тел, уважает `category`/`mask`, будит затронутые тела и очищается через
`draw.physics.clear()` или `field:remove()`.

| `kind` | Сила |
|---|---|
| `magnet` | К центру поля при `strength > 0`, от центра при `strength < 0`, `0` — выключено. |
| `vortex` | Касательная сила против часовой стрелки при положительном `strength`. |
| `wind` | Постоянное направление `direction` (градусы). |
| `drag` | `-velocity * strength`; положительное значение тормозит. |
| `buoyancy` | `-gravity * strength`; положительное значение толкает против гравитации. |
| `electric` | Радиальная сила на `body.charge`; положительный `strength` направляет положительный заряд от центра. |
| `magnetic` | Радиальная сила на `body.pole`; одинаковые полюса отталкиваются, противоположные притягиваются. |
| `heat` | Нагрев/охлаждение частиц и тел на `strength` °C/с (отрицательное значение охлаждает). |
| `custom` | `fn(x, y, vx, vy, temp, weight) -> fx, fy[, dTemp]`, результат умножается на `strength`. |

Параметры: `kind`, `x`, `y`, `shape` (`circle` по умолчанию или `box`), `radius`/`r` для круга
или `width`/`height` для прямоугольника (можно `w`/`h`), `angle` (градусы, для box), `strength`,
`falloff` (`linear` по умолчанию, `constant`, `inverse`, `gaussian`, `smooth`), `maxForce`/`maxforce` (ограничение
модуля силы, `0` — без ограничения), `direction` (градусы), `category`, `mask`, `enabled`, `fn` (для `custom`).
Попадание считается по центру тела; для box учитывается поворот.

```lua
local magnet = draw.physics.field({
    kind = "magnet", x = 320, y = 180, radius = 260,
    strength = 800, falloff = "inverse", maxForce = 2000,
})
magnet:strength(-800) -- теперь отталкивает
magnet:enabled(false)
magnet:remove()
```

### Электричество и магнетизм

Заряды и полюса взаимодействуют попарно: `charge` даёт электрическую силу, `pole` — магнитную.
Поля `kind = "electric"` и `kind = "magnetic"` действуют на эти свойства. Сопротивление
`resistance` (по умолчанию `1`) уменьшает ток и перенос заряда при дуге.

Если разность зарядов и расстояние между поверхностями тел создают поле выше
`draw.physics.breakdown` (по умолчанию `500`), между телами возникает дуга: заряды частично
выравниваются, а тела получают импульс. Дуги живут один шаг и доступны через
`draw.physics.arcs()`.

```lua
local a = draw.physics.body({
    shape = "circle", radius = 12, x = 120, y = 180,
    charge = 80, resistance = 0.5,
})
local b = draw.physics.body({
    shape = "circle", radius = 12, x = 260, y = 180,
    charge = -80, resistance = 0.5,
    pole = 1,
})

draw.physics.breakdown(400)
local field = draw.physics.field({
    kind = "magnetic", x = 320, y = 180, radius = 260,
    strength = 120, falloff = "inverse",
})

-- после шага
draw.physics.step(1 / 60)
for _, arc in ipairs(draw.physics.arcs()) do
    print(arc.a, arc.b, arc.voltage, arc.current)
end
draw.physics.drawArcs() -- рисует дуги последнего шага
```

| Метод `Field` | Возврат | Описание |
|---|---|---|
| `field:id()` | number | Идентификатор. |
| `field:alive()` | boolean | Поле ещё существует. |
| `field:position()` | `x, y, angle` | Угол в градусах. |
| `field:setPosition(x, y[, angle])` | boolean | |
| `field:strength([value])` | number | |
| `field:enabled([bool])` | boolean | |
| `field:remove()` | boolean | |

### Запросы и сон

`draw.physics.queryPoint`, `draw.physics.queryCircle` и `draw.physics.queryBox` возвращают
таблицу userdata `Body` (включая `sensor`) и используют ту же семантику фильтра, что и
столкновения: тело попадает в результат, если `(body.category & mask) ~= 0` и
`(category & body.mask) ~= 0`. Угол `queryBox` — в градусах.

Автосон по умолчанию выключен. Включайте его через `draw.physics.sleeping(true)`; тело с
`sleep=false` не засыпает. Тело засыпает, если скорость его крайней точки не превышает `2` ед/с
в течение `0.5` секунды (Rapier учитывает линейную и угловую скорость вместе). Силы, импульсы,
контакты и активные соединения будят тела; `body:wake()` и `draw.physics.wake(body)` будят
принудительно, `body:sleeping()` сообщает состояние.

Соединения и raycast:

```lua
-- Якорь и груз: обе формы создаются в текущем мире.
local anchor = draw.physics.body({
    shape = "circle", radius = 6, x = 320, y = 60, type = "static",
})
local ball = draw.physics.body({
    shape = "circle", radius = 10, x = 320, y = 120,
})

local joint = draw.physics.spring(ball, anchor, {
    rest = 40,        -- длина покоя (альтернатива — length)
    stiffness = 120,  -- для spring до 10000; для distance/rope 0..1
    damping = 3,
    -- ax, ay, bx, by — локальные точки крепления на телах A и B
})

-- distance — пружина фиксированной длины (stiffness/damping 0..1);
-- rope стягивает только при растяжении (stiffness < 1 — мягкое ограничение, 1 — жёсткое);
-- weld жёстко фиксирует точку и угол; pin/prismatic/pinSlot — жёсткие шарниры,
-- их damping 0..1 задаёт демпфирование мотора (force/torque — предел силы/момента);
-- motor не создаёт якорь, а задаёт относительную угловую скорость
-- (speed в градусах/с, torque — предел момента); неподдерживаемые stiffness/damping отклоняются.
local rope  = draw.physics.rope(ball, anchor, { length = 80 })
local weld  = draw.physics.weld(ball, anchor, { angle = 0 })
local motor = draw.physics.motor(ball, anchor, { speed = 90, torque = 5000 })

-- Призматический сустав: скольжение по оси x с ограничением 0..120.
local slider = draw.physics.joint("prismatic", ball, anchor, {
    axis = "x", min = 0, max = 120, speed = 30, force = 500,
})
-- pinSlot/groove: скольжение по оси и свободное вращение.
local groove = draw.physics.joint("pinSlot", ball, anchor, {
    axis = "y", min = -80, max = 80,
})
-- Для pin/prismatic/pinSlot: min/max включают лимиты (для pin — градусы),
-- speed — целевая скорость (для pin — градусы/с, для prismatic — ед/с),
-- force (или torque) — предел силы/момента мотора.
local limited_pin = draw.physics.joint("pin", ball, anchor, {
    min = -45, max = 45, speed = 90, torque = 2000,
})

draw.physics.jointRemove(joint)

local hit, hx, hy, nx, ny, t = draw.physics.raycast(320, 0, 320, 360)
if hit then
    print(hit:id(), hx, hy, nx, ny, t)
end

-- все попадания по лучу, от ближнего к дальнему
for _, item in ipairs(draw.physics.raycastAll(320, 0, 320, 360)) do
    print(item.body:id(), item.x, item.y, item.t)
end

-- луч с одним отражением; length — общий бюджет пути
local bounces = draw.physics.raycastReflect(320, 0, 1, 1, 500, 1)
for _, item in ipairs(bounces) do
    print(item.body:id(), item.x, item.y, item.t)
end
```


### Мягкие тела

`draw.physics.softBody(spec)` создаёт деформируемое тело Rapier и возвращает userdata
`SoftBody`. Поддерживаются `kind = "rope"`, `"disk"`, `"grid"` и `"polygon"`. Общие поля:
`stiffness` (частота, по умолчанию `60`), `damping`, `linearDamping`, `gravityScale`, `mass`
(масса частицы), `pinned`, `collision`, `friction`, `restitution`, `volumePreservation`,
`volumeFactor`, `shapeMatching`, `selfContacts`, `color`, `width`, `filled`.

`pinned` принимает `"start"`, `"end"`, `"both"`, `true`/`false` или таблицу индексов частиц
(нумерация с `1`). Для `rope` также есть `pinStart`/`pinEnd`. Формы:

- `rope`: `x1`, `y1`, `x2`, `y2`, `segments` (по умолчанию `16`).
- `disk`: `x`, `y`, `radius`/`r`, `segments` (по умолчанию `24`).
- `grid`: `x`, `y`, `width`, `height`, `nx`, `ny` (по умолчанию `6×6`).
- `polygon`: `points` — таблица точек в формате `{x, y, ...}` или `{{x=, y=}, ...}`.

```lua
local rope = draw.physics.softBody({
    kind = "rope", x1 = 320, y1 = 40, x2 = 320, y2 = 260,
    segments = 24, pinned = "start", stiffness = 80, linearDamping = 1,
})

local cloth = draw.physics.softBody({
    kind = "grid", x = 320, y = 160, width = 120, height = 90,
    nx = 10, ny = 8, pinStart = true, stiffness = 40,
    color = { 120, 200, 255 },
})

draw.physics.step(1 / 60)
draw.physics.draw()

-- particle() и setParticle() используют индексы с 1.
local px, py = rope:particle(12)
cloth:setParticle(5, 360, 100)
print(rope:center())
```

| Метод `SoftBody` | Возврат | Описание |
|---|---|---|
| `body:id()` | number | Идентификатор. |
| `body:alive()` | boolean | Тело ещё существует. |
| `body:remove()` | boolean | Удаляет мягкое тело и его colliders. |
| `body:wake()` | boolean | Будит мягкое тело. |
| `body:center()` | `x, y` | Центр масс частиц. |
| `body:particleCount()` | number | Число частиц. |
| `body:particle(index)` | `x, y` | Позиция частицы, индекс с `1`. |
| `body:setParticle(index, x, y)` | boolean | Телепортирует частицу. |
| `body:volume()` | `volume, restVolume` | Текущий и rest-объём (площадь в 2D). |
| `body:volumeFactor([value])` | number | Множитель целевого объёма. |

`draw.physics.draw()` и `draw.physicsdraw()` рисуют мягкие тела заливкой (для `grid` — по
треугольникам, для замкнутых `disk`/`polygon` — по контуру) и линиями границы.

### Порошки и жидкости

`draw.physics.particles(spec)` создаёт лёгкую систему частиц: песок и жидкости считаются
точечными частицами с массой, а не отдельными Rapier-телами. Частицы взаимодействуют друг с
другом через spatial hash, а с обычными телами — через запросы формы и импульсы. Порошок
использует контактное трение и сцепление (образует насыпь с углом откоса); жидкость —
позиционный PBF-замк плотности и поверхностное натяжение, поэтому собирается в капли,
разлетается брызгами при ударе и растекается ровным слоем. `powder(spec)` и `fluid(spec)` —
короткие формы с принудительным `kind`.

```lua
draw.physics.world(0, 900)
local floor = draw.physics.box(320, 330, 480, 24, { static = true })

local sand = draw.physics.powder({
    x = 320, y = 80, count = 300,
    radius = 2, spacing = 4.2, mass = 1,
    friction = 0.75, cohesion = 4,
    color = { 210, 180, 120 },
})

local water = draw.physics.fluid({
    x = 100, y = 60, count = 200,
    radius = 2.5, spacing = 5, mass = 1,
    viscosity = 0.3, pressure = 18, cohesion = 20000,
    color = { 90, 165, 255 },
})

draw.physics.step(1 / 60)
draw.physics.draw()

-- Управление системой:
sand:emit(50, 320, 40)      -- добавить частиц в точке
sand:setParticle(1, 300, 20)
print(sand:count(), sand:kind(), sand:radius())
print(water:particle(1))
```

Поля `spec`: `kind` (`"powder"` по умолчанию или `"fluid"`), `x`, `y`, `count`, `vx`, `vy`,
`radius`, `spacing`, `smoothing`, `mass` (масса одной частицы), `pressure` (жёсткость
несжимаемости жидкости), `viscosity`, `fluidity` (текучесть, `0..4`; выше — легче течёт),
`friction`, `cohesion` (сцепление порошка; для жидкости — поверхностное натяжение, по
умолчанию `20000`), `damping`,
`gravityScale`, `restitution`, `collision` (столкновения с телами), `coupling` (насколько
сильно частицы толкают тела), `charge`/`pole` (алиас `magneticPole`; заряд и магнитный полюс
для полей `electric`/`magnetic`), `category`/`mask` (фильтры взаимодействия), `maxVelocity`
  (ограничение скорости частицы, `0` отключает), `maxParticles`, `color`, `metaballs`
  (`true` по умолчанию для `fluid`: связная сглаженная отрисовка; `false` — отдельные круги),
  `temperature` (начальная температура новых частиц, °C; по умолчанию `20`), `ambient` (`20`),
  `cooling` (возврат к `ambient`, `1/с`, `0..100`), `conduction` (теплообмен между соседями,
  `0..100`), `freeze`/`boil` (пороги перехода фаз, °C; по умолчанию выключены), `solidColor`,
  `liquidColor`, `gasColor` (цвета фаз).
Неупругое гашение брызг задаётся `viscosity` и работает даже при `cohesion = 0`; PBF
переиспользует буферы и список соседей, а итерации замка досрочно завершаются при малом сжатии.

Поля сил (`draw.physics.field`) действуют и на частицы: например, `wind` уносит песок,
`drag` тормозит жидкость, `magnet` с отрицательной `strength` отталкивает частицы,
а `electric`/`magnetic` используют `charge`/`pole` системы. Фильтры `category`/`mask`
управляют и столкновениями частиц с телами, и откликом на поля; `p:filter(...)` меняет оба
фильтра. Быстрые частицы не проходят сквозь тонкие стенки: число подшагов зависит от
реальной скорости частиц (до 8 на шаг), при движении больше половины радиуса работает
непрерывная проверка (swept ball cast), а вытолкнутый вглубь тела или насквозь через
тонкую стенку корректный импульс возвращает частицу с входной стороны. `coupling = 0` не
передаёт импульс телам и не будит спящие тела, при `coupling > 0` лёгкие тела всплывают
за счёт контактных импульсов. `clear()` мира удаляет и частицы.

#### Температура и смена фаз

Температура хранится у каждой частицы в °C (`-273.15..10000`). За шаг действуют поля
`kind = "heat"` (`strength` в °C/с), теплообмен с соседями (`conduction`) и релаксация к
`ambient` со скоростью `cooling`. Пороги `freeze` и `boil` задают обратимые переходы с
гистерезисом `±0.5` °C:

- `temp < freeze - 0.5`: жидкость замерзает в твёрдую фазу (лёд — образует насыпь как порошок);
- `temp > freeze + 0.5`: твёрдая фаза плавится в жидкость (песок → расплавленная лава, течёт PBF);
- `temp > boil + 0.5`: жидкость кипит и становится паром (поднимается против гравитации);
- `temp < boil - 0.5`: пар конденсируется обратно в жидкость.

Без `freeze`/`boil` фазы не меняются, и поведение систем не отличается от обычного. Цвета фаз
задаются `solidColor`, `liquidColor`, `gasColor` (по умолчанию для воды — лёд, вода и пар; для
песка — песок и светящийся расплав).

```lua
local water = draw.physics.fluid({
    x = 160, y = 60, count = 200, freeze = 0, boil = 100,
    temperature = 120, cooling = 0.4, conduction = 3,
})
local fire = draw.physics.field({
    kind = "heat", x = 160, y = 220, radius = 90, strength = 600,
})
local frost = draw.physics.field({
    kind = "heat", x = 320, y = 220, radius = 90, strength = -400,
})
local sand = draw.physics.powder({
    x = 400, y = 60, count = 150, freeze = 1500,
    temperature = 20, liquidColor = { 255, 110, 30 },
})
print(water:phase(1), water:heat(1), sand:phase(1))
```

| Метод `Particles` | Возврат | Описание |
|---|---|---|
| `p:id()`, `p:alive()` | number, boolean | Идентификатор и жизнь системы. |
| `p:remove()` | boolean | Удаляет систему. |
| `p:count()`, `p:clear()` | number, boolean | Число частиц; удалить частицы. |
| `p:emit(count[, x, y, vx, vy])` | number | Добавляет частицы сеткой; возвращает новое число. |
| `p:particle(index)` | `x, y, vx, vy, mass` | Индекс с `1`. |
| `p:setParticle(index, x, y[, vx, vy])` | boolean | Телепортирует частицу. |
| `p:kind([kind])` | string | `"powder"` или `"fluid"`. |
| `p:radius([r])`, `p:viscosity([v])`, `p:fluidity([f])` | number | Параметры системы. |
| `p:friction([f])` | number | Трение частиц. |
| `p:cohesion([c])`, `p:gravityScale([s])` | number | Параметры системы. |
| `p:pressure([p])`, `p:damping([d])` | number | Давление (жидкость) и демпфирование скорости. |
| `p:coupling([c])`, `p:restitution([r])` | number | Передача импульса телам и упругость контакта. |
| `p:collision([bool])` | boolean | Включает/выключает столкновения с телами. |
| `p:charge([v])` / `p:pole([v])` | number | Заряд / магнитный полюс системы для `electric`/`magnetic` (`-1e12..1e12`). |
| `p:filter([category, mask])` | `category, mask` | Фильтры столкновений с телами и полей сил. |
| `p:maxVelocity([limit])` | number | Ограничение скорости частицы; `0` отключает. |
| `p:color([color])` | `r, g, b, a` | Цвет частиц. |
| `p:metaballs([bool])` | boolean | Связная отрисовка жидкости (по умолчанию `true`; `false` — круги). |
| `p:temperature([c])` | number | Температура системы и всех её частиц; задаёт и температуру новых частиц. |
| `p:ambient([c])`, `p:cooling([rate])`, `p:conduction([rate])` | number | Окружающая температура, скорость возврата к ней и теплообмен соседей. |
| `p:freeze([c\|false])`, `p:boil([c\|false])` | number или `nil` | Пороги замерзания/плавления и кипения/конденсации; `false` отключает порог. |
| `p:heat(index[, c])` | number | Температура отдельной частицы (индекс с `1`). |
| `p:phase(index)` | string | `"solid"`, `"liquid"` или `"gas"`. |
| `p:density([v])` | number | Плотность (`0.05..100`): слои жидкостей, выталкивание и импульс телам. |
| `p:ignition([c\|false])`, `p:burnHeat([v])` | number или `nil` | Температура воспламенения и теплота горения (с `burnRate`, `fireColor`). |
| `p:wetness(index)`, `p:burning(index)` | number / boolean | Влажность и горение отдельной частицы. |
| `p:queryCircle(x, y, r)` | table | Индексы частиц в круге (с `1`). |
| `p:nearest(x, y)` | `index, dist` или `nil` | Ближайшая частица. |

### Материалы, defaults, кастомная физика и эффекты

`draw.physics.material(name[, overrides])` возвращает готовый spec: `water`, `ice`, `steam`,
`sand`, `lava`, `oil`, `gunpowder`, `mud`, `fire`, `smoke`, `metal`. `draw.physics.defaults(spec)`
задаёт общие поля для всех последующих `particles`/`powder`/`fluid` (ключи сопоставляются
без учёта регистра, явные поля spec переопределяют defaults).

```lua
draw.physics.defaults({ radius = 2.5, cooling = 0.1, conduction = 3 })
local water = draw.physics.fluid(draw.physics.material("water", { count = 120, x = 160, y = 60 }))
local lava = draw.physics.powder(draw.physics.material("lava", { count = 80, x = 320, y = 60 }))
local fuse = draw.physics.powder(draw.physics.material("gunpowder", { count = 40, x = 240, y = 40 }))

-- Свой закон на Lua: сила/нагрев частиц, сила на тела и реакция на смену фазы
draw.physics.model({
    fn = function(x, y, vx, vy, temp, phase, dt)
        return 0, (y > 180 and -80 or 0), (y > 180 and 20 or 0)
    end,
    bodyForce = function(x, y, vx, vy, mass, temp, dt) return 0, 0, 0 end,
    onPhase = function(x, y, temp, from, to) end,
})
draw.physics.explode(240, 90, 80, 1200, 400)
```

Системы частиц обмениваются теплом и контактируют друг с другом (`category`/`mask`,
`density` задаёт расслаивание), а `heat`-поля и горячие частицы нагревают тела
(`body:temperature([c])`, `body:thermalConductivity([v])`). `ignition` + `burnHeat`
поджигают порох/масло, пламя греет соседей, вода тушит и смачивает (`wetness`
усиливает `cohesion` песка). `joint(..., { breakForce = v })` рвёт соединение при
превышении нагрузки; `draw.physics.debug({ heat = true, velocities = true, grid = true })`
показывает тепловую карту, векторы и сетку.

## Звук

`draw.audio` группирует микшер, музыку, каналы и listener. Громкость — `0..255`; значения `<= 1`
трактуются как доля (`0.5` = 128).

```lua
local draw = require("draw")
draw.open(640, 360)

draw.audio.masterVolume(200)
draw.audio.listener(320, 180, 400) -- x, y, spread

-- Процедурная мелодия из нот: import возвращает количество нот
local notes = draw.import.melody("jump", {
    notes = { { "C5", 0.08 }, { "G5", 0.16 } },
})
print(notes) -- 2
draw.play("jump", 180, 2.0, "square") -- volume, speed, wave

-- Файл: WAV/OGG/MP3/FLAC/M4A/Opus/OGA
local theme = draw.import.audio("theme", "assets/theme.ogg", { mode = "music" })
draw.audio.playMusic("theme", 0, 160) -- 0 = бесконечно
-- theme:play(160, 0) — то же через userdata

local hit = draw.import.audio("hit", "assets/hit.wav", { mode = "sample" })
local channel = draw.audio.playSample("hit", 200, 1, 320, 180, 0)
draw.audio.channelVolume(channel, 128)

-- Sound userdata
theme:play(160, 0)   -- volume, loops (0 = бесконечно)
theme:volume(120)
theme:stop()
hit:play(200)
hit:remove()
```

Методы `draw.audio`:

| Команда | Описание |
|---|---|
| `draw.audio.playSample(name, [volume], [loops], [x], [y], [pan])` | `loops = 0` — бесконечно; возвращает канал. |
| `draw.audio.playMusic(name, [loops], [volume])` | `loops` по умолчанию `1`, `0` — бесконечно. |
| `draw.audio.stopMusic()`, `draw.audio.musicPause([paused])`, `draw.audio.musicPlaying()` | Управление музыкой. |
| `draw.audio.musicVolume([volume])`, `draw.audio.masterVolume([volume])` | Громкость, возвращает текущую. |
| `draw.audio.channelVolume(channel[, volume])`, `draw.audio.channelPan(channel[, pan])`, `draw.audio.stopChannel(channel)` | Каналы; `channel` — **0-based**, как его вернул `playSample`/`Sound:play`. |
| `draw.audio.listener([x, y, spread])` | Позиция слушателя; возвращает `x, y, spread`. |
| `draw.audio.mixerRemove(name)`, `draw.audio.mixerCount()` | Управление загруженными звуками. |

`draw.play(name, [volume], [speed], [wave])` проигрывает процедурную мелодию (а если под этим
именем уже импортирован звук — его). Волны: `sine` (по умолчанию), `square`, `triangle`,
`saw`/`sawtooth`. `draw.stop()` останавливает процедурные мелодии, сэмплы и музыку микшера.

`draw.import.*` возвращает:

- `draw.import.melody(name, notes)` → **количество нот** (number);
- `draw.import.midi(name, path)` → `index, speed`;
- `draw.import.audio(name, path, [opts])` → userdata `Sound` (`.wav`, `.ogg`, `.mp3`,
  `.flac`, `.m4a`, `.opus`, `.oga`).

Методы `Sound`: `name()`, `kind()` (`sample`, `music`, `sound`),
`play([volume], [loops], [x], [y], [pan])`, `stop()`, `volume([value])`, `remove()`.
Учтите: `stop()` и `volume()` реально работают для музыки; для сэмпла `stop()` возвращает `false`,
а `volume()` — `nil`.

## Справочник API

Для объяснений аргументов и примеров использования основных команд см.
**[справочник команд](commands.md)** — в том числе [полный интерактивный пример](commands.md#учебный-пример-целиком).

Полный список с сигнатурами печатает `draw.help()`. `draw.help("pixel")` возвращает строку для
одной команды, `draw.help("physics")` (а также `"shader"`, `"audio"`, `"term"`, `"fill"`,
`"line"`, `"new"`, `"canvas"`, `"particle"`, `"tween"`, `"tilemap"`) — справку по модулю;
неизвестное имя возвращает `nil`. Вызов без аргумента сам печатает обзор и возвращает `nil`;
справку по имени нужно вывести самостоятельно:

```lua
draw.help()                     -- печатает обзор
print(draw.help("pixel"))       -- печатает сигнатуру
print(draw.help("physics"))     -- печатает справку по модулю
```

> Встроенная справка краткая; если сигнатура в ней расходится с поведением текущей версии,
> уточняйте её в соответствующем разделе README и исходном коде.

### Ресурсы и файлы

| Команда | Возврат | Описание |
|---|---|---|
| `draw.palette(name_or_index, r, g, b[, a])` | index | Регистрирует цвет. |
| `draw.import.image`, `.sprite`, `.font`, `.ttf`, `.audio`, `.midi`, `.melody`, `.tilemap`, `.gif` | index, id, count или Sound | Явный импорт ресурса по типу. |
| `draw.frames(name, path, [opts])` | `index, count, fps` | GIF-кадры и анимация. |
| `draw.animation(name, frames, [fps])` | animation | Явная анимация из имён кадров. |
| `draw.saveImage(path, [source])` | boolean | PNG/BMP/PPM/QOI по расширению. `source`: `nil`, `"screen"`/`"frame"`/`"window"` или id canvas. |
| `draw.readFile(path)` | string или nil | Бинарно-безопасное чтение. |
| `draw.writeFile(path, data)` | boolean | Запись строки. |
| `draw.exists(path)` | boolean | |
| `draw.listDir([path])` | table | Отсортированные имена (1-based). |

Формы импорта:

- `draw.import.image("hero", "assets/hero.png")` — изображение;
- `draw.import.image("assets/hero.png")` — имя из имени файла;
- `draw.import.sprite("hero", { rows = ..., palette = ... })` — процедурный спрайт;
- `draw.import.audio("hit", "assets/hit.wav", { mode = "sample" })` — звук;
- `draw.import.melody("jump", { "C5", "G5" })` — процедурная мелодия.

Возврат зависит от типа: спрайт/tilemap — 0-based индекс, TTF — id, аудио — userdata
`Sound`, мелодия — количество нот, MIDI — `index, speed`, GIF — `index, count, fps`.
Старый вызов `draw.import(...)` удалён.

### Остальные группы

- **Шрифты**: `draw.ttfText`, `draw.ttfSize`, `draw.ttfRemove`, `draw.ttfCount` (шрифт создаётся
  через `draw.import.ttf`).
- **Сцена**: `draw.tilemap.*` (`draw`, `remove`, `count`), `draw.camera`, `draw.screenToWorld`,
  `draw.collision`, `draw.contactangle`; корневые `draw.drawTileMap`, `draw.tilemapRemove` и
  `draw.tilemapCount` — deprecated-алиасы.
- **Canvas**: `draw.canvas.*` (`create`, `set`, `clear`, `size`, `remove`, `count`, `draw`);
  корневые `draw.canvas`, `draw.setCanvas`, `draw.canvasClear`, `draw.canvasSize`,
  `draw.canvasRemove`, `draw.canvasCount` и `draw.canvasDraw` — deprecated-алиасы.
- **Частицы**: `draw.particle.*` (`add`, `emit`, `update`, `draw`, `clear`, `count`); корневые
  `draw.particle`, `draw.emit`, `draw.particleUpdate`, `draw.particleDraw`, `draw.particleClear`
  и `draw.particleCount` — deprecated-алиасы.
- **Tween**: `draw.tween.*` (`create`, `value`, `update`, `remove`, `clear`, `count`); корневые
  `draw.tween`, `draw.tweenValue`, `draw.tweenUpdate`, `draw.tweenRemove`, `draw.tweenClear`
  и `draw.tweenCount` — deprecated-алиасы.
- **Терминал**: `draw.term.*` (см. выше).
- **Шейдеры**: `draw.shader.*` (см. выше).
- **Физика**: `draw.physics.*` (см. выше).
- **Звук**: `draw.audio.*`, `draw.play`, `draw.stop`.

## Ограничения

Ресурсы занимают память; их практические размеры ограничены доступной памятью и
возможностями графического backend. Некоторые явные ограничения:

| Что | Лимит |
|---|---|
| Шейдер | 32 uniform, 8 текстур, `s.sum`/`s.range` до 64 итераций; нет `generic for` и нескольких `local`/присваиваний за раз |
| Встроенный шрифт | ASCII `0x20..0x7E`, размеры 4/8/16/24 px; TTF: `style = normal/bold/italic/bold italic`, `outline = 0..32` |
| PNG | до `16384 × 16384`, проверка CRC чанков |
| Терминал | `draw.term.open` — `1..1000` по каждой оси |
| Framebuffer | только 16-bit RGB565, без `resize` и событий ввода |

## Старые имена и миграция

Старые слитные имена удалены: используйте подмодули и camelCase. Соответствия:

| Было | Стало |
|---|---|
| `draw.physicsbody` | `draw.physics.body` |
| `draw.physicsworld` | `draw.physics.world` |
| `draw.physicsstep` | `draw.physics.step` |
| `draw.musicvolume` | `draw.audio.musicVolume` |
| `draw.playsample` | `draw.audio.playSample` |
| `draw.termclear` | `draw.term.clear` |
| `draw.termgradient` | `draw.term.gradient` |
| `draw.setcanvas` | `draw.canvas.set` |
| `draw.saveimage` | `draw.saveImage` |
| `draw.drawtilemap` | `draw.tilemap.draw` |
| `draw.ttftext` | `draw.ttfText` |
| `draw.shaderparam` | `shader:setParam` или `draw.shader.param` |

Корневые `draw.canvas`, `draw.setCanvas`, `draw.canvasClear`, `draw.canvasSize`,
`draw.canvasRemove`, `draw.canvasCount`, `draw.canvasDraw`, `draw.particle`, `draw.emit`,
`draw.particleUpdate`, `draw.particleDraw`, `draw.particleClear`, `draw.particleCount`,
`draw.tween`, `draw.tweenValue`, `draw.tweenUpdate`, `draw.tweenRemove`, `draw.tweenClear`,
`draw.tweenCount`, `draw.drawTileMap`, `draw.tilemapRemove` и `draw.tilemapCount` сохранены
как deprecated-алиасы новых модульных вызовов.

Также:

- `draw.square` и `draw.roundrect` удалены (`nil`); используйте `draw.rect`/`draw.new.fill.rect`
  и `draw.roundRect`/`draw.new.fill.roundRect`.
- `draw.ttf` как отдельная команда не существует; используйте `draw.import.ttf`, `draw.import.gif`,
  `draw.ttfText`. `draw.tilemap` теперь модуль: `draw.tilemap.draw`, `.remove`, `.count`.
- `draw.melody` как команда не существует; мелодии импортируются через `draw.import.melody`.
- `draw.clear()` без цвета — ошибка; цвет обязателен.
- `draw.physics.step()` возвращает число контактов, а не таблицу: таблица — `draw.physics.contacts()`.

## Проверки проекта

```sh
# Сборка библиотеки.
cargo build --release

# Форматирование.
cargo fmt --check

# Тесты и clippy: Lua-символы нужны линковщику тестов.
RUSTFLAGS="-C link-arg=-llua5.4" cargo test
RUSTFLAGS="-C link-arg=-llua5.4" cargo clippy --all-targets -- -D warnings
```

Если `cargo build` падает на `-lz` / `libz.so`, установите zlib (Debian/Ubuntu: `zlib1g-dev`,
Fedora: `zlib-devel`). Если тесты падают на символах `lua_*`, проверьте имя системной библиотеки Lua 5.4
и флаг `-llua5.4`.
