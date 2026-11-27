-- Manual gearbox switch (docs/tasks/09-manual-gearbox.md). While on, the game's automatic is
-- blocked (game option Vehicle/BlockChangeGear; without it the automatic's shift attempts
-- fight the plugin's writes and surge the car) and the plugin's gearbox (gearbox.rs) writes
-- the H-shifter's gear into the transmission. The plugin also needs the car's forward gear
-- count, from the TweakDB gear table (telemetry.lua; the first record is reverse).
-- Turning it off, or the mod unloading, restores the option.

local Gearbox = {}

local state = { enabled = false, strict = false, originalBlock = nil, message = nil, minSpeedsFor = nil, minSpeeds = "" }

local function try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

-- SetBool first, then the string form (write test 4 ran with this fallback; SetBool alone
-- fails in game). The message keeps the errors.
local function setBlock(on)
    local ok, err = pcall(function() GameOptions.SetBool("Vehicle", "BlockChangeGear", on) end)
    if not ok then
        local ok2, err2 = pcall(function() GameOptions.Set("Vehicle", "BlockChangeGear", on and "true" or "false") end)
        ok = ok2
        if not ok then err = tostring(err) .. " / " .. tostring(err2) end
    end
    state.message = (not ok) and ("could not set Vehicle/BlockChangeGear: " .. tostring(err)) or nil
    return ok
end

local function setEnabled(on)
    if on then
        if state.originalBlock == nil then
            state.originalBlock = try(function() return GameOptions.GetBool("Vehicle", "BlockChangeGear") end) or false
        end
        -- Without the block the automatic fights the plugin: stay off.
        if not setBlock(true) then return end
    elseif state.originalBlock ~= nil then
        setBlock(state.originalBlock)
    end
    state.enabled = on
    try(function() return Game.Dryverpunk_SetManualGearbox(on) end)
end

-- Each tick (game thread): the current car's forward gear count for the plugin.
function Gearbox.update(Telemetry)
    local gears = Telemetry.inVehicle() and Telemetry.gears() or nil
    local forward = (type(gears) == "table" and #gears > 1) and (#gears - 1) or 0
    try(function() return Game.Dryverpunk_SetGearCount(forward) end)
    -- Each forward gear's minSpeed (m/s), 1st first, for the plugin's stall check; rebuilt
    -- when the gear table changes.
    if gears ~= state.minSpeedsFor then
        state.minSpeedsFor = gears
        local speeds = {}
        for i = 2, (type(gears) == "table" and #gears or 0) do
            local v = gears[i].minSpeed
            table.insert(speeds, type(v) == "number" and string.format("%.3f", v) or "nan")
        end
        state.minSpeeds = table.concat(speeds, ",")
    end
    try(function() return Game.Dryverpunk_SetGearMinSpeeds(state.minSpeeds) end)
    try(function() return Game.Dryverpunk_SetStrictClutch(state.strict) end)
end

function Gearbox.draw()
    local on = ImGui.Checkbox("Manual gearbox (H-shifter; blocks the automatic)", state.enabled)
    if on ~= state.enabled then setEnabled(on) end
    -- Strict clutch (gearbox.rs): for now only stalls at the full minimum speed (else half).
    local strict = ImGui.Checkbox("Strict clutch (stall at full min speed; assists to do)", state.strict)
    if strict ~= state.strict then state.strict = strict end
    if state.message then ImGui.TextWrapped(state.message) end
end

function Gearbox.shutdown()
    if state.enabled then setEnabled(false) end
end

return Gearbox
