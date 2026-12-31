local W, H = 960, 540
local d = require("draw")

d.open(W, H, 60)
d.mode("fast")
d.vsync(true)
d.title("draw: physics + music + gamepad")

local bg = d.palette("bg", 9, 11, 20)
local grid = d.palette("grid", 22, 28, 44)
local floor = d.palette("floor", 56, 72, 96)
local wall = d.palette("wall", 42, 54, 74)
local hero = d.palette("hero", 100, 230, 255)
local ball = d.palette("ball", 255, 170, 70)
local crate = d.palette("crate", 170, 110, 255)
local spring = d.palette("spring", 255, 90, 120)
local text = d.palette("text", 220, 240, 255)
local dim = d.palette("dim", 110, 140, 170)
local accent = d.palette("accent", 255, 240, 120)
local void = d.palette("void", 5, 2, 14)
local void_ring = d.palette("voidring", 165, 92, 255)
local light = d.palette("light", 255, 252, 225)
local light_ring = d.palette("lightring", 255, 205, 80)

local GROUP_PLAYER = 1
local GROUP_OBJECT = 2
local BLACK_HOLE = {
    x = W - 188, y = 150, radius = 300,
    strength = 700, max_force = 260,
}
local WHITE_HOLE = {
    x = 188, y = 210, radius = 260,
    strength = -600, max_force = 240,
}

local song_lead = {
    { "E5", 1 }, { "C5", 1 }, { "A4", 1 }, { "C5", 1 },
    { "F5", 1.5 }, { "E5", 0.5 }, { "C5", 1 }, { "A4", 1 },
    { "G4", 1 }, { "C5", 1 }, { "E5", 1 }, { "G5", 1 },
    { "D5", 1.5 }, { "B4", 0.5 }, { "G4", 1 }, { "B4", 1 },
    { "A4", 0.5 }, { "C5", 0.5 }, { "E5", 1 }, { "A5", 1 }, { "G5", 1 },
    { "F5", 1 }, { "A5", 1 }, { "G5", 1 }, { "E5", 1 },
    { "E5", 0.5 }, { "G5", 0.5 }, { "C6", 1 }, { "B5", 1 }, { "G5", 1 },
    { "D5", 1 }, { "G5", 1 }, { "F5", 1 }, { "D5", 1 },
    { "A4", 1 }, { "E5", 1 }, { "A5", 1 }, { "E5", 1 },
    { "F5", 1 }, { "C5", 1 }, { "A4", 1 }, { "C5", 1 },
    { "G5", 1 }, { "E5", 1 }, { "C5", 1 }, { "E5", 1 },
    { "D5", 1 }, { "B4", 1 }, { "G4", 1 }, { "B4", 1 },
    { "A4", 0.5 }, { "C5", 0.5 }, { "F5", 1 }, { "E5", 1 }, { "C5", 1 },
    { "B4", 0.5 }, { "D5", 0.5 }, { "G5", 1 }, { "F5", 1 }, { "D5", 1 },
    { "E5", 1 }, { "A5", 1 }, { "G5", 1 }, { "E5", 1 },
    { "A5", 2 }, { "E5", 1 }, { "C5", 1 },
}

local song_bass = {}
local song_arp = {}
local bass_roots = { { "A2", "E3" }, { "F2", "C3" }, { "C3", "G2" }, { "G2", "D3" } }
local arp_chords = {
    { "A4", "C5", "E5" },
    { "F4", "A4", "C5" },
    { "C5", "E5", "G5" },
    { "G4", "B4", "D5" },
}

for _ = 1, 4 do
    for _, chord in ipairs(arp_chords) do
        for i = 1, 8 do
            song_arp[#song_arp + 1] = { chord[(i - 1) % 3 + 1], 0.5 }
        end
    end
    for _, root in ipairs(bass_roots) do
        song_bass[#song_bass + 1] = { root[1], 1 }
        song_bass[#song_bass + 1] = { root[1], 1 }
        song_bass[#song_bass + 1] = { root[2], 1 }
        song_bass[#song_bass + 1] = { root[1], 1 }
    end
end

local song_kick = {}
for _ = 1, 16 do
    song_kick[#song_kick + 1] = { "C2", 0.2 }
    song_kick[#song_kick + 1] = { "rest", 0.8 }
    song_kick[#song_kick + 1] = { "rest", 1 }
    song_kick[#song_kick + 1] = { "C2", 0.2 }
    song_kick[#song_kick + 1] = { "rest", 0.8 }
    song_kick[#song_kick + 1] = { "rest", 1 }
end

local song_bars = 16
d.import.melody("song_lead", { notes = song_lead })
d.import.melody("song_bass", { notes = song_bass })
d.import.melody("song_arp", { notes = song_arp })
d.import.melody("song_kick", { notes = song_kick })
d.import.melody("sfx_jump", { notes = { { "C5", 0.08 }, { "G5", 0.16 } } })
d.import.melody("sfx_hit", { notes = { { "C3", 0.06 }, { "rest", 0.03 }, { "G2", 0.14 } } })
d.import.melody("sfx_spawn", { notes = { { "A4", 0.06 }, { "C5", 0.06 }, { "E5", 0.14 } } })
d.import.melody("sfx_reset", { notes = { { "G3", 0.08 }, { "C4", 0.08 }, { "E4", 0.18 } } })

d.shader.new("crt", {
    uniforms = { amount = 1.0 },
    frag = function(s, u)
        local c = s.tex(s.uv)
        local wave = 0.5 + 0.5 * s.sin(s.uv.y * s.resolution.y * 1.2)
        local edge = s.length(s.uv - s.vec2(0.5, 0.5)) * 0.9
        local vignette = 1.0 - s.clamp(edge, 0.0, 0.45)
        return s.vec4(c.rgb * (1.0 - u.amount * 0.18 * wave) * vignette, c.a)
    end,
})

d.shader.new("bloom", {
    textures = { original = "source" },
    uniforms = { amount = 0.35 },
    frag = function(s, u)
        local base = s.tex(s.uv)
        local glow = s.texlinear("original", s.uv)
        return s.vec4(base.rgb + glow.rgb * u.amount, base.a)
    end,
})

d.shader.new("lua_tint", {
    uniforms = { pulse = 0.05 },
    frag = [[
        local c = s.tex(s.uv)
        local n = 2
        if uv.x < 0.5 and uv.y < 0.5 then
            c += vec4(u.pulse, 0, 0, 0)
        elseif uv.x > 0.75 or uv.y > 0.75 then
            c += vec4(0, 0, pulse, 0)
        else
            c += vec4(0, pulse * 0.4, 0, 0)
        end
        repeat
            n -= 1
        until n <= 0
        for k = 2, 0, -0.5 do
            c += vec4(0.002 * k, 0, 0, 0)
        end
        return c
    ]],
})

local post_mode = 0
local post_sets = { {}, { "crt" }, { "crt", "bloom" }, { "bloom" }, { "lua_tint" } }

local function apply_post()
    local set = post_sets[post_mode + 1]
    d.shader.postFx(#set == 0 and nil or set)
end

d.audio.listener(W * 0.5, H * 0.5, 260)
d.audio.masterVolume(170)
d.audio.musicVolume(155)

local dynamic = {}
local hero_id
local anchor_id
local pendulum_id
local spring_id
local powder_system
local fluid_system
local contacts_total = 0
local contact_cooldown = 0
local spawn_count = 0
local song_speed = 2.0
local song_length = 64 / song_speed
local song_clock = 0

local function play_song()
    d.play("song_lead", 115, song_speed, "square")
    d.play("song_bass", 85, song_speed, "triangle")
    d.play("song_arp", 45, song_speed, "sine")
    d.play("song_kick", 80, song_speed, "sine")
end

local slow = false
local muted = false
local lx, ly, rx, ry = 0, 0, 0, 0
local aim_hit = 0
local aim_x, aim_y = 0.76, -0.65

local function track(id)
    if not id then
        return
    end
    dynamic[#dynamic + 1] = id
    if #dynamic > 48 then
        local old = table.remove(dynamic, 1)
        d.physics.remove(old)
    end
end

local function spawn_orb()
    local hx, hy = d.physics.position(hero_id)
    spawn_count = spawn_count + 1
    local angle = spawn_count * 2.399963
    local radius = 7 + (spawn_count % 4) * 2
    local color = ({ "ball", "crate", "spring" })[(spawn_count - 1) % 3 + 1]
    local id = d.physics.body({
        x = hx + math.cos(angle) * 20,
        y = hy - 18 + math.sin(angle) * 10,
        vx = math.cos(angle) * 210,
        vy = -190 - (spawn_count % 4) * 35,
        circle = { radius = radius },
        restitution = 0.82,
        friction = 0.25,
        lineardamping = 0.15,
        category = GROUP_OBJECT,
        color = color,
    })
    track(id)
    d.play("sfx_spawn", 55, 12, "triangle")
    d.gamepadrumble(0.18, 0.05, 35, 1)
end

local function spawn_crate()
    spawn_count = spawn_count + 1
    local id = d.physics.body({
        x = W * 0.5 + math.sin(spawn_count * 1.7) * 180,
        y = 70,
        vx = math.cos(spawn_count * 1.3) * 60,
        vy = 30,
        angle = spawn_count * 17,
        box = { width = 30, height = 30 },
        restitution = 0.35,
        friction = 0.7,
        lineardamping = 0.1,
        category = GROUP_OBJECT,
        color = "crate",
    })
    track(id)
    d.play("sfx_spawn", 48, 9, "square")
end

local function spawn_orbiters(cx, cy, count, distance, speed, radial, radius, color, phase)
    for i = 1, count do
        local angle = phase + (i - 1) * math.pi * 2 / count
        local orbit = distance + (i % 3) * 18
        local id = d.physics.body({
            x = cx + math.cos(angle) * orbit,
            y = cy + math.sin(angle) * orbit,
            vx = -math.sin(angle) * speed + math.cos(angle) * radial,
            vy = math.cos(angle) * speed + math.sin(angle) * radial,
            circle = { radius = radius },
            restitution = 0.72,
            friction = 0.2,
            lineardamping = 0.02,
            category = GROUP_OBJECT,
            color = color,
        })
        track(id)
    end
end

local function jump_and_pulse()
    local hx, hy = d.physics.position(hero_id)
    local grounded = d.physics.raycast(hx, hy + 16, hx, hy + 46)
    if grounded then
        d.physics.applyImpulse(hero_id, 0, -235)
        d.gamepadrumble(0.3, 0.1, 70, 1)
    end
    for _, id in ipairs(dynamic) do
        local x, y = d.physics.position(id)
        local dx, dy = x - hx, y - hy
        local distance = math.sqrt(dx * dx + dy * dy) + 1
        if distance < 210 then
            local power = (1 - distance / 210) * 155
            d.physics.applyImpulse(id, dx / distance * power, dy / distance * power - 25)
        end
    end
    d.play("sfx_jump", 62, 8, "triangle")
end

local function reset_scene()
    d.physics.clear()
    dynamic = {}
    contacts_total = 0
    contact_cooldown = 0
    spawn_count = 0
    d.physics.world(0, 780)

    d.physics.field({
        kind = "magnet", x = BLACK_HOLE.x, y = BLACK_HOLE.y,
        radius = BLACK_HOLE.radius, strength = BLACK_HOLE.strength,
        falloff = "inverse", maxForce = BLACK_HOLE.max_force,
        category = GROUP_OBJECT, mask = GROUP_OBJECT,
    })
    d.physics.field({
        kind = "magnet", x = WHITE_HOLE.x, y = WHITE_HOLE.y,
        radius = WHITE_HOLE.radius, strength = WHITE_HOLE.strength,
        falloff = "inverse", maxForce = WHITE_HOLE.max_force,
        category = GROUP_OBJECT | GROUP_PLAYER,
        mask = GROUP_OBJECT | GROUP_PLAYER,
    })

    d.physics.body({
        x = W * 0.5, y = H - 24, type = "static",
        box = { width = W, height = 36 }, friction = 0.9, color = "floor",
    })
    d.physics.body({
        x = 8, y = H * 0.5, type = "static",
        box = { width = 16, height = H }, friction = 0.6, color = "wall",
    })
    d.physics.body({
        x = W - 8, y = H * 0.5, type = "static",
        box = { width = 16, height = H }, friction = 0.6, color = "wall",
    })
    d.physics.body({
        x = 735, y = 362, type = "static",
        box = { width = 300, height = 18 }, angle = -18, friction = 0.7, color = "wall",
    })
    d.physics.body({
        x = 390, y = 292, type = "static",
        box = { width = 230, height = 16 }, angle = 14, friction = 0.7, color = "wall",
    })

    anchor_id = d.physics.body({
        x = 285, y = 82, type = "static",
        circle = { radius = 5 }, color = "dim",
    })
    pendulum_id = d.physics.body({
        x = 372, y = 190,
        circle = { radius = 17 }, restitution = 0.45, friction = 0.3,
        lineardamping = 0.12, category = GROUP_OBJECT, color = "spring",
    })
    spring_id = d.physics.joint("spring", anchor_id, pendulum_id, {
        rest = 120, stiffness = 30, damping = 4,
    }    )

    hero_id = d.physics.body({
        x = 120, y = H - 130,
        circle = { radius = 16 }, restitution = 0.2, friction = 0.85,
        lineardamping = 3.0, category = GROUP_PLAYER, color = "hero",
    })

    for i = 1, 7 do
        local id = d.physics.body({
            x = 330 + i * 72, y = 125 - (i % 2) * 45,
            vx = ((i % 3) - 1) * 35, vy = 0,
            circle = { radius = 8 + (i % 3) * 2 },
            restitution = 0.76, friction = 0.3, lineardamping = 0.15,
            category = GROUP_OBJECT, color = "ball",
        })
        track(id)
    end

    for i = 1, 4 do
        local id = d.physics.body({
            x = 590 + i * 34, y = 105 + i * 22,
            angle = i * 13, box = { width = 28, height = 28 },
            restitution = 0.3, friction = 0.75, lineardamping = 0.1,
            category = GROUP_OBJECT, color = "crate",
        })
        track(id)
    end

    spawn_orbiters(BLACK_HOLE.x, BLACK_HOLE.y, 10, 150, 175, -12, 5, "voidring", 0)
    spawn_orbiters(WHITE_HOLE.x, WHITE_HOLE.y, 8, 105, 30, -45, 4, "lightring", math.pi)

    powder_system = d.physics.powder({
        x = W * 0.5 - 155, y = 78, count = 120,
        radius = 2, spacing = 4.2, mass = 1,
        friction = 0.8, cohesion = 3.5, fluidity = 0.9,
        coupling = 0.35, color = { 225, 190, 130 },
    })
    fluid_system = d.physics.fluid({
        x = W * 0.5 + 125, y = 64, count = 80,
        radius = 2.5, spacing = 5, mass = 1,
        viscosity = 0.3, pressure = 18, cohesion = 20000, fluidity = 1.4,
        coupling = 0.5, color = { 90, 165, 255 },
    })
    assert(powder_system:alive() and fluid_system:alive())
    assert(powder_system:kind() == "powder")
    assert(fluid_system:kind() == "fluid")
    assert(powder_system:count() == 120)
    assert(fluid_system:count() == 80)
    local px, py, pvx, pvy, pmass = powder_system:particle(1)
    assert(type(px) == "number" and type(py) == "number")
    assert(type(pvx) == "number" and type(pvy) == "number" and pmass > 0)
    local pstats = d.physics.stats()
    assert(pstats.particles == 200 and pstats.particleSystems == 2)
end

d.physics.callback(function(_, _, _, _, nx, ny, sensor)
    if sensor then
        return
    end
    contacts_total = contacts_total + 1
    if contact_cooldown > 0 then
        return
    end
    contact_cooldown = 0.16
    local strength = math.min(1, math.abs(nx) + math.abs(ny))
    d.play("sfx_hit", 38 + strength * 28, 7, "triangle")
    d.gamepadrumble(0.08 + strength * 0.14, 0.2, 55, 1)
end)

reset_scene()
play_song()

local function keyboard_axis(neg_a, neg_b, pos_a, pos_b)
    local negative = (d.key(neg_a) or d.key(neg_b)) and 1 or 0
    local positive = (d.key(pos_a) or d.key(pos_b)) and 1 or 0
    return positive - negative
end

local elapsed = 0
local typed_text = ""

local function draw_hole(hole, core, ring, phase, inward, time)
    local pulse = 0.5 + 0.5 * math.sin(time * 2.2 + phase)
    d.line.circle(hole.x, hole.y, 62 + pulse * 8, ring, 2)
    d.line.circle(hole.x, hole.y, 86 - pulse * 5, ring, 1)
    d.circle(hole.x, hole.y, inward and 27 or 21, core)
    d.line.circle(hole.x, hole.y, inward and 31 or 25, ring, 2)
    if inward then
        d.circle(hole.x, hole.y, 13, bg)
    else
        d.circle(hole.x, hole.y, 9, ring)
    end
end

while true do
    local dt = d.delta()
    local scale = slow and 0.35 or 1.0
    local sdt = dt * scale
    elapsed = elapsed + sdt
    contact_cooldown = math.max(0, contact_cooldown - sdt)
    song_clock = song_clock + dt

    lx = d.gamepadstick("leftx", 1)
    ly = d.gamepadstick("lefty", 1)
    rx = d.gamepadstick("rightx", 1)
    ry = d.gamepadstick("righty", 1)

    if math.abs(lx) + math.abs(ly) < 0.18 then
        lx = keyboard_axis("a", "left", "d", "right")
        ly = keyboard_axis("w", "up", "s", "down")
    end

    d.physics.applyForce(hero_id, lx * 950, ly * 950)

    if d.gamepadpress("a", 1) or d.keypress("space") then
        spawn_orb()
    end
    if d.gamepadpress("b", 1) or d.keypress("j") then
        jump_and_pulse()
    end
    if d.gamepadpress("x", 1) or d.keypress("r") then
        reset_scene()
        d.play("sfx_reset", 55, 7, "triangle")
        d.gamepadrumble(0.4, 0.2, 100, 1)
    end
    if d.gamepadpress("y", 1) or d.keypress("f1") then
        slow = not slow
    end
    if d.gamepadpress("start", 1) or d.keypress("m") then
        muted = not muted
        d.audio.masterVolume(muted and 0 or 170)
    end
    if d.gamepadpress("dpadup", 1) or d.keypress("c") then
        spawn_crate()
    end
    if d.keypress("p") then
        post_mode = (post_mode + 1) % #post_sets
        apply_post()
    end
    if d.keypress("f11") then
        d.fullscreen(not d.fullscreen())
    end
    local typed = d.textInput()
    if typed ~= "" then
        typed_text = (typed_text .. typed):sub(-48)
    end
    if d.keypress("backspace") then
        typed_text = typed_text:sub(1, -2)
    end

    local contacts = d.physics.step(sdt)

    if song_clock >= song_length then
        song_clock = song_clock - song_length
        play_song()
    end

    local hx, hy = d.physics.position(hero_id)
    local aim_length = math.sqrt(rx * rx + ry * ry)
    if aim_length > 0.25 then
        aim_x = rx / aim_length
        aim_y = ry / aim_length
    end
    local sx, sy = hx + aim_x * 20, hy + aim_y * 20
    local hit_id, hit_x, hit_y = d.physics.raycast(sx, sy, sx + aim_x * 380, sy + aim_y * 380)
    aim_hit = hit_id and hit_id:id() or 0

    d.clear(bg)
    for x = 0, W, 48 do
        d.line(x, 0, x, H, grid)
    end
    for y = 0, H, 48 do
        d.line(0, y, W, y, grid)
    end

    draw_hole(BLACK_HOLE, void, void_ring, 0, true, elapsed)
    draw_hole(WHITE_HOLE, light, light_ring, math.pi, false, elapsed)
    d.text(BLACK_HOLE.x - 38, BLACK_HOLE.y + 100, "BLACK HOLE", 1, void_ring)
    d.text(WHITE_HOLE.x - 38, WHITE_HOLE.y + 98, "WHITE HOLE", 1, light_ring)

    local ax, ay = d.physics.position(anchor_id)
    local px, py = d.physics.position(pendulum_id)
    d.line(ax, ay, px, py, spring, 2)

    if hit_id then
        d.line(sx, sy, hit_x, hit_y, accent, 2)
        d.line.circle(math.floor(hit_x + 0.5), math.floor(hit_y + 0.5), 7, accent, 1)
    else
        d.line(sx, sy, sx + aim_x * 380, sy + aim_y * 380, accent, 1)
    end

    d.physics.draw()
    d.line.circle(math.floor(hx + 0.5), math.floor(hy + 0.5), 19, hero, 2)

    local pad_name = d.gamepadname(1) or "keyboard fallback"
    local state_name = slow and "SLOWMO" or "LIVE"
    local sound_name = muted and "MUTED" or "ON"

    d.rect(16, 16, 760, 96, "bg")
    d.text(26, 24, string.format("PHYSICS  bodies %d  fields %d  contacts %d  ray %s",
        d.physics.bodyCount(), d.physics.fieldCount(), contacts_total,
        aim_hit > 0 and ("hit #" .. aim_hit) or "clear"), 2, text)
    d.text(26, 46, string.format("GAMEPAD  %s", pad_name), 1, dim)
    d.text(26, 60, string.format("left stick %.2f,%.2f   right stick %.2f,%.2f", lx, ly, rx, ry), 1, dim)
    d.text(26, 74, string.format("A orbit  B jump/pulse  X reset  Y %s  START sound %s", state_name, sound_name), 1, dim)
    d.text(26, 88, string.format("song %d bars  spring %d  contacts/frame %d  powder %d  fluid %d",
        song_bars, spring_id, contacts, powder_system:count(), fluid_system:count()), 1, dim)

    d.text(26, H - 50, "black hole pulls  white hole pushes  all dynamic bodies feel the fields", 1, dim)
    d.text(26, H - 34, "keyboard: WASD move  SPACE orb  J jump/pulse  C crate  P postfx  R reset  F1 slow  M mute", 1, dim)
    d.text(26, H - 18, string.format("F11 fullscreen  buffer %dx%d  text: %s", d.width(), d.height(), typed_text), 1, dim)

    local left_cx, left_cy = W - 205, H - 82
    local right_cx, right_cy = W - 105, H - 82
    d.line.circle(left_cx, left_cy, 30, dim, 2)
    d.line.circle(right_cx, right_cy, 30, dim, 2)
    d.line.circle(left_cx + math.floor(lx * 25), left_cy + math.floor(ly * 25), 5, hero, 0)
    d.line.circle(right_cx + math.floor(rx * 25), right_cy + math.floor(ry * 25), 5, accent, 0)
    d.text(left_cx - 32, left_cy + 38, "LEFT", 1, dim)
    d.text(right_cx - 38, right_cy + 38, "RIGHT", 1, dim)

    if d.key("escape") or not d.present() then
        break
    end
end

d.close()
