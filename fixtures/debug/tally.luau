-- Counting, for the walker: a library, so a debugger has a second file to stop in.
local tally = {}

-- Adds one to `seen[key]` and returns the new count.
function tally.count(seen, key)
    local now = (seen[key] or 0) + 1
    seen[key] = now
    return now
end

-- Keeps the largest `value` given for `seen[key]` and returns it.
function tally.most(seen, key, value)
    local most = math.max(seen[key] or 0, value)
    seen[key] = most
    return most
end

return tally
