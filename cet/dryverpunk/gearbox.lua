-- Manual gearbox switch (docs/tasks/09-manual-gearbox.md). While on, the game's automatic is
-- blocked (game option Vehicle/BlockChangeGear; without it the automatic's shift attempts
-- fight the plugin's writes and surge the car) and the plugin's gearbox (gearbox.rs) writes
-- the H-shifter's gear into the transmission. The plugin also needs the car's forward gear
-- count, from the TweakDB gear table (telemetry.lua; the first record is reverse).
-- Turning it off, or the mod unloading, sets the option back to false, the game's default.
-- It isn't restored to the value found at start: after a crash with the box on, that value
-- would be our own block, and the automatic would stay blocked. The switch is the plugin
-- setting gearbox.manual (the Mod Settings page): each tick this follows it, and only tells the
-- plugin's gearbox to run (Dryverpunk_SetManualGearbox) once the block is set.

local Gearbox = {}

local state = {
    enabled = false, message = nil, minSpeedsFor = nil, minSpeeds = "",
    wanted = false, tries = 0, nextTry = 0, -- following the gearbox.manual setting
}

-- Turning the box on retries a block that can't be set (early in loading) once a second,
-- up to MAX_TRIES, then gives up until the setting changes.
local RETRY_EVERY = 1.0
local MAX_TRIES = 30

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

function Gearbox.setEnabled(on)
    if on then
        -- Without the block the automatic fights the plugin: stay off.
        if not setBlock(true) then return end
    else
        setBlock(false)
    end
    state.enabled = on
    try(function() return Game.Dryverpunk_SetManualGearbox(on) end)
end

-- Each tick (game thread), whatever telemetry does: follow the gearbox.manual setting.
-- Turning off always applies at once; turning on is retried with a limit (MAX_TRIES).
function Gearbox.follow()
    local wanted = try(function() return Game.Dryverpunk_Setting("gearbox.manual") end) == "1"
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

-- Each tick (game thread), with telemetry: the current car's forward gear count and the
-- gears' minimum speeds for the plugin.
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
        state.minSpeeds = table.concat(speeds, ";")
    end
    try(function() return Game.Dryverpunk_SetGearMinSpeeds(state.minSpeeds) end)
end

function Gearbox.enabled()
    return state.enabled
end

-- An error setting the game option, or nil.
function Gearbox.message()
    return state.message
end

function Gearbox.shutdown()
    if state.enabled then Gearbox.setEnabled(false) end
end

return Gearbox
