# Drawa: понятный справочник команд

Нужно узнать, **что делает команда, какие значения ей передать и что она вернёт**?
Вы в правильном месте. На каждый раздел — одна короткая подсказка и маленький пример.

Совсем новичок? Начните с [учебника](tutorial.md): там команды изучаются
в составе готовых программ. Установка и первое окно — в
[«С нуля до первой игры»](getting-started.md).
Нужен отдельный пример для одной конкретной команды — откройте
[«Каждая команда с примером»](command-examples.md): там каждая команда
показывается по шагам, простыми словами и с готовым фрагментом кода.

## Содержание

**Начало работы**

- [Учебный пример целиком](#учебный-пример-целиком) — движение, мышь и клавиатура
- [Окно и кадр](#окно-и-кадр) — открытие окна, цикл и время
  - [Полный пример окна](#полный-пример)
- [Установка и сборка](../README.md#установка-за-3-шага) — в основном README

**Графика и ввод**

- [Цвета и пиксели](#цвета-и-пиксели)
  - [Как задаётся цвет](#чем-задаётся-color)
- [Фигуры, линии и текст](#фигуры-линии-и-текст)
  - [Текст, размеры и кириллица](#текст)
- [Ввод: клавиатура, мышь, геймпад](#ввод-клавиатура-мышь-геймпад)
- [Объекты и группы](#объекты-и-группы) — создание и повторное рисование
- [Спрайты, изображения и анимация](#спрайты-изображения-и-анимация)
  - [Загрузка через `draw.import.*`](#drawimport-создать-ресурс)
- [Карта и камера](#карта-и-камера)
- [Canvas](#canvas) — отдельная поверхность

**Игровые системы и эффекты**

- [Частицы и tween](#частицы-и-tween)
- [Физика](#физика)
  - [Как прочитать контакты](#как-прочитать-контакты)
  - [Порошки и жидкости](#порошки-и-жидкости)
- [Звук](#звук)
- [Шейдеры](#шейдеры)
- [Терминал](#терминал)
- [Файлы](#файлы)
- [Частые вопросы](#частые-вопросы)

## Быстрый поиск: «хочу сделать…»

| Хочу… | Раздел здесь | Или готовая программа |
|---|---|---|
| Открыть окно и показать картинку | [Окно и кадр](#окно-и-кадр) | [Урок 1](tutorial.md#1-окно-с-домиком) |
| Двигать объект плавно, без рывков | [Окно и кадр](#окно-и-кадр) (про `dt`) | [Урок 2](tutorial.md#2-прыгающий-мяч) |
| Реагировать на клавиши и мышь | [Ввод](#ввод-клавиатура-мышь-геймпад) | [Уроки 3–4](tutorial.md#3-управление-стрелками) |
| Нарисовать пиксельного героя или картинку | [Спрайты и анимация](#спрайты-изображения-и-анимация) | [Урок 5](tutorial.md#5-пиксельный-герой) |
| Текст по-русски | [Текст](#текст) | [Урок 6](tutorial.md#6-текст-по-русски) |
| Падающие и отскакивающие тела | [Физика](#физика) | [Урок 7](tutorial.md#7-настоящая-физика-падающие-мячи) |
| Звук, мелодию, музыку | [Звук](#звук) | [Урок 8](tutorial.md#8-звук-без-файлов-мелодия-из-нот) |
| Искры, дым, взрыв по клику | [Частицы и tween](#частицы-и-tween) | [Урок 4](tutorial.md#4-клик--взрыв-частиц) |
| Эффект на весь экран (CRT, свечение) | [Шейдеры](#шейдеры) | [Полный справочник](reference.md#шейдеры-и-постобработка-shadran) |
| Интерфейс в терминале вместо окна | [Терминал](#терминал) | [Полный справочник](reference.md#терминальный-режим) |
| Сохранить/прочитать файл, скриншот | [Файлы](#файлы) | — |

## Как пользоваться справочником

В сигнатуре `draw.rect(x, y, width, height, color, [angle])` квадратные скобки означают,
что `angle` можно не передавать. Сами скобки в код писать не нужно. `->` показывает возврат;
`nil` означает отсутствие значения. Имена чувствительны к регистру: `draw.roundRect` и
`draw.roundrect` — разные имена.

Почти все примеры ниже — **фрагменты**: кусочек кода для главного цикла,
а не самостоятельная программа. Чтобы запустить фрагмент, обёрните его в шаблон:

```lua
local draw = require("draw")
draw.open(640, 360)
while true do
    -- сюда вставляется фрагмент
    if not draw.present() then break end
end
draw.close()
```

Файлы `assets/...` в примерах условные: подставьте свои. Полные программы
«скопировал — запустил» лежат в [учебнике](tutorial.md) и в
[разделе «Учебный пример целиком»](#учебный-пример-целиком) ниже.

Типы данных: `number` — число, `string` — строка в кавычках, `boolean` — `true` или `false`,
`table` — таблица Lua, `Body` / `Sound` — объект с методами. Вызов `body:position()` использует
двоеточие Lua, потому что `position` — метод конкретного объекта.

## Учебный пример целиком

Скопируйте код в файл `move.lua` в корне репозитория. После [сборки модуля](../README.md#установка-за-3-шага)
запустите `LUA_CPATH="./target/release/?.so;;" lua5.4 move.lua`. Дополнительных файлов не нужно.
Стрелки двигают круг, левый клик переносит его к указателю, пробел меняет цвет, Escape закрывает окно.

```lua
local draw = require("draw")

draw.title("Move the circle")
draw.open(640, 360)

local background = { 18, 20, 28 }
local colors = {
    { 90, 190, 255 },
    { 255, 150, 90 },
}
local colorIndex = 1                 -- обычный индекс таблицы Lua, начинается с 1
local ball = draw.new.fill.circle {
    x = 320, y = 180, radius = 15, color = colors[colorIndex],
}
local speed = 180                    -- пикселей в секунду
local dt = 0

while true do
    -- 1. Считываем ввод, полученный во время предыдущего present().
    if draw.keypress("escape") then break end
    if draw.keypress("space") then
        colorIndex = colorIndex == 1 and 2 or 1
        ball.color = colors[colorIndex]
    end
    if draw.mousepress("left") then
        ball.x, ball.y = draw.mouseposition()
    end

    -- 2. Обновляем состояние и не даём кругу выйти за границы окна.
    if draw.key("left")  then ball.x = ball.x - speed * dt end
    if draw.key("right") then ball.x = ball.x + speed * dt end
    if draw.key("up")    then ball.y = ball.y - speed * dt end
    if draw.key("down")  then ball.y = ball.y + speed * dt end
    ball.x = math.max(15, math.min(draw.width() - 15, ball.x))
    ball.y = math.max(15, math.min(draw.height() - 15, ball.y))

    -- 3. Очищаем и заново рисуем сцену.
    draw.clear(background)
    draw.draw(ball)
    draw.text(12, 12, "Arrows: move   Click: teleport   Space: color   Esc: quit",
        1, { 240, 240, 240 })

    -- 4. Запоминаем прошедшее время для следующего прохода и показываем кадр.
    dt = math.min(draw.delta(), 0.05)
    if not draw.present() then break end
end

draw.close()
```

**Почему такой порядок?** `draw.new.fill.circle` создаёт описание, а `draw.draw(ball)` рисует его
в каждом кадре. `keypress` реагирует на новое нажатие, а `key` — на удержание. `present()`
обрабатывает события и сбрасывает начало отсчёта `draw.delta()`; поэтому пример измеряет
время перед ним и использует на следующей итерации. Ограничение в 0,05 секунды намеренно
замедляет движение после длинной паузы вместо резкого скачка.

## Окно и кадр

### Полный пример

```lua
local draw = require("draw")

draw.title("My game")       -- настройки можно задавать до открытия
draw.open(640, 360)          -- ширина и высота в пикселях

while true do
    -- Здесь читаем ввод и изменяем состояние игры.
    if draw.keypress("escape") then break end

    draw.clear({ 20, 22, 30 })  -- фон; вызывается каждый кадр
    draw.rect(40, 40, 100, 60, { 80, 180, 240 })
    draw.text(40, 120, "Hello!", 1, { 255, 255, 255 })

    -- Показываем кадр и обрабатываем события окна.
    if not draw.present() then break end
end

draw.close()
```

**Что получится:** окно 640×360 с прямоугольником и текстом. Выход — Escape или закрытие окна.
`present()` обрабатывает события; ввод, полученный в нём, читается на следующем проходе цикла.

| Команда | Что делает и что возвращает |
|---|---|
| `draw.open(width, height) -> boolean` | Создаёт окно. Например, `draw.open(800, 600)`. Очищает физический мир. Старый третий аргумент FPS игнорируется. |
| `draw.title([text]) -> string` | Устанавливает заголовок, например `draw.title("Game")`, и возвращает предыдущий; без аргумента возвращает текущий. |
| `draw.clear(color) -> boolean` | Закрашивает текущую цель. Цвет обязателен: `draw.clear({0, 0, 0})`. Без очистки предыдущие рисунки могут оставаться на экране. |
| `draw.present() -> boolean` | Показывает кадр, опрашивает события. `false` означает завершение окна или терминального вывода. |
| `draw.close() -> boolean` | Закрывает вывод и очищает физический мир. После цикла вызывайте явно. |
| `draw.width()`, `draw.height()` | Текущая ширина и высота; при активном canvas — его размеры. |
| `draw.resize(width, height) -> boolean` | Меняет размер окна; framebuffer backend не поддерживает resize. |
| `draw.fullscreen([enabled])`, `draw.resizable([enabled])` | Передайте `true`/`false`, чтобы изменить настройку, или вызовите без аргумента, чтобы получить её состояние. |
| `draw.vsync([enabled]) -> boolean` | Управляет вертикальной синхронизацией и возвращает её состояние. Это не точный ограничитель FPS. |
| `draw.cursor([name]) -> string` | Вид курсора, например `"default"`, `"crosshair"` или `"none"`. Другие значения — в [полном справочнике](reference.md#окно-и-кадр). |
| `draw.delta() -> number` | Секунды, прошедшие **с начала последнего `present()`**, а не сохранённая длительность последнего кадра. |

Команды производительности:

| Команда | Что возвращает | Что делает | Пример |
|---|---|---|---|
| `draw.fps() -> number` | Текущий FPS (скользящее окно). | | |
| `draw.frameMs() -> number` | Длительность последнего кадра в мс. | | |
| `draw.overlay([enabled]) -> boolean` | Состояние perf-overlay. | Вкл/выкл оверлей (FPS/ms/physics counts). | `draw.overlay(true)` |

Таймеры и события:

| Команда | Что делает и что возвращает |
|---|---|
| `draw.timer(seconds[, name]) -> id` | Одноразовый таймер; срабатывает на `present()` и кладёт событие `{type="timer", id=..., name=...}`. |
| `draw.interval(seconds[, name]) -> id` | Повторяющийся таймер. |
| `draw.timerCancel(id) -> boolean` | Отменяет таймер. |
| `draw.timerClear() -> true` | Удаляет все таймеры. |
| `draw.timerPause(id) -> boolean` | Приостанавливает таймер. |
| `draw.timerResume(id) -> boolean` | Продолжает таймер. |
| `draw.timerRemaining(id) -> number \| nil` | Остаток времени таймера. |
| `draw.timerSet(id, seconds) -> boolean` | Задаёт остаток времени. |
| `draw.timerInfo(id) -> table \| nil` | Информация о таймере. |
| `draw.timers() -> table` | Список id активных таймеров. |
| `draw.timerSpeed([scale]) -> number` | Масштаб времени таймеров. |
| `draw.eventLimit([limit]) -> number` | Лимит очереди событий (по умолчанию 256). |
| `draw.autoClick(name, [opts]) -> boolean \| nil` | Автоповтор удерживаемой клавиши или кнопки мыши. |
| `draw.autoClickClear() -> true` | Сбрасывает настройки автоповтора. |
| `draw.pollEvent() -> event \| nil` | Забирает одно событие из очереди. |
| `draw.events() -> table` | Забирает все события из очереди. |

Для движения используйте время, а не фиксированное число пикселей за кадр:

```lua
-- До цикла: local x, dt = 0, 0
-- В цикле, до рисования:
x = x + 100 * dt             -- примерно 100 пикселей в секунду
-- Непосредственно перед present():
dt = math.min(draw.delta(), 0.05) -- применим на следующем проходе
```

Первый шаг равен нулю. Ограничение `0.05` предотвращает большой скачок после паузы, но при этом
пропускает часть времени. Для физики рассмотрите фиксированный шаг. `draw.close()` сам по себе
не заменяет явное управление всей музыкой и сэмплами: их можно остановить `draw.stop()`.

## Цвета и пиксели

### Чем задаётся `color`

```lua
local red = draw.palette("red", 255, 0, 0) -- имя и RGB, возвращает индекс

draw.pixel(10, 10, "red")                 -- имя из палитры
draw.pixel(11, 10, red)                   -- полученный индекс
draw.pixel(12, 10, { 255, 0, 0 })         -- RGB напрямую
draw.pixel(13, 10, { 255, 0, 0, 0.5 })    -- RGB и прозрачность 50%
```

RGB задаётся числами `0..255`. В таблице цвета четвёртый компонент — альфа: `0` прозрачно,
`1` непрозрачно, значения больше `1` интерпретируются в шкале `0..255`. Важно: в самой
`draw.palette(name, r, g, b, [a])` альфа задаётся по шкале **0..255**, поэтому 50% — `128`.
Названия цветов не встроены: прежде чем использовать `"red"`, зарегистрируйте его.

`draw.palette(...) -> index` создаёт или обновляет цвет и возвращает индекс с нуля. Числовой
первый аргумент записывает слот напрямую и удаляет прежнюю связь этого слота с именем.
Не путайте индекс палитры с позицией в таблице Lua: `colors[1]` — первый элемент Lua.

| Команда | Назначение |
|---|---|
| `draw.pixel(x, y, color)` | Рисует один пиксель текущей цели. `(0, 0)` — верхний левый угол. |
| `draw.getpixel(x, y) -> r, g, b, a` | Читает компоненты `0..255`; за границами возвращает `nil`. |
| `draw.alpha([value])` | Устанавливает общую прозрачность последующих примитивов и возвращает прежнюю; значения `<= 1` — доля, большие — шкала `0..255`. |

```lua
local previous = draw.alpha(128)
draw.rect(20, 20, 80, 40, {255, 0, 0}) -- полупрозрачный
draw.alpha(previous / 255)              -- восстановить прежний уровень как долю
```

## Фигуры, линии и текст

Фигуры с заливкой рисуют сразу. `x, y` прямоугольника — его верхний левый угол;
`x, y` круга — центр. `width`, `height`, `radius` задаются в пикселях; углы — в градусах.

```lua
local white = {255, 255, 255}
local blue = {60, 160, 240}

draw.rect(20, 20, 100, 50, blue)             -- x, y, ширина, высота, цвет
draw.circle(180, 45, 25, blue)                -- центр, радиус, цвет
draw.ellipse(260, 45, 40, 20, blue)           -- центр, радиусы X и Y
draw.line(20, 100, 180, 100, white, 3)        -- начало, конец, цвет, толщина
draw.line.circle(250, 110, 25, white, 2)       -- только контур
```

| Команда | Как читать аргументы |
|---|---|
| `draw.fill.rect(x, y, w, h, color, [angle])` | Прямоугольник с заливкой. `draw.rect` — короткая форма. |
| `draw.fill.circle(x, y, radius, color)` | Круг с заливкой; короткая форма — `draw.circle`. |
| `draw.fill.ellipse(x, y, rx, ry, color)` | Эллипс с горизонтальным и вертикальным радиусом. |
| `draw.fill.roundRect(x, y, w, h, radius, color, [angle])` | Прямоугольник со скруглёнными углами. |
| `draw.fill.triangle(x1, y1, x2, y2, x3, y3, color)` | Три пары координат вершин. |
| `draw.fill.polygon(points, color)` | Многоугольник; точки например `{{10,10}, {60,10}, {30,50}}`. |
| `draw.fill.gradient(x, y, w, h, color1, color2, [mode])` | Градиент; `mode`: `"vertical"`, `"horizontal"`, `"diagonal"`, `"radial"`. |
| `draw.line.segment(x1, y1, x2, y2, color, [width])` | Отрезок; `draw.line(...)` — та же форма. |
| `draw.line.rect`, `.circle`, `.ellipse`, `.triangle`, `.polygon`, `.roundRect` | Контур соответствующей фигуры; необязательная толщина идёт после цвета, а у прямоугольников после неё — угол. |
| `draw.arc(x, y, radius, startAngle, endAngle, color, [width])` | Дуга между двумя углами. Есть также `draw.line.arc`. |

Точные сигнатуры каждого варианта контура — в [полном справочнике](reference.md#примитивы) или
`print(draw.help("line"))`. Immediate-команды также возвращают описание объекта, пригодное
для `draw.draw`; они уже нарисовали фигуру при вызове.

### Текст

`draw.text(x, y, text, [size], [color])` рисует встроенным шрифтом **только ASCII**.
`size` — индекс: `0`, `1`, `2`, `3` соответствуют размерам `4`, `8`, `16`, `24` пикселя.

```lua
draw.text(10, 10, "Score: 42", 1, {255, 255, 255})
```

Для кириллицы загрузите свой TTF и используйте имя шрифта:

```lua
-- Один раз после открытия окна (файл должен существовать):
draw.import.ttf("ui", "assets/font.ttf", { size = 24, style = "bold", outline = 1 })
-- В цикле:
draw.ttfText(10, 40, "ui", "Привет!", {255, 255, 255})
local w, h = draw.ttfSize("ui", "Привет!")
-- Когда шрифт больше не нужен: draw.ttfRemove("ui")
```

`draw.ttfText(x, y, font, text, [color], [alpha])` рисует строку, `draw.ttfSize(font, text)`
возвращает её ширину и высоту, `draw.ttfCount()` — число загруженных TTF-шрифтов. Подробнее,
включая bitmap-шрифты, — [в полном справочнике](reference.md#текст-и-шрифты).

## Ввод: клавиатура, мышь, геймпад

Ввод обновляется при `present()`. `key` отвечает на вопрос «удерживается ли?», `keypress` —
«было ли новое нажатие?». `keypress` потребляет событие: следующий вызов для этой же клавиши
вернёт `false`, пока не придёт новое нажатие.

```lua
-- Внутри цикла:
if draw.key("left") then x = x - 1 end        -- выполняется при удержании
if draw.keypress("space") then jump = true end  -- один раз на нажатие
if draw.keypress("escape") then break end

local mx, my = draw.mouseposition()             -- положение в пикселях окна
if draw.mousepress("left") then
    print("Клик:", mx, my)
end
local dx, dy = draw.mouse()                     -- изменение положения
local wx, wy = draw.wheel()                     -- прокрутка
local entered = draw.textInput()                -- введённый Unicode-текст
```

| Команда | Что возвращает |
|---|---|
| `draw.key(name)`, `draw.keypress(name)` | `boolean`. Например, `"left"`, `"space"`, `"a"`, `"escape"`. |
| `draw.lastkey()` | Имя последней нажатой клавиши или `nil`. |
| `draw.mouseposition([axis])` | `x, y`; с `"x"` или `"y"` — только выбранная координата. |
| `draw.mouse()` | `dx, dy` — изменение положения мыши. |
| `draw.mousepress(button)` | Новое нажатие `"left"`, `"middle"` или `"right"`. |
| `draw.mousebutton()` | Последняя нажатая кнопка или `nil`. |
| `draw.wheel()` | Две компоненты прокрутки. |
| `draw.textInput()` | Строка накопленного текста; при отсутствии ввода — пустая. Чтение забирает накопленный текст. |
| `draw.ime([enabled])` | Управляет IME для ввода текста; возвращает состояние. |
| `draw.gamepadcount()` | Количество подключённых геймпадов. |
| `draw.gamepadname([index])` | Имя геймпада или `nil`; индекс от 1 до 4. |
| `draw.gamepadbutton(name, [index])` | Удерживается ли кнопка, например `"a"`. |
| `draw.gamepadpress(name, [index])` | Новое нажатие кнопки. |
| `draw.gamepadstick(name, [index])` | Значение оси, например `"leftx"` или `"lefty"`. |
| `draw.gamepadrumble(left, right, [ms], [index])` | Вибрация левого/правого мотора, силы `0..1`. Возвращает успех. |

Все имена клавиш, кнопок и осей перечислены в [полном справочнике](reference.md#основной-цикл-и-ввод).
Координаты мыши относятся к окну даже при выбранном canvas.

## Объекты и группы

**Разница:** `draw.fill.circle(...)` сразу рисует круг; `draw.new.fill.circle{...}` создаёт
описание, но не рисует его. Описание удобно менять и рисовать в каждом кадре:

```lua
-- До цикла:
local ball = draw.new.fill.circle { x = 50, y = 80, radius = 15, color = {255, 100, 50} }
-- В цикле:
ball.x = ball.x + 1
draw.draw(ball)                 -- нарисовать один объект
```

`draw.draw(object)` возвращает число нарисованных объектов. Можно передать список
`draw.draw({ball, label})` или именованную группу:

```lua
local group = draw.massive { player = ball, caption = label }
draw.draw(group)                        -- вся группа
draw.draw(group, { "player" })          -- только player
draw.draw(group, { "-player" })         -- всё, кроме player
```

Здесь `label` должен быть заранее создан через `draw.new.text`. Пустой фильтр `{}` означает
все объекты, а не отсутствие объектов. Формы `draw.new.fill.*`, `draw.new.line.*`,
`draw.new.text` и `draw.new.sprite` описаны с примерами в [полном справочнике](reference.md#отложенные-объекты-и-группы).

## Спрайты, изображения и анимация

### `draw.import.*`: создать ресурс

```lua
-- Один раз, до цикла:
draw.import.image("hero", "assets/hero.png")
-- В цикле:
draw.draw(100, 80, "hero", 2) -- x, y, имя, масштаб
```

`draw.import.image(name, path, [options])` загружает файл и связывает его с именем;
`draw.import.image(path)` выводит имя из имени файла. Путь отсчитывается от рабочего каталога,
не обязательно от каталога Lua-скрипта. PNG, BMP, PPM/PGM/PBM, TGA, QOI и JPEG поддерживаются
как изображения; GIF загружается через `draw.import.gif` или `draw.frames`.

Проверка наличия и обработка ошибки загрузки:

```lua
local path = "assets/hero.png"
if not draw.exists(path) then
    error("Не найден файл: " .. path)
end
local ok, result = pcall(draw.import.image, "hero", path)
if not ok then
    error("Не удалось загрузить изображение: " .. tostring(result))
end
-- При успехе result — индекс загруженного спрайта.
```

`pcall` возвращает `true` и результаты функции при успехе или `false` и ошибку при исключении.
Это не универсальная проверка успеха: некоторые команды возвращают `false` или `nil` без
исключения, и их результат надо проверять отдельно. Относительные пути зависят от каталога,
из которого запущен Lua.

```lua
local index, count, fps = draw.frames("walk", "assets/walk.gif", { fps = 8 })
local walk = draw.animation("walking", { "walk_0", "walk_1" }, 8)
-- В цикле:
local frame = walk:frame()
if frame then draw.draw(100, 80, frame, 2) end
-- Когда анимация больше не нужна: walk:remove()
```

`draw.frames` возвращает индекс первого кадра, количество кадров и частоту. Имена кадров
получаются `walk_0`, `walk_1` и т. д. `walk:frame()` возвращает текущий кадр; также доступны
`walk:setFps(fps)`, `walk:count()`, `walk:sprite()` и `walk:remove()`.

`draw.import` — таблица с явными методами: `image`, `sprite`, `font`, `ttf`, `audio`, `midi`,
`melody`, `tilemap` и `gif`. Возвращаемое значение зависит от метода:
например, `sprite` возвращает индекс, `audio` — объект `Sound`, `melody` — число нот.
Старый вызов `draw.import(...)` удалён. Процедурный спрайт и параметры импорта показаны
[в полном справочнике](reference.md#спрайты-анимации-и-tilemap).

## Карта и камера

`draw.tilemap.draw(name, [camx], [camy])` рисует заранее импортированную карту. Если координаты
камеры не переданы, используются значения `draw.camera`. Камера задаёт смещение карты, а не
автоматическую трансформацию всех нарисованных объектов.

```lua
-- После создания карты с именем level:
draw.camera(100, 50)
draw.tilemap.draw("level")
local mx, my = draw.mouseposition()
local worldX, worldY = draw.screenToWorld(mx, my) -- добавляет смещение камеры
```

Для простой проверки пересечения без создания физического мира используйте `draw.collision(a, b)`:

```lua
local a = { square = { x = 0, y = 0, width = 30, height = 30 } }
local b = { square = { x = 20, y = 10, width = 30, height = 30 } }
if draw.collision(a, b) then print("Фигуры пересекаются") end
```

`draw.contactangle(a, b, old_b)` оценивает контакт при движении `b` из прежнего положения
`old_b`; возвращает угол и координаты или `nil`. Описания `b` и `old_b` должны иметь один тип.

`draw.camera()` без аргументов возвращает `x, y`, `draw.tilemap.count()` — число карт,
`draw.tilemap.remove(name)` удаляет карту. Рабочий пример создания карты —
[в полном справочнике](reference.md#tilemap).

## Canvas

Canvas — отдельная поверхность для рисования, а не отдельное окно. Удобен для подготовки
слоя или сохранения изображения. Порядок команд важен:

```lua
-- До цикла:
local layer = draw.canvas.create(160, 90, {0, 0, 0})
draw.canvas.set(layer)                      -- теперь рисуем в canvas
draw.clear({0, 0, 0})
draw.text(8, 8, "HUD", 1, {255, 255, 255})
draw.canvas.set(nil)                        -- снова рисуем в окно
-- В цикле после очистки окна:
draw.canvas.draw(layer, 20, 20, 2)         -- позиция и масштаб
-- После цикла:
draw.canvas.remove(layer)
```

| Команда | Что делает |
|---|---|
| `draw.canvas.create(width, height, [color]) -> id` | Создаёт canvas и возвращает его идентификатор. |
| `draw.canvas.set([id]) -> previous` | Переключает цель и возвращает предыдущую; `nil` выбирает окно. |
| `draw.canvas.clear([color])` | Очищает текущую цель canvas; по умолчанию прозрачным цветом. |
| `draw.canvas.draw(id, x, y, [scale], [angle], [flip], [tint], [pivot], [alpha])` | Рисует canvas в текущую цель. |
| `draw.canvas.size(id) -> width, height` | Размер canvas. |
| `draw.canvas.count()` / `draw.canvas.remove(id)` | Количество / удаление canvas. |
| `draw.saveImage(path, [source])` | Сохраняет экран или canvas по id; формат выбирается по расширению PNG/BMP/PPM/QOI. |

`present()` возвращает цель рисования к окну; не рассчитывайте, что canvas останется выбранным
между кадрами. Подробнее — [в полном справочнике](reference.md#canvas).

## Частицы и tween

Частицы нужно **обновлять и рисовать**. `life` и `dt` задаются в секундах:

```lua
-- Однократно: частица в (100, 100), скорость (30, -50), жизнь 1 секунда.
draw.particle.add(100, 100, 30, -50, 1, {255, 200, 0}, 3, 100, 0)
-- В каждом кадре до present(), dt берётся из цикла:
draw.particle.update(dt)
draw.particle.draw()
```

`draw.particle.emit(x, y, count, speed, life, color, [size], [angle], [spread], [gravity], [drag])`
создаёт сразу несколько частиц. `draw.particle.count()` возвращает количество,
`draw.particle.clear()` удаляет их. `add` возвращает id, `emit` — число созданных частиц.

Tween вычисляет плавное значение между двумя числами; сам объект он не перемещает:

```lua
-- До цикла: от 20 до 300 за одну секунду.
local tween = draw.tween.create(20, 300, 1, "linear")
-- В цикле:
draw.tween.update(dt)
local x, done = draw.tween.value(tween)
draw.circle(x, 100, 10, {255, 100, 50})
-- Когда больше не нужен: draw.tween.remove(tween)
```

`draw.tween.create(from, to, duration, [easing], [delay]) -> id`, `value(id) -> value, done`,
`update([dt]) -> active`; `count()` и `clear()` управляют списком. `delay` откладывает начало
на заданное число секунд. `done == true` означает конец анимации, но не удаляет tween:
вызовите `remove(id)` самостоятельно. `value` для отсутствующего id возвращает `nil`. Список easing —
[в полном справочнике](reference.md#частицы-и-tween).

## Физика

Физический мир **не обновляется автоматически**: создайте тела, вызывайте `step(dt)`, затем
рисуйте их. Ось Y направлена вниз; `dt` — секунды, положение — пиксели.

```lua
-- До цикла:
draw.palette("ball", 255, 120, 40)
draw.physics.world(0, 900)             -- гравитация направлена вниз
local ball = draw.physics.circle(100, 40, 12, { mass = 1, color = "ball" })
local floor = draw.physics.box(160, 220, 300, 20, { static = true })
-- В цикле:
if draw.keypress("space") then ball:applyImpulse(0, -200) end
local contactCount = draw.physics.step(dt)
draw.physics.draw()
```

Короткие конструкторы принимают позиционные координаты/размеры и таблицу параметров:
`circle(x, y, r, opts)`, `box(x, y, w, h, opts)`, `capsule(x, y, r, h, opts)`,
`polygon(x, y, points, opts)`, `edge(x1, y1, x2, y2, opts)`. Алиасы: `rect`/`rectangle`,
`poly`, `line`/`segment`. В `opts` можно писать `static = true` или `kinematic = true` вместо
`type = "..."`. Любая из функций также принимает одну таблицу параметров.

Авто-очистка и время жизни объектов:

| Команда | Что делает и что возвращает |
|---|---|
| `draw.physics.bounds(minX, minY, maxX, maxY[, remove])` | Задаёт границы мира; `remove=true` (по умолчанию) удаляет тела и частицы вне границ (с запасом 256 px). `bounds(false)` сбрасывает. |
| `body:lifetime([seconds])` | Время жизни тела в секундах; `<= 0` отключает. В spec тела можно задать `lifetime` или `ttl`. |
| `body:sprite([name])` | Привязать спрайт из `draw.import.sprite` к телу или узнать его имя. Тело со спрайтом рисуется через `physics.draw()` / `body:draw()` и проходит через активный шейдер/postFx. |

### Как прочитать контакты

После `draw.physics.step(dt)` можно получить контакты последнего шага или установить callback
заранее. Оба способа возвращают тела как `Body`, а не как имена или обычные числа:

```lua
-- В цикле, после step:
for _, contact in ipairs(draw.physics.contacts()) do
    print("Тела:", contact.a:id(), contact.b:id())
    print("Точка:", contact.x, contact.y, "нормаль:", contact.nx, contact.ny)
    if contact.sensor then print("Контакт с датчиком") end
end

-- Альтернатива: установить один раз до цикла.
draw.physics.callback(function(a, b, x, y, nx, ny, sensor)
    print("Контакт", a:id(), b:id(), x, y)
end)
-- Отключить callback: draw.physics.callback(nil)
```

Callback вызывается при `step`, поэтому не вызывайте его повторно без необходимости: обработка
контактов из callback и из таблицы за один шаг может продублировать действие игры.

Контактные события и отложенные мутации:

```lua
draw.physics.onContactStart(function(a, b, x, y, nx, ny, sensor)
    if a:alive() and b:alive() then
        draw.physics.defer(function() a:applyImpulse(0, -20) end)
    end
end)
draw.physics.onContactEnd(function(a, b, x, y, nx, ny, sensor) end)
draw.physics.onSensor(function(a, b, x, y, nx, ny, sensor) end)
-- Или разбор списка после step:
for _, event in ipairs(draw.physics.contactEvents()) do
    -- event.kind == "start" | "end"
end
```

`defer(fn)` выполняется после завершения шага Rapier: из контактных колбэков можно безопасно
удалять и создавать тела.

`step` возвращает **число** контактов, а `draw.physics.contacts()` — таблицу контактов.
`dt` ограничивается сверху `1/30` секунды; передавайте рассчитанный шаг явно. Для точной
симуляции при разной частоте кадров используйте фиксированный шаг и аккумулятор.

| Команда / метод | Действие |
|---|---|
| `draw.physics.world([gx, gy])` / `gravity(...)` | Установить или узнать гравитацию. |
| `draw.physics.body(spec) -> Body` | Создать тело по таблице параметров. Цвет тела — имя зарегистрированного цвета. |
| `draw.physics.circle(...)`, `box(...)`, `capsule(...)`, `polygon(...)`, `edge(...)` | Короткие конструкторы тел. |
| `draw.physics.spring(a, b, [opts])` и аналоги | Короткая запись `joint("spring", ...)`, `rope`, `pin`, `weld`, `motor` и др. |
| `body:position()` / `body:velocity()` | Получить положение `x, y, angle` / скорость `vx, vy, omega`. |
| `body:setPosition(x, y, [angle])` / `body:setVelocity(vx, vy, [omega])` | Изменить положение / скорость. |
| `body:applyForce(fx, fy)` | Добавить силу до следующего шага. |
| `body:applyImpulse(ix, iy)` / `body:applyAngularImpulse(i)` | Сразу изменить скорость / `omega`. |
| `body:linearDamping([v])` / `body:angularDamping([v])` | Линейное / угловое демпфирование. |
| `body:friction([v])` / `body:restitution([v])` | Трение и упругость collider без пересоздания тела. |
| `body:sensor([enabled])` | Включить / выключить sensor. |
| `body:id()` / `body:alive()` / `body:remove()` | Получить id, проверить существование, удалить тело. |
| `body:clone([dx, dy])` | Создать копию тела со смещением. |
| `body:draw([color])` / `draw.physics.draw([color])` | Нарисовать одно тело / все тела. |
| `draw.physics.callback(fn)` | Вызывать функцию при контактах; `nil` отключает callback. |
| `draw.physics.onContactStart(fn)` / `onContactEnd(fn)` / `onSensor(fn)` | События начала/окончания контакта и сенсора; `nil` отключает. |
| `draw.physics.defer(fn)` | Отложить мутации до конца шага Rapier. |
| `draw.physics.pause([bool])` / `timeScale([scale])` / `substeps([n])` / `fixedStep([dt|false])` / `accumulator()` | Управление временем и шагом симуляции. |
| `draw.physics.save()` / `load(snapshot)` | Снимок мира и восстановление после `clear()`/`reset()`. |
| `draw.physics.layer(name[, slot])` / `layers()` | Именованные слои коллизий. |
| `draw.physics.shapeCast(shape, x1, y1, x2, y2[, cat[, mask]])` / `overlap(shape, x, y[, cat[, mask]])` | Проверка промата и перекрытия фигуры (`"point"`, `{shape="circle", radius}`, `{shape="box", width, height[, angle]}`); `cat`/`mask` принимают выражения слоёв. |
| `draw.physics.raycast(x1, y1, x2, y2, [category], [mask])` | Найти первое пересечение луча с телом; возвращает тело и данные попадания либо `nil`. |
| `draw.physics.joint(kind, a, b, [options])` | Соединить два тела; тип `"distance"`, `"spring"`, `"pin"`, `"prismatic"`, `"pinSlot"`, `"rope"`, `"weld"` или `"motor"`. `stiffness`/`damping` поддерживаются для `spring`, `distance`, `rope`, а для `pin`/`prismatic`/`pinSlot` доступен `damping` мотора; для остальных типов эти опции отклоняются. |
| `draw.physics.jointRemove(id)` / `draw.physics.clear()` | Удалить соединение / очистить мир (`clear` сохраняет гравитацию, автосон и `breakdown`). |
| `draw.physics.bodyCount()` / `draw.physics.jointCount()` | Получить количество тел / соединений. |
| `draw.physics.particles(spec)` / `powder(spec)` / `fluid(spec)` | Создать систему частиц песка или жидкости. |
| `draw.physics.particlesCount()` / `particleSystemCount()` | Получить число частиц / систем. |
| `draw.physics.particlesRemove(sys_or_id)` / `particlesClear()` | Удалить систему / очистить все частицы. |

Большинство методов `Body` также доступны как `draw.physics.position(body)`,
`draw.physics.applyImpulse(body, ...)` и т. д. Поля тел, фильтры, контакты и соединения
подробно перечислены [в полном справочнике](reference.md#физика).

### Порошки и жидкости

`draw.physics.particles(spec)` создаёт дешёвую систему точечных частиц: песок и жидкость
взаимодействуют друг с другом и с обычными телами, но не являются отдельными rigid body.
Порошок образует насыпь, а жидкость (PBF + поверхностное натяжение) — капли, брызги и
ровное течение; `cohesion` для жидкости задаёт силу натяжения (по умолчанию `20000`).
`draw.physics.powder(spec)` и `draw.physics.fluid(spec)` принудительно задают `kind`.

```lua
local sand = draw.physics.powder({
    x = 320, y = 80, count = 300, radius = 2, spacing = 4.2,
    friction = 0.75, cohesion = 4, color = { 210, 180, 120 },
})
local water = draw.physics.fluid({
    x = 100, y = 60, count = 200, radius = 2.5, spacing = 5,
    viscosity = 0.3, pressure = 18, cohesion = 20000, color = { 90, 165, 255 },
})

sand:emit(50, 320, 40)
print(sand:count(), sand:kind())
print(water:particle(1)) -- x, y, vx, vy, mass
draw.physics.draw()
```

Основные поля: `x`, `y`, `count`, `radius`, `spacing`, `smoothing`, `mass`, `pressure`,
`viscosity`, `fluidity`, `friction`, `cohesion`, `damping`, `gravityScale`, `restitution`, `collision`,
`coupling`, `charge`, `pole` (`magneticPole`), `category`, `mask`, `maxVelocity`, `maxParticles`, `color`, `metaballs`,
`temperature`, `ambient`, `cooling`, `conduction`, `density`, `ignition`, `burnHeat`, `burnRate`,
`freeze`, `boil`, `solidColor`, `liquidColor`, `gasColor`, `fireColor`.
Методы `Particles`: `count`, `clear`, `emit`, `particle`, `setParticle`, `kind`, `radius`,
`viscosity`, `fluidity`, `friction`, `cohesion`, `gravityScale`, `pressure`, `damping`, `coupling`,
`restitution`, `collision`, `charge`, `pole`, `filter`, `maxVelocity`, `color`, `metaballs`,
`temperature`, `ambient`, `cooling`, `conduction`, `density`, `ignition`, `burnHeat`,
`freeze`, `boil`, `heat`, `phase`, `wetness`, `burning`, `queryCircle`, `nearest`, `remove`.

Пресеты: `draw.physics.material(name[, overrides])` (`water`, `ice`, `steam`, `sand`, `lava`,
`oil`, `gunpowder`, `mud`, `fire`, `smoke`, `metal`), `draw.physics.defaults([spec])`.
Кастомные правила: `draw.physics.model({ fn|force, bodyForce, phase, onPhase, category, mask })`,
`modelRemove(id)`; поля `kind = "custom"` с `fn` и `falloff = gaussian|smooth`.
Эффекты и отладка: `draw.physics.update([dt])`, `explode(x, y, radius, power[, heat[, color]])`,
`debug({ velocities, grid, heat })`, `body:temperature([c])`, `body:thermalConductivity([v])`,
`joint(..., { breakForce = v })`. Системы обмениваются теплом и контактируют между собой.

Температура каждой частицы в °C меняется полями `kind = "heat"` (`strength` °C/с), теплообменом
`conduction` и релаксацией `cooling` к `ambient`. `freeze` и `boil` включают обратимые переходы
с гистерезисом `±0.5` °C: вода при `< 0` замерзает в лёд (насыпь), при `> 100` кипит в пар
(поднимается вверх), песок при `> freeze` плавится в текучую лаву; цвета фаз задаются
`solidColor`/`liquidColor`/`gasColor`.

Поля сил (`wind`, `drag`, `magnet`, `vortex`, `buoyancy`, `heat`) действуют и на частицы;
`electric` и `magnetic` используют `charge`/`pole` систем частиц. Фильтры
`category`/`mask` и `p:filter(...)` управляют и столкновениями частиц с телами,
и откликом на поля. Быстрые частицы не проходят сквозь тонкие стенки благодаря адаптивным
подшагам и swept-проверке; `coupling = 0` не толкает и не будит тела. Жидкость по умолчанию
рисуется связными метаболлами (`p:metaballs(false)` включает круги).
Подробные таблицы — [в полном справочнике](reference.md#порошки-и-жидкости).

## Звук

Звуковые файлы сначала импортируются, затем воспроизводятся. Для работы нужно доступное
аудиоустройство. Громкость задаётся `0..255`; значения `<= 1` трактуются как доля.

```lua
-- Один раз до цикла; подставьте существующие файлы.
draw.import.audio("hit", "assets/hit.wav", { mode = "sample" })
draw.import.audio("theme", "assets/theme.ogg", { mode = "music" })
draw.audio.playMusic("theme", 0, 160)   -- 0 повторов = бесконечно, громкость 160
-- В цикле при событии:
if draw.keypress("space") then
    local channel = draw.audio.playSample("hit", 200, 1)
end
-- При завершении:
draw.audio.stopMusic()
draw.stop()
```

| Команда | Действие |
|---|---|
| `draw.audio.playSample(name, [volume], [loops], [x], [y], [pan])` | Проиграть сэмпл; возвращает номер канала с нуля. |
| `draw.audio.playMusic(name, [loops], [volume])` | Проиграть музыку; порядок `loops` и `volume` отличается от `playSample`. |
| `draw.audio.stopMusic()` | Остановить музыку. |
| `draw.audio.musicPause([paused])`, `draw.audio.musicPlaying()` | Пауза / проверка воспроизведения музыки. |
| `draw.audio.musicVolume([v])`, `draw.audio.masterVolume([v])` | Установить или получить громкость музыки / общую. |
| `draw.audio.channelVolume(channel, [v])`, `draw.audio.channelPan(channel, [pan])` | Изменить громкость / панораму канала. |
| `draw.audio.stopChannel(channel)` | Остановить канал. |
| `draw.audio.listener([x, y, spread])` | Установить или получить положение слушателя. |
| `draw.audio.mixerRemove(name)`, `draw.audio.mixerCount()` | Удалить загруженный звук / узнать количество. |
| `draw.play(name, [volume], [speed], [wave])`, `draw.stop()` | Воспроизвести процедурную мелодию или импортированный звук / остановить проигрывание. |

`draw.import.audio` также возвращает `Sound`, у которого есть `:play`, `:stop`,
`:volume`, `:remove`, `:name`, `:kind`. У сэмпла `:stop()` и `:volume()` не управляют
отдельным проигрыванием: используйте канал. Подробнее и пример нот — [в полном справочнике](reference.md#звук).

## Шейдеры

Шейдер применяется к уже нарисованному кадру. Lua-код строит выражение при создании шейдера,
а не выполняется Lua-интерпретатором для каждого пикселя. Проще всего передать обычный Lua:

```lua
draw.shader.new("plain", [[
    local c = tex(uv)
    local i = 0
    if uv.x < 0.5 and uv.y >= 0.2 then
        c += vec4(1, 0, 0, 0)
    elseif not (uv.x > 0.8) or uv.y ~= 0.0 then
        c += vec4(0, 1, 0, 0)
    else
        c += vec4(0, 0, 1, 0)
    end
    while i < 3 do
        i += 1
    end
    repeat
        i -= 1
    until i <= 0
    for n = 2, 0, -0.5 do
        c += vec4(n * 0.01, 0, 0, 0)
    end
    return c
]])
draw.shader.use("plain")
```

Работают `if/elseif/else`, `while`, `repeat/until`, числовой `for` (в том числе с
отрицательным шагом), `< <= > >= == ~=`, `and/or/not`, `+= -= *= /= %=`, `local`,
присваивания и `return`; доступны global-имена и `s.*`/`u.*`. Результат компилируется
в настоящие GLSL-конструкции без потери производительности. Строка с `#version`
берётся как raw GLSL.

```
-- С uniform и DSL-функцией:
local fade = draw.shader.new("fade", {
    uniforms = { amount = 0.5 },
    frag = function(s, u)
        local color = s.tex(s.uv)
        return s.vec4(color.rgb * u.amount, color.a)
    end,
})
fade:use()                       -- включить эффект
-- Позже можно менять параметр:
fade:setParam("amount", 0.8)
-- Для отключения: draw.shader.use(nil)
```

`draw.shader.new(name, source_or_spec)` создаёт шейдер; `get(name)` ищет его, `source(name)`
возвращает сгенерированный код, `param` / `params` меняют uniform, `use` выбирает эффект,
`postFx` задаёт цепочку, `remove` удаляет шейдер. У объекта есть аналогичные методы
`:source()`, `:setParam()`, `:setParams()`, `:use()`, `:remove()` и `:name()`.
Подробности DSL, типы выражений и пример цепочки — [в полном справочнике](reference.md#шейдеры-и-постобработка-shadran).

## Терминал

Терминальный буфер измеряется **ячейками**, а не пикселями. Для корректного отображения нужен
терминал с поддержкой ANSI truecolor. В этом примере окно не открывается:

```lua
local draw = require("draw")
draw.term.open(40, 10)
draw.term.clear({0, 0, 0})
draw.term.write(2, 2, "Hello!", {255, 255, 255})
draw.present()                    -- вывести буфер
draw.term.close()                -- восстановить терминал
```

`draw.term.read(x, y)` возвращает символ и RGB или `nil`; `draw.term.gradient(...)` рисует
градиент в ячейках; `draw.term.physics(...)` отображает тела физического мира. Полный пример
и аргументы — [в полном справочнике](reference.md#терминальный-режим).

## Файлы

```lua
local ok = draw.writeFile("save.txt", "score=42\n")
if ok and draw.exists("save.txt") then
    local data = draw.readFile("save.txt")
    print(data)
end
for _, name in ipairs(draw.listDir(".")) do print(name) end
-- draw.saveImage("screen.png") -- сохранить текущий экран
```

`writeFile(path, data) -> boolean` записывает строку, `readFile(path) -> string | nil` читает
файл целиком (строка может содержать бинарные данные), `exists(path) -> boolean` проверяет
существование, `listDir([path]) -> table` возвращает отсортированные имена. При ошибке
чтения `readFile` возвращает `nil`, а при ошибке записи `writeFile` — `false`. `listDir`
при ошибке чтения выбрасывает исключение, а для пустого каталога возвращает пустую таблицу.
Пути относительны
рабочему каталогу. Не загружайте непроверенные внешние файлы без обработки возможных ошибок.

## Частые вопросы

**Почему ничего не видно?** Проверьте, что окно открыто, в цикле после `clear` есть команда
рисования и вызывается `present`. `draw.new.*` создаёт объект, но не рисует его: нужен `draw.draw`.

**Почему мой canvas внезапно перестал быть целью?** `present()` и `saveImage()` возвращают
цель к окну. После них снова выберите canvas через `draw.canvas.set(id)`, если хотите
продолжить рисовать в него.

**Почему `tween.value` не меняется?** Создание tween не запускает обновление само по себе:
вызывайте `draw.tween.update(dt)` каждый кадр, затем используйте возвращаемое `value`.

**Почему `"red"` вызывает ошибку?** Имена цветов сначала регистрируются: `draw.palette("red", 255, 0, 0)`.
Либо используйте `{255, 0, 0}` напрямую.

**Почему не видно русский текст?** Встроенный `draw.text` поддерживает ASCII; загрузите TTF и
используйте `draw.ttfText`.

**Почему движение скачет или не движется?** Умножайте скорость на `dt` в секундах. Не считайте,
что `draw.delta()` хранит длительность прошлого кадра: измеряйте до `present` и применяйте на
следующей итерации, как в [примере](#окно-и-кадр).

**Как найти другие команды?** `draw.help()` печатает обзор; `print(draw.help("physics"))`
показывает справку модуля. [Полный справочник](reference.md#справочник-api) содержит полный обзор групп,
дополнительные параметры и примеры, в том числе старые имена и ограничения.
