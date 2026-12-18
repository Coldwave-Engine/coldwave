-- The web parity runs only: the same skies with the sun casting no shadows. Under ANGLE
-- (WebGL2) a bright physical sun's penumbra is one level off along shadow edges, more
-- often than the lit bound allows (crates/frost_cli/tests/web/space.rs says how often).
local function no_shadows()
    set(find("sky"), "Sky", "shadows", false)
end

function on_scene(name)
    no_shadows()
end

function step(dt)
    no_shadows()
end
