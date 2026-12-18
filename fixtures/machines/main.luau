-- The joints fixture: nothing is played. This drives two motors, fires the gun, and
-- writes what it learns into `Tally`.

local PELLET_SPEED = 2400

function step(dt)
    local tally = find("tally")
    local bump = function(field)
        set(tally, "Tally", field, get(tally, "Tally", field) + 1)
    end

    -- The ram goes to and fro. Writing a joint's `speed` changes its motor and nothing
    -- else: its limits stay where they were made.
    local ram = find("ram")
    local x = get(ram, "Transform", "x")
    if x < 505 then
        set(ram, "Joint", "speed", 60)
    elseif x > 605 then
        set(ram, "Joint", "speed", -60)
    end

    -- How far the cart can go before its chassis meets something: a box the size of
    -- the chassis, moved 200 to the right, looking at every layer but the cart's own.
    local chassis = find("chassis")
    local cx, cy = get(chassis, "Transform", "x"), get(chassis, "Transform", "y")
    local met = physics.cast(cx, cy, 48, 10, 200, 0, 0xffff - 4)
    set(tally, "Tally", "ahead", if met then met.fraction * 200 else -1)

    -- A pellet every 40 steps from the left wall, along the line the flap hangs across.
    -- It covers 40 units a step and the flap is 3 thick: every other pellet is a
    -- `bullet`, which is looked for along its whole path.
    state.steps = (state.steps or 0) + 1
    if state.steps % 40 == 0 then
        local bullet = get(tally, "Tally", "fired") % 2 == 0
        spawn("Pellet", "Body", {
            Transform = { x = 20, y = 290 },
            Rect = { w = 4, h = 4, color = if bullet then 0xffffff else 0x8b93a7, layer = 4 },
            Collider = { shape = "circle", w = 4, layer = 8, mask = 8 + 1, density = 0.2 },
            Body = { vx = PELLET_SPEED, gravity = 0, bullet = bullet },
            Pellet = { bullet = bullet },
        })
        bump("fired")
    end

    -- A pellet that touches the flap is spent; one that gets past it is counted at the
    -- far wall. `entity` is the lower slot of the two, so look at both.
    local flap, pellets, spent = find("flap"), {}, {}
    for _, pellet in each("Pellet") do
        pellets[pellet] = true
    end
    for _, event in events("contact_enter") do
        local pellet = if event.entity == flap then event.other elseif event.other == flap then event.entity else nil
        if pellet and pellets[pellet] and not spent[pellet] then
            spent[pellet] = true
            bump(if get(pellet, "Pellet", "bullet") then "hits" else "plain_hits")
        end
    end
    for _, pellet in each("Pellet", "Transform", "Body") do
        if spent[pellet] then
            despawn(pellet)
        elseif get(pellet, "Transform", "x") > 600 or get(pellet, "Body", "vx") < PELLET_SPEED / 2 then
            bump("through")
            despawn(pellet)
        end
    end
end
