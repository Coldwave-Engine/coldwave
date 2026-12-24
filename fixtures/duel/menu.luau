-- Duel's menu (lobby.toml): HOST and JOIN ask the network, which the program does after
-- the step; PLAY ALONE starts the court here. While the network waits, the status line
-- says what for, in the words the window's title says, and CANCEL stops it. Once every
-- player is in, every peer loads the game again at the court, where this script finds no
-- menu and does nothing.

function step(dt)
    local status = find("status")
    if not status then
        return
    end
    for _ in events("host") do
        net.host()
    end
    for _ in events("join") do
        net.join()
    end
    for _ in events("cancel") do
        net.cancel()
    end
    for _ in events("alone") do
        scene.load("court.toml")
    end
    local now = net.state()
    -- Opened by a room's link (link.toml): into that room, with nothing to press.
    if now.invited then
        net.join(now.invited)
    end
    local said = now.words or ""
    if now.refused then
        said = now.refused.code .. ": " .. now.refused.words
    elseif now.phase == "off" then
        said = "this program plays alone"
    end
    set(status, "Text", "text", said)
    set(find("cancel"), "Node", "shown", now.phase == "hosting" or now.phase == "joining")
end
