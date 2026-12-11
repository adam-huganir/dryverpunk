-- The current car's TweakDB data, read once per car: the drive model's steering values, the
-- gear table and the engine's RPM range for the plugin and the gearbox, and with the debug
-- tools on the wheel presets (for the memory scan's tire values find). Also kept as text lines
-- for the window's Drive model section and the method dump.

local Util = require("util")

local try = Util.try

local VehicleData = {}

local state = {
    driveModelKey = nil,
    recordName = "",
    driveModel = {}, -- text lines
    gears = {},
    rpmMax = nil,
    rpmIdle = nil,
    maxWheelTurnDeg = nil,
    wheelPresets = {},
    wheelFindLines = {},
}

-- Steering pipeline parameters of the vehicle's drive model (TweakDB flats on
-- vehicleDriveModelData). The TurnUpdate* and WheelTurnMax* values are the game's
-- steering smoothing and speed-dependent limit (docs/tasks/04-xinput-steering-linearity.md).
local DRIVE_MODEL_FLATS = {
    "maxWheelTurnDeg",
    "perfectSteeringFactor",
    "useAlternativeTurnUpdate",
    "wheelTurnMaxAddPerSecond",
    "wheelTurnMaxSubPerSecond",
    "turnUpdateBaseSpeedThreshold",
    "turnUpdateMidSpeedThreshold",
    "turnUpdateMaxSpeedThreshold",
    "turnUpdateMidSpeedTurnMul",
    "turnUpdateMaxSpeedTurnMul",
    "turnUpdateMidSpeedTurnChangeMul",
    "turnUpdateMaxSpeedTurnChangeMul",
    "turnUpdateInputDiffForFastChange",
    "turnUpdateInputDiffForSlowChange",
    "turnUpdateInputFastChangeSpeed",
    "turnUpdateInputSlowChangeSpeed",
    "turnUpdateInputDiffProgressionPow",
    "slipAngleCurveScale",
    "slipRatioCurveScale",
    "slipAngleMinSpeedThreshold",
    "total_mass",
    "momentOfInertia",
    "sideWeightTransferFactor",
    "forwardWeightTransferFactor",
}

-- The engine's gear table (TweakDB vehicleEngineData.gears, gamedataVehicleGear_Record): each
-- gear's speed band, RPM band and torque multiplier. Below a gear's minSpeed the game pushes
-- the car up to it. Kept in state.gears for the
-- gearbox (the plugin gets the count) and listed under the drive model.
local GEAR_FLATS = { "minSpeed", "maxSpeed", "minEngineRPM", "maxEngineRPM", "torqueMultiplier" }

-- Wheel presets: where the car's tire and suspension values live in TweakDB, to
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
    "tireRadius",
    "rimRadius",
    "tireWidth",
    "wheelOffset",
    "tireFrictionCoef",
    "tireGrip",
    "frictionMulLongitudinal",
    "frictionMulLateral",
    "tireLateralSlipEffectMul",
    "tireLongitudinalSlipEffectMul",
    "tireRollingResistanceCoef",
    "maxBrakingTorque",
    "springStiffness",
    "springDamping",
    "springReboundDamping",
    "springDampingLowRateCompression",
    "springDampingHighRateCompression",
    "springBoundDampingLowRate",
    "springReboundDampingLowRate",
    "swaybarStiffness",
    "swaybarLengthScalar",
    "swaybarDisplacementLimit",
    "visualSuspensionDroop",
    "logicalSuspensionCompressionLength",
    "visualSuspensionCompressionLength",
    "wheelsVerticalOffset",
    "extremeCompressionEventScalor",
    "mass",
}

-- Reads the car's wheel presets into state.wheelPresets ({ name, record, values = {flat=value} })
-- and builds one findset line per preset (state.wheelFindLines): its distinctive values (not
-- 0 or +-1, no repeats), searched in the vehicle's blocks and the blocks they point to.
-- The tires' friction values, front and back, from the first wheel setup that has them: for
-- the plugin's car: log line (what differs between cars).
local function readTireFriction(recordId, model)
    state.tireFriction = {}
    local roots = { vehicle = recordId, model = model }
    for i, side in ipairs(WHEEL_PRESET_SIDES) do
        for _, setup in ipairs(WHEEL_SETUPS) do
            local root = roots[setup.from]
            local setupId = root and try(function() return TweakDB:GetFlat(TweakDBID.new(root, "." .. setup.flat)) end)
            local preset = setupId and try(function() return TweakDB:GetFlat(TweakDBID.new(setupId, "." .. side)) end)
            local get = function(flat)
                local v = preset and try(function() return TweakDB:GetFlat(TweakDBID.new(preset, "." .. flat)) end)
                return type(v) == "number" and v or nil
            end
            local coef = get("tireFrictionCoef")
            if coef then
                state.tireFriction[i] = { coef, get("frictionMulLateral"), get("frictionMulLongitudinal") }
                break
            end
        end
    end
end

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
                    table.insert(
                        state.wheelFindLines,
                        string.format("findset 0x2d0;%s;3000;140;3   # %s in the physics object", list, entry.name)
                    )
                    table.insert(
                        state.wheelFindLines,
                        string.format("findset **;%s;1000;140;3   # %s everywhere", list, entry.name)
                    )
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
    table.insert(
        state.driveModel,
        "wheel presets (TweakDB; searched by the tire values find; also in wheel-presets-<record>.txt)"
    )
    if #state.wheelPresets == 0 then
        table.insert(state.driveModel, "  none found: the setup or preset flat names differ")
    end
    for _, e in ipairs(state.wheelPresets) do
        table.insert(state.driveModel, "  " .. e.name .. "  " .. e.record)
        local names = {}
        for flat in pairs(e.values) do
            table.insert(names, flat)
        end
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
    table.insert(
        state.driveModel,
        "gear  record                                    minSpeed maxSpeed minRPM maxRPM torque"
    )
    for i, id in ipairs(gears) do
        local g = { record = name(id) }
        for _, flat in ipairs(GEAR_FLATS) do
            g[flat] = try(function() return TweakDB:GetFlat(TweakDBID.new(id, "." .. flat)) end)
        end
        table.insert(state.gears, g)
        local f = function(v) return type(v) == "number" and string.format("%8.2f", v) or "     n/a" end
        table.insert(
            state.driveModel,
            string.format(
                "%-4d  %-44s %s %s %s %s %s",
                i - 1,
                g.record,
                f(g.minSpeed),
                f(g.maxSpeed),
                f(g.minEngineRPM),
                f(g.maxEngineRPM),
                f(g.torqueMultiplier)
            )
        )
    end
end

-- `debug`: also read the wheel presets (and write their file). Part of the cache key, so
-- turning the debug tools on reads them for the current car.
function VehicleData.read(vehicle, debug)
    local recordId = try(function() return vehicle:GetRecordID() end)
    local key = recordId
        and (tostring(try(function() return recordId.hash end) or recordId) .. (debug and "+debug" or ""))
    if key ~= nil and state.driveModelKey == key then return end
    -- A new car (or no record): drop the last car's tables before any early return, so the
    -- gearbox never gets the previous car's gear count.
    state.driveModelKey = key
    state.recordName = ""
    state.driveModel = {}
    state.gears = {}
    state.rpmMax, state.rpmIdle = nil, nil
    state.slipAngleScale, state.slipRatioScale = nil, nil
    state.tireFriction = {}
    state.wheelPresets, state.wheelFindLines = {}, {}
    if key == nil then
        table.insert(state.driveModel, "vehicle record not found")
        return
    end
    local model = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehDriveModelData")) end)
    state.maxWheelTurnDeg = model
        and try(function() return TweakDB:GetFlat(TweakDBID.new(model, ".maxWheelTurnDeg")) end)
    if model == nil then
        table.insert(state.driveModel, "vehDriveModelData not found")
        return
    end
    -- Record names, for targeting TweakDB edits.
    local name = function(id)
        return try(function() return TDBID.ToStringDEBUG(id) end) or tostring(id)
    end
    state.recordName = name(recordId)
    table.insert(state.driveModel, "vehicle record                     " .. state.recordName)
    table.insert(state.driveModel, "drive model record                 " .. name(model))
    for _, flat in ipairs(DRIVE_MODEL_FLATS) do
        local value = try(function() return TweakDB:GetFlat(TweakDBID.new(model, "." .. flat)) end)
        table.insert(state.driveModel, string.format("%-34s %s", flat, value == nil and "n/a" or tostring(value)))
    end
    -- The tire curves' scales, for the plugin's per-car grip window (ffb.tire_per_car) and
    -- its car: log line.
    local scale = function(flat)
        local v = try(function() return TweakDB:GetFlat(TweakDBID.new(model, "." .. flat)) end)
        return type(v) == "number" and v or nil
    end
    state.slipAngleScale, state.slipRatioScale = scale("slipAngleCurveScale"), scale("slipRatioCurveScale")
    readTireFriction(recordId, model)
    readGearTable(recordId, name)
    -- Engine limits (vehEngineData maxRPM, minRPM), for the plugin's engine
    -- buzz and the CSV.
    local engine = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehEngineData")) end)
    local get = function(flat)
        return engine and try(function() return TweakDB:GetFlat(TweakDBID.new(engine, "." .. flat)) end)
    end
    state.rpmMax = type(get("maxRPM")) == "number" and get("maxRPM") or nil
    state.rpmIdle = type(get("minRPM")) == "number" and get("minRPM") or nil
    if debug then readWheelPresets(recordId, model, name) end
end

-- The vehicle's TweakDB record name (empty string if unknown).
function VehicleData.recordName() return state.recordName end

-- The current car's slipAngleCurveScale and slipRatioCurveScale (nil if unknown).
function VehicleData.tireScales() return state.slipAngleScale, state.slipRatioScale end

-- The tires' tireFrictionCoef, frictionMulLateral and frictionMulLongitudinal on `axle` (1
-- front, 2 back; nil if unknown).
function VehicleData.tireFriction(axle)
    local f = (state.tireFriction or {})[axle] or {}
    return f[1], f[2], f[3]
end

-- The current car's idle and max RPM (nil if unknown).
function VehicleData.rpmRange() return state.rpmIdle, state.rpmMax end

-- The current car's gear table (nil until read): { record, minSpeed, maxSpeed, ... } per gear,
-- in TweakDB order (the first is reverse, per the modding wiki).
function VehicleData.gears() return state.gears end

-- The drive model's full lock, degrees (nil if unknown).
function VehicleData.maxWheelTurnDeg() return state.maxWheelTurnDeg end

-- The Drive model section's text lines.
function VehicleData.lines() return state.driveModel end

-- Memory scan find lines for the car's tire values (debug tools only; empty if none).
function VehicleData.wheelFindLines() return state.wheelFindLines end

return VehicleData
