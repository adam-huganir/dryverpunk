-- The current car's TweakDB data, read once per car: the drive model's steering values,
-- gear table and engine RPM range for the debug window and telemetry export, and with the
-- debug tools on the wheel presets (for the memory scan's tire values find). Also kept as
-- text lines for the window's Drive model section and the method dump.

local Util = require("util")
local Plugin = require("plugin_bridge")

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
-- the car up to it. Kept in state.gears for the debug telemetry channels and listed under the
-- drive model.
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

-- The drive model's helpers (TweakDB `driveHelpers`): each one's record, type and, for the
-- uphill helper, `slopeCompensationFactor` and `slopeCompensationMaxAngle`. The uphill helper
-- is the suspect for the rolling resistance reading 0 on climbs (docs/log.md, 2026-12-18), and
-- General Vehicle Fixes zeroes it on some cars only. Into the Drive model lines and the plugin
-- log, once per car.
local HELPER_FLATS = { "slopeCompensationFactor", "slopeCompensationMaxAngle" }

local function readDriveHelpers(model, name)
    local helpers = try(function() return TweakDB:GetFlat(TweakDBID.new(model, ".driveHelpers")) end)
    local parts, names = {}, {}
    if type(helpers) ~= "table" or #helpers == 0 then
        table.insert(parts, "none")
    else
        for _, helper in ipairs(helpers) do
            local kind = try(function() return TweakDB:GetFlat(TweakDBID.new(helper, ".type")) end)
            table.insert(names, name(helper))
            local text = name(helper) .. " (" .. (kind and name(kind) or "?") .. ")"
            for _, flat in ipairs(HELPER_FLATS) do
                local value = try(function() return TweakDB:GetFlat(TweakDBID.new(helper, "." .. flat)) end)
                if value ~= nil then text = text .. " " .. flat .. "=" .. tostring(value) end
            end
            table.insert(parts, text)
        end
    end
    local line = "drive helpers                      " .. table.concat(parts, "; ")
    table.insert(state.driveModel, line)
    Plugin.noteCar(state.recordName .. " drive model " .. name(model) .. ": helpers " .. table.concat(parts, "; "))
    return names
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
    readGearTable(recordId, name)
    local records = readDriveHelpers(model, name)
    table.insert(records, state.recordName)
    table.insert(records, name(model))
    -- Engine limits (vehEngineData maxRPM, minRPM), for the plugin's engine
    -- buzz and the CSV.
    local engine = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehEngineData")) end)
    local get = function(flat)
        return engine and try(function() return TweakDB:GetFlat(TweakDBID.new(engine, "." .. flat)) end)
    end
    state.rpmMax = type(get("maxRPM")) == "number" and get("maxRPM") or nil
    state.rpmIdle = type(get("minRPM")) == "number" and get("minRPM") or nil
    if engine then table.insert(records, name(engine)) end
    Plugin.carRecords(table.concat(records, "\n"))
    if debug then readWheelPresets(recordId, model, name) end
end

-- The vehicle's TweakDB record name (empty string if unknown).
function VehicleData.recordName() return state.recordName end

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
