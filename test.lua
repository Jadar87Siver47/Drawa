local W, H = 640, 360
local d = require("draw")

d.open(W, H, 60)
d.title("draw terminal + physics + sdf test")

local bg = d.palette("bg", 8, 10, 18)
local fg = d.palette("fg", 230, 240, 255)
local dim = d.palette("dim", 110, 130, 160)
local hot = d.palette("hot", 255, 90, 120)
local cool = d.palette("cool", 80, 180, 255)
local gold = d.palette("gold", 255, 210, 90)
local accent = d.palette("accent", 170, 255, 150)

local object_dot = d.import.sprite("object_dot", { "0,0", "0,0" }, { "accent" })
local demo_ball = d.new.fill.circle({ x = 340, y = 330, radius = 10, color = "cool" })
local demo_sprite = d.new.sprite({ sprite = object_dot, x = 380, y = 330, scale = 3 })
local demo_objects = { demo_ball, demo_sprite }

local terminal_on = false
local sdf_on = false
local clock = 0

d.shader.new("sdf", {
    uniforms = { softness = 1.5, edge = 2.5 },
    frag = function(s, u)
        local p = s.pixel
        local t = s.time
        local c1 = {
            W * 0.5 + s.sin(t * 0.6) * 90,
            H * 0.5 + s.cos(t * 0.8) * 45,
        }
        local c2 = {
            W * 0.5 + s.cos(t * 0.5) * 120,
            H * 0.5 + s.sin(t * 0.7) * 50,
        }
        local d = s.sdfcircle(p, c1, 62)
        d = s.smin(d, s.sdfbox(p, c2, { 72, 38 }), 24)
        d = s.smin(d, s.sdfring(p, { W * 0.5, H * 0.5 }, 100, 8), 12)
        d = s.smin(d, s.sdfellipse(p, c2, { 90, 28 }), 14)
        d = s.smin(d, s.sdftriangle(
            p,
            { W * 0.2, H * 0.75 },
            { W * 0.32, H * 0.55 },
            { W * 0.12, H * 0.55 }
        ), 10)
        d = s.smin(d, s.sdfhexagon(p, { W * 0.8, H * 0.72 }, 42), 10)
        d = s.smin(d, s.sdfstar(p, { W * 0.5, H * 0.25 }, 46, 21), 10)
        d = s.smin(d, s.sdfrhombus(p, { W * 0.72, H * 0.28 }, 34), 8)
        d = s.smax(d, -s.sdfcircle(p, { W * 0.5, H * 0.5 }, 48), 18)
        local fill = s.sdffill(d, u.softness)
        local edge = s.sdfoutline(d, 3, u.edge)
        local tint = s.mix(
            s.vec3(0.15, 0.65, 1.0),
            s.vec3(1.0, 0.35, 0.55),
            s.uv.x
        )
        return s.vec4(tint * fill + edge, 1)
    end,
})

local function start_term_physics()
    d.physics.clear()
    d.physics.world(0, 180)
    d.camera(0, -40)
    d.physics.body({
        box = { width = 240, height = 4 },
        x = 128,
        y = 36,
        type = "static",
        color = "dim",
    })
    d.physics.body({
        circle = { radius = 8 },
        x = 48,
        y = 4,
        color = "hot",
        restitution = 0.82,
        friction = 0.25,
    })
    d.physics.body({
        box = { width = 24, height = 16 },
        x = 112,
        y = -2,
        color = "cool",
        restitution = 0.4,
        friction = 0.5,
    })
    d.physics.body({
        circle = { radius = 6 },
        x = 176,
        y = -8,
        color = "gold",
        restitution = 0.9,
        friction = 0.2,
    })
    d.physics.body({
        circle = { radius = 5 },
        x = 216,
        y = -16,
        color = "accent",
        restitution = 0.86,
        friction = 0.3,
    })
end

local function draw_terminal()
    d.term.clear()
    d.term.write(1, 0, " D R A W   T E R M I N A L   +   P H Y S I C S ", {
        from = "hot",
        to = "cool",
        mode = "horizontal",
    })
    d.term.write(1, 2, "T toggle   R reset physics   ESC quit", "gold")
    d.term.gradient(2, 4, 8, 3, "hot", "gold", "vertical")
    d.term.gradient(12, 4, 8, 3, "cool", "gold", "diagonal")
    d.term.gradient(22, 4, 8, 3, "hot", "cool", "radial", "#")
    d.term.gradient(32, 4, 8, 3, "gold", "hot", "horizontal", "░")
    d.term.gradient(42, 4, 8, 3, "cool", "fg", "vertical", "▒")

    local pulse = math.floor((0.5 + 0.5 * math.sin(clock * 2.4)) * 58) + 1
    d.term.gradient(2, 8, pulse, 1, "hot", "gold", "horizontal", "█")
    local ch, r, g, b = d.term.read(2, 8)
    d.term.write(1, 9, string.format("read(2,8) = %q  rgb(%d,%d,%d)", ch, r, g, b), "dim")

    d.physics.step(math.min(d.delta(), 0.05))
    d.term.physics(4, "fg", "█")
end

while true do
    clock = clock + d.delta()

    if d.keypress("t") then
        terminal_on = not terminal_on
        if terminal_on then
            d.term.open(64, 20)
            start_term_physics()
        else
            d.term.close()
            d.physics.clear()
            d.camera(0, 0)
        end
    end

    if terminal_on and d.keypress("r") then
        start_term_physics()
    end

    if d.keypress("f") then
        sdf_on = not sdf_on
        d.shader.use(sdf_on and "sdf" or nil)
    end

    if d.keypress("escape") then
        break
    end

    if terminal_on then
        draw_terminal()
    end

    d.clear(bg)
    demo_ball.x = 340 + math.sin(clock * 2) * 8
    d.draw(demo_objects)
    d.text(420, 196, "ellipse / polygon / roundrect / arc", 1, dim)
    d.ellipse(470, 244, 44, 24, cool)
    d.polygon({ { x = 520, y = 220 }, { x = 582, y = 220 }, { x = 551, y = 278 } }, gold)
    d.line.roundRect(500, 292, 90, 38, 12, hot, 2)
    d.arc(420, 300, 34, 200, 340, accent, 3)
    d.text(24, 24, "TERMINAL CANVAS + PHYSICS TEST", 1, fg)
    d.text(24, 48, terminal_on and "terminal: ON" or "terminal: OFF", 1, gold)
    d.text(24, 72, "T toggles draw.term.*", 1, dim)
    d.text(24, 88, "draw.term.gradient uses palette names and ANSI colors", 1, dim)
    d.text(24, 104, "draw.term.physics renders circles, boxes and gravity", 1, dim)
    d.text(24, 120, "R resets terminal physics", 1, dim)
    d.text(24, 144, sdf_on and "SDF shader: ON" or "SDF shader: OFF  (F)", 1, gold)
    d.text(24, 168, string.format("time %.1fs", clock), 1, cool)
    d.text(316, 350, "draw.draw object layer", 1, dim)

    if not d.present() then
        break
    end
end

d.close()
