-- Drive-model changes applied from CET's onInit, before any save or car is loaded (task 4).
--
-- The game reads drive-model flats when a vehicle spawns, so writing them here covers
-- every car from its first spawn. (A write while playing only affects cars spawned later.)
-- Values can be computed per car from its original. Replaces the old TweakXL steering.yaml.

local StartupTweaks = {}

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

-- Plain SetFlat call, deliberately NOT inside pcall: inside pcall every form failed at onInit
-- with "stack index -1, expected userdata, received nil", for both name and ID and for
-- integer and float values. CET's SetFlat looks up the calling mod's environment, which may
-- be lost inside pcall. If this throws, CET logs the error and onInit stops.
local function setFlat(name, flatId, value)
    TweakDB:SetFlat(name or flatId, value)
    local now = try(function() return TweakDB:GetFlat(flatId) end)
    if type(value) == "boolean" then
        if now == value then
            return name and "name" or "id"
        end
    elseif type(now) == "number" and math.abs(now - value) < 1e-4 * math.max(1, math.abs(value)) then
        return name and "name" or "id"
    end
    return nil, "read back " .. tostring(now)
end

function StartupTweaks.apply()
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
                    -- CET runs Lua 5.4, where 10 is an integer. A Float flat may need a float
                    -- value (the integer 10 failed with "expected userdata, received nil").
                    if type(original) == "number" and math.type and math.type(original) == "float" then
                        target = target + 0.0
                    end
                    local name = modelName and (modelName .. "." .. flat)
                    local form, err = setFlat(name, flatId, target)
                    if form then
                        flats = flats + 1
                        forms[form] = (forms[form] or 0) + 1
                    elseif firstIssue == nil then
                        firstIssue = string.format("%s (%s): %s (was %s)", flat, tostring(name), err, tostring(original))
                    end
                elseif firstIssue == nil then
                    firstIssue = string.format("%s: original is %s (%s)", flat, tostring(original), type(original))
                end
            end
            try(function() return TweakDB:Update(model) end)
        end
    end
    StartupTweaks.summary = string.format("startup tweaks: %d vehicle records, %d drive models, %d originals, %d flats set (by name %d, by id %d)%s",
        #records, models, originals, flats, forms.name or 0, forms.id or 0, firstIssue and ("; first issue: " .. firstIssue) or "")
    print("[dryverpunk] " .. StartupTweaks.summary)
end

return StartupTweaks
