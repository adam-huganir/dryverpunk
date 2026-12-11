-- Manual gearbox switch (docs/tasks/09-manual-gearbox.md). While on, the game's automatic is
-- blocked (game option Vehicle/BlockChangeGear; without it the automatic's shift attempts
-- fight the plugin's writes and surge the car) and the plugin's gearbox (transmission.rs) writes
-- the H-shifter's gear into the transmission. The plugin also needs the car's forward gear
-- count, from the TweakDB gear table (vehicle_data.lua; the first record is reverse).
-- Turning it off, or the mod unloading, sets the option back to false, the game's default.
-- It isn't restored to the value found at start: after a crash with the box on, that value
-- would be our own block, and the automatic would stay blocked. The switch is the plugin
-- setting gearbox.manual (the Mod Settings page): each tick this follows it, and only tells the
-- plugin's gearbox to run (Dryverpunk_SetManualGearbox) once the block is set.
-- A stall turns the game's engine off (TurnEngineOn) until the plugin's gearbox starts it again.

local Plugin = require("plugin_bridge")

local Gearbox = {}

local state = {
    enabled = false,
    message = nil,
    minSpeedsFor = nil,
    minSpeeds = "",
    maxSpeeds = "",
    maxRpms = "",
    wanted = false,
    tries = 0,
    nextTry = 0, -- following the gearbox.manual setting
    engineOff = false, -- this script turned the car's engine off
}

-- Turning the box on retries a block that can't be set (early in loading) once a second,
-- up to MAX_TRIES, then gives up until the setting changes.
local RETRY_EVERY = 1.0
local MAX_TRIES = 30

-- SetBool first, then the string form (SetBool alone fails in game). The message keeps the
-- errors.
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

function Gearbox.setEnabled(on)
    if on then
        -- Without the block the automatic fights the plugin: stay off.
        if not setBlock(true) then return end
    else
        setBlock(false)
    end
    state.enabled = on
    Plugin.setManualGearbox(on)
end

-- Each tick (game thread), whatever telemetry does: follow the gearbox.manual setting.
-- Turning off always applies at once; turning on is retried with a limit (MAX_TRIES).
function Gearbox.follow()
    local wanted = Plugin.setting("gearbox.manual") == "1"
    if wanted ~= state.wanted then
        state.wanted, state.tries, state.nextTry = wanted, 0, 0
    end
    if wanted == state.enabled then return end
    if not wanted then
        Gearbox.setEnabled(false)
    elseif state.tries < MAX_TRIES and os.clock() >= state.nextTry then
        state.tries = state.tries + 1
        state.nextTry = os.clock() + RETRY_EVERY
        Gearbox.setEnabled(true)
        if not state.enabled and state.tries >= MAX_TRIES then
            state.message = (state.message or "") .. " (gave up; switch the setting off and on to retry)"
        end
    end
end

-- The game's engine follows the plugin's stall (its HUD value `stalled`, the engine off until
-- started again): off while stalled, on again once started, and on again if the manual gearbox
-- is turned off while stalled. A car left while stalled is left to the game, which starts the
-- engine of a car the player gets into.
local function followEngine(vehicle)
    local stalled = Plugin.hud(Plugin.HUD.stalled)
    local off = state.enabled and vehicle ~= nil and type(stalled) == "number" and stalled > 0.5
    if off == state.engineOff then return end
    state.engineOff = off
    if vehicle == nil then return end
    local ok, err = pcall(function() vehicle:TurnEngineOn(not off) end)
    if not ok then state.message = "could not turn the engine " .. (off and "off" or "on") .. ": " .. tostring(err) end
end

-- Each tick (game thread), with telemetry: the current car's forward gear count, the gears'
-- minimum and maximum speeds (stalls, and the H-shifter's gears past 6th) and their max engine
-- RPMs (the rev lights' shift points) for the plugin.
function Gearbox.update(Telemetry)
    local gears = Telemetry.inVehicle() and Telemetry.gears() or nil
    local forward = (type(gears) == "table" and #gears > 1) and (#gears - 1) or 0
    Plugin.setGearCount(forward)
    -- Each forward gear's minSpeed and maxSpeed (m/s: the plugin's stall check, and which gear
    -- an H-shifter position means past 6th) and maxEngineRPM (the rev lights), 1st first;
    -- rebuilt when the gear table changes.
    if gears ~= state.minSpeedsFor then
        state.minSpeedsFor = gears
        local speeds, maxSpeeds, rpms = {}, {}, {}
        local fmt = function(v, f) return type(v) == "number" and string.format(f, v) or "nan" end
        for i = 2, (type(gears) == "table" and #gears or 0) do
            table.insert(speeds, fmt(gears[i].minSpeed, "%.3f"))
            table.insert(maxSpeeds, fmt(gears[i].maxSpeed, "%.3f"))
            table.insert(rpms, fmt(gears[i].maxEngineRPM, "%.0f"))
        end
        state.minSpeeds = table.concat(speeds, ";")
        state.maxSpeeds = table.concat(maxSpeeds, ";")
        state.maxRpms = table.concat(rpms, ";")
    end
    Plugin.setGearMinSpeeds(state.minSpeeds)
    Plugin.setGearMaxSpeeds(state.maxSpeeds)
    Plugin.setGearMaxRpms(state.maxRpms)
    followEngine(Telemetry.vehicle())
end

-- An error setting the game option or turning the engine off or on, or nil.
function Gearbox.message() return state.message end

function Gearbox.shutdown()
    if state.enabled then Gearbox.setEnabled(false) end
end

return Gearbox
