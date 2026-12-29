-- What she feels, a face at a time, and what she says over it: two words of three sounds.
local FEELS = { "smile", "surprised", "angry", "sad", "happy" }
local SAYS = { "aa", "oh", "ee" }

state.steps = 0

local function show(who, face)
    -- A face fades into the next as any clip does, in the seconds its Pose says (scene.toml).
    set(find(who), "Pose", "clip", if face then "face." .. face else "")
end

function step()
    local at = state.steps
    state.steps = at + 1
    if at % 90 == 0 then
        show("feeling", FEELS[at // 90 % #FEELS + 1])
    end
    -- She speaks while she smiles, once.
    if at >= 45 and at < 90 and at % 9 == 0 then
        show("says", SAYS[(at - 45) // 9 % 3 + 1])
    elseif at == 90 then
        show("says", nil)
    end
    -- The lantern goes from one side of her to the other, and past what her neck can.
    local turn = math.sin(at / 60) * 1.4
    local lantern = find("lantern")
    set(lantern, "Transform", "x", math.sin(turn) * 0.8)
    set(lantern, "Transform", "y", 0.28 + math.sin(at / 23) * 0.12)
    set(lantern, "Transform", "z", math.cos(turn) * 0.8)
end
