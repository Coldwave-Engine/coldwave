-- The node with the focus wears its Halo's ring; the one it left takes it off. The
-- interface says where the focus went with `ui_moved`, about the node.

local RING = 2

function on_scene(name)
    state.ringed = find("music")
    set(state.ringed, "Halo", "ring_width", RING)
end

function step(dt)
    for _, moved in events("ui_moved") do
        if state.ringed then
            set(state.ringed, "Halo", "ring_width", 0)
        end
        set(moved.entity, "Halo", "ring_width", RING)
        state.ringed = moved.entity
    end
end
