-- Drive-model changes applied from CET's onInit, before any save or car is loaded
-- (docs/tasks/04-xinput-steering-linearity.md).
--
-- The game reads drive-model flats when a vehicle spawns, so writing them here covers
-- every car from its first spawn. (A write while playing only affects cars spawned later.)
-- Values can be computed per car from its original.

local Plugin = require("plugin_bridge")

local StartupTweaks = {}

-- The drive helpers' flats set to 0 unless `physics.uphill_assist` is on: the uphill helper's
-- push up a slope. Authentic Shift's tuned drive models carry it at 0.5 up to 20 degrees, and
-- it took the rolling resistance to about 0 on a 2% climb and below it on 5-6% (G29,
-- 2026-12-18).
local HELPER_ZERO = { "slopeCompensationFactor" }

-- flat -> function(original) returning the new value, applied to every vehicle's drive model.
-- Steering pass-through for the wheel: the plugin's direct input already shapes steering,
-- so the drive model shouldn't smooth or speed-limit it again.
local CHANGES = {
    -- input rate limiting (Caliburn: 1 / 0.1 per second): effectively instant
    turnUpdateInputFastChangeSpeed = function() return 100.0 end,
    turnUpdateInputSlowChangeSpeed = function() return 100.0 end,
    -- road-wheel slew rate (Caliburn: 100 / 130 deg/s): effectively instant
    wheelTurnMaxAddPerSecond = function() return 2000.0 end,
    wheelTurnMaxSubPerSecond = function() return 2000.0 end,
    -- speed-dependent lock (Caliburn: 0.41 above 25 m/s, 0.16 above 45 m/s): none
    turnUpdateMidSpeedTurnMul = function() return 1.0 end,
    turnUpdateMaxSpeedTurnMul = function() return 1.0 end,
    -- disable the thumbstick squared-input branch so road wheels follow TurnX linearly
    useAlternativeTurnUpdate = function() return false end,
}

StartupTweaks.summary = "startup tweaks: not run"

local function try(f)
    local ok, v = pcall(f)
    if ok then return v end
    return nil
end

-- Plain SetFlat call, NOT inside pcall: inside pcall it fails at onInit ("stack index -1,
-- expected userdata, received nil"), likely because CET's SetFlat looks up the calling mod's
-- environment. If this throws, CET logs the error and onInit stops.
local function setFlat(name, flatId, value)
    TweakDB:SetFlat(name or flatId, value)
    local now = try(function() return TweakDB:GetFlat(flatId) end)
    if type(value) == "boolean" then
        if now == value then return name and "name" or "id" end
    elseif type(now) == "number" and math.abs(now - value) < 1e-4 * math.max(1, math.abs(value)) then
        return name and "name" or "id"
    end
    return nil, "read back " .. tostring(now)
end

-- Each helper of the drive model `model` once (`seen`): its HELPER_ZERO flats to 0. Returns
-- the counts of flats found and set, and the first issue.
local function zeroHelpers(model, seen)
    local found, set, issue = 0, 0, nil
    local helpers = try(function() return TweakDB:GetFlat(TweakDBID.new(model, ".driveHelpers")) end)
    if type(helpers) ~= "table" then return found, set, issue end
    for _, helper in ipairs(helpers) do
        local key = tostring(try(function() return helper.hash end) or helper)
        if not seen[key] then
            seen[key] = true
            local helperName = try(function() return TDBID.ToStringDEBUG(helper) end)
            for _, flat in ipairs(HELPER_ZERO) do
                local flatId = TweakDBID.new(helper, "." .. flat)
                local original = try(function() return TweakDB:GetFlat(flatId) end)
                if type(original) == "number" then
                    found = found + 1
                    if original == 0 then
                        set = set + 1
                    else
                        local form, err = setFlat(helperName and (helperName .. "." .. flat), flatId, 0.0)
                        if form then
                            set = set + 1
                        elseif issue == nil then
                            issue =
                                string.format("%s.%s: %s (was %s)", tostring(helperName), flat, err, tostring(original))
                        end
                    end
                end
            end
            try(function() return TweakDB:Update(helper) end)
        end
    end
    return found, set, issue
end

function StartupTweaks.apply()
    -- Off unless the setting says on ("1"); unread (no plugin) counts as the default, off.
    local zero = Plugin.setting("physics.uphill_assist") ~= "1"
    local seenHelpers, helpersFound, helpersSet = {}, 0, 0
    local records = try(function() return TweakDB:GetRecords("gamedataVehicle_Record") end) or {}
    local seen, models, flats, originals, firstIssue, forms = {}, 0, 0, 0, nil, {}
    for _, record in ipairs(records) do
        local id = try(function() return record:GetID() end)
        local model = id and try(function() return TweakDB:GetFlat(TweakDBID.new(id, ".vehDriveModelData")) end)
        local key = model and tostring(try(function() return model.hash end) or model)
        if key and not seen[key] then
            seen[key] = true
            models = models + 1
            local modelName = try(function() return TDBID.ToStringDEBUG(model) end)
            for flat, change in pairs(CHANGES) do
                local flatId = TweakDBID.new(model, "." .. flat)
                local original = try(function() return TweakDB:GetFlat(flatId) end)
                if type(original) == "number" or type(original) == "boolean" then
                    originals = originals + 1
                    local target = change(original)
                    -- CET runs Lua 5.4, where 10 is an integer; a Float flat needs a float
                    -- value.
                    if type(original) == "number" and math.type and math.type(original) == "float" then
                        target = target + 0.0
                    end
                    local name = modelName and (modelName .. "." .. flat)
                    local form, err = setFlat(name, flatId, target)
                    if form then
                        flats = flats + 1
                        forms[form] = (forms[form] or 0) + 1
                    elseif firstIssue == nil then
                        firstIssue =
                            string.format("%s (%s): %s (was %s)", flat, tostring(name), err, tostring(original))
                    end
                elseif firstIssue == nil then
                    firstIssue = string.format("%s: original is %s (%s)", flat, tostring(original), type(original))
                end
            end
            try(function() return TweakDB:Update(model) end)
            if zero then
                local found, set, issue = zeroHelpers(model, seenHelpers)
                helpersFound, helpersSet = helpersFound + found, helpersSet + set
                if firstIssue == nil then firstIssue = issue end
            end
        end
    end
    StartupTweaks.summary = string.format(
        "startup tweaks: %d vehicle records, %d drive models, %d originals, %d flats set (by name %d, by id %d); uphill assist %s%s",
        #records,
        models,
        originals,
        flats,
        forms.name or 0,
        forms.id or 0,
        zero and string.format("off (%d of %d helper flats at 0)", helpersSet, helpersFound) or "on (the game's)",
        firstIssue and ("; first issue: " .. firstIssue) or ""
    )
    print("[dryverpunk] " .. StartupTweaks.summary)
end

return StartupTweaks
