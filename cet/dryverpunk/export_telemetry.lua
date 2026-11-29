-- Dryverpunk export telemetry: the values an external dashboard, sim-racing telemetry app
-- or HUD overlay would want (speed, RPM, gear, pedals, steering, g-forces, flags).
--
-- For now it only shows them in a CET window. Each channel has a stable id (snake_case)
-- and a unit, so a later exporter (UDP, shared memory, file) can send the same list.
-- Most values come from the telemetry explorer (telemetry.lua), which reads the vehicle
-- every tick; the wheel's own pedals come from the plugin (Dryverpunk_Pedal).

local Export = {}

-- The wheel's rotation lock to lock (its profile or the wheel.rotation_deg setting), from the
-- plugin; 900 (the G923) until it answers.
local wheelRotationDeg = 900

local state = {
    visible = true,
    recordKey = nil,
    rpmMax = nil, rpmIdle = nil, gearCount = nil,
    channels = {}, -- { id, value, unit } in display order, rebuilt each update
}

local function try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

local function num(v)
    if type(v) == "number" and v == v then return v end -- drops nil, booleans and NaN
    return nil
end

local function flag(v)
    if type(v) == "boolean" then return v end
    if type(v) == "number" then return v ~= 0 end
    return nil
end

-- Engine limits from the vehicle record's engine data (TweakDB), once per vehicle record.
local function readEngine(vehicle)
    local recordId = try(function() return vehicle:GetRecordID() end)
    local key = recordId and tostring(try(function() return recordId.hash end) or recordId)
    if key == nil or key == state.recordKey then return end
    state.recordKey = key
    local engine = try(function() return TweakDB:GetFlat(TweakDBID.new(recordId, ".vehEngineData")) end)
    local get = function(flat) return engine and try(function() return TweakDB:GetFlat(TweakDBID.new(engine, "." .. flat)) end) end
    state.rpmMax = num(get("maxRPM"))
    state.rpmIdle = num(get("minRPM"))
    local gears = get("gears")
    state.gearCount = type(gears) == "table" and #gears or nil
end

local function add(id, value, unit)
    table.insert(state.channels, { id = id, value = value, unit = unit or "" })
end

-- `debug`: the debug tools are on (settings.lua). Off, only the RPM range goes to the plugin
-- and no channels are built.
function Export.update(Telemetry, debug)
    state.channels = {}
    if not Telemetry.inVehicle() then return end
    local player = Game.GetPlayer()
    local vehicle = player and try(function() return Game.GetMountedVehicle(player) end)
    if vehicle then readEngine(vehicle) end
    -- The RPM range for the plugin's engine buzz (ffb.rs, task 08.8); nil sends NaN, and the
    -- plugin falls back to its defaults.
    try(function() return Game.Dryverpunk_SetRpmRange(state.rpmIdle or 0 / 0, state.rpmMax or 0 / 0) end)
    if not debug then return end
    local v = Telemetry.value

    local speed = num(v("|v|"))
    local rpm = num(v("bb RPMValue"))
    local wheel = num(v("wheel steer"))
    local pedal = function(i) return num(try(function() return Game.Dryverpunk_Pedal(i) end)) end

    -- Drivetrain
    add("speed_kmh", speed and speed * 3.6, "km/h")
    add("speed_mph", speed and speed * 2.23694, "mph")
    add("speed_forward", num(v("v_x forward")), "m/s")
    add("rpm", rpm, "rpm")
    add("rpm_max", state.rpmMax, "rpm")
    add("rpm_idle", state.rpmIdle, "rpm")
    add("rpm_fraction", rpm and state.rpmMax and state.rpmMax > 0 and rpm / state.rpmMax or nil, "")
    add("gear", num(v("bb GearValue")), "")
    add("gear_count", state.gearCount, "")
    add("reversing", flag(v("prop isReversing")), "")
    add("engine_on", flag(v("IsEngineTurnedOn")), "")
    -- Inputs: what the game applies, and the wheel itself
    add("throttle", num(v("prop acceleration")), "0..1")
    add("brake", num(v("prop deceleration")), "0..1")
    add("handbrake", flag(v("bb IsHandbraking")), "")
    add("pedal_throttle", pedal(0), "0..1")
    add("pedal_brake", pedal(1), "0..1")
    add("pedal_clutch", pedal(2), "0..1")
    local rotation = try(function() return Game.Dryverpunk_WheelRotation() end)
    if type(rotation) == "number" and rotation > 0 then wheelRotationDeg = rotation end
    add("steering_wheel_deg", wheel and wheel * wheelRotationDeg / 2, "deg")
    add("road_wheel_deg", num(v("road wheel est")), "deg")
    add("road_wheel_max_deg", num(v("max wheel turn deg")), "deg")
    -- Motion
    add("g_lat", num(v("a_lat right+")), "g")
    add("g_long", num(v("a_long")), "g")
    add("yaw_rate", num(v("yaw rate right+")), "deg/s")
    add("body_slip", num(v("body slip")), "deg")
    add("wheel_slip", num(v("wheel slip >=")), "")
    -- State
    add("in_air", flag(v("IsInAir")), "")
    -- The blackboard Collision flag is stuck true and DamageState stays 0 on cars (task 5).
    add("collision", (num(v("collision |F|")) or 0) > 0, "")
end

function Export.toggle()
    state.visible = not state.visible
end

local function format(value)
    if value == nil then return "n/a" end
    if type(value) == "boolean" then return value and "yes" or "no" end
    if value == math.floor(value) and math.abs(value) < 1e9 then return string.format("%d", value) end
    return string.format("%.2f", value)
end

local function channel(id)
    for _, c in ipairs(state.channels) do
        if c.id == id then return c.value end
    end
    return nil
end

local function bar(label, fraction)
    fraction = num(fraction)
    local text = fraction and string.format("%s %.0f%%", label, fraction * 100) or (label .. " n/a")
    ImGui.ProgressBar(math.max(0, math.min(1, fraction or 0)), -1, 0, text)
end

function Export.draw(Telemetry, debug)
    if not (debug and state.visible) then return end
    if ImGui.Begin("Dryverpunk export telemetry") then
        if #state.channels == 0 then
            ImGui.Text("Not in a vehicle.")
        else
            ImGui.Text(Telemetry.vehicleName())
            ImGui.Text(string.format("%s km/h   gear %s   %s rpm", format(channel("speed_kmh")), format(channel("gear")), format(channel("rpm"))))
            bar("rpm", channel("rpm_fraction"))
            bar("throttle", channel("throttle"))
            bar("brake", channel("brake"))
            ImGui.Separator()
            ImGui.Columns(3)
            for _, c in ipairs(state.channels) do
                ImGui.Text(c.id); ImGui.NextColumn()
                ImGui.Text(format(c.value)); ImGui.NextColumn()
                ImGui.Text(c.unit); ImGui.NextColumn()
            end
            ImGui.Columns(1)
        end
    end
    ImGui.End()
end

return Export
