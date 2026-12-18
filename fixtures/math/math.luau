-- Folds every bit of a few thousand results of each function into one whole number a
-- function, and keeps the numbers in the world. Only whole-number arithmetic below
-- 2^53 is used for the folding, which is exact everywhere.

-- h with every bit of v folded in.
local function fold(h, v)
    if v ~= v then return (h * 33 + 1) % 2147483648 end
    if v == math.huge or v == -math.huge then return (h * 33 + 2) % 2147483648 end
    local m, e = math.frexp(v)
    local n = math.abs(m) * 9007199254740992
    local lo = n % 16777216
    local mid = math.floor(n / 16777216) % 16777216
    local hi = math.floor(n / 281474976710656)
    h = (h * 33 + lo) % 2147483648
    h = (h * 33 + mid) % 2147483648
    h = (h * 33 + hi) % 2147483648
    h = (h * 33 + e + 2048) % 2147483648
    if m < 0 then h = (h * 33 + 7) % 2147483648 end
    return h
end

local count = 4096

local function over(low, high, f)
    local h = 5381
    for i = 0, count - 1 do
        h = fold(h, f(low + (high - low) * i / count, i))
    end
    return h
end

-- Tables keyed by whole numbers too large for 32 bits, which is what an entity's
-- number is once its slot has been used a second time. Every value put in is added up
-- as it is read back: 4 * (1 + 2 + ... + 64) when none is lost.
local function keys()
    local found = 0
    for i = 0, 63 do
        local key = 4294967296 * (i % 7 + 1) + i
        local held = {}
        held[key] = i + 1
        held[-key] = i + 1
        held[key * 1048576] = i + 1
        local made = { [key] = i + 1 }
        found += (held[key] or 0) + (held[-key] or 0) + (held[key * 1048576] or 0) + (made[key] or 0)
    end
    return found
end

function step(dt)
    if state.done then return end
    state.done = true
    local sums = {
        sin = over(-20, 20, math.sin) + over(-1e6, 1e6, math.sin),
        cos = over(-20, 20, math.cos) + over(-1e6, 1e6, math.cos),
        tan = over(-1.5, 1.5, math.tan),
        asin = over(-1, 1, math.asin),
        acos = over(-1, 1, math.acos),
        atan = over(-50, 50, math.atan),
        atan2 = over(-7, 7, function(y, i) return math.atan2(y, (i % 64) / 8 - 4) end),
        sinh = over(-12, 12, math.sinh),
        cosh = over(-12, 12, math.cosh),
        tanh = over(-12, 12, math.tanh),
        exp = over(-30, 30, math.exp),
        log = over(0.001, 1000, math.log) + over(0.001, 1000, function(x, i) return math.log(x, 2 + i % 9) end),
        log10 = over(0.001, 1000, math.log10),
        pow = over(0.01, 12, function(x, i) return math.pow(x, (i % 23) / 4 - 2.5) end)
            + over(-9, 9, function(x, i) return math.pow(x, i % 7) end),
        sqrt = over(0, 1e9, math.sqrt),
        noise = over(-40, 40, function(x, i) return math.noise(x, x * 0.37 + 1, (i % 13) * 0.21) end),
        lerp = over(-3, 3, function(x, i) return math.lerp(x * 1.7, 0.3 - x, (i % 101) / 100) end),
        fmod = over(-900, 900, function(x, i) return math.fmod(x, 0.7 + (i % 5)) + x % 1.3 end),
        -- The `^` operator is the interpreter's own. These three powers it works out by
        -- multiplying and by the square root; any other it hands to the machine's C
        -- library, which is why scripts have `math.pow`.
        caret = over(-9, 9, function(x) return x ^ 2 + x ^ 3 end) + over(0, 900, function(x) return x ^ 0.5 end),
        keys = keys(),
    }
    local e = find("sums")
    for name, sum in pairs(sums) do
        set(e, "Sums", name, sum % 2147483648)
        print(name, sum % 2147483648)
    end
end
