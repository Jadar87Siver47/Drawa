local W, H = 900, 600
local d = require("draw")

d.open(W, H, 60)
d.title("draw physics test")

local bg = d.palette("bg", 8, 10, 18)
local fg = d.palette("fg", 230, 240, 255)
local dim = d.palette("dim", 110, 130, 160)
local hot = d.palette("hot", 255, 90, 120)
local cool = d.palette("cool", 80, 180, 255)
local gold = d.palette("gold", 255, 210, 90)
local accent = d.palette("accent", 170, 255, 150)

local passed = 0
local failures = {}

local function check(condition, message)
    if not condition then
        error(message or "check failed", 2)
    end
end

local function near(value, expected, eps, message)
    check(math.abs(value - expected) <= eps, (message or "near") .. ": " .. tostring(value) .. " ~= " .. tostring(expected))
end

local function steps(count, dt)
    for _ = 1, count do
        d.physics.step(dt or 1 / 60)
    end
end

local function reset()
    d.physics.clear()
    d.physics.world(0, 0)
    d.physics.callback(nil)
    d.physics.sleeping(false)
    d.physics.breakdown(500)
end

local function run(name, fn)
    reset()
    local ok, err = pcall(fn)
    if ok then
        passed = passed + 1
        print("PASS " .. name)
    else
        failures[#failures + 1] = name .. ": " .. tostring(err)
        print("FAIL " .. name .. ": " .. tostring(err))
    end
end

run("shader lua syntax", function()
    local sh = d.shader.new("lua_syntax", [[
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
        for n = 0, 2, 0.5 do
            c = c + v4(n * 0.01, 0, 0, 0)
        end
        return c
    ]])
    local src = sh:source()
    check(src:find("#version 450", 1, true) ~= nil, "missing version")
    check(src:find("if (", 1, true) ~= nil, "missing if")
    check(src:find("&&", 1, true) ~= nil, "missing and")
    check(src:find("||", 1, true) ~= nil, "missing or")
    check(src:find("} else {", 1, true) ~= nil, "missing else")
    check(src:find("for (float ", 1, true) ~= nil, "missing for")
    check(src:find("while (", 1, true) ~= nil, "missing while")
    local spec = d.shader.new("lua_spec", {
        frag = [[
            if uv.x < 0.5 then
                return v3(1, 0, 0)
            else
                return v3(0, 0, 1)
            end
        ]],
    })
    check(spec:source():find("out_color = ", 1, true) ~= nil, "missing output")
    sh:remove()
    spec:remove()
end)

run("shader lua syntax modern", function()
    local sh = d.shader.new("lua_modern", {
        uniforms = { tint = { 1, 0.5, 0.25 } },
        frag = [[
            local c = s.tex(s.uv)
            c += vec4(u.tint, 0)
            local n = 3
            n %= 4
            repeat
                n -= 1
            until n <= 0
            for k = 3, 0, -1 do
                c *= vec4(1.0 + 0.01 * k, 1, 1, 1)
            end
            return c
        ]],
    })
    local src = sh:source()
    check(src:find("> 0.0;", 1, true) ~= nil, "missing descending for")
    check(src:find("while (", 1, true) ~= nil, "missing repeat")
    check(src:find("mod(", 1, true) ~= nil, "missing modulo")
    check(src:find("p_0", 1, true) ~= nil, "missing uniform")
    sh:remove()
end)

run("api surface", function()
    local names = {
        "world", "gravity", "clear", "step", "draw", "sleeping", "body", "circle", "box",
        "capsule", "polygon", "edge", "rect", "rectangle", "poly", "line", "segment",
        "position", "velocity", "setPosition", "setVelocity", "applyForce", "applyImpulse",
        "applyTorque", "applyAngularImpulse", "applyForceAt", "applyImpulseAt",
        "gravityScale", "linearDamping", "angularDamping", "friction", "restitution",
        "sensor", "charge", "resistance", "pole", "ccd", "stats", "wake", "filter",
        "field", "fieldRemove", "fieldCount", "fieldClear", "contacts", "callback",
        "queryPoint", "queryCircle", "queryBox", "raycast", "raycastAll", "raycastReflect",
        "bodyCount", "jointCount", "joint", "jointRemove", "spring", "distance", "pin",
        "prismatic", "pinSlot", "rope", "weld", "motor", "softBody", "softBodyRemove",
        "softBodyCount", "softBodies", "particles", "powder", "fluid", "particlesRemove",
        "particlesCount", "particleSystemCount", "particleSystems", "particlesClear",
        "drawParticles", "breakdown", "arcs", "drawArcs", "remove",
    }
    for _, name in ipairs(names) do
        check(type(d.physics[name]) == "function", "missing draw.physics." .. name)
    end
    local help = d.help("physics")
    for _, term in ipairs({
        "draw.physics.body", "draw.physics.field", "draw.physics.queryCircle",
        "applyAngularImpulse", "linearDamping", "angularDamping", "body:sensor",
        "softBody", "particles", "p:pressure", "p:maxVelocity",
    }) do
        check(help:find(term, 1, true) ~= nil, "help missing " .. term)
    end
end)

run("world and body shapes", function()
    local gx, gy = d.physics.world()
    check(gx == 0 and gy == 0)
    gx, gy = d.physics.world(0, 600)
    check(gx == 0 and gy == 600)
    gx, gy = d.physics.gravity(0, 0)
    check(gx == 0 and gy == 0)

    local floor = d.physics.body({
        box = { width = 200, height = 10 },
        x = 100, y = 100, type = "static", color = "dim", category = 2, mask = 4,
    })
    local ball = d.physics.body({
        circle = { radius = 5 }, x = 100, y = 91,
        restitution = 0.4, friction = 0.6, color = "hot",
    })
    check(tostring(floor) == "Body(1)" and tostring(ball) == "Body(2)")
    check(floor:alive() and ball:alive())
    check(d.physics.bodyCount() == 2)

    local category, mask = ball:filter()
    check(category == 0xffffffff and mask == 0xffffffff)
    category, mask = d.physics.filter(ball, 4, 2)
    check(category == 4 and mask == 2)
    d.physics.filter(ball, 0xffffffff, 0xffffffff)

    check(ball:containsPoint(100, 91))
    check(not ball:containsPoint(200, 200))
    local bx, by, ba = ball:position()
    near(bx, 100, 1e-9)
    near(by, 91, 1e-9)
    near(ba, 0, 1e-9)
    local vx, vy, omega = ball:velocity()
    check(type(vx) == "number" and type(vy) == "number" and type(omega) == "number")
    check(ball:mass() > 0 and ball:inertia() > 0 and ball:energy() >= 0)
    check(ball:draw())

    local bodies = { floor, ball }
    bodies[#bodies + 1] = d.physics.circle(10, 10, 3, { mass = 1 })
    bodies[#bodies + 1] = d.physics.box(30, 10, 12, 8)
    bodies[#bodies + 1] = d.physics.rect(50, 10, 12, 8)
    bodies[#bodies + 1] = d.physics.rectangle({ x = 70, y = 10, width = 12, height = 8 })
    bodies[#bodies + 1] = d.physics.capsule(90, 10, 3, 12)
    bodies[#bodies + 1] = d.physics.polygon(110, 10, { -5, -5, 5, -5, 5, 5, -5, 5 })
    bodies[#bodies + 1] = d.physics.poly({ x = 130, y = 10, points = { -5, -5, 5, -5, 5, 5, -5, 5 } })
    local line = d.physics.line(0, 80, 100, 80, { static = true })
    local segment = d.physics.segment({ x1 = 0, y1 = 90, x2 = 100, y2 = 90, static = true })
    bodies[#bodies + 1] = line
    bodies[#bodies + 1] = segment
    local lx, ly = line:position()
    near(lx, 50, 1e-9)
    near(ly, 80, 1e-9)

    local compound = d.physics.body({
        parts = {
            { circle = { radius = 3 } },
            { circle = { radius = 3 }, x = 2 },
            { box = { width = 4, height = 2 }, x = 8 },
            { shape = "triangle", x1 = 0, y1 = 0, x2 = 3, y2 = 0, x3 = 0, y3 = 3, x = 12 },
            { shape = "capsule", radius = 1, height = 4, x = -8 },
        },
        x = 500, y = 10,
    })
    bodies[#bodies + 1] = compound
    local hits = d.physics.queryCircle(500, 10, 10)
    check(#hits == 1 and tostring(hits[1]) == "Body(12)")
    check(d.physics.bodyCount() == #bodies)

    for _, body in ipairs(bodies) do
        check(body:remove())
    end
    check(d.physics.bodyCount() == 0)
end)

run("forces and body state", function()
    d.physics.world(0, 10)
    local body = d.physics.body({
        circle = { radius = 2 }, x = 0, y = 0, weight = 2,
        linearDamping = 0.1, angularDamping = 0.2, ccd = true,
    })
    check(body:mass() == 2)
    check(body:weight() == 20)
    near(body:linearDamping(), 0.1, 1e-9)
    near(body:angularDamping(), 0.2, 1e-9)
    check(body:friction() == 0.5 and body:restitution() == 0)
    check(body:ccd())
    check(d.physics.ccd(body))
    check(body:ccd(false) == false)
    check(d.physics.ccd(body, true))

    check(body:linearDamping(2) == 2)
    check(body:angularDamping(0) == 0)
    check(body:friction(0.25) == 0.25)
    check(body:restitution(0.5) == 0.5)
    check(body:sensor(true))
    check(d.physics.sensor(body, false) == false)
    check(d.physics.linearDamping(body, 1) == 1)
    check(d.physics.angularDamping(body, 0) == 0)
    check(d.physics.friction(body, 0.5) == 0.5)
    check(d.physics.restitution(body, 0.25) == 0.25)
    check(not pcall(function() body:restitution(2) end))
    check(not pcall(function() body:linearDamping(-1) end))

    check(body:gravityScale(0) == 0)
    check(d.physics.gravityScale(body, 1) == 1)
    check(body:charge(5) == 5)
    check(body:resistance(0.25) == 0.25)
    check(body:pole(-1) == -1)
    check(d.physics.charge(body, 10) == 10)
    check(d.physics.resistance(body, 0) == 0)
    check(d.physics.pole(body, 0) == 0)

    check(body:setPosition(10, 20, 90))
    local x, y, angle = body:position()
    near(x, 10, 1e-9)
    near(y, 20, 1e-9)
    near(angle, 90, 1e-6)
    check(body:setVelocity(0, 0, 0))
    check(body:applyAngularImpulse(10))
    check(d.physics.applyAngularImpulse(body, 10))
    steps(1)
    local _, _, spin = body:velocity()
    check(spin > 0)

    body:setVelocity(0, 0, 0)
    check(body:applyForce(0, 100))
    check(body:applyImpulse(0, 20))
    check(d.physics.applyForce(body, 0, 100))
    check(d.physics.applyImpulse(body, 0, 20))
    check(body:applyTorque(10))
    check(d.physics.applyTorque(body, 10))
    check(body:applyForceAt(0, 10, 10, 0))
    check(d.physics.applyForceAt(body, 0, 10, 10, 0))
    check(body:applyImpulseAt(0, 10, 10, 0))
    check(d.physics.applyImpulseAt(body, 0, 10, 10, 0))
    steps(1)
    local _, vy2, omega2 = body:velocity()
    check(vy2 > 0 and omega2 > 0)
    check(body:wake())
    check(body:remove())

    local single = d.physics.body({ circle = { radius = 5 }, x = 0, y = 0, mass = 1 })
    local compound = d.physics.body({
        parts = {
            { circle = { radius = 5 }, x = -20 },
            { circle = { radius = 5 }, x = 20 },
        },
        mass = 2, x = 0, y = 0,
    })
    near(compound:inertia(), 2 * (single:inertia() + 400), 1e-3, "compound inertia")
    check(compound:remove() and single:remove())
end)

run("contacts and callback", function()
    d.physics.world(0, 600)
    local floor = d.physics.body({
        box = { width = 100, height = 10 }, x = 0, y = 20, type = "static",
    })
    local ball = d.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
    d.physics.sleeping(true)
    local hits = 0
    check(d.physics.callback(function(a, b, x, y, nx, ny, sensor)
        check(type(a) == "userdata" and type(b) == "userdata")
        check(type(x) == "number" and type(y) == "number")
        check(type(nx) == "number" and type(ny) == "number")
        check(type(sensor) == "boolean")
        hits = hits + 1
    end))
    steps(120)
    check(ball:sleeping())
    check(hits > 0)
    local contacts = d.physics.contacts()
    check(#contacts >= 1 and contacts[1].sensor == false)
    check(math.abs(contacts[1].ny + 1) < 0.2)
    check(d.physics.callback(nil) == false)
    check(floor:remove() and ball:remove())

    d.physics.clear()
    d.physics.world(0, 0)
    local zone = d.physics.body({
        box = { width = 100, height = 100 }, x = 0, y = 0,
        type = "static", sensor = true,
    })
    local solid = d.physics.body({
        box = { width = 100, height = 100 }, x = 0, y = 0, type = "static",
    })
    check(d.physics.step(1 / 60) == 1)
    contacts = d.physics.contacts()
    check(#contacts == 1 and contacts[1].sensor)
    check(zone:remove() and solid:remove())

    d.physics.clear()
    local sensor_a = d.physics.body({
        circle = { radius = 10 }, x = 0, y = 0, type = "static", sensor = true,
    })
    local sensor_b = d.physics.body({
        circle = { radius = 10 }, x = 5, y = 0, type = "static", sensor = true,
    })
    check(d.physics.step(1 / 60) == 1)
    contacts = d.physics.contacts()
    check(#contacts == 1 and contacts[1].sensor)
    check(tostring(contacts[1].a) == "Body(1)" and tostring(contacts[1].b) == "Body(2)")
end)

run("joints and motors", function()
    local anchor = d.physics.body({
        circle = { radius = 1 }, x = 0, y = 0, type = "static", sensor = true,
    })
    local rope_body = d.physics.body({ circle = { radius = 1 }, x = 10, y = 0 })
    local rope_joint = d.physics.joint("rope", anchor, rope_body, { length = 5 })
    check(rope_joint and d.physics.jointCount() == 1)
    steps(10)
    local x, y = rope_body:position()
    check(math.sqrt(x * x + y * y) <= 6)
    check(d.physics.jointRemove(rope_joint))
    check(d.physics.jointCount() == 0)

    local weld_anchor = d.physics.body({
        circle = { radius = 1 }, x = 20, y = 0, type = "static", sensor = true,
    })
    local weld_body = d.physics.body({ circle = { radius = 1 }, x = 23, y = 0 })
    d.physics.joint("weld", weld_anchor, weld_body, { angle = 45 })
    steps(10)
    x, y = weld_body:position()
    local weld_angle = select(3, weld_body:position())
    check(math.abs(x - 20) < 0.5 and math.abs(y) < 0.5)
    check(weld_angle > 10)

    local motor_anchor = d.physics.body({
        circle = { radius = 1 }, x = 40, y = 0, type = "static", sensor = true,
    })
    local motor_body = d.physics.body({ circle = { radius = 1 }, x = 50, y = 0 })
    d.physics.joint("motor", motor_anchor, motor_body, { speed = 90, torque = 100 })
    steps(1)
    local _, _, omega = motor_body:velocity()
    check(omega > 80 and omega < 100)

    d.physics.clear()
    local a = d.physics.body({ circle = { radius = 2 }, x = 0, y = 0 })
    local b = d.physics.body({ circle = { radius = 2 }, x = 30, y = 0 })
    local shortcuts = {
        d.physics.distance(a, b, { length = 10 }),
        d.physics.spring(a, b, { rest = 10 }),
        d.physics.pin(a, b),
        d.physics.prismatic(a, b, { axis = "x", min = 0, max = 10 }),
        d.physics.pinSlot(a, b, { axis = "y", min = -5, max = 5 }),
        d.physics.rope(a, b, { length = 20 }),
        d.physics.weld(a, b),
        d.physics.motor(a, b, { speed = 10, torque = 5 }),
    }
    for _, joint in ipairs(shortcuts) do
        check(joint)
    end
    check(d.physics.jointCount() == 8)
    steps(1)
    check(d.physics.clear())
    check(d.physics.jointCount() == 0)

    local weld_a = d.physics.body({ circle = { radius = 2 }, x = 0, y = 0 })
    local weld_b = d.physics.body({ circle = { radius = 2 }, x = 40, y = 0 })
    local ok, err = pcall(function()
        return d.physics.joint("weld", weld_a, weld_b, { stiffness = 0.5 })
    end)
    check(not ok and tostring(err):find("stiffness is not supported", 1, true))
    ok, err = pcall(function()
        return d.physics.joint("pin", weld_a, weld_b, { damping = 2 })
    end)
    check(not ok and tostring(err):find("damping must be 0..1", 1, true))
    local soft_rope = d.physics.rope(weld_a, weld_b, { length = 15, stiffness = 0.5, damping = 1 })
    check(soft_rope)
    steps(6)
    local ax, ay = weld_a:position()
    local bx, by = weld_b:position()
    local rope_dist = math.sqrt((bx - ax) ^ 2 + (by - ay) ^ 2)
    check(rope_dist < 40 and rope_dist >= 14.9, "soft rope: " .. tostring(rope_dist))
    check(d.physics.jointRemove(soft_rope))
    check(weld_a:remove() and weld_b:remove())
end)

run("queries and raycasts", function()
    local left = d.physics.body({ circle = { radius = 5 }, x = -20, y = 0, category = 2 })
    local right = d.physics.body({ circle = { radius = 5 }, x = 20, y = 0, category = 4 })
    local hits = d.physics.queryPoint(-20, 0)
    check(#hits == 1 and tostring(hits[1]) == "Body(1)")
    hits = d.physics.queryCircle(0, 0, 30)
    check(#hits == 2)
    hits = d.physics.queryCircle(0, 0, 30, 0xffffffff, 4)
    check(#hits == 1 and tostring(hits[1]) == "Body(2)")
    hits = d.physics.queryBox(0, 0, 100, 20, 0)
    check(#hits == 2)
    hits = d.physics.queryBox(0, 0, 10, 10, 0)
    check(#hits == 0)
    check(left:remove() and right:remove())

    d.physics.clear()
    local near_wall = d.physics.body({
        circle = { radius = 2 }, x = 0, y = 0, type = "static",
    })
    local far_wall = d.physics.body({
        circle = { radius = 2 }, x = 20, y = 0, type = "static",
    })
    local hit, hx, hy, nx, ny, t = d.physics.raycast(-20, 0, 40, 0)
    check(type(hit) == "userdata")
    check(type(hx) == "number" and type(hy) == "number")
    check(type(nx) == "number" and type(ny) == "number")
    check(type(t) == "number")
    local all = d.physics.raycastAll(-20, 0, 40, 0)
    check(#all == 2)
    check(tostring(all[1].body) == "Body(1)" and tostring(all[2].body) == "Body(2)")
    check(all[1].x < all[2].x and all[1].t <= all[2].t)
    check(near_wall:remove() and far_wall:remove())

    d.physics.clear()
    local floor = d.physics.body({
        box = { width = 100, height = 4 }, x = 0, y = 20, type = "static",
    })
    local ceiling = d.physics.body({
        box = { width = 100, height = 4 }, x = 0, y = -10, type = "static",
    })
    local reflected = d.physics.raycastReflect(0, 0, 0, 1, 50, 1)
    check(#reflected == 2)
    check(tostring(reflected[1].body) == "Body(1)" and tostring(reflected[2].body) == "Body(2)")
    check(reflected[1].t < reflected[2].t)
    check(floor:remove() and ceiling:remove())

    d.physics.clear()
    local probe = d.physics.body({ circle = { radius = 5 }, x = 0, y = 0, category = 2, mask = 2 })
    check(#d.physics.queryCircle(0, 0, 10, 2, 2) == 1)
    check(probe:filter(4, 4))
    check(#d.physics.queryCircle(0, 0, 10, 2, 2) == 0)
    check(probe:sensor(true))
    check(probe:remove())
    local soft = d.physics.softBody({
        kind = "disk", x = 0, y = 0, radius = 8, segments = 8, collision = true,
    })
    steps(1)
    check(d.physics.softBodyRemove(soft))
    check(#d.physics.raycastAll(-50, 0, 50, 0) == 0)
end)

run("force fields", function()
    local body = d.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
    local field = d.physics.field({
        kind = "magnet", x = 100, y = 0, radius = 200,
        strength = 100, falloff = "constant",
    })
    check(tostring(field) == "Field(1)")
    check(field:id() == 1 and field:alive())
    check(d.physics.fieldCount() == 1)
    local fx, fy = field:position()
    near(fx, 100, 1e-9)
    near(fy, 0, 1e-9)
    steps(1)
    local x, y = body:position()
    check(x > 0.1 and math.abs(y) < 0.01)

    body:setPosition(0, 0)
    body:setVelocity(0, 0)
    check(field:strength(-100) == -100)
    steps(1)
    x, y = body:position()
    check(x < -0.1)
    check(field:setPosition(100, 0, 0))
    check(field:enabled(false) == false)
    body:setPosition(0, 0)
    body:setVelocity(0, 0)
    steps(1)
    x, y = body:position()
    check(math.abs(x) < 1e-9 and math.abs(y) < 1e-9)
    check(field:enabled(true))
    check(d.physics.fieldRemove(field))
    check(not field:alive() and d.physics.fieldCount() == 0)

    local wind = d.physics.field({
        kind = "wind", x = 0, y = 0, radius = 50, strength = 10, direction = 0,
    })
    body:setPosition(0, 0)
    body:setVelocity(0, 0)
    steps(1)
    x, y = body:position()
    check(x > 0.01)
    check(wind:remove())

    local box_wind = d.physics.field({
        kind = "wind", shape = "box", x = 0, y = 0, width = 100, height = 20,
        strength = 10, direction = 90,
    })
    body:setPosition(0, 0)
    body:setVelocity(0, 0)
    steps(1)
    x, y = body:position()
    check(y > 0.01)
    check(box_wind:remove())

    local vortex = d.physics.field({
        kind = "vortex", x = 0, y = 0, radius = 50, strength = 10,
    })
    body:setPosition(10, 0)
    body:setVelocity(0, 0)
    steps(1)
    x, y = body:position()
    check(y > 0.01)
    check(vortex:remove())

    local drag = d.physics.field({
        kind = "drag", x = 0, y = 0, radius = 50, strength = 1,
    })
    body:setPosition(0, 0)
    body:setVelocity(10, 0)
    steps(1)
    local vx = body:velocity()
    check(vx < 10)
    check(drag:remove())

    d.physics.world(0, 600)
    local buoyancy = d.physics.field({
        kind = "buoyancy", x = 0, y = 0, radius = 50, strength = 1,
    })
    body:setPosition(0, 0)
    body:setVelocity(0, 0)
    steps(1)
    local _, vy = body:velocity()
    check(vy < 0)
    check(buoyancy:remove())
    d.physics.world(0, 0)

    local electric = d.physics.field({
        kind = "electric", x = 100, y = 0, radius = 200,
        strength = 100, falloff = "constant",
    })
    local charged = d.physics.body({ circle = { radius = 2 }, x = 0, y = 0, charge = 1 })
    steps(1)
    x, y = charged:position()
    check(x < -0.1 and math.abs(y) < 0.01)
    local charged_dust = d.physics.particles({
        kind = "powder", x = 0, y = 0, count = 1, radius = 1,
        collision = false, gravityScale = 0, damping = 0,
        pressure = 0, viscosity = 0, cohesion = 0, charge = 1,
    })
    check(charged_dust:charge() == 1)
    steps(1)
    local _, _, edx = charged_dust:particle(1)
    check(edx < -0.1, "electric particle: " .. tostring(edx))
    check(charged_dust:charge(-1) == -1)
    charged_dust:setParticle(1, 0, 0, 0, 0)
    steps(1)
    _, _, edx = charged_dust:particle(1)
    check(edx > 0.1, "electric particle reversed: " .. tostring(edx))
    check(charged_dust:remove() and charged:remove() and electric:remove())

    local magnetic = d.physics.field({
        kind = "magnetic", x = 100, y = 0, radius = 200,
        strength = 100, falloff = "constant",
    })
    local magnet = d.physics.body({
        circle = { radius = 2 }, x = 0, y = 0, magneticPole = 1,
    })
    steps(1)
    x, y = magnet:position()
    check(x < -0.1 and math.abs(y) < 0.01)
    local polarized = d.physics.particles({
        kind = "powder", x = 0, y = 0, count = 1, radius = 1,
        collision = false, gravityScale = 0, damping = 0,
        pressure = 0, viscosity = 0, cohesion = 0, magneticPole = 1,
    })
    check(polarized:pole() == 1 and polarized:pole(-1) == -1)
    steps(1)
    local _, _, mdx = polarized:particle(1)
    check(mdx > 0.1, "magnetic particle: " .. tostring(mdx))
    check(polarized:remove() and magnet:remove() and magnetic:remove())

    local clear_field = d.physics.field({
        kind = "wind", x = 0, y = 0, radius = 20, strength = 1,
    })
    check(clear_field:alive() and d.physics.fieldCount() == 1)
    check(d.physics.fieldClear())
    check(not clear_field:alive() and d.physics.fieldCount() == 0)
end)

run("electricity and magnetism", function()
    local a = d.physics.body({
        circle = { radius = 2 }, x = 0, y = 0, charge = 10, resistance = 0,
    })
    local b = d.physics.body({
        circle = { radius = 2 }, x = 10, y = 0, charge = -10,
    })
    check(a:charge() == 10 and a:resistance() == 0)
    check(b:resistance() == 1)
    check(a:charge(8) == 8 and a:resistance(0.25) == 0.25)
    check(a:pole(-1) == -1)
    check(d.physics.charge(a, 10) == 10)
    check(d.physics.resistance(a, 0) == 0)
    check(d.physics.pole(a, 0) == 0)
    check(d.physics.breakdown(1) == 1)
    check(#d.physics.arcs() == 0)
    steps(1)
    local arcs = d.physics.arcs()
    check(#arcs == 1)
    check(tostring(arcs[1].a) == "Body(1)" and tostring(arcs[1].b) == "Body(2)")
    check(arcs[1].voltage > 0 and arcs[1].current > 0)
    check(math.abs(a:charge()) < 10)
    check(d.physics.drawArcs({ 0.6, 0.8, 1.0, 1.0 }))

    d.physics.clear()
    local source = d.physics.body({
        circle = { radius = 2 }, x = 0, y = 0, charge = 10, resistance = 0,
    })
    local target = d.physics.body({
        circle = { radius = 2 }, x = 10, y = 0, type = "static",
    })
    d.physics.breakdown(1)
    steps(1)
    check(#d.physics.arcs() == 1)
    check(target:charge() > 0 and source:charge() < 10)
    check(d.physics.breakdown(500) == 500)
end)

run("sleeping", function()
    local sleeper = d.physics.body({ circle = { radius = 5 }, x = 0, y = 0 })
    steps(40)
    check(not sleeper:sleeping())
    check(d.physics.sleeping(true))
    steps(40)
    check(sleeper:sleeping())
    check(d.physics.wake(sleeper))
    check(not sleeper:sleeping())
    local insomniac = d.physics.body({
        circle = { radius = 5 }, x = 200, y = 0, sleep = false,
    })
    d.physics.sleeping(true)
    steps(40)
    check(not insomniac:sleeping())
    check(not d.physics.sleeping(false))
end)

run("soft bodies", function()
    local rope = d.physics.softBody({
        kind = "rope", x1 = 0, y1 = 100, x2 = 20, y2 = 100,
        segments = 8, pinned = "start", collision = false, color = "cool",
    })
    check(tostring(rope) == "SoftBody(1)")
    check(rope:alive())
    check(rope:particleCount() == 8)
    local x1, y1 = rope:particle(1)
    local x2, y2 = rope:particle(8)
    near(x1, 0, 1e-5)
    near(y1, 100, 1e-5)
    near(x2, 20, 1e-5)
    near(y2, 100, 1e-5)
    check(rope:setParticle(8, 21, 100))
    local mx, my = rope:particle(8)
    near(mx, 21, 1e-5)
    near(my, 100, 1e-5)
    check(rope:volumeFactor(1.5) == 1.5)
    check(rope:wake())

    local disk = d.physics.softBody({
        kind = "disk", x = 60, y = 100, radius = 5, segments = 12,
        collision = false, color = "gold",
    })
    local volume, rest = disk:volume()
    check(volume > 0 and rest > 0)
    local cx, cy = disk:center()
    check(type(cx) == "number" and type(cy) == "number")

    local grid = d.physics.softBody({
        kind = "grid", x = 100, y = 100, width = 30, height = 30,
        nx = 4, ny = 4, collision = false,
    })
    check(grid:particleCount() == 16)

    local polygon = d.physics.softBody({
        kind = "polygon", x = 150, y = 100,
        points = { -8, -8, 8, -8, 8, 8, -8, 8 }, collision = false,
    })
    check(polygon:particleCount() == 4)

    steps(1)
    check(d.physics.softBodyCount() == 4)
    check(#d.physics.softBodies() == 4)
    local stats = d.physics.stats()
    check(stats.softBodies == 4)
    check(d.physics.softBodyRemove(rope))
    check(d.physics.softBodyCount() == 3)
    check(not rope:remove())
    check(disk:remove() and grid:remove() and polygon:remove())
    check(d.physics.softBodyCount() == 0)
end)

run("particles and fluids", function()
    d.physics.world(0, 10)
    local ball = d.physics.body({
        circle = { radius = 1 }, x = -100, y = 0, weight = 2,
    })
    check(ball:mass() == 2 and ball:weight() == 20)

    local sand = d.physics.particles({
        kind = "powder", x = 0, y = 0, count = 100,
        radius = 1, spacing = 2.1, mass = 1,
    })
    check(tostring(sand) == "Particles(1)")
    check(sand:alive() and sand:count() == 100)
    check(sand:kind() == "powder")
    check(sand:kind("fluid") == "fluid")
    check(sand:kind("powder") == "powder")
    check(sand:radius() == 1)
    check(sand:viscosity(0.5) == 0.5)
    check(sand:fluidity(1.5) == 1.5)
    check(sand:friction(0.5) == 0.5)
    check(sand:cohesion(2) == 2)
    check(sand:gravityScale(1) == 1)
    check(sand:pressure(8) == 8)
    check(sand:damping(0.5) == 0.5)
    check(sand:coupling(2) == 2)
    check(sand:restitution(0.25) == 0.25)
    check(sand:collision(false) == false)
    check(sand:collision(true))
    local r, g, b, a = sand:color()
    check(r >= 0 and g >= 0 and b >= 0 and a == 1)

    local px, py, pvx, pvy, pm = sand:particle(1)
    check(type(px) == "number" and type(py) == "number")
    check(pvx == 0 and pvy == 0 and pm == 1)
    check(sand:setParticle(1, 5, 6, 10, 20))
    local x, y, vx, vy = sand:particle(1)
    check(x == 5 and y == 6 and vx == 10 and vy == 20)
    check(sand:emit(2, 20, 30, 1, 2) and sand:count() == 102)

    local water = d.physics.fluid({
        x = 100, y = 0, count = 50, radius = 1, collision = false,
    })
    check(water:kind() == "fluid")
    check(d.physics.particleSystemCount() == 2)
    check(d.physics.particlesCount() == 152)
    check(#d.physics.particleSystems() == 2)
    check(d.physics.drawParticles())

    local stats = d.physics.stats()
    check(stats.particles == 152 and stats.particleSystems == 2)
    check(stats.particlesMs >= 0)
    steps(1)
    check(d.physics.particlesCount() == 152)

    local motes = d.physics.particles({
        kind = "powder", x = 1000, y = 1000, count = 1,
        radius = 1, spacing = 2.1, damping = 0, gravityScale = 0,
        pressure = 0, viscosity = 0, cohesion = 0, collision = false,
        maxVelocity = 1000, category = 4, mask = 4,
    })
    local category, mask = motes:filter()
    check(category == 4 and mask == 4)
    check(motes:maxVelocity() == 1000)
    local wind = d.physics.field({
        kind = "wind", x = 1000, y = 1000, radius = 100,
        strength = 600, direction = 0, falloff = "constant",
        category = 4, mask = 4,
    })
    local _, _, mvx, mvy = motes:particle(1)
    check(mvx == 0 and mvy == 0)
    steps(1)
    _, _, mvx, mvy = motes:particle(1)
    near(mvx, 10, 1e-6, "particle wind")
    near(mvy, 0, 1e-9)

    category, mask = motes:filter(8, 8)
    check(category == 8 and mask == 8)
    steps(1)
    _, _, mvx, mvy = motes:particle(1)
    near(mvx, 10, 1e-6, "particle filter")
    near(mvy, 0, 1e-9)

    motes:setParticle(1, 1000, 1000, 99999, 0)
    steps(1)
    _, _, mvx = motes:particle(1)
    check(mvx <= 1000.0001)
    check(wind:remove() and motes:remove())

    check(d.physics.particlesClear())
    check(sand:count() == 0 and water:count() == 0)
    check(sand:remove() and not sand:remove())
    check(water:remove())
    check(ball:remove())

    d.physics.world(0, 0)
    local wall = d.physics.body({
        shape = "box", width = 40, height = 20, x = 0, y = 0,
        type = "static", category = 2, mask = 2,
    })
    local grits = d.physics.particles({
        kind = "powder", x = 0, y = -20, count = 1, radius = 1,
        gravityScale = 0, pressure = 0, viscosity = 0, cohesion = 0,
        damping = 0, restitution = 0, category = 2, mask = 2, maxVelocity = 0,
    })
    grits:setParticle(1, 0, -20, 0, 200)
    steps(12)
    local _, gy = grits:particle(1)
    check(gy <= -10.5, "particle-wall collision: " .. tostring(gy))
    grits:filter(4, 4)
    grits:setParticle(1, 0, -20, 0, 200)
    steps(12)
    _, gy = grits:particle(1)
    check(gy > 1, "particle-wall filter: " .. tostring(gy))
    check(grits:remove() and wall:remove())

    local thin = d.physics.body({
        shape = "box", width = 2, height = 400, x = 300, y = 0,
        type = "static", category = 8, mask = 8,
    })
    local fast = d.physics.particles({
        kind = "powder", x = 100, y = 0, count = 1, radius = 2,
        gravityScale = 0, pressure = 0, viscosity = 0, cohesion = 0,
        damping = 0, restitution = 0, collision = true,
        category = 8, mask = 8, maxVelocity = 0,
    })
    fast:setParticle(1, 100, 0, 3000, 0)
    steps(4)
    local fx, _, fvx = fast:particle(1)
    check(fx < 299 and fvx <= 0, "swept wall: " .. tostring(fx))
    fast:filter(16, 16)
    fast:setParticle(1, 100, 0, 3000, 0)
    steps(8)
    fx, _, fvx = fast:particle(1)
    check(fx > 301 and fvx > 0, "swept filter: " .. tostring(fx))
    check(fast:remove() and thin:remove())
end)

run("stats and reset", function()
    local body = d.physics.body({ circle = { radius = 2 }, x = 0, y = 0 })
    local anchor = d.physics.body({ circle = { radius = 1 }, x = 10, y = 0, type = "static" })
    d.physics.spring(body, anchor, { rest = 10 })
    local field = d.physics.field({ kind = "wind", x = 0, y = 0, radius = 50, strength = 1 })
    local rope = d.physics.softBody({ kind = "rope", x1 = 0, y1 = 50, x2 = 20, y2 = 50, segments = 4, collision = false })
    local powder = d.physics.powder({ x = 0, y = 100, count = 10, radius = 1, spacing = 2.1 })
    steps(1)
    local stats = d.physics.stats()
    check(stats.bodies == 2 and stats.joints == 1 and stats.fields == 1)
    check(stats.softBodies == 1 and stats.particles == 10 and stats.particleSystems == 1)
    check(stats.stepMs >= 0 and stats.syncMs >= 0 and stats.contactsMs >= 0)
    check(d.physics.clear())
    check(d.physics.bodyCount() == 0 and d.physics.jointCount() == 0)
    check(d.physics.fieldCount() == 0 and d.physics.softBodyCount() == 0)
    check(d.physics.particleSystemCount() == 0 and d.physics.particlesCount() == 0)
    check(not body:alive() and not anchor:alive() and not field:alive())
    check(not rope:alive() and not powder:alive())

    d.physics.world(100, 200)
    d.physics.sleeping(true)
    d.physics.breakdown(250)
    steps(1)
    check(d.physics.clear())
    local gx, gy = d.physics.gravity()
    check(gx == 100 and gy == 200)
    check(d.physics.sleeping() == true and d.physics.breakdown() == 250)
    check(d.physics.stats().stepMs == 0)
end)

run("tilemap and contact helper", function()
    check(d.physics.bodyCount() == 0)
    d.import.tilemap("physics_map", {
        rows = { { 0, 1 }, { 1, 0 } },
        tiles = {}, size = 16, solid = { 1 },
    })
    check(d.physics.bodyCount() == 2)
    check(d.tilemapRemove("physics_map"))
    check(d.physics.bodyCount() == 0)

    local floor = { square = { x = 0, y = 100, width = 100, height = 10 } }
    local old = { square = { x = 40, y = 80, width = 10, height = 10 } }
    local current = { square = { x = 40, y = 95, width = 10, height = 10 } }
    local angle, x, y = d.contactangle(floor, current, old)
    check(angle == 270)
    check(type(x) == "number" and type(y) == "number")
    check(not pcall(d.contactangle, floor, current, { point = { x = 1, y = 2 } }))
end)

print(string.format("PHYSICS TEST: %d passed, %d failed", passed, #failures))
for _, failure in ipairs(failures) do
    print(failure)
end

local demo_field

local function build_demo()
    d.physics.clear()
    d.physics.world(0, 420)
    d.physics.sleeping(false)
    d.physics.breakdown(500)

    d.physics.box(W * 0.5, H - 24, W - 40, 20, { static = true, color = "dim" })
    d.physics.box(W * 0.5, 40, 24, 180, { static = true, x = W * 0.5, y = 30, color = "dim" })

    local ball = d.physics.circle(160, 120, 14, {
        mass = 1, restitution = 0.82, friction = 0.25, color = "hot",
    })
    local box = d.physics.box(300, 120, 42, 26, {
        mass = 2, restitution = 0.45, friction = 0.5, color = "cool",
    })
    local capsule = d.physics.capsule(430, 120, 10, 30, {
        mass = 1.5, restitution = 0.6, color = "gold",
    })
    local compound = d.physics.body({
        parts = {
            { circle = { radius = 10 } },
            { box = { width = 16, height = 8 }, x = 14 },
        },
        x = 560, y = 120, color = "accent",
    })
    d.physics.rope(ball, box, { length = 70, stiffness = 0.5, damping = 0.2 })
    d.physics.motor(capsule, compound, { speed = 45, torque = 30 })

    d.physics.softBody({
        kind = "rope", x1 = 690, y1 = 80, x2 = 830, y2 = 80,
        segments = 12, pinned = "both", collision = false, color = "cool",
    })
    d.physics.powder({
        x = 180, y = 60, count = 90, radius = 2, spacing = 4.2,
        friction = 0.75, cohesion = 3, color = "gold",
    })
    d.physics.fluid({
        x = 760, y = 60, count = 80, radius = 2.5, spacing = 5,
        pressure = 16, viscosity = 0.8, color = "cool",
    })
    demo_field = d.physics.field({
        kind = "wind", shape = "box", x = 300, y = 260,
        width = 260, height = 120, strength = 90, direction = 0,
        falloff = "linear",
    })
    d.physics.draw()
end

build_demo()

while true do
    local dt = math.min(d.delta(), 1 / 30)

    if d.keypress("escape") then
        break
    end
    if d.keypress("r") then
        build_demo()
    end
    if d.keypress("f") and demo_field:alive() then
        demo_field:enabled(not demo_field:enabled())
    end

    d.physics.step(dt)
    d.clear(bg)
    d.physics.draw()
    d.text(20, 18, string.format("PHYSICS TEST: %d passed, %d failed", passed, #failures), 1, #failures == 0 and accent or hot)
    d.text(20, 40, "R reset   F toggle wind   ESC quit", 1, dim)
    for index, failure in ipairs(failures) do
        if index <= 6 then
            d.text(20, 60 + index * 18, failure, 1, hot)
        end
    end
    d.text(20, H - 34, "bodies " .. d.physics.bodyCount() .. "  joints " .. d.physics.jointCount() .. "  particles " .. d.physics.particlesCount(), 1, fg)

    if not d.present() then
        break
    end
end

d.close()
