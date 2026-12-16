-- Manual gearbox gear table bridge (docs/tasks/09-manual-gearbox.md). The plugin blocks the
-- game's automatic per vehicle (game/gear_hook.rs) and writes the H-shifter's or paddles' gear
-- into the transmission (transmission.rs). This module pushes the current car's TweakDB gear
-- table (vehicle_data.lua; the first record is reverse) so the plugin knows the forward gear
-- count, stall speeds, high-gear speed bands and rev-matching/rev-light RPMs.

local Plugin = require("plugin_bridge")

local Gearbox = {}

local state = {
    minSpeedsFor = nil,
    minSpeeds = "",
    maxSpeeds = "",
    maxRpms = "",
    minRpms = "",
}

-- Each tick (game thread), with telemetry: the current car's forward gear count, the gears'
-- minimum and maximum speeds (stalls, and the H-shifter's gears past 6th) and their max engine
-- RPMs (the rev lights' shift points) for the plugin.
function Gearbox.update(Telemetry)
    local gears = Telemetry.inVehicle() and Telemetry.gears() or nil
    local forward = (type(gears) == "table" and #gears > 1) and (#gears - 1) or 0
    Plugin.setGearCount(forward)
    -- Each forward gear's minSpeed and maxSpeed (m/s: the plugin's stall check, and which gear
    -- an H-shifter position means past 6th), maxEngineRPM (the rev lights) and minEngineRPM
    -- (with the rest, the engine speed each gear needs at a road speed), 1st first;
    -- rebuilt when the gear table changes.
    if gears ~= state.minSpeedsFor then
        state.minSpeedsFor = gears
        local speeds, maxSpeeds, rpms, minRpms = {}, {}, {}, {}
        local fmt = function(v, f) return type(v) == "number" and string.format(f, v) or "nan" end
        for i = 2, (type(gears) == "table" and #gears or 0) do
            table.insert(speeds, fmt(gears[i].minSpeed, "%.3f"))
            table.insert(maxSpeeds, fmt(gears[i].maxSpeed, "%.3f"))
            table.insert(rpms, fmt(gears[i].maxEngineRPM, "%.0f"))
            table.insert(minRpms, fmt(gears[i].minEngineRPM, "%.0f"))
        end
        state.minSpeeds = table.concat(speeds, ";")
        state.maxSpeeds = table.concat(maxSpeeds, ";")
        state.maxRpms = table.concat(rpms, ";")
        state.minRpms = table.concat(minRpms, ";")
    end
    Plugin.setGearMinSpeeds(state.minSpeeds)
    Plugin.setGearMaxSpeeds(state.maxSpeeds)
    Plugin.setGearMaxRpms(state.maxRpms)
    Plugin.setGearMinRpms(state.minRpms)
end

return Gearbox
