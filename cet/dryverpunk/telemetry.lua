-- Dryverpunk telemetry collector (docs/tasks/05-vehicle-telemetry.md).
--
-- Reads what vehicle state is available every tick, for the CSV (csv_recorder.lua) and the
-- export telemetry window (export_telemetry.lua):
--   * direct values: vehicle blackboard (speed, RPM, gear), script getters, flags
--   * derived values: forward/lateral velocity, body slip, yaw rate, g-forces and the
--     per-tick velocity change, from GetLinearVelocity and GetWorldForward
--   * the plugin's view: its gearbox, steering, pedals, force feedback and the car physics it
--     reads from memory ("phys ..." columns)
-- Passes the plugin the car's full lock and the blackboard gear and RPM (memory scan
-- references); the car's TweakDB data is read by vehicle_data.lua.
-- With the debug tools off (the plugin setting debug.enabled) only what the plugin and the
-- gearbox need is read: the blackboard gear and RPM, the full lock and the gear table. No CSV,
-- wheel preset files or method dump.

local Util = require("util")
local Plugin = require("plugin_bridge")
local VehicleData = require("vehicle_data")
local ReflectionDump = require("reflection_dump")
local CsvRecorder = require("csv_recorder")
local MemscanUi = require("memscan_ui")

local try, nameOf = Util.try, Util.nameOf
local HUD, FFB = Plugin.HUD, Plugin.FFB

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
    physNames = nil,
    time = 0,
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

-- The plugin's view: the wheel, its gearbox, steering, handbrake and paddles, and the force
-- feedback after the safety gate and output shaping (`src/ffb/`).
local function readPlugin()
    -- The physical wheel (normalized -1..1, right positive) and its own pedals, 0..1 (the game's
    -- applied throttle and brake are the props above).
    put("wheel steer", Plugin.steer())
    put("pedal throttle", Plugin.pedal(0))
    put("pedal brake", Plugin.pedal(1))
    put("pedal clutch", Plugin.pedal(2))
    local hud = Plugin.hud
    put("plugin gear", hud(HUD.gear)) -- the manual gearbox's gear, else the game's: -1 N, 0 R
    put("manual gearbox", hud(HUD.manual))
    put("stalled", hud(HUD.stalled))
    put("rim deg", hud(HUD.rim_deg), "deg")
    put("wheel rotation deg", hud(HUD.rotation_deg), "deg")
    put("steer range deg", hud(HUD.steer_range_deg), "deg")
    put("plugin road wheel deg", hud(HUD.road_wheel_deg), "deg")
    put("plugin full lock deg", hud(HUD.full_lock_deg), "deg")
    put("bike", hud(HUD.bike))
    put("autodrive", hud(HUD.autodrive)) -- the game's autodrive is on (the rim then follows the tires)
    put("flat tire mask", hud(HUD.flat_tires)) -- bit 0 front left, 1 front right, 2 rear right, 3 rear left
    put("follow rim deg", hud(HUD.follow_deg), "deg") -- the rim angle the servo turns to; empty when not following
    put("handbrake held", hud(HUD.handbrake))
    put("handbrake lever", hud(HUD.lever))
    put("paddle up", hud(HUD.upshift_paddle))
    put("paddle down", hud(HUD.downshift_paddle))
    put("game rumble left", hud(HUD.rumble_left))
    put("game rumble right", hud(HUD.rumble_right))
    -- Gate: 0 open, 1 no wheel, 2 unfocused, 3 not driving, 4 watchdog, 5 killed, 6 menu /
    -- slowed / photo mode.
    local ffb = Plugin.ffb
    put("ffb requested", ffb(FFB.requested))
    put("ffb out", ffb(FFB.output))
    put("ffb gate", ffb(FFB.gate))
    put("ffb fade", ffb(FFB.fade))
    put("ffb clipped", ffb(FFB.clipped))
    put("ffb soft lock", ffb(FFB.soft_lock))
    put("ffb spring", ffb(FFB.spring))
    put("ffb damper", ffb(FFB.damper))
    put("ffb friction", ffb(FFB.friction))
    put("ffb slip angle", ffb(FFB.slip_angle), "deg")
    put("ffb aligning", ffb(FFB.aligning))
    put("ffb yaw rate", ffb(FFB.yaw_rate), "deg/s")
    put("ffb grip use", ffb(FFB.grip_use))
    put("ffb grip limit", ffb(FFB.grip_limit), "g")
    put("ffb rear slip", ffb(FFB.rear_slip), "deg")
    put("ffb rear slide", ffb(FFB.rear_slide))
    put("ffb vibration", ffb(FFB.vibration))
    put("ffb vibration hz", ffb(FFB.vibration_hz), "Hz")
    put("ffb impact", ffb(FFB.impact))
    put("ffb thump", ffb(FFB.thump))
    put("ffb in air", ffb(FFB.in_air))
    put("ffb wheel slip", ffb(FFB.wheel_slip))
    put("ffb wheelspin", ffb(FFB.wheelspin))
    put("ffb road", ffb(FFB.road))
    put("ffb surface", ffb(FFB.surface))
    put("ffb engine", ffb(FFB.engine_buzz))
    put("ffb shift", ffb(FFB.shift_kick))
    put("ffb limiter", ffb(FFB.rev_limiter))
    -- The vibration cue playing (ffb::Cue): 0 none, 1 front buzz, 2 rear rumble, 3 wheelspin,
    -- 4 thump, 5 stall, 6 limiter, 7 road, 8 shift, 9 engine.
    put("ffb cue", ffb(FFB.cue))
    put("ffb centering", ffb(FFB.centering))
    put("ffb speed damper", ffb(FFB.speed_damper))
    put("rim speed", ffb(FFB.rim_speed))
    -- The wheel effects (ffb/tires.rs) and the manual gearbox's throttle.
    put("ffb load factor", ffb(FFB.load_factor))
    put("ffb front load", ffb(FFB.front_load))
    put("ffb rest load", ffb(FFB.rest_load))
    put("ffb downforce", ffb(FFB.downforce))
    put("ffb counter", ffb(FFB.counter))
    put("ffb torque steer", ffb(FFB.torque_steer))
    put("ffb pull", ffb(FFB.pull))
    put("ffb bump", ffb(FFB.bump))
    put("throttle out", ffb(FFB.throttle_out))
    put("rev cut", ffb(FFB.rev_cut))

    -- The car's physics read from memory by the plugin (game/wheel_phys.rs): the drive model's
    -- maxWheelTurnDeg (should equal "max wheel turn deg"), the rigid body, and each wheel's
    -- runtime data. Column names come from the plugin, once.
    if state.physNames == nil then
        local names = Plugin.physNames()
        if type(names) == "string" and names ~= "" then
            state.physNames = {}
            for name in string.gmatch(names, "[^,]+") do
                table.insert(state.physNames, name)
            end
        end
    end
    for i, name in ipairs(state.physNames or {}) do
        put(name, Plugin.phys(i - 1))
    end
    -- The surface under each wheel (its physics material name; text in the CSV).
    for w = 0, 3 do
        put("phys w" .. w .. " surface", Plugin.physSurface(w) or "")
    end
end

-- Every blackboard entry, for the CSV's "all blackboard entries" option.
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

local function mountedVehicle()
    local player = Game.GetPlayer()
    return player and try(function() return Game.GetMountedVehicle(player) end)
end

-- `debug`: the debug tools are on (the plugin setting debug.enabled); off, only what the plugin
-- and the gearbox need is read, and a CSV being recorded is closed.
function Telemetry.update(dt, debug)
    if CsvRecorder.recording() and not debug then state.message = CsvRecorder.stop() end
    state.time = state.time + dt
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
    -- The CSV keeps numbers only, so the car is identified by its full lock.
    local maxWheelTurnDeg = VehicleData.maxWheelTurnDeg()
    put("max wheel turn deg", maxWheelTurnDeg, "deg")
    -- The plugin needs the car's full lock to turn the wheel into a road-wheel angle
    -- (aligning torque).
    if type(maxWheelTurnDeg) == "number" then Plugin.setMaxWheelTurn(maxWheelTurnDeg) end
    if not debug then return end

    readVehicle(vehicle)
    readMotion(vehicle, dt)
    readPlugin()
    if state.showBlackboard and bb then readAllBlackboard(bb, defs) end
    if CsvRecorder.recording() then CsvRecorder.write(state.values, state.time) end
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

-- Start or stop CSV recording (Record CSV button, the record key).
function Telemetry.toggleCsv()
    if CsvRecorder.recording() then
        state.message = CsvRecorder.stop()
    elseif state.inVehicle then
        state.message = CsvRecorder.start(state.order, state.values, state.time)
    else
        state.message = "get in a vehicle to record"
    end
end

-- Start or stop the CSV and the plugin's memory scan together (the record key, F6 by default,
-- or the record button): the scan is set to match the CSV, so a start that failed on one side
-- is evened out next press.
function Telemetry.toggleRecording()
    Telemetry.toggleCsv()
    Plugin.memscanSet(CsvRecorder.recording())
end

-- Write vehicle-methods.txt (Dump vehicle methods button).
function Telemetry.dump()
    local vehicle = mountedVehicle()
    if vehicle then
        state.message = ReflectionDump.methods(vehicle, VehicleData.lines())
    else
        state.message = "get in a vehicle to dump its methods"
    end
end

-- Controls for the Dryverpunk window (window.lua draws the window around them).
-- No value table: the dashboard values are in the export telemetry window, and everything
-- else is in the CSV.
function Telemetry.drawControls()
    local recording = CsvRecorder.recording()
    if ImGui.Button(recording and "Stop recording (record key)" or "Record CSV + memory scan (record key)") then
        Telemetry.toggleRecording()
    end
    ImGui.SameLine()
    if ImGui.Button("Dump vehicle methods") then Telemetry.dump() end
    -- Follows the general.enabled setting (Mod Settings).
    ImGui.Text("Input: " .. (INPUT_MODE_NAMES[Plugin.inputMode()] or "?"))
    ImGui.SameLine()
    state.showBlackboard = ImGui.Checkbox("CSV: all blackboard entries", state.showBlackboard)
    if CsvRecorder.recording() then
        ImGui.Text(string.format("recording %s: %d rows", CsvRecorder.path(), CsvRecorder.rows()))
    end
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

function Telemetry.shutdown()
    if CsvRecorder.recording() then state.message = CsvRecorder.stop() end
end

return Telemetry
