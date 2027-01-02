# Каждая команда Drawa с примером

Этот файл — самый простой способ понять **все команды Drawa по одной**.
Для каждой команды даны: точная запись вызова, объяснение простыми словами
и готовый пример на Lua, который можно скопировать в свою программу.

> **Новичёк?** Сначала прочитайте [установку](getting-started.md#установка-по-шагам)
> и [первую программу](../README.md#первая-программа), а потом возвращайтесь сюда.
> Если нужны целые готовые игры — они в [учебнике](tutorial.md).
> Краткий обзор аргументов и возвратов — в [справочнике команд](commands.md),
> редкие параметры и ограничения — в [полном справочнике API](reference.md).

## Содержание

1. [Как читать примеры](#1-как-читать-примеры)
2. [Окно, кадр и время](#2-окно-кадр-и-время)
3. [Таймеры и события](#3-таймеры-и-события)
4. [Цвет, палитра и пиксели](#4-цвет-палитра-и-пиксели)
5. [Фигуры, линии и градиенты](#5-фигуры-линии-и-градиенты)
6. [Текст и шрифты](#6-текст-и-шрифты)
7. [Отложенные объекты и группы](#7-отложенные-объекты-и-группы)
8. [Ввод: клавиатура, мышь, геймпад](#8-ввод-клавиатура-мышь-геймпад)
9. [Ресурсы: картинки, спрайты, GIF, шрифты, звук, карты](#9-ресурсы-картинки-спрайты-gif-шрифты-звук-карты)
10. [Файлы и скриншоты](#10-файлы-и-скриншоты)
11. [Canvas — отдельная поверхность](#11-canvas--отдельная-поверхность)
12. [Частицы и tween](#12-частицы-и-tween)
13. [Шейдеры и постобработка](#13-шейдеры-и-постобработка)
14. [Терминал вместо окна](#14-терминал-вместо-окна)
15. [Звук и музыка](#15-звук-и-музыка)
16. [Карта, камера и проверка столкновений](#16-карта-камера-и-проверка-столкновений)
17. [Физика](#17-физика)
18. [Справка и старые имена](#18-справка-и-старые-имена)
19. [Алфавитный указатель команд](#19-алфавитный-указатель-команд)

## 1. Как читать примеры

**Три правила, которые объясняют почти всё:**

- `до цикла` — команда выполняется **один раз** при запуске (открыть окно, загрузить картинку);
- `в цикле` — команда выполняется **каждый кадр** (прочитать клавиши, обновить позиции,
  очистить экран, нарисовать, показать кадр);
- `после цикла` — команда выполняется **один раз** при выходе (`draw.close()`).

Большинство примеров ниже — **фрагменты** для главного цикла. Вот шаблон,
в который их можно вставить без изменений:

```lua
local draw = require("draw")     -- подключить библиотеку (обязательная первая строка)

draw.open(640, 360)              -- ОДИН РАЗ: открыть окно

-- ↓ здесь разместите команды «до цикла» из примеров ниже

local dt = 0                     -- время последнего кадра в секундах
while true do                    -- КАЖДЫЙ КАДР: один проход = один кадр
    -- ↓ здесь разместите команды «в цикле» из примеров ниже

    draw.clear({18, 20, 28})     -- 1. стереть старый кадр (фон)
    -- ↓ здесь разместите команды рисования

    dt = math.min(draw.delta(), 0.05)     -- 2. измерить время для следующего кадра
    if not draw.present() then break end  -- 3. показать кадр; окно закрыли → выйти
end

draw.close()                     -- ПОСЛЕ ЦИКЛА: освободить окно
```

**Обозначения в заголовках:**

- `draw.rect(x, y, w, h, color)` — обязательные аргументы;
- `draw.rect(x, y, w, h, color, [angle])` — аргумент в `[квадратных скобках]` необязательный,
  скобки в код **не пишутся**;
- `-> boolean` — что команда возвращает (можно сохранить в переменную);
- `color` — таблица `{красный, зелёный, синий}`, каждое число от `0` до `255`,
  например `{255, 0, 0}` — красный. Четвёртое число задаёт прозрачность: `{255, 0, 0, 0.5}`.

> Координаты: `(0, 0)` — **левый верхний угол** окна, `x` растёт вправо, `y` — вниз.
> У прямоугольника `(x, y)` — левый верхний угол, у круга — центр.
> Пути к файлам (`assets/...`) в примерах условные: создайте такие файлы или подставьте свои.
> Если в примере используется `dt`, он уже объявлен в шаблоне выше.

## 2. Окно, кадр и время

Эти команды создают окно и управляют главным циклом. Без `draw.clear()` и `draw.present()`
на экране ничего не появится.

### `draw.open(width, height) -> boolean`

Открывает окно заданного размера в пикселях. Вызывается **один раз до цикла**.

```lua
draw.open(640, 360)   -- окно шириной 640 и высотой 360 пикселей
```

### `draw.title([text]) -> string`

Задаёт заголовок окна и возвращает предыдущий. Без аргумента просто возвращает текущий.

```lua
draw.title("Моя игра")           -- до или после draw.open
local old = draw.title()         -- узнать текущий заголовок
print("Было:", old)
```

### `draw.clear(color)`

Закрашивает весь экран (или выбранный canvas) одним цветом. **Обязательно в начале каждого кадра**,
иначе прошлые рисунки останутся на экране. Цвет обязателен — `draw.clear()` без аргумента вызовет ошибку.

```lua
draw.clear({18, 20, 28})          -- тёмно-синий фон
draw.clear({0, 0, 0, 0.5})        -- полупрозрачная заливка (для canvas)
```

### `draw.present() -> boolean`

Показывает нарисованный кадр и обрабатывает события (клавиши, мышь, закрытие окна).
Возвращает `false`, если окно закрыли, — поэтому цикл обычно пишут именно так:

```lua
if not draw.present() then break end
-- или, если нужно что-то сделать перед выходом:
local stillOpen = draw.present()
if not stillOpen then
    print("Окно закрыто")
    break
end
```

### `draw.close() -> boolean`

Закрывает окно и очищает физический мир. Вызывается **один раз после цикла**.

```lua
draw.close()
```

### `draw.width() -> number` и `draw.height() -> number`

Возвращают ширину и высоту текущей цели рисования (окна или canvas). Удобно для отскока от стенок
и выравнивания по центру.

```lua
local cx, cy = draw.width() / 2, draw.height() / 2
draw.circle(cx, cy, 20, {255, 100, 50})   -- круг ровно в центре окна
```

### `draw.resize(width, height) -> boolean`

Меняет размер окна на ходу (в framebuffer-режиме не поддерживается).

```lua
if draw.keypress("f") then
    draw.resize(800, 600)
end
```

### `draw.fullscreen([enabled]) -> boolean`

Включает/выключает полноэкранный режим или возвращает его текущее состояние.

```lua
draw.fullscreen(true)            -- включить
local isFull = draw.fullscreen() -- узнать состояние
print("Полный экран:", isFull)
```

### `draw.resizable([enabled]) -> boolean`

Разрешает/запрещает пользователю менять размер окна мышью.

```lua
draw.resizable(false)            -- окно фиксированного размера
```

### `draw.vsync([enabled]) -> boolean`

Включает/выключает вертикальную синхронизацию и возвращает состояние. Это **не** точный ограничитель FPS.

```lua
draw.vsync(true)
```

### `draw.cursor([name]) -> string`

Меняет вид курсора мыши: `"default"`, `"crosshair"`, `"hand"`, `"none"` и др. Без аргумента
возвращает текущий вид.

```lua
draw.cursor("crosshair")         -- прицел
-- draw.cursor("none")           -- скрыть курсор в игре
```

### `draw.delta() -> number`

Секунды, прошедшие **с начала последнего `present()`**. Измеряйте его **перед** `present()`,
а скорость умножайте на сохранённое значение на следующем кадре:

```lua
-- до цикла: local x, dt = 0, 0
x = x + 200 * dt                          -- 200 пикселей в секунду
dt = math.min(draw.delta(), 0.05)         -- сразу перед present(), ограничение защищает от скачка
if not draw.present() then break end
```

### `draw.fps() -> number`

Возвращает текущее число кадров в секунду (скользящее среднее).

```lua
draw.text(10, 10, "FPS: " .. math.floor(draw.fps()), 1, {255, 255, 255})
```

### `draw.frameMs() -> number`

Длительность последнего кадра в миллисекундах.

```lua
draw.text(10, 24, "Frame: " .. string.format("%.1f ms", draw.frameMs()), 1, {255, 255, 255})
```

### `draw.overlay([enabled]) -> boolean`

Включает/выключает встроенную панель производительности (FPS, мс, счётчики физики) и возвращает состояние.

```lua
draw.overlay(true)               -- показывать оверлей поверх игры
```

## 3. Таймеры и события

Таймеры отсчитывают секунды внутри `present()`. Когда таймер срабатывает, в очередь событий
кладутся записи `{type = "timer", id = ..., name = ...}`.

### `draw.timer(seconds[, name]) -> id`

Одноразовый таймер: сработает один раз через `seconds` секунд.

```lua
-- до цикла:
local shotTimer = draw.timer(2.0, "shot")   -- через 2 секунды событие с именем "shot"
-- в цикле:
for _, ev in ipairs(draw.events()) do
    if ev.type == "timer" and ev.name == "shot" then
        print("Выстрел по таймеру, id =", ev.id)
    end
end
```

### `draw.interval(seconds[, name]) -> id`

Повторяющийся таймер: срабатывает каждые `seconds` секунд.

```lua
local tick = draw.interval(1.0, "second")   -- каждую секунду
for _, ev in ipairs(draw.events()) do
    if ev.name == "second" then print("Тик!") end
end
```

### `draw.timerCancel(id) -> boolean`

Отменяет таймер по его `id`. Возвращает `true`, если таймер был найден.

```lua
local t = draw.timer(5)
draw.timerCancel(t)
```

### `draw.timerClear() -> true`

Удаляет все таймеры сразу.

```lua
draw.timerClear()
```

### `draw.timerPause(id) -> boolean`

Приостанавливает таймер, не удаляя его.

```lua
draw.timerPause(tick)
```

### `draw.timerResume(id) -> boolean`

Продолжает приостановленный таймер с того же места.

```lua
draw.timerResume(tick)
```

### `draw.timerRemaining(id) -> number | nil`

Сколько секунд осталось до срабатывания (`nil`, если таймера нет).

```lua
print("Осталось:", draw.timerRemaining(t))
```

### `draw.timerSet(id, seconds) -> boolean`

Переназначает оставшееся время таймера.

```lua
draw.timerSet(t, 0.5)    -- сработает через полсекунды
```

### `draw.timerInfo(id) -> table | nil`

Возвращает таблицу с полями `id`, `name`, `remaining`, `interval`, `repeat`, `paused`.

```lua
local info = draw.timerInfo(tick)
if info then print(info.name, info.remaining, info.paused) end
```

### `draw.timers() -> table`

Возвращает список `id` всех активных таймеров.

```lua
for _, id in ipairs(draw.timers()) do print("Таймер:", id) end
```

### `draw.timerSpeed([scale]) -> number`

Замедляет (`< 1`) или ускоряет (`> 1`) все таймеры; без аргумента возвращает текущий масштаб.

```lua
draw.timerSpeed(0.5)     -- таймеры идут вдвое медленнее (эффект «замедления времени»)
```

### `draw.eventLimit([limit]) -> number`

Ограничивает длину очереди событий (по умолчанию `256`, максимум `4096`), чтобы она не росла бесконечно.

```lua
draw.eventLimit(64)
```

### `draw.autoClick(name, [opts]) -> boolean | nil`

Включает автоповтор удерживаемой клавиши или кнопки мыши. Имена кнопок мыши: `"mouse:left"`,
`"mouse:right"`, `"mouse:middle"`; `"*"` — все кнопки. В `opts`: `delay` (пауза перед первым
повтором, по умолчанию `0.3` с), `interval` (период повтора, `0.08` с).

```lua
draw.autoClick("space", { delay = 0.4, interval = 0.1 }) -- удерживание пробела повторяет нажатие
draw.autoClick("mouse:left", true)                       -- настройки по умолчанию
-- draw.autoClick("space", false)                        -- выключить для одной кнопки
```

### `draw.autoClickClear() -> true`

Сбрасывает все настройки автоповтора.

```lua
draw.autoClickClear()
```

### `draw.pollEvent() -> event | nil`

Забирает **одно** самое старое событие из очереди (`{type, id, name}`) или `nil`, если очередь пуста.

```lua
local ev = draw.pollEvent()
if ev and ev.type == "timer" then
    print("Сработал таймер", ev.id, ev.name)
end
```

### `draw.events() -> table`

Забирает **все** события из очереди и очищает её. Удобно в цикле:

```lua
for _, ev in ipairs(draw.events()) do
    print(ev.type, ev.id, ev.name)
end
```

## 4. Цвет, палитра и пиксели

Цвет — это таблица `{R, G, B}` (каждый `0..255`), при желании с прозрачностью четвёртым числом.

### `draw.palette(name_or_index, r, g, b[, a]) -> index`

Регистрирует цвет под именем и возвращает его индекс (с нуля). Имена нужны, например,
для физических тел. **Альфа здесь по шкале `0..255`**, а не `0..1`.

```lua
local red = draw.palette("red", 255, 0, 0)        -- 50% прозрачности: draw.palette("red", 255, 0, 0, 128)
draw.circle(100, 100, 20, "red")                  -- можно использовать имя
draw.circle(140, 100, 20, red)                    -- или индекс
```

### `draw.alpha([value]) -> number`

Задаёт общую прозрачность для следующих примитивов и возвращает прежнее значение.
`<= 1` — доля (`0.5` = 50%), больше `1` — шкала `0..255`.

```lua
local old = draw.alpha(0.5)                       -- всё ниже наполовину прозрачно
draw.rect(20, 20, 80, 40, {255, 0, 0})
draw.alpha(old)                                   -- вернуть как было
```

### `draw.pixel(x, y, color)`

Рисует **один пиксель** в точке `(x, y)`.

```lua
draw.pixel(10, 10, {255, 255, 255})
draw.pixel(11, 10, "red")                         -- имя из палитры
```

### `draw.getpixel(x, y) -> r, g, b, a | nil`

Читает цвет пикселя (компоненты `0..255`). За границами цели возвращает `nil`.

```lua
local r, g, b, a = draw.getpixel(10, 10)
if r then print("Цвет пикселя:", r, g, b, a) end
```

## 5. Фигуры, линии и градиенты

Все команды этого раздела **рисуют сразу** при вызове. Углы задаются **в градусах**.

Короткие формы (`draw.rect`, `draw.circle`, …) — это сокращения для `draw.fill.*`.
Они также возвращают описание фигуры, которое можно потом нарисовать снова через `draw.draw(obj)`.

### `draw.rect(x, y, width, height, color, [angle])` / `draw.fill.rect(...)`

Прямоугольник с заливкой; `(x, y)` — левый верхний угол, `angle` поворачивает вокруг центра.

```lua
draw.rect(40, 30, 120, 60, {90, 190, 255})
draw.fill.rect(200, 30, 120, 60, {255, 150, 90}, 15)   -- повёрнут на 15°
```

### `draw.circle(x, y, radius, color)` / `draw.fill.circle(...)`

Залитый круг; `(x, y)` — **центр**.

```lua
draw.circle(320, 180, 40, {255, 80, 80})
```

### `draw.ellipse(x, y, radiusX, radiusY, color)` / `draw.fill.ellipse(...)`

Залитый эллипс с горизонтальным и вертикальным радиусом.

```lua
draw.ellipse(320, 180, 60, 25, {120, 220, 150})
```

### `draw.roundRect(x, y, width, height, radius, color, [angle])` / `draw.fill.roundRect(...)`

Прямоугольник со скруглёнными углами (`radius` — радиус скругления).

```lua
draw.roundRect(40, 120, 140, 60, 12, {200, 120, 255})
```

### `draw.triangle(x1, y1, x2, y2, x3, y3, color)` / `draw.fill.triangle(...)`

Залитый треугольник по трём вершинам.

```lua
draw.triangle(230, 180, 410, 180, 320, 110, {235, 70, 80})   -- крыша домика
```

### `draw.polygon(points, color)` / `draw.fill.polygon(...)`

Залитый многоугольник; `points` — список таблиц `{x, y}`.

```lua
draw.polygon({{100, 100}, {160, 100}, {190, 160}, {130, 190}, {70, 160}}, {80, 200, 220})
```

### `draw.gradient(x, y, width, height, color1, color2, [mode])` / `draw.fill.gradient(...)`

Плавный переход между двумя цветами. `mode`: `"vertical"` (по умолчанию), `"horizontal"`,
`"diagonal"`, `"radial"`.

```lua
draw.gradient(0, 0, draw.width(), draw.height(), {20, 20, 60}, {80, 30, 120}, "vertical")
```

### `draw.arc(x, y, radius, startAngle, endAngle, color, [width])`

Дуга окружности между двумя углами в градусах; `width` — толщина линии.

```lua
draw.arc(320, 180, 60, 0, 180, {255, 220, 90}, 4)   -- нижняя полудуга
```

### `draw.line(x1, y1, x2, y2, color, [width])` / `draw.line.segment(...)`

Отрезок от `(x1, y1)` до `(x2, y2)` заданной толщины.

```lua
draw.line(20, 100, 180, 100, {255, 255, 255}, 3)
draw.line.segment(20, 120, 180, 120, {255, 0, 0}, 1)
```

### `draw.line.rect(x, y, width, height, color, [lineWidth], [angle])`

Контур (рамка) прямоугольника без заливки.

```lua
draw.line.rect(40, 40, 100, 60, {255, 255, 255}, 2)
```

### `draw.line.circle(x, y, radius, color, [lineWidth])`

Контур круга.

```lua
draw.line.circle(250, 70, 30, {255, 255, 255}, 2)
```

### `draw.line.ellipse(x, y, radiusX, radiusY, color, [lineWidth])`

Контур эллипса.

```lua
draw.line.ellipse(320, 70, 50, 25, {255, 255, 255}, 2)
```

### `draw.line.triangle(x1, y1, x2, y2, x3, y3, color, [lineWidth])`

Контур треугольника.

```lua
draw.line.triangle(60, 200, 120, 200, 90, 150, {255, 255, 255}, 2)
```

### `draw.line.polygon(points, color, [lineWidth])`

Контур многоугольника.

```lua
draw.line.polygon({{200, 200}, {260, 200}, {230, 150}}, {255, 255, 255}, 2)
```

### `draw.line.roundRect(x, y, width, height, radius, color, [lineWidth], [angle])`

Контур прямоугольника со скруглёнными углами.

```lua
draw.line.roundRect(300, 150, 140, 60, 12, {255, 255, 255}, 2)
```

### `draw.line.arc(x, y, radius, startAngle, endAngle, color, [lineWidth])`

Контур дуги (то же, что `draw.arc`).

```lua
draw.line.arc(320, 180, 80, 270, 360, {90, 190, 255}, 3)
```

## 6. Текст и шрифты

Встроенный шрифт `draw.text` умеет только латиницу (ASCII). Для русского текста
загрузите любой TTF-файл и рисуйте через `draw.ttfText`.

### `draw.text(x, y, text, [font], [color])`

Рисует текст встроенным пиксельным шрифтом. Вместо `font` передаётся размер:
`0` = 4 px, `1` = 8 px, `2` = 16 px, `3` = 24 px.

```lua
draw.text(10, 10, "Score: 42", 1, {255, 255, 255})
draw.text(10, 30, "BIG TITLE", 3, {255, 210, 90})
```

### `draw.import.ttf(name, path, [opts])`

Загружает TTF-шрифт **один раз до цикла**. `opts`: `size` (размер в пикселях),
`style` (`"normal"`, `"bold"`, `"italic"`, `"bold italic"`), `outline` (обводка `0..32`).

```lua
-- до цикла; файл tests/fixtures/Cantarell-Regular.ttf есть в репозитории
draw.import.ttf("ui", "tests/fixtures/Cantarell-Regular.ttf", { size = 24, style = "normal" })
```

### `draw.ttfText(x, y, font, text, [color], [alpha])`

Рисует текст загруженным TTF-шрифтом, **включая кириллицу**.

```lua
-- после draw.import.ttf("ui", ...), в цикле:
draw.ttfText(20, 20, "ui", "Привет, мир!", {240, 240, 250})
```

### `draw.ttfSize(font, text) -> width, height`

Возвращает ширину и высоту строки в пикселях — полезно для центрирования и рамок.

```lua
local w, h = draw.ttfSize("ui", "Играть")
draw.roundRect(280, 160, w + 30, h + 20, 8, {60, 70, 100})
draw.ttfText(280 + 15, 160 + 10, "ui", "Играть", {255, 255, 255})
```

### `draw.ttfRemove(font) -> boolean`

Удаляет загруженный TTF-шрифт и освобождает память.

```lua
draw.ttfRemove("ui")
```

### `draw.ttfCount() -> number`

Число загруженных TTF-шрифтов.

```lua
print("Шрифтов:", draw.ttfCount())
```

### `draw.import.font(name, path, [opts])`

Загружает **bitmap-шрифт** (картинку с глифами) для `draw.text`.
`opts`: `cellw`, `cellh` (размер ячейки, по умолчанию `8×8`), `first` (первый код символа,
по умолчанию `32`), `scale`, `palette`.

```lua
draw.import.font("pixel", "assets/font_sheet.png", { cellw = 8, cellh = 8, scale = 2 })
draw.text(10, 10, "HELLO", "pixel", {255, 255, 255})
```

## 7. Отложенные объекты и группы

`draw.new.*` **создаёт описание, но не рисует его**. Это удобно: объект можно хранить,
передвигать и рисовать в каждом кадре через `draw.draw(obj)`.
Поля в таблице совпадают с именами аргументов (`x`, `y`, `radius`, `color`, …).

### `draw.new.fill.rect{...}` … `draw.new.fill.gradient{...}`

Создаёт объект-заготовку для каждой из заливок (`rect`, `circle`, `ellipse`, `triangle`,
`polygon`, `roundRect`, `gradient`) — без немедленного рисования.

```lua
-- до цикла:
local box = draw.new.fill.rect { x = 40, y = 40, width = 100, height = 60, color = {90, 190, 255} }
local sun = draw.new.fill.circle { x = 300, y = 80, radius = 25, color = {255, 210, 90} }
local oval = draw.new.fill.ellipse { x = 200, y = 200, radiusX = 40, radiusY = 20, color = {120, 220, 150} }
local tri = draw.new.fill.triangle { x1 = 10, y1 = 10, x2 = 60, y2 = 10, x3 = 35, y3 = 60, color = {255, 80, 80} }
local poly = draw.new.fill.polygon { points = {{10, 10}, {50, 10}, {30, 50}}, color = {200, 100, 255} }
local card = draw.new.fill.roundRect { x = 80, y = 120, width = 140, height = 70, radius = 12, color = {60, 70, 100} }
local bg = draw.new.fill.gradient { x = 0, y = 0, width = 640, height = 360, color1 = {20, 20, 50}, color2 = {60, 30, 90} }

-- в цикле:
box.x = box.x + 60 * dt      -- двигаем, меняя поле
draw.draw(bg)
draw.draw({ box, sun, oval, tri, poly, card })
```

### `draw.new.line.*{...}` и `draw.new.segment{...}`

Создаёт объекты-контуры. У `segment` толщина задаётся полем `width`,
у остальных — `lineWidth` (или `stroke`).

```lua
local seg  = draw.new.segment { x1 = 0, y1 = 0, x2 = 100, y2 = 50, color = {255, 255, 255}, width = 2 }
local rect = draw.new.line.rect { x = 20, y = 20, width = 80, height = 40, color = {255, 255, 255}, lineWidth = 2 }
local circ = draw.new.line.circle { x = 200, y = 80, radius = 30, color = {255, 255, 255}, lineWidth = 3 }
local ell  = draw.new.line.ellipse { x = 300, y = 80, radiusX = 40, radiusY = 20, color = {255, 255, 255}, lineWidth = 2 }
local tri  = draw.new.line.triangle { x1 = 10, y1 = 120, x2 = 60, y2 = 120, x3 = 35, y3 = 70, color = {255, 255, 255}, lineWidth = 2 }
local pol  = draw.new.line.polygon { points = {{100, 120}, {150, 120}, {125, 70}}, color = {255, 255, 255}, lineWidth = 2 }
local rnd  = draw.new.line.roundRect { x = 200, y = 120, width = 100, height = 50, radius = 10, color = {255, 255, 255}, lineWidth = 2 }
local arc  = draw.new.line.arc { x = 400, y = 120, radius = 40, startAngle = 0, endAngle = 180, color = {255, 255, 255}, lineWidth = 2 }

draw.draw({ seg, rect, circ, ell, tri, pol, rnd, arc })
```

### `draw.new.text{...}` и `draw.new.sprite{...}`

Создаёт объекты для текста и спрайта, которые потом рисует `draw.draw`.

```lua
local label = draw.new.text { x = 20, y = 20, text = "HELLO", size = 2, color = {255, 255, 255} }
local hero = draw.new.sprite { sprite = "hero", x = 100, y = 100, scale = 3 }
draw.draw({ label, hero })
```

### `draw.draw(object | objects | massive, [selection]) -> count`

Рисует один отложенный объект, список объектов или именованную группу.
Возвращает число нарисованных объектов. Старая форма `draw.draw(x, y, name, scale, ...)`
рисует спрайт по имени.

```lua
draw.draw(box)                          -- один объект
draw.draw({ box, label })               -- список объектов
draw.draw(100, 80, "hero", 2)           -- спрайт "hero" в (100, 80), масштаб ×2
```

### `draw.massive{name = object, ...} -> massive`

Объединяет объекты в именованную группу, из которой можно выбрать часть.

```lua
local group = draw.massive { player = box, caption = label }
draw.draw(group)                       -- вся группа
draw.draw(group, { "player" })         -- только player
draw.draw(group, { "-player" })        -- всё, кроме player
```

## 8. Ввод: клавиатура, мышь, геймпад

Ввод обновляется во время `draw.present()`, а читается **в начале следующего прохода цикла**.
`key` = «удерживается», `keypress` = «нажали один раз» (потребляет событие).

### `draw.key(name) -> boolean`

`true`, пока клавиша удерживается. Имена: `"left"`, `"right"`, `"up"`, `"down"`,
`"space"`, `"a"`…`"z"`, `"escape"`, `"enter"` и др.

```lua
if draw.key("left")  then x = x - 180 * dt end
if draw.key("right") then x = x + 180 * dt end
```

### `draw.keypress(name) -> boolean`

`true` **один раз** на каждое новое нажатие; второй вызов подряд вернёт `false`.

```lua
if draw.keypress("space") then jump = true end
if draw.keypress("escape") then break end
```

### `draw.lastkey() -> string | nil`

Имя последней нажатой клавиши или `nil`, если ещё ничего не нажимали.

```lua
local k = draw.lastkey()
if k then print("Последняя клавиша:", k) end
```

### `draw.mouseposition([axis]) -> x, y | number`

Положение курсора в пикселях окна; с `"x"` или `"y"` возвращает одну координату.

```lua
local mx, my = draw.mouseposition()
draw.circle(mx, my, 5, {255, 255, 255})
local onlyX = draw.mouseposition("x")
```

### `draw.mouse() -> dx, dy`

На сколько пикселей сдвинулась мышь с прошлого кадра (приращение).

```lua
local dx, dy = draw.mouse()
cameraX = cameraX - dx
```

### `draw.mousepress(button) -> boolean`

Новое нажатие кнопки `"left"`, `"middle"` или `"right"` (срабатывает один раз).

```lua
if draw.mousepress("left") then
    local x, y = draw.mouseposition()
    draw.particle.emit(x, y, 20, 90, 0.6, {255, 200, 80})
end
```

### `draw.mousebutton() -> string | nil`

Последняя нажатая кнопка мыши или `nil`.

```lua
print("Кнопка:", draw.mousebutton() or "не нажата")
```

### `draw.wheel() -> dx, dy`

Прокрутка колеса мыши по горизонтали и вертикали.

```lua
local _, wy = draw.wheel()
zoom = zoom + wy * 0.1
```

### `draw.textInput() -> string`

Возвращает и **забирает** накопленный Unicode-текст, введённый с клавиатуры
(для полей ввода, включая кириллицу).

```lua
local typed = draw.textInput()
if typed ~= "" then input = input .. typed end
draw.text(10, 10, input, 1, {255, 255, 255})
```

### `draw.ime([enabled]) -> boolean`

Включает/выключает систему ввода IME (нужна для некоторых языков) и возвращает состояние.

```lua
draw.ime(true)
```

### `draw.gamepadcount() -> number`

Число подключённых геймпадов.

```lua
if draw.gamepadcount() > 0 then print("Геймпад подключён") end
```

### `draw.gamepadname([index]) -> string | nil`

Имя геймпада с индексом от `1` до `4`.

```lua
print("Геймпад 1:", draw.gamepadname(1) or "нет")
```

### `draw.gamepadbutton(name, [index]) -> boolean`

Удерживается ли кнопка геймпада, например `"a"`, `"b"`, `"start"`.

```lua
if draw.gamepadbutton("a") then jump = true end
```

### `draw.gamepadpress(name, [index]) -> boolean`

Новое нажатие кнопки геймпада (один раз).

```lua
if draw.gamepadpress("start") then paused = not paused end
```

### `draw.gamepadstick(name, [index]) -> number`

Значение оси от `-1` до `1`: `"leftx"`, `"lefty"`, `"rightx"`, `"righty"`.

```lua
local axis = draw.gamepadstick("leftx")
x = x + axis * 200 * dt
```

### `draw.gamepadrumble(left, right, [ms], [index]) -> boolean`

Запускает вибрацию левого и правого моторов (сила `0..1`), длительность в миллисекундах.

```lua
if draw.keypress("space") then draw.gamepadrumble(0.6, 0.3, 200) end
```

## 9. Ресурсы: картинки, спрайты, GIF, шрифты, звук, карты

`draw.import.*` — таблица с явными методами. Ресурсы загружают **один раз до цикла**,
а затем используют по имени в каждом кадре. Пути отсчитываются от рабочего каталога,
из которого запущена Lua.

### `draw.import.image(name, path, [opts]) -> index`

Загружает изображение (PNG, BMP, PPM/PGM/PBM, TGA, QOI, JPEG) под именем `name`.
`opts`: `maxcolors` (по умолчанию `256`), `alpha` (`true`/`false`), `palette`.
Если имя не передать, оно берётся из имени файла.

```lua
draw.import.image("hero", "assets/hero.png", { maxcolors = 32, alpha = true })
-- в цикле:
draw.draw(100, 80, "hero", 2)     -- x, y, имя, масштаб
```

### `draw.import.sprite(name, rows, [palette]) -> index`

Создаёт пиксельный спрайт из строк индексов палитры (`-1` — прозрачная клетка).
Можно передать одну таблицу `{rows = ..., palette = ...}`.

```lua
local ink  = draw.palette("ink", 235, 240, 255)
local skin = draw.palette("skin", 255, 190, 130)
draw.import.sprite("hero", {
    rows = {
        "0,0,1,1,1,1,0,0",
        "0,0,1,2,2,1,0,0",
        "0,0,0,1,1,0,0,0",
    },
    palette = { ink, skin },
})
-- в цикле:
draw.draw(320, 180, "hero", 4)
```

### `draw.sprite(spec) -> table`

Создаёт объект-описание спрайта (не рисует сразу; нарисует `draw.draw`).

```lua
local obj = draw.sprite { sprite = "hero", x = 100, y = 100, scale = 2, angle = 0 }
draw.draw(obj)
```

### `draw.import.gif(name, path, [opts]) -> index, count, fps`

Загружает GIF покадрово. Кадры получают имена `<name>_0`, `<name>_1`, …
`opts.fps` задаёт частоту, если её нет в файле.

```lua
local first, count, fps = draw.import.gif("walk", "assets/walk.gif", { fps = 8 })
print("Кадров:", count, "FPS:", fps)
```

### `draw.frames(name, path, [opts]) -> index, count, fps`

То же, что `draw.import.gif` (прежняя короткая форма).

```lua
draw.frames("walk", "assets/walk.gif", { fps = 10 })
```

### `draw.animation(name, frames, [fps]) -> animation`

Собирает анимацию из имён кадров; `fps` по умолчанию `10`.
Методы: `:frame()`, `:sprite()`, `:setFps(fps)`, `:count()`, `:remove()`.

```lua
-- до цикла, после загрузки GIF "walk":
local walk = draw.animation("walking", { "walk_0", "walk_1", "walk_2" }, 8)
-- в цикле:
local frame = walk:frame()
if frame then draw.draw(100, 100, frame, 3) end
-- при завершении:
walk:remove()
```

### `draw.import.ttf`, `draw.import.font`

Описаны в [разделе «Текст и шрифты»](#6-текст-и-шрифты).

### `draw.import.audio(name, path, [opts]) -> Sound`

Загружает звуковой файл (`.wav`, `.ogg`, `.mp3`, `.flac`, `.m4a`, `.opus`).
`opts.mode`: `"sample"` (короткий эффект), `"music"` (фоновая музыка) или `"sound"`.

```lua
local hit = draw.import.audio("hit", "assets/hit.wav", { mode = "sample" })
```

### `draw.import.midi(name, path) -> index, speed`

Загружает MIDI-файл как процедурную мелодию.

```lua
draw.import.midi("theme", "assets/theme.mid")
draw.play("theme", 200, 1.0)
```

### `draw.import.melody(name, notes) -> number`

Сохраняет мелодию из нот под именем и возвращает количество нот.
Ноты пишутся строками вида `"C5"`, `"G5"`; пауза — `"-"`.

```lua
draw.import.melody("jump", { "C5", "E5", "G5" })
draw.play("jump", 200, 1.5, "square")
```

### `draw.import.tilemap(name, opts) -> index`

Создаёт карту из тайлов. `opts`: `rows` (символы `0..9`, `a..z`, `A..Z`, `.` — пусто),
`tiles` (список **имён спрайтов**), `size` (размер тайла в пикселях),
`solid` (`true` или список индексов тайлов, создающих статические тела).

```lua
local grass = draw.palette("grass", 70, 160, 90)
local dirt  = draw.palette("dirt", 140, 100, 60)
draw.import.sprite("grass", { rows = { "0" }, palette = { grass } })
draw.import.sprite("dirt",  { rows = { "0" }, palette = { dirt } })

draw.import.tilemap("level", {
    rows = { "000000", "011110", "011110" },
    tiles = { "grass", "dirt" },
    size = 32,
    solid = { 1 },
})
```

## 10. Файлы и скриншоты

Все пути относительны рабочего каталога, из которого запущен Lua.

### `draw.writeFile(path, data) -> boolean`

Записывает строку в файл. `true` при успехе, `false` при ошибке.

```lua
draw.writeFile("save.txt", "score=42\n")
```

### `draw.readFile(path) -> string | nil`

Читает файл целиком (годится и для бинарных данных). При ошибке возвращает `nil`.

```lua
local text = draw.readFile("save.txt")
if text then print(text) else print("Файл не найден") end
```

### `draw.exists(path) -> boolean`

Проверяет, существует ли файл или каталог.

```lua
if draw.exists("save.txt") then print("Сохранение есть") end
```

### `draw.listDir([path]) -> table`

Возвращает отсортированный список имён в каталоге (по умолчанию `.`).

```lua
for _, name in ipairs(draw.listDir(".")) do print(name) end
```

### `draw.saveImage(path, [source]) -> boolean`

Сохраняет текущий экран или canvas в PNG/BMP/PPM/QOI (формат по расширению).
`source`: `nil`/`"screen"` (окно) или `id` canvas.

```lua
draw.saveImage("screenshot.png")
-- draw.saveImage("layer.png", canvasId)
```

## 11. Canvas — отдельная поверхность

Canvas — это не окно, а отдельный буфер, в который можно рисовать, а потом нарисовать
его на экране как картинку. `draw.present()` всегда возвращает цель к окну.

### `draw.canvas.create(width, height, [color]) -> id`

Создаёт canvas и возвращает его идентификатор.

```lua
local layer = draw.canvas.create(160, 90, {0, 0, 0, 0})   -- 160×90, прозрачный фон
```

### `draw.canvas.set([id]) -> previous`

Выбирает цель рисования: `id` — рисовать в canvas, `nil` — вернуться в окно.
Возвращает предыдущую цель.

```lua
draw.canvas.set(layer)
draw.clear({0, 0, 0, 0})
draw.text(8, 8, "HUD", 1, {255, 255, 255})
draw.canvas.set(nil)      -- обязательно вернуться к окну!
```

### `draw.canvas.clear([color])`

Очищает текущую цель canvas; по умолчанию прозрачным цветом.

```lua
draw.canvas.set(layer)
draw.canvas.clear({20, 20, 30})
draw.canvas.set(nil)
```

### `draw.canvas.draw(id, x, y, [scale], [angle], [flip], [tint], [pivot], [alpha])`

Рисует canvas в текущую цель (обычно в окно) в точке `(x, y)`.

```lua
draw.canvas.draw(layer, 20, 20, 2)   -- масштаб ×2
```

### `draw.canvas.size(id) -> width, height`

Возвращает размеры canvas.

```lua
local w, h = draw.canvas.size(layer)
print("Canvas:", w, "×", h)
```

### `draw.canvas.count() -> number`

Число созданных canvas.

```lua
print("Canvas:", draw.canvas.count())
```

### `draw.canvas.remove(id) -> boolean`

Удаляет canvas и освобождает память.

```lua
draw.canvas.remove(layer)
```

## 12. Частицы и tween

Частицы — это маленькие квадратики (искры, снег, дым), которые движутся сами:
вы только создаёте их, а потом каждый кадр вызываете `update` и `draw`.
Tween — это «плавный переход числа» от одного значения к другому за заданное время.

Готовая мини-программа с частицами:

```lua
local draw = require("draw")
draw.open(640, 360)

local gold = draw.palette("gold", 255, 210, 90)

local dt = 0
while true do
    draw.clear({18, 20, 28})

    -- раз в кадр выпускаем по несколько искр из точки в центре окна
    draw.particle.emit(320, 180, 3, 120, 0.8, gold, 3, -90, 60, 300, 0.2)

    draw.particle.update(dt)   -- передвинуть частицы и убрать «умершие»
    draw.particle.draw()       -- нарисовать оставшиеся

    dt = math.min(draw.delta(), 0.05)
    if not draw.present() then break end
end
draw.close()
```

### `draw.particle.add(x, y, vx, vy, life, color, [size], [gravity], [drag]) -> id`

Создаёт **одну** частицу. `vx, vy` — скорость в пикселях в секунду, `life` — сколько секунд
она живёт, `size` — размер квадратика (по умолчанию `1`), `gravity` — ускорение вниз
в пикселях/с² (по умолчанию `0`), `drag` — сопротивление воздуха (по умолчанию `0`).
Возвращает номер частицы — **начинается с 1**.

```lua
local gold = draw.palette("gold", 255, 210, 90)
local id = draw.particle.add(320, 180, 60, -120, 1.0, gold, 3, 300, 0.2)
print("Частица №", id)   -- например: Частица № 1
```

### `draw.particle.emit(x, y, count, speed, life, color, [size], [angle], [spread], [gravity], [drag]) -> count`

Создаёт сразу **count** частиц в точке `(x, y)` веером. `speed` — скорость всех частиц,
`angle` — направление в градусах (по умолчанию `0` — вправо, `-90` — вверх),
`spread` — ширина веера в градусах (по умолчанию `360` — во все стороны).
Возвращает, сколько частиц создано.

```lua
-- 24 искры вверх веером в 60 градусов
local created = draw.particle.emit(320, 300, 24, 140, 0.9, gold, 3, -90, 60, 300, 0.2)
print("Создано частиц:", created)
```

### `draw.particle.update([dt]) -> count`

Двигает все частицы: применяет гравитацию и сопротивление, уменьшает время жизни
и удаляет те, у которых время вышло. Вызывайте **каждый кадр**, передавая `dt` из цикла.
Возвращает, сколько частиц осталось живыми.

```lua
-- в главном цикле:
local left = draw.particle.update(dt)
print("Живы:", left)
```

### `draw.particle.draw()`

Рисует все частицы. Чем меньше осталось времени жизни, тем прозрачнее частица.
Вызывайте **в цикле после** `draw.particle.update(dt)`.

```lua
draw.particle.update(dt)
draw.particle.draw()
```

### `draw.particle.clear() -> boolean`

Удаляет все частицы сразу.

```lua
draw.particle.clear()
print("Осталось:", draw.particle.count())   -- 0
```

### `draw.particle.count() -> number`

Сообщает, сколько частиц сейчас живо.

```lua
if draw.particle.count() == 0 then print("Небо пусто — выпусти ещё искр!") end
```

### Старые имена частиц: `draw.emit`, `draw.particleUpdate`, `draw.particleDraw`, `draw.particleClear`, `draw.particleCount`, `draw.particle(...)`

Раньше эти команды лежали прямо в `draw`, теперь удобнее модуль `draw.particle.*`.
Старые имена всё ещё работают и делают ровно то же самое:

```lua
draw.emit(320, 180, 10, 100, 0.8, gold, 2, -90, 90, 200, 0.1)  -- то же, что particle.emit
draw.particleUpdate(dt)     -- то же, что particle.update(dt)
draw.particleDraw()         -- то же, что particle.draw()
print(draw.particleCount()) -- то же, что particle.count()
draw.particleClear()        -- то же, что particle.clear()
draw.particle(320, 180, 0, -100, 1.0, gold, 2, 200, 0)  -- одна частица, как particle.add
```

### `draw.tween.create(from, to, duration, [easing], [delay]) -> id`

Создаёт плавный переход числа от `from` к `to` за `duration` секунд. `easing` — форма
перехода (по умолчанию `"linear"` — равномерно), `delay` — пауза перед началом в секундах
(по умолчанию `0`). Возвращает номер перехода — **начинается с 1**; сохраните его,
чтобы потом спрашивать текущее значение.

Режимы `easing`: `"linear"` (равномерно), `"quadin"` (медленный старт),
`"quadout"` (мягкая посадка), `"quadinout"` (мягко и в начале, и в конце),
`"cubicout"` (ещё мягче в конце), `"sineinout"` (плавно, как синус),
`"backout"` (с лёгким «отскоком» в конце), `"elasticout"` (пружинисто).

```lua
local id = draw.tween.create(0, 300, 1.2, "quadout")   -- x доедет от 0 до 300 за 1.2 с
print("Номер перехода:", id)

local slow = draw.tween.create(0, 100, 0.6, "linear", 0.5)  -- подождёт 0.5 с, потом пойдёт
```

### `draw.tween.value(id) -> value, done`

Возвращает текущее значение перехода и признак `done`: `true`, если переход завершён.
Если такого номера нет, возвращает `nil`. Вызывайте в цикле и используйте значение,
например, как координату.

```lua
-- в главном цикле получили id один раз ДО цикла, а здесь каждый кадр:
local x, done = draw.tween.value(id)
if done then print("Доехали до конца!") end
draw.circle(x, 100, 16, {255, 120, 60})
```

### `draw.tween.update([dt]) -> active`

Продвигает все переходы на `dt` секунд. Вызывайте **каждый кадр до** `draw.tween.value`.
Возвращает число ещё не завершённых переходов.

```lua
draw.tween.update(dt)
local x = draw.tween.value(id)
```

### `draw.tween.remove(id) -> boolean`

Отменяет один переход по его номеру.

```lua
draw.tween.remove(id)
```

### `draw.tween.clear() -> boolean`

Отменяет все переходы сразу.

```lua
draw.tween.clear()
print("Активных переходов:", draw.tween.count())   -- 0
```

### `draw.tween.count() -> number`

Сообщает, сколько переходов ещё существует.

```lua
print("Переходов:", draw.tween.count())
```

### Старые имена tween: `draw.tweenValue`, `draw.tweenUpdate`, `draw.tweenRemove`, `draw.tweenClear`, `draw.tweenCount`, `draw.tween(...)`

В новых программах используйте `draw.tween.*` (см. выше). Старые имена работают так же:

```lua
local oldId = draw.tween(0, 100, 1.0, "cubicout")  -- то же, что tween.create
draw.tweenUpdate(dt)                               -- то же, что tween.update(dt)
local v, finished = draw.tweenValue(oldId)         -- то же, что tween.value(oldId)
draw.tweenRemove(oldId)                            -- то же, что tween.remove(oldId)
print(draw.tweenCount())                           -- то же, что tween.count()
draw.tweenClear()                                  -- то же, что tween.clear()
```

> Если `duration` равен `0`, переход считается завершённым сразу и `value`
> возвращает конечное число. Неизвестное имя `easing` трактуется как `"linear"`.

## 13. Шейдеры и постобработка

Шейдер применяется к **уже нарисованному кадру** (например, CRT-эффект или затемнение).
Обычный Lua внутри шейдера один раз переводится в GLSL — писать на GLSL не обязательно.

### `draw.shader.new(name, source_or_spec) -> shader`

Создаёт шейдер из строки с Lua-кодом или из таблицы `{uniforms = ..., frag = function(s, u) ... end}`.
В Lua-форме доступны `uv` (координаты `0..1`), `tex(uv)` (цвет пикселя), `vec4(...)`, `sin`, `cos` и др.

```lua
-- Простой вариант: затемнить экран на 20%
draw.shader.new("dim", [[
    local c = tex(uv)
    return vec4(c.r * 0.8, c.g * 0.8, c.b * 0.8, c.a)
]])
draw.shader.use("dim")
```

```lua
-- Вариант с параметром (uniform), который можно менять во время игры:
local fade = draw.shader.new("fade", {
    uniforms = { amount = 0.5 },
    frag = function(s, u)
        local c = s.tex(s.uv)
        return s.vec4(c.rgb * u.amount, c.a)
    end,
})
fade:use()
fade:setParam("amount", 0.8)     -- затемнить сильнее
```

### `draw.shader.get(name) -> shader | nil`

Находит ранее созданный шейдер и возвращает объект с методами `:use()`, `:setParam()`, `:source()`, `:remove()`.

```lua
local dim = draw.shader.get("dim")
if dim then dim:use() end
```

### `draw.shader.use([name])`

Включает шейдер по имени; `draw.shader.use(nil)` выключает эффект.

```lua
draw.shader.use("dim")           -- включить
draw.shader.use(nil)             -- выключить, вернуть обычный кадр
```

### `shader:use()`, `shader:name()`, `shader:source()`, `shader:remove()`

Методы объекта шейдера: включить, узнать имя, получить сгенерированный GLSL, удалить.

```lua
print(dim:name())
print(dim:source())
dim:use()
-- dim:remove()
```

### `draw.shader.source(name) -> string`

Возвращает сгенерированный GLSL-код шейдера по имени.

```lua
print(draw.shader.source("fade"))
```

### `draw.shader.param(name, uniform, x[, y[, z[, w]]])`

Меняет значение одного uniform у шейдера по имени (аналог `shader:setParam`).

```lua
draw.shader.param("fade", "amount", 0.25)
```

### `draw.shader.params(name, table)`

Меняет несколько uniform сразу (аналог `shader:setParams`).

```lua
draw.shader.params("fade", { amount = 0.6 })
```

### `shader:setParam(uniform, ...)` и `shader:setParams(table)`

Те же действия на объекте шейдера.

```lua
fade:setParam("amount", 0.9)
fade:setParams({ amount = 0.4 })
```

### `draw.shader.postFx([name | list | nil])`

Задаёт цепочку постэффектов: одно имя, список имён или `nil` для сброса.

```lua
draw.shader.postFx({ "dim", "crt" })   -- применить два эффекта по очереди
-- draw.shader.postFx(nil)             -- сбросить цепочку
```

### `draw.shader.postFxCount() -> number`

Число активных постэффектов в цепочке.

```lua
print("Эффектов:", draw.shader.postFxCount())
```

### `draw.shader.count() -> number`

Число созданных шейдеров.

```lua
print("Шейдеров:", draw.shader.count())
```

### `draw.shader.remove(name) -> boolean`

Удаляет шейдер по имени.

```lua
draw.shader.remove("dim")
```

## 14. Терминал вместо окна

Терминальный буфер измеряется **ячейками**, а не пикселями. Окно не открывается;
нужен терминал с поддержкой 24-bit ANSI-цветов.

### `draw.term.open(width, height)`

Создаёт буфер заданного размера в ячейках (`1..1000` по каждой оси).

```lua
draw.term.open(40, 10)
```

### `draw.term.clear([color])`

Очищает буфер (по умолчанию белым).

```lua
draw.term.clear({0, 0, 0})
```

### `draw.term.write(x, y, text, [color])`

Пишет текст в ячейку `(x, y)` (индексы с нуля); поддерживает `\n` и градиент
`{from = "red", to = "blue", mode = "horizontal"}`.

```lua
draw.term.write(2, 2, "Hello!", {255, 255, 255})
draw.term.write(2, 4, "Градиент", { from = "red", to = "blue", mode = "horizontal" })
```

### `draw.term.read(x, y) -> char, r, g, b | nil`

Читает символ и RGB ячейки.

```lua
local ch, r, g, b = draw.term.read(2, 2)
if ch then print(ch, r, g, b) end
```

### `draw.term.gradient(x, y, w, h, color1, color2, [mode], [symbol])`

Заливает прямоугольник градиентом: режимы `vertical`, `horizontal`, `diagonal`, `radial`;
символ по умолчанию `█`.

```lua
draw.term.gradient(2, 6, 20, 3, {255, 0, 0}, {0, 0, 255}, "diagonal", "█")
```

### `draw.term.physics([scale], [color], [symbol])`

Рисует физические тела в терминале. `scale` — сколько мировых пикселей приходится на ячейку
(по умолчанию `8`).

```lua
draw.term.physics(8, {120, 200, 255}, "█")
```

### `draw.term.close()`

Восстанавливает терминал после завершения.

```lua
draw.present()          -- вывести буфер на экран
draw.term.close()       -- восстановить терминал
```

## 15. Звук и музыка

Громкость — `0..255` (значения `<= 1` трактуются как доля). Звуковые файлы сначала
импортируют через `draw.import.audio`, а короткие мелодии можно задать нотами.

### `draw.audio.playSample(name, [volume], [loops], [x], [y], [pan]) -> channel`

Проигрывает короткий сэмпл; возвращает номер канала **с нуля**. `loops = 0` — бесконечно.

```lua
local channel = draw.audio.playSample("hit", 200, 1, 320, 180, 0)
```

### `draw.audio.playMusic(name, [loops], [volume])`

Проигрывает фоновую музыку; `loops = 0` — бесконечно. **Порядок аргументов отличается
от `playSample`: сначала повторы, потом громкость.**

```lua
draw.audio.playMusic("theme", 0, 160)   -- зацикленно, громкость 160
```

### `draw.audio.stopMusic()`

Останавливает музыку.

```lua
draw.audio.stopMusic()
```

### `draw.audio.musicPause([paused]) -> boolean`

Ставит музыку на паузу или снимает её; без аргумента возвращает состояние паузы.

```lua
draw.audio.musicPause(true)
-- draw.audio.musicPause(false)
```

### `draw.audio.musicPlaying() -> boolean`

Проверяет, играет ли музыка сейчас.

```lua
if not draw.audio.musicPlaying() then draw.audio.playMusic("theme", 0, 160) end
```

### `draw.audio.musicVolume([volume]) -> number`

Задаёт или возвращает громкость музыки.

```lua
draw.audio.musicVolume(120)
```

### `draw.audio.masterVolume([volume]) -> number`

Общая громкость всего звука.

```lua
draw.audio.masterVolume(200)
```

### `draw.audio.channelVolume(channel, [volume]) -> number`

Громкость конкретного канала, возвращённого `playSample`.

```lua
draw.audio.channelVolume(channel, 80)
```

### `draw.audio.channelPan(channel, [pan]) -> number`

Панорама канала от `-1` (лево) до `1` (право).

```lua
draw.audio.channelPan(channel, -0.5)
```

### `draw.audio.stopChannel(channel)`

Останавливает один канал сэмпла.

```lua
draw.audio.stopChannel(channel)
```

### `draw.audio.listener([x, y, spread]) -> x, y, spread`

Положение «слушателя» для позиционного звука и ширина зоны слышимости.

```lua
draw.audio.listener(320, 180, 400)
```

### `draw.audio.mixerRemove(name) -> boolean`

Удаляет загруженный звук из микшера.

```lua
draw.audio.mixerRemove("hit")
```

### `draw.audio.mixerCount() -> number`

Число загруженных звуков в микшере.

```lua
print("Звуков:", draw.audio.mixerCount())
```

### `draw.play(name, [volume], [speed], [wave]) -> boolean`

Проигрывает импортированную мелодию/звук или ноты по имени. Волны: `"sine"` (по умолчанию),
`"square"`, `"triangle"`, `"saw"`.

```lua
draw.import.melody("jump", { "C5", "E5", "G5" })
draw.play("jump", 180, 1.5, "square")
```

### `draw.stop()`

Останавливает все проигрываемые мелодии, сэмплы и музыку.

```lua
draw.stop()
```

### Методы объекта `Sound`: `:name()`, `:kind()`, `:play(...)`, `:stop()`, `:volume(...)`, `:remove()`

Объект возвращает `draw.import.audio`. Для **музыки** работают `:stop()` и `:volume()`;
для сэмпла используйте канал из `:play()`.

```lua
local hit = draw.import.audio("hit", "assets/hit.wav", { mode = "sample" })
print(hit:name(), hit:kind())
local ch = hit:play(200, 1)
hit:remove()
```

## 16. Карта, камера и проверка столкновений

### `draw.camera([x], [y]) -> x, y`

Задаёт смещение камеры (влияет на `tilemap.draw` и `screenToWorld`) или возвращает текущее.

```lua
draw.camera(100, 50)             -- сдвинуть карту
local cx, cy = draw.camera()     -- узнать позицию
```

### `draw.screenToWorld(x, y) -> worldX, worldY`

Преобразует координаты точки на экране в координаты мира с учётом камеры.

```lua
local mx, my = draw.mouseposition()
local wx, wy = draw.screenToWorld(mx, my)
print("Курсор в мире:", wx, wy)
```

### `draw.tilemap.draw(name, [camx], [camy])`

Рисует импортированную карту; без `camx, camy` использует `draw.camera()`.

```lua
draw.tilemap.draw("level")
-- draw.tilemap.draw("level", 100, 50)   -- явное смещение
```

### `draw.tilemap.remove(name) -> boolean`

Удаляет карту по имени.

```lua
draw.tilemap.remove("level")
```

### `draw.tilemap.count() -> number`

Число загруженных карт.

```lua
print("Карт:", draw.tilemap.count())
```

### `draw.collision(a, b) -> boolean`

Проверяет пересечение двух описаний фигур **без создания физического мира**.
Поддерживаются формы `square`, `circle`, `triangle`, `polygon`, `segment`.

```lua
local a = { square = { x = 0, y = 0, width = 30, height = 30 } }
local b = { square = { x = 20, y = 10, width = 30, height = 30 } }
if draw.collision(a, b) then print("Пересекаются") end
```

### `draw.contactangle(a, b, old_b) -> angle, x, y | nil`

Оценивает контакт при движении `b` из прежнего положения `old_b`; возвращает угол
отражения, точку контакта или `nil`, если контакта нет.

```lua
local a    = { circle = { x = 100, y = 100, radius = 20 } }
local oldB = { circle = { x = 150, y = 100, radius = 10 } }
local b    = { circle = { x = 118, y = 100, radius = 10 } }
local angle, px, py = draw.contactangle(a, b, oldB)
if angle then print("Угол:", angle, "точка:", px, py) end
```

## 17. Физика

Физический мир **не обновляется сам**: создайте тела до цикла, а в каждом кадре вызывайте
`draw.physics.step(dt)` и `draw.physics.draw()`. Ось `y` направлена вниз, расстояния — в пикселях,
`dt` — в секундах. `dt` для физики ограничено `1/30` с.

> **Важно:** в физических функциях все тела можно передавать либо как объект `Body`,
> либо как числовой `id`. Цвет тела задаётся **именем из палитры** (`draw.palette`),
> а не таблицей `{r, g, b}`.

### Мир и шаг симуляции

#### `draw.physics.world([gx, gy]) -> gx, gy` / `draw.physics.gravity(...)`

Задаёт гравитацию (вектор ускорения в пикселях/с²) или возвращает текущую.
`gravity` — то же самое имя.

```lua
draw.physics.world(0, 900)       -- гравитация вниз, как на Земле
local gx, gy = draw.physics.gravity()
```

#### `draw.physics.step([dt]) -> contacts`

Продвигает симуляцию на один шаг и возвращает **число** контактов. Вызывайте в цикле
до рисования.

```lua
draw.physics.step(dt)            -- dt из главного цикла
```

#### `draw.physics.update([dt]) -> contacts`

Сразу делает `step`, рисует тела, частицы, дуги и эффекты. Удобно, когда не нужно
настраивать порядок отрисовки вручную.

```lua
draw.clear({18, 20, 28})
draw.physics.update(dt)
```

#### `draw.physics.draw([color])`

Рисует все тела, мягкие тела и системы частиц. Цветом можно перекрасить тела без своего цвета.

```lua
draw.physics.draw()
-- draw.physics.draw("silver")   -- тела без собственного цвета будут серебряными
```

#### `draw.physics.clear() -> boolean`

Удаляет все тела, соединения и системы частиц. Гравитация, автосон и `breakdown` сохраняются.

```lua
draw.physics.clear()
```

#### `draw.physics.bodyCount() -> number` и `draw.physics.jointCount() -> number`

Счётчики тел и соединений.

```lua
print("Тел:", draw.physics.bodyCount(), "соединений:", draw.physics.jointCount())
```

#### `draw.physics.contacts() -> table`

Возвращает таблицу контактов последнего шага; поля каждого контакта: `a`, `b` (объекты `Body`),
`x`, `y`, `nx`, `ny`, `sensor`.

```lua
for _, c in ipairs(draw.physics.contacts()) do
    print("Контакт:", c.a:id(), c.b:id(), "в точке", c.x, c.y)
end
```

#### `draw.physics.callback([fn]) -> boolean`

Задаёт функцию, которая вызывается при каждом контакте во время `step`.
`draw.physics.callback(nil)` отключает её.

```lua
draw.physics.callback(function(a, b, x, y, nx, ny, sensor)
    if not sensor then print("Столкнулись", a:id(), "и", b:id()) end
end)
-- draw.physics.callback(nil)
```

### Создание тел

Тела принимают таблицу настроек: `mass`, `static = true`, `kinematic = true`, `restitution`
(упругость), `friction`, `color` (имя из палитры), `sensor = true`, `lifetime` и др.

#### `draw.physics.body(spec) -> Body`

Универсальный конструктор: форма задаётся полем `shape`.

```lua
draw.palette("ball", 255, 140, 60)
local b = draw.physics.body({
    shape = "circle", x = 100, y = 60, radius = 14,
    mass = 1, restitution = 0.7, color = "ball",
})
```

#### `draw.physics.circle(x, y, radius[, options]) -> Body`

Круглое тело с центром в `(x, y)`.

```lua
local ball = draw.physics.circle(100, 60, 16, { restitution = 0.6, color = "ball" })
```

#### `draw.physics.box(x, y, width, height[, options]) -> Body`

Прямоугольное тело; `(x, y)` — центр. Алиасы: `rect`, `rectangle`.

```lua
local floor = draw.physics.box(320, 340, 560, 24, { static = true, color = "floor" })
local b2    = draw.physics.rect(100, 100, 30, 30, { static = true })      -- алиас
local b3    = draw.physics.rectangle(200, 100, 30, 30, { static = true }) -- алиас
```

#### `draw.physics.capsule(x, y, radius, height[, options]) -> Body`

Капсула (цилиндр с закруглёнными концами).

```lua
local pill = draw.physics.capsule(200, 80, 10, 40, { color = "ball" })
```

#### `draw.physics.polygon(x, y, points[, options]) -> Body`

Многоугольник; `points` — список `{x, y}` относительно центра. Алиас: `poly`.

```lua
local tri = draw.physics.polygon(300, 100, {{0, -20}, {20, 20}, {-20, 20}}, { color = "ball" })
local p2  = draw.physics.poly(400, 100, {{0, -15}, {15, 15}, {-15, 15}}) -- алиас
```

#### `draw.physics.edge(x1, y1, x2, y2[, options]) -> Body`

Неподвижный отрезок-стенка (или наклонная поверхность). Алиасы: `line`, `segment`.

```lua
draw.physics.edge(0, 300, 640, 330, { static = true })
draw.physics.line(0, 0, 0, 360)             -- алиас: левая стена
draw.physics.segment(640, 0, 640, 360)      -- алиас: правая стена
```

### Функции для работы с телами

Они дублируют методы `Body` (можно писать `draw.physics.applyImpulse(ball, 0, -200)`
или `ball:applyImpulse(0, -200)`).

#### `draw.physics.position(body) -> x, y, angle` / `draw.physics.velocity(body) -> vx, vy, omega`

Читают положение и скорость тела.

```lua
local x, y, angle = draw.physics.position(ball)
local vx, vy, omega = draw.physics.velocity(ball)
```

#### `draw.physics.setPosition(body, x, y[, angle])` / `setVelocity(body, vx, vy[, omega])`

Телепортируют тело или задают его скорость.

```lua
draw.physics.setPosition(ball, 320, 40, 0)
draw.physics.setVelocity(ball, 120, -300, 0)
```

#### `draw.physics.applyForce(body, fx, fy)` / `applyImpulse(body, ix, iy)`

Сила действует до следующего шага, импульс **сразу** меняет скорость.

```lua
draw.physics.applyForce(ball, 0, -500)       -- мягко подталкивать вверх
draw.physics.applyImpulse(ball, 0, -200)     -- прыжок
```

#### `draw.physics.applyTorque(body, torque)` / `applyAngularImpulse(body, impulse)`

Вращают тело: крутящий момент действует до шага, угловой импульс меняет вращение сразу.

```lua
draw.physics.applyTorque(ball, 30)
draw.physics.applyAngularImpulse(ball, 8)
```

#### `draw.physics.applyForceAt(body, fx, fy, px, py)` / `applyImpulseAt(body, ix, iy, px, py)`

Прикладывают силу/импульс не в центр, а в точку `(px, py)` — тело ещё и закрутится.

```lua
local bx, by = ball:position()   -- центр мяча в мире
draw.physics.applyForceAt(ball, 0, -300, bx, by)        -- сила в центр: без закручивания
draw.physics.applyImpulseAt(ball, 0, -150, bx + 5, by)  -- импульс чуть правее центра: закрутится
```

#### `draw.physics.gravityScale(body[, scale]) -> number`

Множитель гравитации для одного тела (`0` — невесомость).

```lua
draw.physics.gravityScale(ball, 0.3)
```

#### `draw.physics.linearDamping(body[, v])` / `angularDamping(body[, v])` / `friction(body[, v])` / `restitution(body[, v])`

Читают или меняют сопротивление движению, вращению, трение и упругость.

```lua
draw.physics.linearDamping(ball, 0.2)
draw.physics.angularDamping(ball, 0.5)
draw.physics.friction(ball, 0.8)
draw.physics.restitution(ball, 0.9)          -- почти упругий мяч
```

#### `draw.physics.sensor(body[, enabled]) -> boolean`

Датчик: фиксирует контакты, но не толкает другие тела.

```lua
draw.physics.sensor(ball, true)
```

#### `draw.physics.charge(body[, v])` / `resistance(body[, v])` / `pole(body[, v])`

Электрический заряд, сопротивление и магнитный полюс тела.

```lua
draw.physics.charge(ball, 80)
draw.physics.resistance(ball, 0.5)
draw.physics.pole(ball, 1)
```

#### `draw.physics.ccd(body[, enabled]) -> boolean`

Включает непрерывную проверку столкновений для очень быстрых тел (чтобы не проскакивали стенки).

```lua
draw.physics.ccd(ball, true)
```

#### `draw.physics.filter(body[, category[, mask]]) -> category, mask`

Задаёт битовые категории столкновений: тело взаимодействует только с теми,
у кого пересекаются `category` и `mask`.

```lua
draw.physics.filter(ball, 2, 1)     -- категория 2, сталкивается с категорией 1
draw.physics.filter(floor, 1, 2)    -- категория 1, сталкивается с категорией 2
```

#### `draw.physics.sleeping(body) -> boolean` / `draw.physics.wake(body) -> boolean`

Проверяет, «спит» ли тело, и будит его.

```lua
if draw.physics.sleeping(ball) then draw.physics.wake(ball) end
```

#### `draw.physics.remove(body) -> boolean`

Удаляет тело из мира.

```lua
draw.physics.remove(ball)
```

### Методы объекта `Body`

Тот же набор действий удобно записывать через двоеточие: `ball:position()` вместо
`draw.physics.position(ball)`.

#### `body:id()`, `body:alive()`, `body:remove()`

Идентификатор, проверка существования и удаление.

```lua
print("id:", ball:id(), "жив:", ball:alive())
ball:remove()
print("после удаления:", ball:alive())
```

#### `body:position()`, `body:velocity()`, `body:setPosition(...)`, `body:setVelocity(...)`

Чтение и запись положения и скорости.

```lua
local x, y, angle = ball:position()
local vx, vy, omega = ball:velocity()
print("Скорость:", vx, vy, "вращение:", omega)
ball:setPosition(x + 10, y)
ball:setVelocity(0, -250, 0)
```

#### `body:applyForce(fx, fy)`, `body:applyImpulse(ix, iy)`, `body:applyTorque(t)`, `body:applyAngularImpulse(i)`, `body:applyForceAt(...)`, `body:applyImpulseAt(...)`

Прикладывают силы и импульсы к телу.

```lua
ball:applyForce(0, -500)                    -- сила до следующего шага
if draw.keypress("space") then ball:applyImpulse(0, -200) end
ball:applyTorque(15)
ball:applyAngularImpulse(8)                 -- вращение изменится сразу
local bx, by = ball:position()
ball:applyForceAt(0, -300, bx, by)          -- сила в центр мяча
ball:applyImpulseAt(0, -100, bx + 5, by)    -- импульс чуть правее центра
```

#### `body:linearDamping([v])`, `body:angularDamping([v])`, `body:friction([v])`, `body:restitution([v])`

Свойства движения и материала; без аргумента возвращают текущее значение.

```lua
ball:linearDamping(0.1)
ball:angularDamping(0.5)
ball:friction(0.7)
print("Упругость:", ball:restitution())
```

#### `body:sensor([bool])`, `body:charge([v])`, `body:resistance([v])`, `body:pole([v])`, `body:ccd([bool])`, `body:gravityScale([scale])`, `body:filter([category[, mask]])`

Настройки датчика, заряда, сопротивления, полюса, CCD, гравитации и фильтров.

```lua
ball:sensor(false)
ball:charge(40)
ball:resistance(0.5)
ball:pole(1)
ball:ccd(true)          -- быстрый мяч не проскочит сквозь стенку
ball:gravityScale(0.5)
ball:filter(2, 1)
```

#### `body:sleeping()`, `body:wake()`, `body:mass()`, `body:weight()`, `body:inertia()`, `body:energy()`

Состояние сна и физические характеристики тела.

```lua
print("Масса:", ball:mass(), "вес:", ball:weight(), "инерция:", ball:inertia())
print("Энергия:", ball:energy())
if ball:sleeping() then ball:wake() end
```

#### `body:containsPoint(x, y) -> boolean`

Проверяет, находится ли точка внутри тела.

```lua
local mx, my = draw.mouseposition()
if ball:containsPoint(mx, my) then print("Попали в мяч!") end
```

#### `body:draw([color])`, `body:sprite([name])`, `body:lifetime([seconds])`

Рисует одно тело, привязывает спрайт (`draw.import.sprite`), задаёт время жизни в секундах.

```lua
ball:draw()                         -- нарисовать только этот мяч
ball:sprite("hero")                 -- рисовать его спрайтом
ball:lifetime(5)                    -- удалится через 5 секунд
```

#### `body:temperature([c])`, `body:thermalConductivity([v])`

Температура в °C и теплопроводность (для тепловой симуляции).

```lua
ball:temperature(120)
print("Т:", ball:temperature(), "проводимость:", ball:thermalConductivity())
```

### Соединения (joints)

Соединение связывает два тела. Доступные типы: `"distance"`, `"spring"`, `"pin"`,
`"prismatic"`, `"pinSlot"`, `"rope"`, `"weld"`, `"motor"`.

#### `draw.physics.joint(kind, a, b[, options]) -> id`

Создаёт соединение и возвращает его `id`. В `options` можно задать `stiffness`, `damping`,
`breakForce` и др. (поддерживаемые поля зависят от типа).

```lua
local a = draw.physics.circle(200, 100, 10, { static = true })
local b = draw.physics.circle(200, 160, 10)
local spring = draw.physics.joint("spring", a, b, { stiffness = 300, damping = 5 })
```

#### Короткие формы: `distance`, `spring`, `pin`, `prismatic`, `pinSlot`, `rope`, `weld`, `motor`

То же, что `joint("<имя>", a, b, opts)`.

```lua
local r  = draw.physics.rope(a, b, { stiffness = 1 })       -- верёвка
local p  = draw.physics.pin(a, b)                           -- шарнир
local w  = draw.physics.weld(a, b)                          -- жёсткая сварка
local d  = draw.physics.distance(a, b, { stiffness = 0.5 }) -- пружинная связь
local m  = draw.physics.motor(a, b)                         -- мотор
local pr = draw.physics.prismatic(a, b, { axis = "y" })     -- направляющая по оси y
local ps = draw.physics.pinSlot(a, b)                       -- паз со штифтом
local s2 = draw.physics.spring(a, b, { stiffness = 200 })   -- пружина
```

#### `draw.physics.jointRemove(id) -> boolean`

Удаляет соединение по `id`.

```lua
draw.physics.jointRemove(spring)
```

### Запросы к миру (поиск тел и лучи)

#### `draw.physics.queryPoint(x, y[, category[, mask]]) -> table`

Возвращает список тел, содержащих точку `(x, y)`.

```lua
local hits = draw.physics.queryPoint(320, 180)
for _, body in ipairs(hits) do print("Тут тело:", body:id()) end
```

#### `draw.physics.queryCircle(x, y, radius[, category[, mask]]) -> table`

Находит тела в круге заданного радиуса.

```lua
for _, body in ipairs(draw.physics.queryCircle(320, 180, 60)) do
    print("В радиусе 60:", body:id())
end
```

#### `draw.physics.queryBox(x, y, width, height[, angle[, category[, mask]]]) -> table`

Находит тела в прямоугольной области с центром `(x, y)`.

```lua
for _, body in ipairs(draw.physics.queryBox(320, 180, 100, 60)) do
    print("В области:", body:id())
end
```

#### `draw.physics.raycast(x1, y1, x2, y2[, category[, mask]]) -> Body, x, y, nx, ny, t`

Пускает луч из `(x1, y1)` в `(x2, y2)` и возвращает **первое** попавшееся тело
и данные точки удара; `nil`, если ничего нет.

```lua
local hit, hx, hy, nx, ny = draw.physics.raycast(100, 100, 500, 100)
if hit then print("Попали в тело", hit:id(), "в точке", hx, hy) end
```

#### `draw.physics.raycastAll(x1, y1, x2, y2[, category[, mask]]) -> table`

Возвращает **все** пересечения луча в порядке от начала.

```lua
for _, hit in ipairs(draw.physics.raycastAll(0, 180, 640, 180)) do
    print("Пересечение:", hit.body:id(), hit.x, hit.y)
end
```

#### `draw.physics.raycastReflect(x, y, dx, dy, length, bounces[, category[, mask]]) -> table`

Пускает луч с отражениями от стен (например, для лазера); `bounces` — число отскоков.

```lua
local path = draw.physics.raycastReflect(80, 80, 1, 0.4, 600, 3)
for i = 1, #path - 1 do
    draw.line(path[i].x, path[i].y, path[i + 1].x, path[i + 1].y, {255, 60, 60}, 2)
end
```

### Поля сил

Поле действует на все динамические тела в своей области. `kind`: `"magnet"`, `"vortex"`,
`"wind"`, `"drag"`, `"buoyancy"`, `"electric"`, `"magnetic"`, `"heat"`, `"custom"`.

#### `draw.physics.field(spec) -> Field`

Создаёт поле и возвращает объект `Field`. Параметры: `kind`, `x`, `y`, `radius` (или
`shape = "box"`, `width`, `height`), `strength`, `falloff`, `direction`, `maxForce`.

```lua
local wind = draw.physics.field({
    kind = "wind", x = 320, y = 180, radius = 300,
    strength = 400, direction = 0,          -- дует вправо
})
```

#### `field:id()`, `field:alive()`, `field:position()`, `field:setPosition(...)`, `field:strength([v])`, `field:enabled([bool])`, `field:remove()`

Управление созданным полем.

```lua
print("Поле:", wind:id(), wind:alive())
local fx, fy = wind:position()
wind:setPosition(fx + 50, fy)
wind:strength(-400)          -- направление силы изменилось
wind:enabled(false)
wind:remove()
```

#### `draw.physics.fieldRemove(Field | id) -> boolean`, `fieldCount()`, `fieldClear()`

Удаление одного поля, количество полей, удаление всех полей.

```lua
print("Полей:", draw.physics.fieldCount())
draw.physics.fieldRemove(wind)
draw.physics.fieldClear()
```

### Электричество, магнетизм и тепло

#### `draw.physics.breakdown([value]) -> value`

Порог пробоя воздуха для электрических дуг (по умолчанию `500`).

```lua
draw.physics.breakdown(400)
```

#### `draw.physics.arcs() -> table`

Дуги последнего шага: поля `a`, `b`, `x1`, `y1`, `x2`, `y2`, `current`, `voltage`, `resistance`.

```lua
draw.physics.step(dt)
for _, arc in ipairs(draw.physics.arcs()) do
    print("Ток:", arc.current, "напряжение:", arc.voltage)
end
```

#### `draw.physics.drawArcs([color])`

Рисует дуги последнего шага.

```lua
draw.physics.drawArcs({120, 220, 255})
```

### Порошки и жидкости

Системы частиц не являются отдельными твёрдыми телами, но взаимодействуют с миром.
`kind = "powder"` образует насыпи (песок), `kind = "fluid"` течёт и разливается (вода).

#### `draw.physics.particles(spec) -> Particles`, `powder(spec)`, `fluid(spec)`

Создают систему частиц. `spec`: `x`, `y`, `count`, `radius`, `spacing`, `color`, `viscosity`,
`friction`, `cohesion`, `gravityScale` и др.

```lua
local sand = draw.physics.powder({
    x = 320, y = 80, count = 300, radius = 2, spacing = 4.2,
    friction = 0.75, color = { 210, 180, 120 },
})
local water = draw.physics.fluid({
    x = 100, y = 60, count = 200, radius = 2.5, spacing = 5,
    viscosity = 0.3, color = { 90, 165, 255 },
})
local generic = draw.physics.particles({ kind = "powder", x = 200, y = 60, count = 50 })
```

#### `draw.physics.particlesCount()`, `particleSystemCount()`, `particleSystems()`

Число частиц, число систем и список систем.

```lua
print("Частиц:", draw.physics.particlesCount(), "систем:", draw.physics.particleSystemCount())
for _, sys in ipairs(draw.physics.particleSystems()) do print("Система", sys:id()) end
```

#### `draw.physics.particlesRemove(Particles | id)`, `particlesClear()`

Удаляет одну систему или все частицы всех систем.

```lua
draw.physics.particlesRemove(generic)
-- draw.physics.particlesClear()
```

#### `draw.physics.drawParticles([color])`

Рисует системы частиц отдельно от твёрдых тел.

```lua
draw.physics.drawParticles()
```

#### `draw.physics.material(name[, overrides]) -> spec` и `defaults([spec]) -> spec`

Готовые пресеты материалов: `"water"`, `"ice"`, `"steam"`, `"sand"`, `"lava"`, `"oil"`,
`"gunpowder"`, `"mud"`, `"fire"`, `"smoke"`, `"metal"`. `defaults` задаёт поля по умолчанию
для будущих систем.

```lua
draw.physics.defaults({ gravityScale = 1.0 })
local lavaSpec = draw.physics.material("lava", { count = 100, x = 320, y = 60 })
local lava = draw.physics.particles(lavaSpec)
```

#### `draw.physics.model({ fn | force, ... }) -> id` / `modelRemove(id)`

Задаёт пользовательское правило взаимодействия частиц (кастомная физика) и удаляет его.

```lua
local modelId = draw.physics.model({
    fn = function(x, y, vx, vy, temp, weight)
        return 0, -10        -- fx, fy: слабая подъёмная сила
    end,
    category = 1, mask = 1,
})
-- draw.physics.modelRemove(modelId)
```

#### Методы `Particles`

Объект, возвращённый `powder`/`fluid`/`particles`. Методы чтения/записи без аргумента
возвращают текущее значение.

```lua
print("id:", sand:id(), "жива:", sand:alive(), "частиц:", sand:count(), "тип:", sand:kind())
sand:emit(40, 320, 40)                   -- count[, x, y, vx, vy]
local px, py, vx, vy, mass = sand:particle(1)   -- индекс с 1
sand:setParticle(1, 300, 90, 0, 0)       -- переместить частицу
sand:radius(2.5)
sand:viscosity(0.4)
sand:fluidity(0.5)
sand:friction(0.8)
sand:cohesion(5)
sand:gravityScale(1.2)
sand:pressure(20)
sand:damping(0.1)
sand:coupling(0.8)
sand:restitution(0.2)
sand:collision(true)
sand:charge(10)
sand:pole(1)
sand:filter(2, 1)
sand:maxVelocity(300)
sand:color({ 230, 190, 120 })
sand:metaballs(true)
sand:temperature(150)
sand:ambient(20)
sand:cooling(0.01)
sand:conduction(0.1)
sand:freeze(0)
sand:boil(100)
sand:density(1.5)
sand:ignition(300)
sand:burnHeat(40)
print("Температура:", sand:heat(1), "фаза:", sand:phase(1),
      "влажность:", sand:wetness(1), "горит:", sand:burning(1))
print("Рядом:", sand:nearest(320, 100))
print("В круге:", #sand:queryCircle(320, 100, 30))
sand:clear()                  -- удалить все частицы системы
sand:remove()                 -- удалить всю систему
```

### Мягкие тела (верёвки, ткань, резина)

#### `draw.physics.softBody(spec[, color]) -> SoftBody`

Создаёт деформируемое тело: `kind` — `"rope"`, `"disk"`, `"grid"` или `"polygon"`,
`pinned` — `"start"`, `"end"`, `"both"`, `true` или список индексов.

```lua
local rope = draw.physics.softBody({
    kind = "rope", x1 = 320, y1 = 40, x2 = 320, y2 = 260,
    segments = 24, pinned = "start", stiffness = 80,
}, { 220, 180, 120 })

local cloth = draw.physics.softBody({
    kind = "grid", x = 120, y = 80, width = 120, height = 90,
    nx = 10, ny = 8, pinned = "start", color = { 120, 200, 255 },
})
```

#### `draw.physics.softBodyCount()`, `softBodies()`, `softBodyRemove(SoftBody | id)`

Количество, список и удаление мягких тел.

```lua
print("Мягких тел:", draw.physics.softBodyCount())
for _, sb in ipairs(draw.physics.softBodies()) do print("Мягкое тело", sb:id()) end
draw.physics.softBodyRemove(rope)
```

#### Методы `SoftBody`

```lua
print("id:", cloth:id(), "живо:", cloth:alive())
local cx, cy = cloth:center()                 -- центр масс
print("Частиц:", cloth:particleCount())
local x1, y1 = cloth:particle(1)              -- индекс с 1
cloth:setParticle(1, x1 + 20, y1)             -- потянуть частицу
local volume, rest = cloth:volume()
cloth:volumeFactor(1.1)
cloth:wake()
```

### Отладка, границы и служебные команды

#### `draw.physics.explode(x, y, radius, power[, heat[, color]]) -> affected`

Взрыв: толкает тела и частицы в радиусе `radius`, опционально нагревает и окрашивает.

```lua
if draw.keypress("space") then draw.physics.explode(320, 180, 120, 500, 100) end
```

#### `draw.physics.debug({ velocities, grid, heat }) -> boolean`

Показывает отладочные векторы скорости, сетку и температуру.

```lua
draw.physics.debug({ velocities = true, grid = false, heat = true })
```

#### `draw.physics.bounds([minX, minY, maxX, maxY[, remove]])`

Задаёт границы мира; `remove = true` (по умолчанию) удаляет вылетевшие за границы тела
и частицы. `draw.physics.bounds(false)` сбрасывает границы.

```lua
draw.physics.bounds(0, 0, 640, 360, true)
-- draw.physics.bounds(false)
```

#### `draw.physics.limits([bodies, particles, effects] | {bodies, particles, effects})`

Ограничивает максимальное число тел, частиц и эффектов; возвращает текущие лимиты.

```lua
draw.physics.limits(500, 20000, 200)
local maxBodies = draw.physics.limits()
```

#### `draw.physics.sleeping([enabled]) -> enabled`

Включает/выключает автосон неподвижных тел (экономит CPU).

```lua
draw.physics.sleeping(true)
```

#### `draw.physics.stats() -> table`

Сводка по миру: тела, соединения, частицы, контакты и др.

```lua
local s = draw.physics.stats()
print("Тел:", s.bodies, "контактов:", s.contacts)
```

#### `draw.physics.gc() -> systems, particles, effects`

Принудительная очистка мёртвых систем, частиц и эффектов.

```lua
local sys, parts, fx = draw.physics.gc()
```

#### `draw.physics.prune() -> particles`

Удаляет «лишние» частицы сверх лимита.

```lua
print("Удалено частиц:", draw.physics.prune())
```

#### `draw.physics.effectsClear() -> boolean`

Очищает временные эффекты (взрывы, дуги, следы).

```lua
draw.physics.effectsClear()
```

## 18. Справка и старые имена

### `draw.help([command])`

Показывает справку **прямо из программы**. Без аргумента печатает обзор всех команд
и возвращает `nil`; с именем возвращает строку (её нужно напечатать через `print`).

```lua
draw.help()                          -- напечатать обзор всех команд
print(draw.help("pixel"))            -- сигнатура одной команды
print(draw.help("physics"))          -- справка по модулю
-- другие модули: "fill", "line", "new", "import", "term", "shader",
--                "audio", "canvas", "particle", "tween", "tilemap"
```

### Старые (deprecated) имена

Раньше часть команд называлась иначе. Они всё ещё работают, но в новых программах
лучше использовать верхнюю колонку:

| Было (старое имя) | Стало (рекомендуется) | Пример |
|---|---|---|
| `draw.setCanvas(id)` | `draw.canvas.set(id)` | `draw.canvas.set(layer)` |
| `draw.canvasClear(c)` | `draw.canvas.clear(c)` | `draw.canvas.clear({0, 0, 0, 0})` |
| `draw.canvasSize(id)` | `draw.canvas.size(id)` | `local w, h = draw.canvas.size(layer)` |
| `draw.canvasRemove(id)` | `draw.canvas.remove(id)` | `draw.canvas.remove(layer)` |
| `draw.canvasCount()` | `draw.canvas.count()` | `print(draw.canvas.count())` |
| `draw.canvasDraw(id, x, y)` | `draw.canvas.draw(id, x, y)` | `draw.canvas.draw(layer, 10, 10)` |
| `draw.emit(...)` | `draw.particle.emit(...)` | `draw.particle.emit(100, 100, 10, 60, 0.5, {255, 200, 0})` |
| `draw.particleUpdate(dt)` | `draw.particle.update(dt)` | `draw.particle.update(dt)` |
| `draw.particleDraw()` | `draw.particle.draw()` | `draw.particle.draw()` |
| `draw.particleClear()` | `draw.particle.clear()` | `draw.particle.clear()` |
| `draw.particleCount()` | `draw.particle.count()` | `print(draw.particle.count())` |
| `draw.tweenValue(id)` | `draw.tween.value(id)` | `local v, done = draw.tween.value(id)` |
| `draw.tweenUpdate(dt)` | `draw.tween.update(dt)` | `draw.tween.update(dt)` |
| `draw.tweenRemove(id)` | `draw.tween.remove(id)` | `draw.tween.remove(id)` |
| `draw.tweenClear()` | `draw.tween.clear()` | `draw.tween.clear()` |
| `draw.tweenCount()` | `draw.tween.count()` | `print(draw.tween.count())` |
| `draw.drawTileMap(name)` | `draw.tilemap.draw(name)` | `draw.tilemap.draw("level")` |
| `draw.tilemapRemove(name)` | `draw.tilemap.remove(name)` | `draw.tilemap.remove("level")` |
| `draw.tilemapCount()` | `draw.tilemap.count()` | `print(draw.tilemap.count())` |
| `draw.shaderParam(n, u, v)` | `draw.shader.param(n, u, v)` | `draw.shader.param("fade", "amount", 0.5)` |
| `draw.setShader(n)` | `draw.shader.use(n)` | `draw.shader.use("dim")` |
| `draw.postFx(n)` | `draw.shader.postFx(n)` | `draw.shader.postFx("dim")` |
| `draw.physicsworld(0, 900)` | `draw.physics.world(0, 900)` | `draw.physics.world(0, 900)` |
| `draw.physicsstep(dt)` | `draw.physics.step(dt)` | `draw.physics.step(dt)` |
| `draw.physicsbody(spec)` | `draw.physics.body(spec)` | `local b = draw.physics.body({shape = "circle", radius = 10})` |
| `draw.playsample(name)` | `draw.audio.playSample(name)` | `draw.audio.playSample("hit", 200)` |
| `draw.musicvolume(120)` | `draw.audio.musicVolume(120)` | `draw.audio.musicVolume(120)` |
| `draw.termclear(c)` | `draw.term.clear(c)` | `draw.term.clear({0, 0, 0})` |
| `draw.termgradient(...)` | `draw.term.gradient(...)` | `draw.term.gradient(2, 2, 10, 3, "red", "blue")` |
| `draw.ttftext(...)` | `draw.ttfText(...)` | `draw.ttfText(10, 10, "ui", "Привет")` |
| `draw.saveimage(path)` | `draw.saveImage(path)` | `draw.saveImage("screen.png")` |

Полная таблица миграции — в [полном справочнике](reference.md#старые-имена-и-миграция).

## 19. Алфавитный указатель команд

Нажмите на имя, чтобы перейти к описанию и готовому примеру.

### Команды `draw.*`

| Команда | Пример |
|---|---|
| `draw.alpha` | [перейти →](#drawalphavalue---number) |
| `draw.animation` | [перейти →](#drawanimationname-frames-fps---animation) |
| `draw.arc` | [перейти →](#drawarcx-y-radius-startangle-endangle-color-width) |
| `draw.audio.channelPan` | [перейти →](#drawaudiochannelpanchannel-pan---number) |
| `draw.audio.channelVolume` | [перейти →](#drawaudiochannelvolumechannel-volume---number) |
| `draw.audio.listener` | [перейти →](#drawaudiolistenerx-y-spread---x-y-spread) |
| `draw.audio.masterVolume` | [перейти →](#drawaudiomastervolumevolume---number) |
| `draw.audio.mixerCount` | [перейти →](#drawaudiomixercount---number) |
| `draw.audio.mixerRemove` | [перейти →](#drawaudiomixerremovename---boolean) |
| `draw.audio.musicPause` | [перейти →](#drawaudiomusicpausepaused---boolean) |
| `draw.audio.musicPlaying` | [перейти →](#drawaudiomusicplaying---boolean) |
| `draw.audio.musicVolume` | [перейти →](#drawaudiomusicvolumevolume---number) |
| `draw.audio.playMusic` | [перейти →](#drawaudioplaymusicname-loops-volume) |
| `draw.audio.playSample` | [перейти →](#drawaudioplaysamplename-volume-loops-x-y-pan---channel) |
| `draw.audio.stopChannel` | [перейти →](#drawaudiostopchannelchannel) |
| `draw.audio.stopMusic` | [перейти →](#drawaudiostopmusic) |
| `draw.autoClick` | [перейти →](#drawautoclickname-opts---boolean--nil) |
| `draw.autoClickClear` | [перейти →](#drawautoclickclear---true) |
| `draw.camera` | [перейти →](#drawcamerax-y---x-y) |
| `draw.canvas.clear` | [перейти →](#drawcanvasclearcolor) |
| `draw.canvas.count` | [перейти →](#drawcanvascount---number) |
| `draw.canvas.create` | [перейти →](#drawcanvascreatewidth-height-color---id) |
| `draw.canvas.draw` | [перейти →](#drawcanvasdrawid-x-y-scale-angle-flip-tint-pivot-alpha) |
| `draw.canvas.remove` | [перейти →](#drawcanvasremoveid---boolean) |
| `draw.canvas.set` | [перейти →](#drawcanvassetid---previous) |
| `draw.canvas.size` | [перейти →](#drawcanvassizeid---width-height) |
| `draw.circle` | [перейти →](#drawcirclex-y-radius-color--drawfillcircle) |
| `draw.clear` | [перейти →](#drawclearcolor) |
| `draw.close` | [перейти →](#drawclose---boolean) |
| `draw.collision` | [перейти →](#drawcollisiona-b---boolean) |
| `draw.contactangle` | [перейти →](#drawcontactanglea-b-old_b---angle-x-y--nil) |
| `draw.cursor` | [перейти →](#drawcursorname---string) |
| `draw.delta` | [перейти →](#drawdelta---number) |
| `draw.draw` | [перейти →](#drawdrawobject--objects--massive-selection---count) |
| `draw.ellipse` | [перейти →](#drawellipsex-y-radiusx-radiusy-color--drawfillellipse) |
| `draw.emit` | [перейти →](#старые-имена-частиц-drawemit-drawparticleupdate-drawparticledraw-drawparticleclear-drawparticlecount-drawparticle) |
| `draw.eventLimit` | [перейти →](#draweventlimitlimit---number) |
| `draw.events` | [перейти →](#drawevents---table) |
| `draw.exists` | [перейти →](#drawexistspath---boolean) |
| `draw.fill.circle` | [перейти →](#drawcirclex-y-radius-color--drawfillcircle) |
| `draw.fill.ellipse` | [перейти →](#drawellipsex-y-radiusx-radiusy-color--drawfillellipse) |
| `draw.fill.gradient` | [перейти →](#drawgradientx-y-width-height-color1-color2-mode--drawfillgradient) |
| `draw.fill.polygon` | [перейти →](#drawpolygonpoints-color--drawfillpolygon) |
| `draw.fill.rect` | [перейти →](#drawrectx-y-width-height-color-angle--drawfillrect) |
| `draw.fill.roundRect` | [перейти →](#drawroundrectx-y-width-height-radius-color-angle--drawfillroundrect) |
| `draw.fill.triangle` | [перейти →](#drawtrianglex1-y1-x2-y2-x3-y3-color--drawfilltriangle) |
| `draw.fps` | [перейти →](#drawfps---number) |
| `draw.frameMs` | [перейти →](#drawframems---number) |
| `draw.frames` | [перейти →](#drawframesname-path-opts---index-count-fps) |
| `draw.fullscreen` | [перейти →](#drawfullscreenenabled---boolean) |
| `draw.gamepadbutton` | [перейти →](#drawgamepadbuttonname-index---boolean) |
| `draw.gamepadcount` | [перейти →](#drawgamepadcount---number) |
| `draw.gamepadname` | [перейти →](#drawgamepadnameindex---string--nil) |
| `draw.gamepadpress` | [перейти →](#drawgamepadpressname-index---boolean) |
| `draw.gamepadrumble` | [перейти →](#drawgamepadrumbleleft-right-ms-index---boolean) |
| `draw.gamepadstick` | [перейти →](#drawgamepadstickname-index---number) |
| `draw.getpixel` | [перейти →](#drawgetpixelx-y---r-g-b-a--nil) |
| `draw.gradient` | [перейти →](#drawgradientx-y-width-height-color1-color2-mode--drawfillgradient) |
| `draw.height` | [перейти →](#drawwidth---number-и-drawheight---number) |
| `draw.help` | [перейти →](#drawhelpcommand) |
| `draw.ime` | [перейти →](#drawimeenabled---boolean) |
| `draw.import.audio` | [перейти →](#drawimportaudioname-path-opts---sound) |
| `draw.import.font` | [перейти →](#drawimportfontname-path-opts) |
| `draw.import.gif` | [перейти →](#drawimportgifname-path-opts---index-count-fps) |
| `draw.import.image` | [перейти →](#drawimportimagename-path-opts---index) |
| `draw.import.melody` | [перейти →](#drawimportmelodyname-notes---number) |
| `draw.import.midi` | [перейти →](#drawimportmidiname-path---index-speed) |
| `draw.import.sprite` | [перейти →](#drawimportspritename-rows-palette---index) |
| `draw.import.tilemap` | [перейти →](#drawimporttilemapname-opts---index) |
| `draw.import.ttf` | [перейти →](#drawimportttfname-path-opts) |
| `draw.interval` | [перейти →](#drawintervalseconds-name---id) |
| `draw.key` | [перейти →](#drawkeyname---boolean) |
| `draw.keypress` | [перейти →](#drawkeypressname---boolean) |
| `draw.lastkey` | [перейти →](#drawlastkey---string--nil) |
| `draw.line` | [перейти →](#drawlinex1-y1-x2-y2-color-width--drawlinesegment) |
| `draw.line.arc` | [перейти →](#drawlinearcx-y-radius-startangle-endangle-color-linewidth) |
| `draw.line.circle` | [перейти →](#drawlinecirclex-y-radius-color-linewidth) |
| `draw.line.ellipse` | [перейти →](#drawlineellipsex-y-radiusx-radiusy-color-linewidth) |
| `draw.line.polygon` | [перейти →](#drawlinepolygonpoints-color-linewidth) |
| `draw.line.rect` | [перейти →](#drawlinerectx-y-width-height-color-linewidth-angle) |
| `draw.line.roundRect` | [перейти →](#drawlineroundrectx-y-width-height-radius-color-linewidth-angle) |
| `draw.line.segment` | [перейти →](#drawlinex1-y1-x2-y2-color-width--drawlinesegment) |
| `draw.line.triangle` | [перейти →](#drawlinetrianglex1-y1-x2-y2-x3-y3-color-linewidth) |
| `draw.listDir` | [перейти →](#drawlistdirpath---table) |
| `draw.massive` | [перейти →](#drawmassivename--object----massive) |
| `draw.mouse` | [перейти →](#drawmouse---dx-dy) |
| `draw.mousebutton` | [перейти →](#drawmousebutton---string--nil) |
| `draw.mouseposition` | [перейти →](#drawmousepositionaxis---x-y--number) |
| `draw.mousepress` | [перейти →](#drawmousepressbutton---boolean) |
| `draw.new.fill.gradient` | [перейти →](#drawnewfillrect--drawnewfillgradient) |
| `draw.new.fill.rect` | [перейти →](#drawnewfillrect--drawnewfillgradient) |
| `draw.new.line` | [перейти →](#drawnewline-и-drawnewsegment) |
| `draw.new.segment` | [перейти →](#drawnewline-и-drawnewsegment) |
| `draw.new.sprite` | [перейти →](#drawnewtext-и-drawnewsprite) |
| `draw.new.text` | [перейти →](#drawnewtext-и-drawnewsprite) |
| `draw.open` | [перейти →](#drawopenwidth-height---boolean) |
| `draw.overlay` | [перейти →](#drawoverlayenabled---boolean) |
| `draw.palette` | [перейти →](#drawpalettename_or_index-r-g-b-a---index) |
| `draw.particle` | [перейти →](#старые-имена-частиц-drawemit-drawparticleupdate-drawparticledraw-drawparticleclear-drawparticlecount-drawparticle) |
| `draw.particle.add` | [перейти →](#drawparticleaddx-y-vx-vy-life-color-size-gravity-drag---id) |
| `draw.particle.clear` | [перейти →](#drawparticleclear---boolean) |
| `draw.particle.count` | [перейти →](#drawparticlecount---number) |
| `draw.particle.draw` | [перейти →](#drawparticledraw) |
| `draw.particle.emit` | [перейти →](#drawparticleemitx-y-count-speed-life-color-size-angle-spread-gravity-drag---count) |
| `draw.particle.update` | [перейти →](#drawparticleupdatedt---count) |
| `draw.particleClear` | [перейти →](#старые-имена-частиц-drawemit-drawparticleupdate-drawparticledraw-drawparticleclear-drawparticlecount-drawparticle) |
| `draw.particleCount` | [перейти →](#старые-имена-частиц-drawemit-drawparticleupdate-drawparticledraw-drawparticleclear-drawparticlecount-drawparticle) |
| `draw.particleDraw` | [перейти →](#старые-имена-частиц-drawemit-drawparticleupdate-drawparticledraw-drawparticleclear-drawparticlecount-drawparticle) |
| `draw.particleUpdate` | [перейти →](#старые-имена-частиц-drawemit-drawparticleupdate-drawparticledraw-drawparticleclear-drawparticlecount-drawparticle) |
| `draw.physics.applyForce` | [перейти →](#drawphysicsapplyforcebody-fx-fy--applyimpulsebody-ix-iy) |
| `draw.physics.applyForceAt` | [перейти →](#drawphysicsapplyforceatbody-fx-fy-px-py--applyimpulseatbody-ix-iy-px-py) |
| `draw.physics.applyTorque` | [перейти →](#drawphysicsapplytorquebody-torque--applyangularimpulsebody-impulse) |
| `draw.physics.arcs` | [перейти →](#drawphysicsarcs---table) |
| `draw.physics.body` | [перейти →](#drawphysicsbodyspec---body) |
| `draw.physics.bodyCount` | [перейти →](#drawphysicsbodycount---number-и-drawphysicsjointcount---number) |
| `draw.physics.bounds` | [перейти →](#drawphysicsboundsminx-miny-maxx-maxy-remove) |
| `draw.physics.box` | [перейти →](#drawphysicsboxx-y-width-height-options---body) |
| `draw.physics.breakdown` | [перейти →](#drawphysicsbreakdownvalue---value) |
| `draw.physics.callback` | [перейти →](#drawphysicscallbackfn---boolean) |
| `draw.physics.capsule` | [перейти →](#drawphysicscapsulex-y-radius-height-options---body) |
| `draw.physics.ccd` | [перейти →](#drawphysicsccdbody-enabled---boolean) |
| `draw.physics.charge` | [перейти →](#drawphysicschargebody-v--resistancebody-v--polebody-v) |
| `draw.physics.circle` | [перейти →](#drawphysicscirclex-y-radius-options---body) |
| `draw.physics.clear` | [перейти →](#drawphysicsclear---boolean) |
| `draw.physics.contactEvents` | [перейти →](#drawphysicscontactevents---table) |
| `draw.physics.contacts` | [перейти →](#drawphysicscontacts---table) |
| `draw.physics.debug` | [перейти →](#drawphysicsdebug-velocities-grid-heat-bounds-aabb-joints-contacts----boolean) |
| `draw.physics.defer` | [перейти →](#drawphysicsdeferfn---boolean) |
| `draw.physics.draw` | [перейти →](#drawphysicsdrawcolor) |
| `draw.physics.drawArcs` | [перейти →](#drawphysicsdrawarcscolor) |
| `draw.physics.drawParticles` | [перейти →](#drawphysicsdrawparticlescolor) |
| `draw.physics.edge` | [перейти →](#drawphysicsedgex1-y1-x2-y2-options---body) |
| `draw.physics.effectsClear` | [перейти →](#drawphysicseffectsclear---boolean) |
| `draw.physics.explode` | [перейти →](#drawphysicsexplodex-y-radius-power-heat-color---affected) |
| `draw.physics.field` | [перейти →](#drawphysicsfieldspec---field) |
| `draw.physics.fieldRemove` | [перейти →](#drawphysicsfieldremovefield--id---boolean-fieldcount-fieldclear) |
| `draw.physics.filter` | [перейти →](#drawphysicsfilterbody-category-mask---category-mask) |
| `draw.physics.fixedStep` | [перейти →](#drawphysicsfixedstepsecondsfalse---secondsnil) |
| `draw.physics.gc` | [перейти →](#drawphysicsgc---systems-particles-effects) |
| `draw.physics.gravity` | [перейти →](#drawphysicsworldgx-gy---gx-gy--drawphysicsgravity) |
| `draw.physics.gravityScale` | [перейти →](#drawphysicsgravityscalebody-scale---number) |
| `draw.physics.joint` | [перейти →](#drawphysicsjointkind-a-b-options---id) |
| `draw.physics.jointCount` | [перейти →](#drawphysicsbodycount---number-и-drawphysicsjointcount---number) |
| `draw.physics.jointRemove` | [перейти →](#drawphysicsjointremoveid---boolean) |
| `draw.physics.layer` | [перейти →](#drawphysicslayername-slot---mask) |
| `draw.physics.limits` | [перейти →](#drawphysicslimitsbodies-particles-effects--bodies-particles-effects) |
| `draw.physics.linearDamping` | [перейти →](#drawphysicslineardampingbody-v--angulardampingbody-v--frictionbody-v--restitutionbody-v) |
| `draw.physics.load` | [перейти →](#drawphysicsloadsnapshot---boolean) |
| `draw.physics.material` | [перейти →](#drawphysicsmaterialname-overrides---spec-и-defaultsspec---spec) |
| `draw.physics.model` | [перейти →](#drawphysicsmodel-fn--force-----id--modelremoveid) |
| `draw.physics.onContactEnd` | [перейти →](#drawphysicsoncontactendfn---boolean) |
| `draw.physics.onContactStart` | [перейти →](#drawphysicsoncontactstartfn---boolean) |
| `draw.physics.onSensor` | [перейти →](#drawphysicsonsensorfn---boolean) |
| `draw.physics.overlap` | [перейти →](#drawphysicsoverlapshape-x-y-cat-maskfilter---table) |
| `draw.physics.particles` | [перейти →](#drawphysicsparticlesspec---particles-powderspec-fluidspec) |
| `draw.physics.particlesCount` | [перейти →](#drawphysicsparticlescount-particlesystemcount-particlesystems) |
| `draw.physics.particlesRemove` | [перейти →](#drawphysicsparticlesremoveparticles--id-particlesclear) |
| `draw.physics.pause` | [перейти →](#drawphysicspausebool---boolean) |
| `draw.physics.polygon` | [перейти →](#drawphysicspolygonx-y-points-options---body) |
| `draw.physics.position` | [перейти →](#drawphysicspositionbody---x-y-angle--drawphysicsvelocitybody---vx-vy-omega) |
| `draw.physics.prune` | [перейти →](#drawphysicsprune---particles) |
| `draw.physics.queryBox` | [перейти →](#drawphysicsqueryboxx-y-width-height-angle-category-mask---table) |
| `draw.physics.queryCircle` | [перейти →](#drawphysicsquerycirclex-y-radius-category-mask---table) |
| `draw.physics.queryPoint` | [перейти →](#drawphysicsquerypointx-y-category-mask---table) |
| `draw.physics.raycast` | [перейти →](#drawphysicsraycastx1-y1-x2-y2-category-mask---body-x-y-nx-ny-t) |
| `draw.physics.raycastAll` | [перейти →](#drawphysicsraycastallx1-y1-x2-y2-category-mask---table) |
| `draw.physics.raycastReflect` | [перейти →](#drawphysicsraycastreflectx-y-dx-dy-length-bounces-category-mask---table) |
| `draw.physics.remove` | [перейти →](#drawphysicsremovebody---boolean) |
| `draw.physics.save` | [перейти →](#drawphysicssave---snapshot) |
| `draw.physics.sensor` | [перейти →](#drawphysicssensorbody-enabled---boolean) |
| `draw.physics.setPosition` | [перейти →](#drawphysicssetpositionbody-x-y-angle--setvelocitybody-vx-vy-omega) |
| `draw.physics.shapeCast` | [перейти →](#drawphysicsshapecastshape-x1-y1-x2-y2-cat-maskfilter---hitnil) |
| `draw.physics.sleeping` | [перейти →](#drawphysicssleepingbody---boolean--drawphysicswakebody---boolean) |
| `draw.physics.softBody` | [перейти →](#drawphysicssoftbodyspec-color---softbody) |
| `draw.physics.softBodyCount` | [перейти →](#drawphysicssoftbodycount-softbodies-softbodyremovesoftbody--id) |
| `draw.physics.stats` | [перейти →](#drawphysicsstats---table) |
| `draw.physics.step` | [перейти →](#drawphysicsstepdt---contacts) |
| `draw.physics.substeps` | [перейти →](#drawphysicssubstepscount---count) |
| `draw.physics.timeScale` | [перейти →](#drawphysicstimescalescale---number) |
| `draw.physics.update` | [перейти →](#drawphysicsupdatedt---contacts) |
| `draw.physics.velocity` | [перейти →](#drawphysicspositionbody---x-y-angle--drawphysicsvelocitybody---vx-vy-omega) |
| `draw.physics.wake` | [перейти →](#drawphysicssleepingbody---boolean--drawphysicswakebody---boolean) |
| `draw.physics.world` | [перейти →](#drawphysicsworldgx-gy---gx-gy--drawphysicsgravity) |
| `draw.pixel` | [перейти →](#drawpixelx-y-color) |
| `draw.play` | [перейти →](#drawplayname-volume-speed-wave---boolean) |
| `draw.pollEvent` | [перейти →](#drawpollevent---event--nil) |
| `draw.polygon` | [перейти →](#drawpolygonpoints-color--drawfillpolygon) |
| `draw.present` | [перейти →](#drawpresent---boolean) |
| `draw.readFile` | [перейти →](#drawreadfilepath---string--nil) |
| `draw.rect` | [перейти →](#drawrectx-y-width-height-color-angle--drawfillrect) |
| `draw.resizable` | [перейти →](#drawresizableenabled---boolean) |
| `draw.resize` | [перейти →](#drawresizewidth-height---boolean) |
| `draw.roundRect` | [перейти →](#drawroundrectx-y-width-height-radius-color-angle--drawfillroundrect) |
| `draw.saveImage` | [перейти →](#drawsaveimagepath-source---boolean) |
| `draw.screenToWorld` | [перейти →](#drawscreentoworldx-y---worldx-worldy) |
| `draw.shader.count` | [перейти →](#drawshadercount---number) |
| `draw.shader.get` | [перейти →](#drawshadergetname---shader--nil) |
| `draw.shader.new` | [перейти →](#drawshadernewname-source_or_spec---shader) |
| `draw.shader.param` | [перейти →](#drawshaderparamname-uniform-x-y-z-w) |
| `draw.shader.params` | [перейти →](#drawshaderparamsname-table) |
| `draw.shader.postFx` | [перейти →](#drawshaderpostfxname--list--nil) |
| `draw.shader.postFxCount` | [перейти →](#drawshaderpostfxcount---number) |
| `draw.shader.remove` | [перейти →](#drawshaderremovename---boolean) |
| `draw.shader.source` | [перейти →](#drawshadersourcename---string) |
| `draw.shader.use` | [перейти →](#drawshaderusename) |
| `draw.sprite` | [перейти →](#drawspritespec---table) |
| `draw.stop` | [перейти →](#drawstop) |
| `draw.term.clear` | [перейти →](#drawtermclearcolor) |
| `draw.term.close` | [перейти →](#drawtermclose) |
| `draw.term.gradient` | [перейти →](#drawtermgradientx-y-w-h-color1-color2-mode-symbol) |
| `draw.term.open` | [перейти →](#drawtermopenwidth-height) |
| `draw.term.physics` | [перейти →](#drawtermphysicsscale-color-symbol) |
| `draw.term.read` | [перейти →](#drawtermreadx-y---char-r-g-b--nil) |
| `draw.term.write` | [перейти →](#drawtermwritex-y-text-color) |
| `draw.text` | [перейти →](#drawtextx-y-text-font-color) |
| `draw.textInput` | [перейти →](#drawtextinput---string) |
| `draw.tilemap.count` | [перейти →](#drawtilemapcount---number) |
| `draw.tilemap.draw` | [перейти →](#drawtilemapdrawname-camx-camy) |
| `draw.tilemap.remove` | [перейти →](#drawtilemapremovename---boolean) |
| `draw.timer` | [перейти →](#drawtimerseconds-name---id) |
| `draw.timerCancel` | [перейти →](#drawtimercancelid---boolean) |
| `draw.timerClear` | [перейти →](#drawtimerclear---true) |
| `draw.timerInfo` | [перейти →](#drawtimerinfoid---table--nil) |
| `draw.timerPause` | [перейти →](#drawtimerpauseid---boolean) |
| `draw.timerRemaining` | [перейти →](#drawtimerremainingid---number--nil) |
| `draw.timerResume` | [перейти →](#drawtimerresumeid---boolean) |
| `draw.timers` | [перейти →](#drawtimers---table) |
| `draw.timerSet` | [перейти →](#drawtimersetid-seconds---boolean) |
| `draw.timerSpeed` | [перейти →](#drawtimerspeedscale---number) |
| `draw.title` | [перейти →](#drawtitletext---string) |
| `draw.triangle` | [перейти →](#drawtrianglex1-y1-x2-y2-x3-y3-color--drawfilltriangle) |
| `draw.ttfCount` | [перейти →](#drawttfcount---number) |
| `draw.ttfRemove` | [перейти →](#drawttfremovefont---boolean) |
| `draw.ttfSize` | [перейти →](#drawttfsizefont-text---width-height) |
| `draw.ttfText` | [перейти →](#drawttftextx-y-font-text-color-alpha) |
| `draw.tween` | [перейти →](#старые-имена-tween-drawtweenvalue-drawtweenupdate-drawtweenremove-drawtweenclear-drawtweencount-drawtween) |
| `draw.tween.clear` | [перейти →](#drawtweenclear---boolean) |
| `draw.tween.count` | [перейти →](#drawtweencount---number) |
| `draw.tween.create` | [перейти →](#drawtweencreatefrom-to-duration-easing-delay---id) |
| `draw.tween.remove` | [перейти →](#drawtweenremoveid---boolean) |
| `draw.tween.update` | [перейти →](#drawtweenupdatedt---active) |
| `draw.tween.value` | [перейти →](#drawtweenvalueid---value-done) |
| `draw.tweenClear` | [перейти →](#старые-имена-tween-drawtweenvalue-drawtweenupdate-drawtweenremove-drawtweenclear-drawtweencount-drawtween) |
| `draw.tweenCount` | [перейти →](#старые-имена-tween-drawtweenvalue-drawtweenupdate-drawtweenremove-drawtweenclear-drawtweencount-drawtween) |
| `draw.tweenRemove` | [перейти →](#старые-имена-tween-drawtweenvalue-drawtweenupdate-drawtweenremove-drawtweenclear-drawtweencount-drawtween) |
| `draw.tweenUpdate` | [перейти →](#старые-имена-tween-drawtweenvalue-drawtweenupdate-drawtweenremove-drawtweenclear-drawtweencount-drawtween) |
| `draw.tweenValue` | [перейти →](#старые-имена-tween-drawtweenvalue-drawtweenupdate-drawtweenremove-drawtweenclear-drawtweencount-drawtween) |
| `draw.vsync` | [перейти →](#drawvsyncenabled---boolean) |
| `draw.wheel` | [перейти →](#drawwheel---dx-dy) |
| `draw.width` | [перейти →](#drawwidth---number-и-drawheight---number) |
| `draw.writeFile` | [перейти →](#drawwritefilepath-data---boolean) |

### Методы объектов

| Метод | Пример |
|---|---|
| `body:alive` | [перейти →](#bodyid-bodyalive-bodyremove) |
| `body:angularDamping` | [перейти →](#bodylineardampingv-bodyangulardampingv-bodyfrictionv-bodyrestitutionv) |
| `body:applyAngularImpulse` | [перейти →](#bodyapplyforcefx-fy-bodyapplyimpulseix-iy-bodyapplytorquet-bodyapplyangularimpulsei-bodyapplyforceat-bodyapplyimpulseat) |
| `body:applyForce` | [перейти →](#bodyapplyforcefx-fy-bodyapplyimpulseix-iy-bodyapplytorquet-bodyapplyangularimpulsei-bodyapplyforceat-bodyapplyimpulseat) |
| `body:applyForceAt` | [перейти →](#bodyapplyforcefx-fy-bodyapplyimpulseix-iy-bodyapplytorquet-bodyapplyangularimpulsei-bodyapplyforceat-bodyapplyimpulseat) |
| `body:applyImpulse` | [перейти →](#bodyapplyforcefx-fy-bodyapplyimpulseix-iy-bodyapplytorquet-bodyapplyangularimpulsei-bodyapplyforceat-bodyapplyimpulseat) |
| `body:applyImpulseAt` | [перейти →](#bodyapplyforcefx-fy-bodyapplyimpulseix-iy-bodyapplytorquet-bodyapplyangularimpulsei-bodyapplyforceat-bodyapplyimpulseat) |
| `body:applyTorque` | [перейти →](#bodyapplyforcefx-fy-bodyapplyimpulseix-iy-bodyapplytorquet-bodyapplyangularimpulsei-bodyapplyforceat-bodyapplyimpulseat) |
| `body:ccd` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:charge` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:clone` | [перейти →](#bodyclonedx-dy---body) |
| `body:containsPoint` | [перейти →](#bodycontainspointx-y---boolean) |
| `body:draw` | [перейти →](#bodydrawcolor-bodyspritename-bodylifetimeseconds) |
| `body:energy` | [перейти →](#bodysleeping-bodywake-bodymass-bodyweight-bodyinertia-bodyenergy) |
| `body:filter` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:friction` | [перейти →](#bodylineardampingv-bodyangulardampingv-bodyfrictionv-bodyrestitutionv) |
| `body:gravityScale` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:id` | [перейти →](#bodyid-bodyalive-bodyremove) |
| `body:inertia` | [перейти →](#bodysleeping-bodywake-bodymass-bodyweight-bodyinertia-bodyenergy) |
| `body:lifetime` | [перейти →](#bodydrawcolor-bodyspritename-bodylifetimeseconds) |
| `body:linearDamping` | [перейти →](#bodylineardampingv-bodyangulardampingv-bodyfrictionv-bodyrestitutionv) |
| `body:mass` | [перейти →](#bodysleeping-bodywake-bodymass-bodyweight-bodyinertia-bodyenergy) |
| `body:pole` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:position` | [перейти →](#bodyposition-bodyvelocity-bodysetposition-bodysetvelocity) |
| `body:remove` | [перейти →](#bodyid-bodyalive-bodyremove) |
| `body:resistance` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:restitution` | [перейти →](#bodylineardampingv-bodyangulardampingv-bodyfrictionv-bodyrestitutionv) |
| `body:sensor` | [перейти →](#bodysensorbool-bodychargev-bodyresistancev-bodypolev-bodyccdbool-bodygravityscalescale-bodyfiltercategory-mask) |
| `body:setPosition` | [перейти →](#bodyposition-bodyvelocity-bodysetposition-bodysetvelocity) |
| `body:setVelocity` | [перейти →](#bodyposition-bodyvelocity-bodysetposition-bodysetvelocity) |
| `body:sleeping` | [перейти →](#bodysleeping-bodywake-bodymass-bodyweight-bodyinertia-bodyenergy) |
| `body:sprite` | [перейти →](#bodydrawcolor-bodyspritename-bodylifetimeseconds) |
| `body:temperature` | [перейти →](#bodytemperaturec-bodythermalconductivityv) |
| `body:thermalConductivity` | [перейти →](#bodytemperaturec-bodythermalconductivityv) |
| `body:velocity` | [перейти →](#bodyposition-bodyvelocity-bodysetposition-bodysetvelocity) |
| `body:wake` | [перейти →](#bodysleeping-bodywake-bodymass-bodyweight-bodyinertia-bodyenergy) |
| `body:weight` | [перейти →](#bodysleeping-bodywake-bodymass-bodyweight-bodyinertia-bodyenergy) |
| `field:alive` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `field:enabled` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `field:id` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `field:position` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `field:remove` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `field:setPosition` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `field:strength` | [перейти →](#fieldid-fieldalive-fieldposition-fieldsetposition-fieldstrengthv-fieldenabledbool-fieldremove) |
| `Particles:alive` | [перейти →](#методы-particles) |
| `Particles:ambient` | [перейти →](#методы-particles) |
| `Particles:boil` | [перейти →](#методы-particles) |
| `Particles:burnHeat` | [перейти →](#методы-particles) |
| `Particles:burning` | [перейти →](#методы-particles) |
| `Particles:charge` | [перейти →](#методы-particles) |
| `Particles:clear` | [перейти →](#методы-particles) |
| `Particles:cohesion` | [перейти →](#методы-particles) |
| `Particles:collision` | [перейти →](#методы-particles) |
| `Particles:color` | [перейти →](#методы-particles) |
| `Particles:conduction` | [перейти →](#методы-particles) |
| `Particles:cooling` | [перейти →](#методы-particles) |
| `Particles:count` | [перейти →](#методы-particles) |
| `Particles:coupling` | [перейти →](#методы-particles) |
| `Particles:damping` | [перейти →](#методы-particles) |
| `Particles:density` | [перейти →](#методы-particles) |
| `Particles:emit` | [перейти →](#методы-particles) |
| `Particles:filter` | [перейти →](#методы-particles) |
| `Particles:fluidity` | [перейти →](#методы-particles) |
| `Particles:freeze` | [перейти →](#методы-particles) |
| `Particles:friction` | [перейти →](#методы-particles) |
| `Particles:gravityScale` | [перейти →](#методы-particles) |
| `Particles:heat` | [перейти →](#методы-particles) |
| `Particles:id` | [перейти →](#методы-particles) |
| `Particles:ignition` | [перейти →](#методы-particles) |
| `Particles:kind` | [перейти →](#методы-particles) |
| `Particles:maxVelocity` | [перейти →](#методы-particles) |
| `Particles:metaballs` | [перейти →](#методы-particles) |
| `Particles:nearest` | [перейти →](#методы-particles) |
| `Particles:particle` | [перейти →](#методы-particles) |
| `Particles:phase` | [перейти →](#методы-particles) |
| `Particles:pole` | [перейти →](#методы-particles) |
| `Particles:pressure` | [перейти →](#методы-particles) |
| `Particles:queryCircle` | [перейти →](#методы-particles) |
| `Particles:radius` | [перейти →](#методы-particles) |
| `Particles:remove` | [перейти →](#методы-particles) |
| `Particles:restitution` | [перейти →](#методы-particles) |
| `Particles:setParticle` | [перейти →](#методы-particles) |
| `Particles:temperature` | [перейти →](#методы-particles) |
| `Particles:viscosity` | [перейти →](#методы-particles) |
| `Particles:wetness` | [перейти →](#методы-particles) |
| `shader:name` | [перейти →](#shaderuse-shadername-shadersource-shaderremove) |
| `shader:remove` | [перейти →](#shaderuse-shadername-shadersource-shaderremove) |
| `shader:setParam` | [перейти →](#shadersetparamuniform--и-shadersetparamstable) |
| `shader:setParams` | [перейти →](#shadersetparamuniform--и-shadersetparamstable) |
| `shader:source` | [перейти →](#shaderuse-shadername-shadersource-shaderremove) |
| `shader:use` | [перейти →](#shaderuse-shadername-shadersource-shaderremove) |
| `SoftBody:alive` | [перейти →](#методы-softbody) |
| `SoftBody:center` | [перейти →](#методы-softbody) |
| `SoftBody:id` | [перейти →](#методы-softbody) |
| `SoftBody:particle` | [перейти →](#методы-softbody) |
| `SoftBody:particleCount` | [перейти →](#методы-softbody) |
| `SoftBody:setParticle` | [перейти →](#методы-softbody) |
| `SoftBody:volume` | [перейти →](#методы-softbody) |
| `SoftBody:volumeFactor` | [перейти →](#методы-softbody) |
| `SoftBody:wake` | [перейти →](#методы-softbody) |
| `Sound:kind` | [перейти →](#методы-объекта-sound-name-kind-play-stop-volume-remove) |
| `Sound:name` | [перейти →](#методы-объекта-sound-name-kind-play-stop-volume-remove) |
| `Sound:play` | [перейти →](#методы-объекта-sound-name-kind-play-stop-volume-remove) |
| `Sound:remove` | [перейти →](#методы-объекта-sound-name-kind-play-stop-volume-remove) |
| `Sound:stop` | [перейти →](#методы-объекта-sound-name-kind-play-stop-volume-remove) |
| `Sound:volume` | [перейти →](#методы-объекта-sound-name-kind-play-stop-volume-remove) |
