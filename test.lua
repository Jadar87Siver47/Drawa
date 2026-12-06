local W, H = 640, 360
local d = require("draw")

d.open(W, H, 60)
d.title("draw terminal test")

local bg = d.palette("bg", 8, 10, 18)
local fg = d.palette("fg", 230, 240, 255)
local dim = d.palette("dim", 110, 130, 160)
local hot = d.palette("hot", 255, 90, 120)
local cool = d.palette("cool", 80, 180, 255)
local gold = d.palette("gold", 255, 210, 90)

local terminal_on = false
local clock = 0

local function draw_terminal()
    d.termclear()
    d.write(1, 0, " D R A W   T E R M I N A L ", {
        from = "hot",
        to = "cool",
        mode = "horizontal",
    })
    d.write(1, 2, "palette colors feed both text and gradients", "fg")
    d.termgradient(2, 4, 8, 3, "hot", "gold", "vertical")
    d.termgradient(12, 4, 8, 3, "cool", "gold", "diagonal")
    d.termgradient(22, 4, 8, 3, "hot", "cool", "radial", "#")
    d.termgradient(32, 4, 8, 3, "gold", "hot", "horizontal", "░")
    d.termgradient(42, 4, 8, 3, "cool", "fg", "vertical", "▒")

    local pulse = math.floor((0.5 + 0.5 * math.sin(clock * 2.4)) * 58) + 1
    d.termgradient(2, 9, pulse, 1, "hot", "gold", "horizontal", "█")
    d.termgradient(2, 10, 60, 1, "dim", "cool", "horizontal", "─")

    local ch, r, g, b = d.read(2, 9)
    d.write(1, 12, string.format("read(2,9) = %q  rgb(%d,%d,%d)", ch, r, g, b), "dim")
    d.write(1, 14, "T  toggle terminal", "gold")
    d.write(1, 15, "ESC  quit", "gold")
    d.write(1, 17, "the terminal is drawn with ANSI 24-bit color", "dim")
    d.write(1, 18, "gradient endpoints use palette names", {
        from = "cool",
        to = "hot",
        mode = "horizontal",
    })
end

while true do
    clock = clock + d.delta()

    if d.keypress("t") then
        terminal_on = not terminal_on
        if terminal_on then
            d.term(64, 20)
        else
            d.term()
        end
    end

    if d.keypress("escape") then
        break
    end

    if terminal_on then
        draw_terminal()
    end

    d.clear(bg)
    d.text(24, 24, "TERMINAL CANVAS TEST", 1, fg)
    d.text(24, 48, terminal_on and "terminal: ON" or "terminal: OFF", 1, gold)
    d.text(24, 72, "T toggles draw.term / draw.termclear / draw.write / draw.read", 1, dim)
    d.text(24, 88, "draw.termgradient uses palette names and ANSI colors", 1, dim)
    d.text(24, 112, string.format("time %.1fs", clock), 1, cool)

    if not d.present() then
        break
    end
end

d.close()
