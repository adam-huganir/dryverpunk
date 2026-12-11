-- Dryverpunk telemetry collector (docs/tasks/05-vehicle-telemetry.md).
--
-- Reads what vehicle state is available every tick, for the `cet` stream of the plugin's
-- `.drvp` recordings and the export telemetry window (export_telemetry.lua):
--   * direct values: vehicle blackboard (speed, RPM, gear), script getters, flags
--   * derived values: forward/lateral velocity, body slip, yaw rate, g-forces and the
--     per-tick velocity change, from GetLinearVelocity and GetWorldForward
-- What the plugin itself knows (its gearbox, steering, pedals, force feedback, the car physics
-- it reads from memory) it records in its own streams.
-- Passes the plugin the car's full lock and the blackboard gear and RPM (memory scan
-- references); the car's TweakDB data is read by vehicle_data.lua.
-- With the debug tools off (the plugin setting debug.enabled) only what the plugin and the
-- gearbox need is read: the blackboard gear and RPM, the full lock and the gear table. No
-- recording, wheel preset files or method dump.

local Util = require("util")
local Plugin = require("plugin_bridge")
local VehicleData = require("vehicle_data")
local ReflectionDump = require("reflection_dump")
local MemscanUi = require("memscan_ui")

local try, nameOf = Util.try, Util.nameOf

local Telemetry = {}

local GRAVITY = 9.81
-- Assumed wheelbase for the road-wheel angle estimate (m); the real one isn't read yet.
local WHEELBASE = 2.8
-- Plugin input modes (Dryverpunk_InputMode).
local INPUT_MODE_NAMES = { [0] = "off", [1] = "direct" }

-- IsSkidding thresholds swept each tick, ascending.
local SLIP_THRESHOLDS = { 0.02, 0.05, 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 5.0 }

-- VehicleDef blackboard entries read every tick, by type (NativeDB, game 2.5).
local BB_FLOATS = {
    "SuspensionTransversalForce",
    "SuspensionLongitudinalForce",
    "MeanSlipRatio",
    "DeclutchTimer",
    "HandlingPenalty",
    "BikeTilt",
}
local BB_INTS = { "IsHandbraking", "DamageState" }
local BB_BOOLS = { "Collision", "IsInWater" }

local atan2 = math.atan2 or math.atan

local state = {
    inVehicle = false,
    name = "",
    pushedVehicle = nil,
    order = {},
    seen = {},
    values = {},
    units = {},
    prev = nil,
    blackboard = nil, -- discovered VehicleDef entries { name, kind }
    showBlackboard = false,
    -- The `.drvp` file the `cet` stream goes to (its plugin number, 0 none) and its columns.
    file = 0,
    columns = nil,
    message = nil,
}

local function dot(a, b) return a.x * b.x + a.y * b.y + a.z * b.z end
local function length(a) return math.sqrt(dot(a, a)) end
local function wrapAngle(a)
    while a > math.pi do
        a = a - 2 * math.pi
    end
    while a < -math.pi do
        a = a + 2 * math.pi
    end
    return a
end

-- Record one field for this tick: value and unit.
local function put(name, value, unit)
    if not state.seen[name] then
        state.seen[name] = true
        table.insert(state.order, name)
    end
    state.values[name] = value
    state.units[name] = unit or ""
end

-- The blackboard's speed, gear, RPM and physics outputs; the gear and RPM also go to the plugin
-- as the memory scan's references.
local function readBlackboard(bb, defs)
    put("bb SpeedValue", try(function() return bb:GetFloat(defs.SpeedValue) end))
    local gear = try(function() return bb:GetInt(defs.GearValue) end)
    local rpm = try(function() return bb:GetFloat(defs.RPMValue) end)
    put("bb RPMValue", rpm, "rpm")
    put("bb GearValue", gear)
    if type(gear) == "number" and type(rpm) == "number" then Plugin.setRefs(gear, rpm) end
    -- Physics outputs on the vehicle blackboard (found in NativeDB, VehicleDef).
    for _, name in ipairs(BB_FLOATS) do
        put("bb " .. name, try(function() return bb:GetFloat(defs[name]) end))
    end
    for _, name in ipairs(BB_INTS) do
        put("bb " .. name, try(function() return bb:GetInt(defs[name]) end))
    end
    for _, name in ipairs(BB_BOOLS) do
        local value = try(function() return bb:GetBool(defs[name]) end)
        put("bb " .. name, value)
        -- The plugin quietens the landing thump and the stall shake in water.
        if name == "IsInWater" then Plugin.setInWater(value == true) end
    end
end

-- Script getters and properties of the vehicle, and its damage.
local function readVehicle(vehicle)
    put("input mode", Plugin.inputMode())
    put("GetCurrentSpeed", try(function() return vehicle:GetCurrentSpeed() end))
    put("IsPlayerDriver", try(function() return vehicle:IsPlayerDriver() end))
    put("IsEngineTurnedOn", try(function() return vehicle:IsEngineTurnedOn() end))
    -- IsSkidding(wheelSlipThreshold: Float): true when some wheel's slip is over the
    -- threshold. Sweeping thresholds gives the highest one exceeded, a coarse wheel slip.
    local slip = 0
    for _, threshold in ipairs(SLIP_THRESHOLDS) do
        if try(function() return vehicle:IsSkidding(threshold) end) then
            slip = threshold
        else
            break
        end
    end
    put("wheel slip >=", slip)
    put("IsInAir", try(function() return vehicle:IsInAir() end))
    put("IsFlippedOver", try(function() return vehicle:IsFlippedOver() end))
    put("IsLeaningOnOneWheel", try(function() return vehicle:IsLeaningOnOneWheel() end))
    put("AreFrontWheelsCentered", try(function() return vehicle:AreFrontWheelsCentered() end))
    put("GetTotalMass", try(function() return vehicle:GetTotalMass() end), "kg")
    -- Damage (NativeDB "Vehicle damage"): the vehicle's Health stat pool as a
    -- percentage, and VehicleComponent.damageLevel (likely the smoke and fire stage).
    put(
        "health",
        try(
            function()
                return Game.GetStatPoolsSystem()
                    :GetStatPoolValue(vehicle:GetEntityID(), gamedataStatPoolType.Health, true)
            end
        ),
        "%"
    )
    put("damage level", try(function() return vehicle:GetVehicleComponent().damageLevel end))
    -- Tires (NativeDB "Vehicle damage"): which tire the game says is flat: -1 none, else one index
    -- (likely the lowest flat tire). "flat tire mask" is the plugin's view.
    put("flat tire index", try(function() return vehicle:GetFlatTireIndex() end))
    -- Per-car constants: the engine's RPM range and the gear table's length (TweakDB).
    local rpmIdle, rpmMax = VehicleData.rpmRange()
    local gears = VehicleData.gears()
    put("rpm max", rpmMax, "rpm")
    put("rpm idle", rpmIdle, "rpm")
    put("gear count", gears and #gears or nil)
    -- Script properties of vehicleBaseObject (found in the method dump).
    put("prop acceleration", try(function() return vehicle.acceleration end))
    put("prop deceleration", try(function() return vehicle.deceleration end))
    put("prop burnout", try(function() return vehicle.burnout end))
    put("prop isReversing", try(function() return vehicle.isReversing end))
    put("prop isOnGround", try(function() return vehicle.isOnGround end))
    put("prop bumpedRecently", try(function() return vehicle.bumpedRecently end))
    put("prop bumpTimestamp", try(function() return vehicle.bumpTimestamp end))
    put("prop hitTimestamp", try(function() return vehicle.hitTimestamp end))
end

-- Derived kinematics. World is z-up; heading is counter-clockwise from +x, so a right turn
-- (clockwise from above) lowers it.
local function readMotion(vehicle, dt)
    local vel = try(function() return vehicle:GetLinearVelocity() end)
    local fwd = try(function() return vehicle:GetWorldForward() end)
    if not (vel and fwd) then return end
    local right = { x = fwd.y, y = -fwd.x, z = 0 }
    local rightLength = math.sqrt(right.x * right.x + right.y * right.y)
    if rightLength > 0 then
        right.x, right.y = right.x / rightLength, right.y / rightLength
    end
    local vx, vy = dot(vel, fwd), dot(vel, right)
    put("|v|", length(vel), "m/s")
    put("v_x forward", vx, "m/s")
    put("v_y right", vy, "m/s")
    put("v_z", vel.z, "m/s")
    put("body slip", math.deg(atan2(vy, math.max(math.abs(vx), 0.5))), "deg")
    local heading = atan2(fwd.y, fwd.x)
    if state.prev and dt > 0 then
        local p = state.prev
        local yawRate = -wrapAngle(heading - p.heading) / dt
        put("yaw rate right+", math.deg(yawRate), "deg/s")
        -- Road-wheel angle the motion implies (no-slip bicycle: tan delta = yaw * L / v).
        -- Compare with the commanded `wheel steer`.
        put("road wheel est", vx > 4 and math.deg(math.atan(yawRate * WHEELBASE / vx)) or 0, "deg")
        local dv = { x = vel.x - p.vel.x, y = vel.y - p.vel.y, z = vel.z - p.vel.z }
        put("a_long", dot(dv, fwd) / dt / GRAVITY, "g")
        put("a_lat right+", dot(dv, right) / dt / GRAVITY, "g")
        put("|dv| tick", length(dv), "m/s")
    end
    state.prev = { heading = heading, vel = { x = vel.x, y = vel.y, z = vel.z } }

    -- Collision force in the vehicle frame (GetCollisionForce, a world vector).
    local hit = try(function() return vehicle:GetCollisionForce() end)
    if hit then
        put("collision |F|", length(hit))
        put("collision fwd", dot(hit, fwd))
        put("collision right", dot(hit, right))
    end
end

-- Every blackboard entry, for the "all blackboard entries" option.
local function readAllBlackboard(bb, defs)
    if not state.blackboard then
        state.blackboard, state.message = ReflectionDump.blackboardEntries()
    end
    for _, e in ipairs(state.blackboard) do
        local read = ReflectionDump.readers[e.kind]
        local value = read and try(function() return read(bb, defs[e.name]) end)
        put("bb." .. e.name, value, read and "" or e.kind)
    end
end

-- Field and unit separators of the plugin's `cet` stream (plugin/src/natives/recording.rs).
local SEP, UNIT_SEP = "\31", "\30"

-- Send this tick's values to the plugin's open `.drvp` file, if one is open. A new file gets
-- the columns read so far (numbers, flags and text); fields first seen later wait for the next
-- file.
local function sendRow()
    local file = Plugin.recordingId() or 0
    if file == 0 then
        state.file, state.columns = 0, nil
        return
    end
    if file ~= state.file then
        state.file, state.columns = file, {}
        local declared = {}
        for _, name in ipairs(state.order) do
            local v = state.values[name]
            local kind = type(v)
            if kind == "number" or kind == "boolean" or kind == "string" then
                table.insert(state.columns, name)
                local column = (kind == "string" and "$" or "") .. name:gsub("[\30\31]", " ")
                local unit = state.units[name] or ""
                table.insert(declared, unit ~= "" and (column .. UNIT_SEP .. unit) or column)
            end
        end
        if not Plugin.logSchema(table.concat(declared, SEP)) then state.columns = {} end
    end
    if #state.columns == 0 then return end
    local row = {}
    for i, name in ipairs(state.columns) do
        local v = state.values[name]
        if type(v) == "boolean" then v = v and 1 or 0 end
        if type(v) == "number" then
            -- NaN (an unreadable value) is sent empty.
            row[i] = v == v and string.format("%.9g", v) or ""
        elseif type(v) == "string" then
            row[i] = (v:gsub("[\30\31]", " "))
        else
            row[i] = ""
        end
    end
    Plugin.logRow(table.concat(row, SEP))
end

local function mountedVehicle()
    local player = Game.GetPlayer()
    return player and try(function() return Game.GetMountedVehicle(player) end)
end

-- `debug`: the debug tools are on (the plugin setting debug.enabled); off, only what the plugin
-- and the gearbox need is read, and nothing is recorded.
function Telemetry.update(dt, debug)
    local vehicle = mountedVehicle()
    if vehicle == nil then
        state.pushedVehicle = nil
        state.inVehicle = false
        state.prev = nil
        return
    end
    state.inVehicle = true
    state.name = nameOf(try(function() return vehicle:GetDisplayName() end))

    put("dt", dt * 1000, "ms")
    local bb = try(function() return vehicle:GetBlackboard() end)
    local defs = try(function() return GetAllBlackboardDefs().Vehicle end)
    if bb and defs then readBlackboard(bb, defs) end
    VehicleData.read(vehicle, debug)
    local recordName = VehicleData.recordName() or ""
    -- Pushed again whenever the plugin sees a new vehicle (a new generation), so the info it
    -- keeps is always this car's, even after a switch with no unmounted frame between.
    local generation = Plugin.vehicleGeneration()
    local infoKey = state.name .. "\0" .. recordName .. "\0" .. tostring(generation)
    if generation ~= nil and state.pushedVehicle ~= infoKey then
        Plugin.setVehicleInfo(state.name, recordName, generation)
        state.pushedVehicle = infoKey
    end
    -- Steering values are set at CET onInit (startup_tweaks.lua).
    -- Numbers identify the car in recordings too: its full lock.
    local maxWheelTurnDeg = VehicleData.maxWheelTurnDeg()
    put("max wheel turn deg", maxWheelTurnDeg, "deg")
    -- The plugin needs the car's full lock to turn the wheel into a road-wheel angle
    -- (aligning torque).
    if type(maxWheelTurnDeg) == "number" then Plugin.setMaxWheelTurn(maxWheelTurnDeg) end
    if not debug then return end

    readVehicle(vehicle)
    readMotion(vehicle, dt)
    if state.showBlackboard and bb then readAllBlackboard(bb, defs) end
    sendRow()
end

-- Latest value of a field (nil if never read), and whether the player is in a vehicle.
-- Used by the export telemetry window (export_telemetry.lua).
function Telemetry.value(name) return state.values[name] end
function Telemetry.inVehicle() return state.inVehicle end
function Telemetry.vehicleName() return state.name end

-- The current car's idle and max RPM, and its gear table (vehicle_data.lua).
Telemetry.rpmRange = VehicleData.rpmRange
Telemetry.tireScales = VehicleData.tireScales
Telemetry.tireFriction = VehicleData.tireFriction
Telemetry.gears = VehicleData.gears

-- Write vehicle-methods.txt (Dump vehicle methods button).
function Telemetry.dump()
    local vehicle = mountedVehicle()
    if vehicle then
        state.message = ReflectionDump.methods(vehicle, VehicleData.lines())
    else
        state.message = "get in a vehicle to dump its methods"
    end
end

-- Controls for the Dryverpunk debug window (window.lua draws the window around them).
-- Recordings: the newest file, shown in Explorer or zipped with the plugin log for a bug report
-- (docs/using/reporting-a-bug.md), so nobody has to search the game folder for them.
function Telemetry.drawRecordings()
    local last = Plugin.lastRecording() or ""
    ImGui.Text("Last recording: " .. (last ~= "" and last or "none yet"))
    if last == "" then return end
    if ImGui.Button("Show in folder") then state.message = Plugin.showLastRecording() end
    ImGui.SameLine()
    if ImGui.Button("Make bug report zip") then state.message = Plugin.makeBugReport() end
    if ImGui.IsItemHovered() then
        ImGui.SetTooltip(
            "Zips the last recording and the plugin log, then opens Explorer with the zip selected:\n"
                .. "drag it into the GitHub issue. Explorer takes the focus (exclusive fullscreen minimizes the game)."
        )
    end
end

-- No value table: the dashboard values are in the export telemetry window, and everything
-- else is in `.drvp` recordings.
function Telemetry.drawControls()
    local recording = (Plugin.recordingId() or 0) ~= 0
    if ImGui.Button(recording and "Stop recording (record key)" or "Record .drvp + memory scan (record key)") then
        Plugin.recordToggle()
    end
    ImGui.SameLine()
    if ImGui.Button("Dump vehicle methods") then Telemetry.dump() end
    -- Follows the general.enabled setting (Mod Settings).
    ImGui.Text("Input: " .. (INPUT_MODE_NAMES[Plugin.inputMode()] or "?"))
    ImGui.SameLine()
    -- Takes effect from the next recording: a file's columns are fixed when it opens.
    state.showBlackboard = ImGui.Checkbox("Record all blackboard entries", state.showBlackboard)
    Telemetry.drawRecordings()
    MemscanUi.draw(VehicleData.wheelFindLines(), state.inVehicle)
    if state.message then ImGui.Text(state.message) end
    if not state.inVehicle then return end
    local lines = VehicleData.lines()
    if lines and ImGui.CollapsingHeader("Drive model steering (TweakDB)") then
        for _, line in ipairs(lines) do
            ImGui.Text(line)
        end
    end
end

return Telemetry
