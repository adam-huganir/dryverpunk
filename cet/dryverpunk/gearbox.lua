-- Manual gearbox switch (docs/tasks/09-manual-gearbox.md). While on, the game's automatic is
-- blocked (game option Vehicle/BlockChangeGear; without it the automatic's shift attempts
-- fight the plugin's writes and surge the car) and the plugin's gearbox (gearbox.rs) writes
-- the H-shifter's gear into the transmission. The plugin also needs the car's forward gear
-- count, from the TweakDB gear table (telemetry.lua; the first record is reverse).
-- Turning it off, or the mod unloading, restores the option.

local Gearbox = {}

local state = { enabled = false, originalBlock = nil, message = nil }

local function try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

local function setBlock(on)
    local ok = pcall(function() GameOptions.SetBool("Vehicle", "BlockChangeGear", on) end)
    state.message = ok and nil or "could not set Vehicle/BlockChangeGear"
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
end

function Gearbox.draw()
    local on = ImGui.Checkbox("Manual gearbox (H-shifter; blocks the automatic)", state.enabled)
    if on ~= state.enabled then setEnabled(on) end
    if state.message then ImGui.Text(state.message) end
end

function Gearbox.shutdown()
    if state.enabled then setEnabled(false) end
end

return Gearbox
