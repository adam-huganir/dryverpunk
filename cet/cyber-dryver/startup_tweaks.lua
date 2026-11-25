-- Drive-model changes applied from CET's onInit, before any save or car is loaded (task 4).
--
-- Changing these flats while a car is spawned had no effect, but the same change from
-- TweakXL at game start did. This checks whether onInit is early enough. If it is,
-- steering values can be computed per car here instead of a static TweakXL .yaml.

local StartupTweaks = {}

-- flat -> function(original) returning the new value, applied to every vehicle's drive model.
local CHANGES = {
    -- (empty while the runtime lock test runs; the onInit 10 deg test worked, task 4)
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
    if type(now) == "number" and math.abs(now - value) < 1e-4 * math.max(1, math.abs(value)) then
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
                if type(original) == "number" then
                    originals = originals + 1
                    local target = change(original)
                    -- CET runs Lua 5.4, where 10 is an integer. A Float flat may need a float
                    -- value (the integer 10 failed with "expected userdata, received nil").
                    if math.type and math.type(original) == "float" then target = target + 0.0 end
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
    StartupTweaks.summary = string.format("startup tweaks: %d vehicle records, %d drive models, %d numeric originals, %d flats set (by name %d, by id %d)%s",
        #records, models, originals, flats, forms.name or 0, forms.id or 0, firstIssue and ("; first issue: " .. firstIssue) or "")
    print("[cyber-dryver] " .. StartupTweaks.summary)
end

return StartupTweaks
