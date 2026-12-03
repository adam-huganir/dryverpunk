-- Codeware reflection tools for the debug window: list every VehicleDef blackboard entry (for
-- the CSV's "all blackboard entries" option) and dump the vehicle's class hierarchy to
-- vehicle-methods.txt in this mod's folder.

local Util = require("util")

local try, nameOf = Util.try, Util.nameOf

local ReflectionDump = {}

-- Every BlackboardID_* property of VehicleDef ({ name, kind }, sorted), and a message.
function ReflectionDump.blackboardEntries()
    local cls = try(function() return Reflection.GetClass(CName.new("VehicleDef")) end)
    if cls == nil then return {}, "Codeware Reflection not available; can't list blackboard entries" end
    local entries = {}
    for _, prop in ipairs(try(function() return cls:GetProperties() end) or {}) do
        local typeName = nameOf(try(function() return prop:GetType():GetName() end))
        local kind = typeName:match("BlackboardID_(%w+)")
        if kind then table.insert(entries, { name = nameOf(prop:GetName()), kind = kind }) end
    end
    table.sort(entries, function(a, b) return a.name < b.name end)
    return entries, string.format("found %d VehicleDef blackboard entries", #entries)
end

-- How to read a blackboard entry of each kind, as a value for the CSV.
ReflectionDump.readers = {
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
    return try(function() return nameOf(t:GetName()) end) or try(function() return nameOf(t:GetType():GetName()) end)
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

-- Write the vehicle's class hierarchy, and its VehicleComponent's, to vehicle-methods.txt, with
-- the drive model's lines (VehicleData.lines) at the end. Returns a message.
function ReflectionDump.methods(vehicle, driveModelLines)
    local file = io.open("vehicle-methods.txt", "w")
    if file == nil then return "could not open vehicle-methods.txt" end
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
            classes = classes
                + dumpClass(file, try(function() return Reflection.GetClass(controller:GetClassName()) end))
        end
    end
    if driveModelLines then
        file:write("## drive model steering (TweakDB vehDriveModelData)\n")
        for _, line in ipairs(driveModelLines) do
            file:write("  " .. line .. "\n")
        end
    end
    file:close()
    return string.format("wrote vehicle-methods.txt (%d classes)", classes)
end

return ReflectionDump
