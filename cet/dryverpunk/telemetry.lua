-- Dryverpunk telemetry explorer (docs/tasks/05-vehicle-telemetry.md).
--
-- Reads what vehicle state is available every tick, for the CSV, the plots and the export
-- telemetry window:
--   * direct values: vehicle blackboard (speed, RPM, gear), script getters, flags
--   * derived values: forward/lateral velocity, body slip, yaw rate, g-forces and the
--     per-tick velocity change, from GetLinearVelocity and GetWorldForward
-- Also reads the car's drive model and gear table (TweakDB), and passes values to the plugin:
-- the car's full lock (Dryverpunk_SetMaxWheelTurn) and the blackboard gear and RPM for memory
-- scans (Dryverpunk_SetRefs).
-- Tools: list every VehicleDef blackboard entry (Codeware reflection), dump the vehicle
-- class's methods to vehicle-methods.txt, record all numeric fields to a CSV file and a
-- memory scan together (F6), and the memory scan controls (pasted poke lines). The plugin's physics readout
-- (Dryverpunk_Phys: per-wheel runtime data from memory) is added to the CSV as "phys ..."
-- columns. Files are written to this mod's folder.
-- With the debug tools off (the plugin setting debug.enabled) only what the plugin and the gearbox
-- need is read: the blackboard gear and RPM, the full lock and the gear table. No CSV, plots,
-- wheel preset files or method dump.

local Telemetry = {}

local HISTORY = 300 -- samples kept per numeric field for the plots
local GRAVITY = 9.81
-- Assumed wheelbase for the road-wheel angle estimate (m); the real one isn't read yet.
local WHEELBASE = 2.8
-- Plugin input modes (Dryverpunk_InputMode).
local INPUT_MODE_NAMES = { [0] = "off", [1] = "xinput", [2] = "direct" }

-- Poke sets planned before a test run, one button each in the Memory scan section, so
-- nothing has to be typed in game. Temporary: replace them per test (docs/memory-scan.md).
-- Lines are path;kind[;value]: with a value it is held every tick (a WRITE, can crash the
-- game if wrong), without one it is only watched. `find path;kind;value[;size]` searches
-- once (path * = every block the vehicle points to).
local POKE_PRESETS = {
    {
        name = "1: physics check (watch only)",
        lines = table.concat({
            "0x2d0 0xc50;f32   # maxWheelTurnDeg on 2.5 (0xc10 in the fork), = TweakDB",
            "0x2d8 0x1bc;f32   # total mass (kg)",
            -- Wheel blocks on 2.5: 0x5e0 + i*0x190; steering angle at +0x104 (docs/memory-layout.md).
            "0x2d0 0x6e4;f32   # front left steering angle",
            "0x2d0 0x874;f32   # front right steering angle",
            "0x2d0 0x700;f32   # front left spring compression",
            "0x2d0 0x620;u64   # front left block's rigid body pointer",
            "0x2d8;u64         # = the rigid body (compare with the line above)",
        }, "\n"),
    },
    {
        -- maxWheelTurnDeg read 0.03 at [vehicle+0x2d0]+0xc10 on 2.5: search for the car's
        -- TweakDB value (45 for the user's car) in that block, the vehicle, and every block
        -- the vehicle points to. Each hit shows the next two floats (the fork has
        -- wheelTurnMaxAddPerSecond and wheelTurnMaxSubPerSecond right after it).
        name = "2: find maxWheelTurnDeg 45 (read only)",
        lines = "find 0x2d0;f32;45;4000\nfind vehicle;f32;45;1000\nfind *;f32;45",
    },
    {
        name = "3: hold 1st gear (WRITES)",
        lines = "0xbc8 0x1c4;i32;1\n0xbc8 0x1c8;i32;1",
    },
    {
        name = "4: neutral, target 1st (WRITES)",
        lines = "0xbc8 0x1c4;i32;1\n0xbc8 0x1c8;i32;-1",
    },
}

-- IsSkidding thresholds swept each tick, ascending.
local SLIP_THRESHOLDS = { 0.02, 0.05, 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 5.0 }
local PLOTS = { "wheel steer", "road wheel est", "ffb out", "ffb aligning", "ffb grip use", "ffb vibration", "ffb impact", "ffb rear slip", "yaw rate right+", "a_lat right+", "collision |F|", "bb SuspensionTransversalForce", "bb SuspensionLongitudinalForce" }

local atan2 = math.atan2 or math.atan

local state = {
    inVehicle = false,
    name = "",
    order = {}, seen = {}, values = {}, units = {}, history = {},
    prev = nil,
    blackboard = nil, -- discovered VehicleDef entries { name, kind }
    showBlackboard = false,
    csv = nil, csvPath = nil, csvColumns = nil, csvRows = 0,
    time = 0,
    message = nil,
}

local function try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

-- A CName (or anything name-like) as a Lua string.
local function nameOf(n)
    if n == nil then return "?" end
    if type(n) == "string" then return n end
    local s = try(function() return n.value end)
    if type(s) == "string" and s ~= "" then return s end
    s = try(function() return Game.NameToString(n) end)
    if type(s) == "string" then return s end
    return tostring(n)
end

local function dot(a, b) return a.x * b.x + a.y * b.y + a.z * b.z end
local function length(a) return math.sqrt(dot(a, a)) end
local function wrapAngle(a)
    while a > math.pi do a = a - 2 * math.pi end
    while a < -math.pi do a = a + 2 * math.pi end
    return a
end

-- Record one field for this tick: value, unit and plot history.
local function put(name, value, unit)
    if not state.seen[name] then
        state.seen[name] = true
        table.insert(state.order, name)
    end
    state.values[name] = value
    state.units[name] = unit or ""
    if type(value) == "number" then
        local h = state.history[name] or {}
        table.insert(h, value)
        if #h > HISTORY then table.remove(h, 1) end
        state.history[name] = h
    end
end

local function format(value)
    if value == nil then return "n/a" end
    if type(value) == "number" then
        if value == math.floor(value) and math.abs(value) < 1e9 then return string.format("%d", value) end
        return string.format("%.3f", value)
    end
    return tostring(value)
end

-- Every BlackboardID_* property of VehicleDef, via Codeware reflection.
local function discoverBlackboard()
    local cls = try(function() return Reflection.GetClass(CName.new("VehicleDef")) end)
    if cls == nil then
        state.message = "Codeware Reflection not available; can't list blackboard entries"
        return {}
    end
    local entries = {}
    for _, prop in ipairs(try(function() return cls:GetProperties() end) or {}) do
        local typeName = nameOf(try(function() return prop:GetType():GetName() end))
        local kind = typeName:match("BlackboardID_(%w+)")
        if kind then table.insert(entries, { name = nameOf(prop:GetName()), kind = kind }) end
    end
    table.sort(entries, function(a, b) return a.name < b.name end)
    state.message = string.format("found %d VehicleDef blackboard entries", #entries)
    return entries
end

local readers = {
    Float = function(bb, id) return bb:GetFloat(id) end,
    Int = function(bb, id) return bb:GetInt(id) end,
    Uint = function(bb, id) return bb:GetUint(id) end,
    Bool = function(bb, id) return bb:GetBool(id) end,
    Vector4 = function(bb, id)
        local v = bb:GetVector4(id)
        return string.format("(%.2f, %.2f, %.2f)", v.x, v.y, v.z)
    end,
    Name = function(bb, id) return nameOf(bb:GetName(id)) end,
}

-- The name of a Codeware reflection type, whichever shape the API hands back.
local function typeNameOf(t)
    if t == nil then return nil end
    return try(function() return nameOf(t:GetName()) end)
        or try(function() return nameOf(t:GetType():GetName()) end)
end

-- One class hierarchy (starting at `cls`) written to `file`: functions with parameter
-- and return types, then properties.
local function dumpClass(file, cls)
    local classes = 0
    while cls ~= nil do
        classes = classes + 1
        file:write("# " .. nameOf(cls:GetName()) .. "\n")
        for _, f in ipairs(try(function() return cls:GetFunctions() end) or {}) do
            local params = {}
            for _, p in ipairs(try(function() return f:GetParameters() end) or {}) do
                local pname = try(function() return nameOf(p:GetName()) end) or "?"
                table.insert(params, pname .. ": " .. (typeNameOf(try(function() return p:GetType() end)) or "?"))
            end
            local ret = typeNameOf(try(function() return f:GetReturnType() end)) or "Void"
            file:write(string.format("  fn %s(%s) -> %s\n", nameOf(f:GetName()), table.concat(params, ", "), ret))
        end
        for _, p in ipairs(try(function() return cls:GetProperties() end) or {}) do
            local typeName = typeNameOf(try(function() return p:GetType() end)) or "?"
            file:write(string.format("  prop %s: %s\n", nameOf(p:GetName()), typeName))
        end
        cls = try(function() return cls:GetParent() end)
    end
    return classes
end

-- Write the vehicle's class hierarchy, and its VehicleComponent's, to vehicle-methods.txt.
local function dumpMethods(vehicle)
    local file = io.open("vehicle-methods.txt", "w")
    if file == nil then
        state.message = "could not open vehicle-methods.txt"
        return
    end
    local classes = 0
    local cls = try(function() return Reflection.GetClass(vehicle:GetClassName()) end)
    if cls == nil then file:write("Codeware Reflection not available\n") end
    file:write("## vehicle\n")
    classes = classes + dumpClass(file, cls)
    local component = try(function() return vehicle:GetVehicleComponent() end)
    if component then
        file:write("## VehicleComponent\n")
        classes = classes + dumpClass(file, try(function() return Reflection.GetClass(component:GetClassName()) end))
        local controller = try(function() return component:GetVehicleController() end)
        if controller then
            file:write("## vehicleController\n")
            classes = classes + dumpClass(file, try(function() return Reflection.GetClass(controller:GetClassName()) end))
        end
    end
    if state.driveModel then
        file:write("## drive model steering (TweakDB vehDriveModelData)\n")
        for _, line in ipairs(state.driveModel) do file:write("  " .. line .. "\n") end
    end
    file:close()
    state.message = string.format("wrote vehicle-methods.txt (%d classes)", classes)
end

local function startCsv()
    local stamp = try(function() return os.date("%Y%m%d-%H%M%S") end) or tostring(math.floor(state.time))
    state.csvPath = "telemetry-" .. stamp .. ".csv"
    state.csv = io.open(state.csvPath, "w")
    if state.csv == nil then
        state.message = "could not open " .. state.csvPath
        return
    end
    state.csvColumns = { "time" }
    for _, name in ipairs(state.order) do
        local v = state.values[name]
        if type(v) == "number" or type(v) == "boolean" or type(v) == "string" then table.insert(state.csvColumns, name) end
    end
    state.csv:write(table.concat(state.csvColumns, ",") .. "\n")
    state.csvRows = 0
    state.message = "recording " .. state.csvPath
end

local function writeCsvRow()
    local row = { string.format("%.4f", state.time) }
    for i = 2, #state.csvColumns do
        local v = state.values[state.csvColumns[i]]
        if type(v) == "boolean" then v = v and 1 or 0 end
        -- NaN (an unreadable plugin value) is written empty; text is quoted.
        if type(v) == "string" then
            row[i] = '"' .. v:gsub('"', '""') .. '"'
        else
            row[i] = (type(v) == "number" and v == v) and string.format("%.6g", v) or ""
        end
    end
    state.csv:write(table.concat(row, ",") .. "\n")
    state.csvRows = state.csvRows + 1
    if state.csvRows % 120 == 0 then state.csv:flush() end
end

-- VehicleDef blackboard entries read every tick, by type (NativeDB, game 2.5).
local BB_FLOATS = { "SuspensionTransversalForce", "SuspensionLongitudinalForce", "MeanSlipRatio", "DeclutchTimer", "HandlingPenalty", "BikeTilt" }
local BB_INTS = { "IsHandbraking", "DamageState" }
local BB_BOOLS = { "Collision", "IsInWater" }

-- Steering pipeline parameters of the vehicle's drive model (TweakDB flats on
-- vehicleDriveModelData). The TurnUpdate* and WheelTurnMax* values look like the game's
-- steering smoothing and speed-dependent limit that task 4 measures.
local DRIVE_MODEL_FLATS = {
    "maxWheelTurnDeg", "perfectSteeringFactor", "useAlternativeTurnUpdate",
    "wheelTurnMaxAddPerSecond", "wheelTurnMaxSubPerSecond",
    "turnUpdateBaseSpeedThreshold", "turnUpdateMidSpeedThreshold", "turnUpdateMaxSpeedThreshold",
    "turnUpdateMidSpeedTurnMul", "turnUpdateMaxSpeedTurnMul",
    "turnUpdateMidSpeedTurnChangeMul", "turnUpdateMaxSpeedTurnChangeMul",
    "turnUpdateInputDiffForFastChange", "turnUpdateInputDiffForSlowChange",
    "turnUpdateInputFastChangeSpeed", "turnUpdateInputSlowChangeSpeed",
    "turnUpdateInputDiffProgressionPow",
    "slipAngleCurveScale", "slipRatioCurveScale", "slipAngleMinSpeedThreshold",
    "total_mass", "momentOfInertia", "sideWeightTransferFactor", "forwardWeightTransferFactor",
}

-- Read the drive model's steering parameters once per vehicle record.
-- The engine's gear table (TweakDB vehicleEngineData.gears, gamedataVehicleGear_Record): each
-- gear's speed band, RPM band and torque multiplier. Below a gear's minSpeed the game pushes
-- the car up to it (seen with a forced gear, memory-scan.md). Kept in state.gears for the
-- gearbox (the plugin gets the count) and listed under the drive model.
local GEAR_FLATS = { "minSpeed", "maxSpeed", "minEngineRPM", "maxEngineRPM", "torqueMultiplier" }

-- Wheel presets (task 10): where the car's tire and suspension values live in TweakDB, to
-- search for them in memory. Setups hang off the vehicle record and the drive model, each
-- with a front and a back preset. Flat names follow the SDK fork's vehicle::Wheel fields;
-- names that don't resolve are skipped, so the list can be generous.
local WHEEL_SETUPS = {
    { from = "vehicle", flat = "vehWheelDimensionsSetup" },
    { from = "model", flat = "wheelSetup" },
    { from = "vehicle", flat = "vehWheelDrivingSetup" },
}
local WHEEL_PRESET_SIDES = { "frontPreset", "backPreset" }
local WHEEL_FLATS = {
    "tireRadius", "rimRadius", "tireWidth", "wheelOffset",
    "tireFrictionCoef", "tireGrip", "frictionMulLongitudinal", "frictionMulLateral",
    "tireLateralSlipEffectMul", "tireLongitudinalSlipEffectMul", "tireRollingResistanceCoef",
    "maxBrakingTorque", "springStiffness", "springDamping", "springReboundDamping",
    "springDampingLowRateCompression", "springDampingHighRateCompression",
    "springBoundDampingLowRate", "springReboundDampingLowRate", "swaybarStiffness",
    "swaybarLengthScalar", "swaybarDisplacementLimit", "visualSuspensionDroop",
    "logicalSuspensionCompressionLength", "visualSuspensionCompressionLength",
    "wheelsVerticalOffset", "extremeCompressionEventScalor", "mass",
}

-- Reads the car's wheel presets into state.wheelPresets ({ name, record, values = {flat=value} })
-- and builds one findset line per preset (state.wheelFindLines): its distinctive values (not
-- 0 or +-1, no repeats), searched in the vehicle's blocks and the blocks they point to.
local function readWheelPresets(recordId, model, name)
    state.wheelPresets, state.wheelFindLines = {}, {}
    local roots = { vehicle = recordId, model = model }
    for _, setup in ipairs(WHEEL_SETUPS) do
        local root = roots[setup.from]
        local setupId = root and try(function() return TweakDB:GetFlat(TweakDBID.new(root, "." .. setup.flat)) end)
        for _, side in ipairs(WHEEL_PRESET_SIDES) do
            local preset = setupId and try(function() return TweakDB:GetFlat(TweakDBID.new(setupId, "." .. side)) end)
            if preset then
                local entry = { name = setup.flat .. "." .. side, record = name(preset), values = {} }
                local values, seen = {}, {}
                for _, flat in ipairs(WHEEL_FLATS) do
                    local v = try(function() return TweakDB:GetFlat(TweakDBID.new(preset, "." .. flat)) end)
                    if type(v) == "number" then
                        entry.values[flat] = v
                        local key = string.format("%.6g", v)
                        if v ~= 0 and math.abs(v) ~= 1 and not seen[key] then
                            seen[key] = true
                            table.insert(values, key)
                        end
                    end
                end
                table.insert(state.wheelPresets, entry)
                if #values >= 3 then
                    -- The wheeled physics object is larger than 0x1000, so search it whole; the
                    -- general sweep reads 0x1000 per block to keep the one-off hitch short.
                    local list = table.concat(values, ",")
                    table.insert(state.wheelFindLines,
                        string.format("findset 0x2d0;%s;3000;140;3   # %s in the physics object", list, entry.name))
                    table.insert(state.wheelFindLines,
                        string.format("findset **;%s;1000;140;3   # %s everywhere", list, entry.name))
                end
            end
        end
    end
    -- Also to a file (this mod's folder), so the values can be matched to memory offsets
    -- offline: one line per flat, "preset record flat value".
    -- One file per vehicle record, e.g. wheel-presets-Vehicle.v_sport1_quadra_turbo_player.txt.
    local file = "wheel-presets-" .. tostring(name(recordId)):gsub("[^%w%._-]", "_") .. ".txt"
    local out = io.open(file, "w")
    if out then
        out:write("# vehicle " .. name(recordId) .. "\n")
        for _, e in ipairs(state.wheelPresets) do
            for flat, v in pairs(e.values) do
                out:write(string.format("%s %s %s %.9g\n", e.name, e.record, flat, v))
            end
        end
        out:close()
    end
    table.insert(state.driveModel, "wheel presets (TweakDB; searched by poke set 5; also in wheel-presets-<record>.txt)")
    if #state.wheelPresets == 0 then
        table.insert(state.driveModel, "  none found: the setup or preset flat names differ")
    end
    for _, e in ipairs(state.wheelPresets) do
        table.insert(state.driveModel, "  " .. e.name .. "  " .. e.record)
        local names = {}
        for flat in pairs(e.values) do table.insert(names, flat) end
        table.sort(names)
        for _, flat in ipairs(names) do
            table.insert(state.driveModel, string.format("    %-34s %s", flat, tostring(e.values[flat])))
        end
    end
end

local function readGearTable(recordId, name)
    state.gears = {}
    local engine = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehEngineData")) end)
    local gears = engine and try(function() return TweakDB:GetFlat(TweakDBID.new(engine, ".gears")) end)
    if type(gears) ~= "table" then
        table.insert(state.driveModel, "gear table: not found")
        return
    end
    table.insert(state.driveModel, "engine record                      " .. name(engine))
    table.insert(state.driveModel, "gear  record                                    minSpeed maxSpeed minRPM maxRPM torque")
    for i, id in ipairs(gears) do
        local g = { record = name(id) }
        for _, flat in ipairs(GEAR_FLATS) do
            g[flat] = try(function() return TweakDB:GetFlat(TweakDBID.new(id, "." .. flat)) end)
        end
        table.insert(state.gears, g)
        local f = function(v) return type(v) == "number" and string.format("%8.2f", v) or "     n/a" end
        table.insert(state.driveModel, string.format("%-4d  %-44s %s %s %s %s %s", i - 1, g.record, f(g.minSpeed), f(g.maxSpeed), f(g.minEngineRPM), f(g.maxEngineRPM), f(g.torqueMultiplier)))
    end
end

-- The current car's idle and max RPM (nil if unknown).
function Telemetry.rpmRange() return state.rpmIdle, state.rpmMax end

-- The current car's gear table (nil until read): { record, minSpeed, maxSpeed, ... } per gear,
-- in TweakDB order (the first is reverse, per the modding wiki).
function Telemetry.gears() return state.gears end

-- `debug`: also read the wheel presets (and write their file). Part of the cache key, so
-- turning the debug tools on reads them for the current car.
local function readDriveModel(vehicle, debug)
    local recordId = try(function() return vehicle:GetRecordID() end)
    local key = recordId and (tostring(try(function() return recordId.hash end) or recordId) .. (debug and "+debug" or ""))
    if key ~= nil and state.driveModelKey == key then return end
    -- A new car (or no record): drop the last car's tables before any early return, so the
    -- gearbox never gets the previous car's gear count.
    state.driveModelKey = key
    state.driveModel = {}
    state.gears = {}
    state.rpmMax, state.rpmIdle = nil, nil
    state.wheelPresets, state.wheelFindLines = {}, {}
    if key == nil then
        table.insert(state.driveModel, "vehicle record not found")
        return
    end
    local model = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehDriveModelData")) end)
    state.driveModelId = model
    state.maxWheelTurnDeg = model and try(function() return TweakDB:GetFlat(TweakDBID.new(model, ".maxWheelTurnDeg")) end)
    if model == nil then
        table.insert(state.driveModel, "vehDriveModelData not found")
        return
    end
    -- Record names, for targeting a TweakXL .yaml (task 4).
    local name = function(id) return try(function() return TDBID.ToStringDEBUG(id) end) or tostring(id) end
    table.insert(state.driveModel, "vehicle record                     " .. name(recordId))
    state.driveModelName = name(model)
    table.insert(state.driveModel, "drive model record                 " .. state.driveModelName)
    for _, flat in ipairs(DRIVE_MODEL_FLATS) do
        local value = try(function() return TweakDB:GetFlat(TweakDBID.new(model, "." .. flat)) end)
        table.insert(state.driveModel, string.format("%-34s %s", flat, value == nil and "n/a" or tostring(value)))
    end
    readGearTable(recordId, name)
    -- Engine limits (vehEngineData maxRPM, minRPM; names unconfirmed), for the plugin's engine
    -- buzz and the CSV.
    local engine = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehEngineData")) end)
    local get = function(flat) return engine and try(function() return TweakDB:GetFlat(TweakDBID.new(engine, "." .. flat)) end) end
    state.rpmMax = type(get("maxRPM")) == "number" and get("maxRPM") or nil
    state.rpmIdle = type(get("minRPM")) == "number" and get("minRPM") or nil
    if debug then readWheelPresets(recordId, model, name) end
end

local function stopCsv()
    if state.csv then state.csv:close() end
    state.message = string.format("saved %s (%d rows)", state.csvPath or "?", state.csvRows)
    state.csv = nil
end

-- `debug`: the debug tools are on (the plugin setting debug.enabled); off, only what the plugin and the gearbox
-- need is read, and a CSV being recorded is closed.
function Telemetry.update(dt, debug)
    if state.csv and not debug then stopCsv() end
    state.time = state.time + dt
    local player = Game.GetPlayer()
    local vehicle = player and try(function() return Game.GetMountedVehicle(player) end)
    if vehicle == nil then
        state.inVehicle = false
        state.prev = nil
        return
    end
    state.inVehicle = true
    state.name = nameOf(try(function() return vehicle:GetDisplayName() end))

    put("dt", dt * 1000, "ms")

    -- Direct values.
    local bb = try(function() return vehicle:GetBlackboard() end)
    local defs = try(function() return GetAllBlackboardDefs().Vehicle end)
    if bb and defs then
        put("bb SpeedValue", try(function() return bb:GetFloat(defs.SpeedValue) end))
        local gear = try(function() return bb:GetInt(defs.GearValue) end)
        local rpm = try(function() return bb:GetFloat(defs.RPMValue) end)
        put("bb RPMValue", rpm, "rpm")
        put("bb GearValue", gear)
        -- Reference values for the plugin's memory scan (memscan.rs).
        if type(gear) == "number" and type(rpm) == "number" then
            try(function() return Game.Dryverpunk_SetRefs(gear, rpm) end)
        end
        -- Physics outputs on the vehicle blackboard (found in NativeDB, VehicleDef).
        for _, name in ipairs(BB_FLOATS) do
            put("bb " .. name, try(function() return bb:GetFloat(defs[name]) end))
        end
        for _, name in ipairs(BB_INTS) do
            put("bb " .. name, try(function() return bb:GetInt(defs[name]) end))
        end
        for _, name in ipairs(BB_BOOLS) do
            put("bb " .. name, try(function() return bb:GetBool(defs[name]) end))
        end
    end
    readDriveModel(vehicle, debug)
    -- Steering values are set at CET onInit (startup_tweaks.lua).
    -- The CSV keeps numbers only, so the car is identified by its full lock.
    put("max wheel turn deg", state.maxWheelTurnDeg, "deg")
    -- The plugin needs the car's full lock to turn the wheel into a road-wheel angle
    -- (aligning torque, task 08.1).
    if type(state.maxWheelTurnDeg) == "number" then
        try(function() return Game.Dryverpunk_SetMaxWheelTurn(state.maxWheelTurnDeg) end)
    end
    if not debug then return end
    put("input mode", try(function() return Game.Dryverpunk_InputMode() end))
    put("GetCurrentSpeed", try(function() return vehicle:GetCurrentSpeed() end))
    put("IsPlayerDriver", try(function() return vehicle:IsPlayerDriver() end))
    put("IsEngineTurnedOn", try(function() return vehicle:IsEngineTurnedOn() end))
    -- IsSkidding(wheelSlipThreshold: Float): true when some wheel's slip is over the
    -- threshold. Sweeping thresholds gives the highest one exceeded, a coarse wheel slip.
    local slip = 0
    for _, threshold in ipairs(SLIP_THRESHOLDS) do
        if try(function() return vehicle:IsSkidding(threshold) end) then slip = threshold else break end
    end
    put("wheel slip >=", slip)
    put("IsInAir", try(function() return vehicle:IsInAir() end))
    put("IsFlippedOver", try(function() return vehicle:IsFlippedOver() end))
    put("IsLeaningOnOneWheel", try(function() return vehicle:IsLeaningOnOneWheel() end))
    put("AreFrontWheelsCentered", try(function() return vehicle:AreFrontWheelsCentered() end))
    put("GetTotalMass", try(function() return vehicle:GetTotalMass() end), "kg")
    -- Damage (task 08.11; NativeDB "Vehicle damage"): the vehicle's Health stat pool as a
    -- percentage, and VehicleComponent.damageLevel (likely the smoke and fire stage).
    put("health", try(function()
        return Game.GetStatPoolsSystem():GetStatPoolValue(vehicle:GetEntityID(), gamedataStatPoolType.Health, true)
    end), "%")
    put("damage level", try(function() return vehicle:GetVehicleComponent().damageLevel end))
    -- Per-car constants: the engine's RPM range and the gear table's length (TweakDB).
    put("rpm max", state.rpmMax, "rpm")
    put("rpm idle", state.rpmIdle, "rpm")
    put("gear count", state.gears and #state.gears or nil)
    -- Script properties of vehicleBaseObject (found in the method dump).
    put("prop acceleration", try(function() return vehicle.acceleration end))
    put("prop deceleration", try(function() return vehicle.deceleration end))
    put("prop burnout", try(function() return vehicle.burnout end))
    put("prop isReversing", try(function() return vehicle.isReversing end))
    put("prop isOnGround", try(function() return vehicle.isOnGround end))
    put("prop bumpedRecently", try(function() return vehicle.bumpedRecently end))
    put("prop bumpTimestamp", try(function() return vehicle.bumpTimestamp end))
    put("prop hitTimestamp", try(function() return vehicle.hitTimestamp end))

    -- Derived kinematics. World is z-up; heading is counter-clockwise from +x, so a
    -- right turn (clockwise from above) lowers it.
    local vel = try(function() return vehicle:GetLinearVelocity() end)
    local fwd = try(function() return vehicle:GetWorldForward() end)
    if vel and fwd then
        local right = { x = fwd.y, y = -fwd.x, z = 0 }
        local rightLength = math.sqrt(right.x * right.x + right.y * right.y)
        if rightLength > 0 then right.x, right.y = right.x / rightLength, right.y / rightLength end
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
            -- Compare with the commanded `wheel steer` (task 4).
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

    -- The physical wheel, from the plugin (normalized -1..1, right positive).
    put("wheel steer", try(function() return Game.Dryverpunk_Steer() end))
    -- The wheel's own pedals, 0..1 (the game's applied throttle and brake are the props above).
    local pedal = function(i) return try(function() return Game.Dryverpunk_Pedal(i) end) end
    put("pedal throttle", pedal(0))
    put("pedal brake", pedal(1))
    put("pedal clutch", pedal(2))
    -- The plugin's view (lib.rs Hud): its gearbox, steering, handbrake and paddles.
    local hud = function(i) return try(function() return Game.Dryverpunk_Hud(i) end) end
    put("plugin gear", hud(1)) -- the manual gearbox's gear, else the game's: -1 N, 0 R
    put("manual gearbox", hud(2))
    put("stalled", hud(3))
    put("rim deg", hud(5), "deg")
    put("wheel rotation deg", hud(6), "deg")
    put("steer range deg", hud(7), "deg")
    put("plugin road wheel deg", hud(8), "deg")
    put("plugin full lock deg", hud(9), "deg")
    put("bike", hud(15))
    put("handbrake held", hud(16))
    put("handbrake lever", hud(17))
    put("paddle up", hud(18))
    put("paddle down", hud(19))
    put("game rumble left", hud(20))
    put("game rumble right", hud(21))
    -- Force feedback after the safety gate and output shaping (plugin ffb.rs). Gate: 0 open,
    -- 1 no wheel, 2 unfocused, 3 not driving, 4 watchdog, 5 killed, 6 menu / slowed / photo mode.
    local ffb = function(i) return try(function() return Game.Dryverpunk_Ffb(i) end) end
    put("ffb requested", ffb(0))
    put("ffb out", ffb(1))
    put("ffb gate", ffb(2))
    put("ffb fade", ffb(3))
    put("ffb clipped", ffb(4))
    put("ffb soft lock", ffb(5))
    put("ffb spring", ffb(6))
    put("ffb damper", ffb(7))
    put("ffb friction", ffb(8))
    put("ffb slip angle", ffb(9), "deg")
    put("ffb aligning", ffb(10))
    put("ffb yaw rate", ffb(11), "deg/s")
    put("ffb grip use", ffb(12))
    put("ffb grip limit", ffb(13), "g")
    put("ffb rear slip", ffb(14), "deg")
    put("ffb rear slide", ffb(15))
    put("ffb vibration", ffb(16))
    put("ffb vibration hz", ffb(17), "Hz")
    put("ffb impact", ffb(18))
    put("ffb thump", ffb(19))
    put("ffb in air", ffb(20))
    put("ffb wheel slip", ffb(21))
    put("ffb wheelspin", ffb(22))
    put("ffb road", ffb(23))
    put("ffb surface", ffb(24))
    put("ffb engine", ffb(25))
    put("ffb shift", ffb(26))
    put("ffb limiter", ffb(27))
    -- The vibration cue playing (ffb::Cue): 0 none, 1 front buzz, 2 rear rumble, 3 wheelspin,
    -- 4 thump, 5 stall, 6 limiter, 7 road, 8 shift, 9 engine.
    put("ffb cue", ffb(28))
    put("ffb centering", ffb(29))
    put("ffb speed damper", ffb(30))
    put("rim speed", ffb(31))

    -- The car's physics read from memory by the plugin (wheel_phys.rs, task 10): the drive
    -- model's maxWheelTurnDeg (should equal "max wheel turn deg" above), the rigid body, and
    -- each wheel's runtime data. Column names come from the plugin, once.
    if state.physNames == nil then
        local names = try(function() return Game.Dryverpunk_PhysNames() end)
        if type(names) == "string" and names ~= "" then
            state.physNames = {}
            for name in string.gmatch(names, "[^,]+") do table.insert(state.physNames, name) end
        end
    end
    for i, name in ipairs(state.physNames or {}) do
        put(name, try(function() return Game.Dryverpunk_Phys(i - 1) end))
    end
    -- The surface under each wheel (its physics material name; text in the CSV).
    for w = 0, 3 do
        put("phys w" .. w .. " surface", try(function() return Game.Dryverpunk_PhysSurface(w) end) or "")
    end

    -- Every blackboard entry, when asked for.
    if state.showBlackboard and bb then
        state.blackboard = state.blackboard or discoverBlackboard()
        for _, e in ipairs(state.blackboard) do
            local read = readers[e.kind]
            local value = read and try(function() return read(bb, defs[e.name]) end)
            put("bb." .. e.name, value, read and "" or e.kind)
        end
    end

    if state.csv then writeCsvRow() end
end

-- Latest value of a field (nil if never read), and whether the player is in a vehicle.
-- Used by the export telemetry window (export_telemetry.lua).
function Telemetry.value(name) return state.values[name] end
function Telemetry.inVehicle() return state.inVehicle end
function Telemetry.vehicleName() return state.name end

local function mountedVehicle()
    local player = Game.GetPlayer()
    return player and try(function() return Game.GetMountedVehicle(player) end)
end

-- Start or stop CSV recording (Record CSV button, F6).
function Telemetry.toggleCsv()
    if state.csv then
        stopCsv()
    elseif state.inVehicle then
        startCsv()
    else
        state.message = "get in a vehicle to record"
    end
end

-- Start or stop the CSV and the plugin's memory scan together (F6, the record button): the
-- scan is set to match the CSV, so a start that failed on one side is evened out next press.
function Telemetry.toggleRecording()
    Telemetry.toggleCsv()
    try(function() return Game.Dryverpunk_MemscanSet(state.csv ~= nil) end)
end

-- Write vehicle-methods.txt (Dump vehicle methods button).
function Telemetry.dump()
    local vehicle = mountedVehicle()
    if vehicle then dumpMethods(vehicle) else state.message = "get in a vehicle to dump its methods" end
end

-- Controls and plots for the Dryverpunk window (init.lua draws the window around them).
-- No value table: the dashboard values are in the export telemetry window, and everything
-- else is in the CSV.
function Telemetry.drawControls()
    if ImGui.Button(state.csv and "Stop recording (F6)" or "Record CSV + memory scan (F6)") then Telemetry.toggleRecording() end
    ImGui.SameLine()
    if ImGui.Button("Dump vehicle methods") then Telemetry.dump() end
    -- The input mode is a setting (settings window).
    local mode = try(function() return Game.Dryverpunk_InputMode() end)
    ImGui.Text("Input: " .. (INPUT_MODE_NAMES[mode] or "?"))
    ImGui.SameLine()
    state.showBlackboard = ImGui.Checkbox("CSV: all blackboard entries", state.showBlackboard)
    if state.csv then ImGui.Text(string.format("recording %s: %d rows", state.csvPath, state.csvRows)) end
    if ImGui.CollapsingHeader("Memory scan (docs/memory-scan.md)") then
        if ImGui.Button("Start / stop memory scan alone") then try(function() return Game.Dryverpunk_MemscanToggle() end) end
        -- Read-only text box, so find results and values can be selected and copied.
        local memStatus = try(function() return Game.Dryverpunk_MemscanStatus() end) or "plugin not reachable"
        ImGui.InputTextMultiline("##memscanstatus", memStatus, #memStatus + 1, -1, 160, ImGuiInputTextFlags and ImGuiInputTextFlags.ReadOnly or 0)
        -- Poke lines, one per line: path;kind[;value]. With a value it is held every tick,
        -- without one it is watched (read only); "clear" drops all. Example:
        --   0xbc8 0x1c4;i32;1
        --   0x2d0 0xc50;f32
        ImGui.Text("poke lines: path;kind[;value]  (kinds i32 u32 i8 u8 i16 f32 u64; no value = watch; clear)")
        state.pokeText = ImGui.InputTextMultiline("##poke", state.pokeText or "", 4000, -1, 90)
        if ImGui.Button("Apply") then
            state.pokeError = try(function() return Game.Dryverpunk_MemscanPoke(state.pokeText) end)
        end
        ImGui.SameLine()
        if ImGui.Button("Clear all") then
            state.pokeError = try(function() return Game.Dryverpunk_MemscanPoke("clear") end)
        end
        ImGui.SameLine()
        if ImGui.Button("Copy current to box") then
            state.pokeText = try(function() return Game.Dryverpunk_MemscanPokeText() end) or state.pokeText
        end
        -- Planned sets: replace whatever is held with the preset.
        -- Set 5 is built from the current car's TweakDB wheel presets (readWheelPresets):
        -- find where the engine keeps its copy of them. Read only. It searches a few thousand
        -- blocks once, so park first; expect a short hitch.
        if state.wheelFindLines and #state.wheelFindLines > 0 then
            if ImGui.Button("Apply set 5: find this car's TweakDB tire values (read only, park first)") then
                local lines = table.concat(state.wheelFindLines, "\n")
                state.pokeText = lines
                state.pokeError = try(function() return Game.Dryverpunk_MemscanPoke("clear\n" .. lines) end)
            end
        elseif state.inVehicle then
            ImGui.Text("set 5 (TweakDB tire values): no wheel presets read for this car; see the Drive model section")
        end
        for _, preset in ipairs(POKE_PRESETS) do
            if ImGui.Button("Apply set " .. preset.name) then
                state.pokeText = preset.lines
                state.pokeError = try(function() return Game.Dryverpunk_MemscanPoke("clear\n" .. preset.lines) end)
            end
        end
        if state.pokeError and state.pokeError ~= "" then ImGui.Text(state.pokeError) end
    end
    if state.message then ImGui.Text(state.message) end
    if not state.inVehicle then return end
    if state.driveModel and ImGui.CollapsingHeader("Drive model steering (TweakDB)") then
        for _, line in ipairs(state.driveModel) do ImGui.Text(line) end
    end
    if ImGui.CollapsingHeader("Plots") then
        for _, name in ipairs(PLOTS) do
            local h = state.history[name]
            if h and #h > 1 then
                local lo, hi = math.huge, -math.huge
                for _, v in ipairs(h) do lo, hi = math.min(lo, v), math.max(hi, v) end
                if hi - lo < 1e-6 then lo, hi = lo - 1, hi + 1 end
                local overlay = string.format("%s %s", format(h[#h]), state.units[name] or "")
                if not pcall(ImGui.PlotLines, name, h, #h, 0, overlay, lo, hi, 0, 50) then
                    pcall(ImGui.PlotLines, name, h, #h)
                end
            end
        end
    end
end

function Telemetry.shutdown()
    if state.csv then stopCsv() end
end

return Telemetry
