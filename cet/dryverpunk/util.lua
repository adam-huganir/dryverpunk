-- Small helpers shared by the Dryverpunk CET files.

local Util = {}

-- `f()`, or nil if it raises. Game calls fail while loading and on missing objects.
function Util.try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

-- A CName (or anything name-like) as a Lua string.
function Util.nameOf(n)
    if n == nil then return "?" end
    if type(n) == "string" then return n end
    local s = Util.try(function() return n.value end)
    if type(s) == "string" and s ~= "" then return s end
    s = Util.try(function() return Game.NameToString(n) end)
    if type(s) == "string" then return s end
    return tostring(n)
end

return Util
