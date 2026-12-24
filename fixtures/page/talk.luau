-- What a page says is an event of one step, the same on every machine, and of one player:
-- never trust it more than that player's keys. What is owned comes from the relay alone,
-- which read the token the game's server signed.
local COLOURS = { 0x29adff, 0xff004d, 0x00e436 }
local HAT = 7

state.said = {}

local function of(component, player)
    for _, one in each(component) do
        if get(one, component, "player") == player then
            return one
        end
    end
end

function step()
    for _, event in events("page") do
        table.insert(state.said, `{event.player} {event.name}`)
        if event.name == "colour" then
            local colour = COLOURS[event.said.hue]
            if colour then
                set(of("Lamp", event.player), "Rect", "color", colour)
            end
        elseif event.name == "token" then
            local hat = of("Hat", event.player)
            set(hat, "Opacity", "alpha", if table.find(event.said.owned, HAT) then 1 else 0)
        end
    end
    for _, lamp in each("Lamp") do
        local player = get(lamp, "Lamp", "player")
        if input.just_pressed("wave", player) then
            local waves = get(lamp, "Lamp", "waves") + 1
            set(lamp, "Lamp", "waves", waves)
            page.say("waved", { times = waves }, { player = player })
        end
    end
end
