-- Every call the CET mod makes to the RED4ext plugin's global natives (plugin/src/natives/),
-- in one place. Each returns nil if the plugin doesn't answer (not loaded yet, or an older DLL
-- without that native), except `status`, which also gives the error.

local Util = require("util")

local try = Util.try

local Plugin = {}

-- Dryverpunk_Hud indices (the plugin's `Hud`, plugin/src/natives/hud.rs). A plugin test
-- checks this table against it.
Plugin.HUD = {
    driving = 0,
    gear = 1,
    manual = 2,
    stalled = 3,
    rpm_fraction = 4,
    rim_deg = 5,
    rotation_deg = 6,
    steer_range_deg = 7,
    road_wheel_deg = 8,
    full_lock_deg = 9,
    throttle = 10,
    brake = 11,
    clutch = 12,
    widgets = 13,
    scale = 14,
    bike = 15,
    handbrake = 16,
    lever = 17,
    upshift_paddle = 18,
    downshift_paddle = 19,
    rumble_left = 20,
    rumble_right = 21,
    rpm = 22,
    cue = 23,
    autodrive = 24,
    follow_deg = 25,
    flat_tires = 26,
    vr_dash = 27,
    vr_dash_right = 28,
    vr_dash_up = 29,
    vr_dash_forward = 30,
}

-- Dryverpunk_Ffb indices (the plugin's `FfbValue`, plugin/src/natives/telemetry.rs). A plugin
-- test checks this table against it.
Plugin.FFB = {
    requested = 0,
    output = 1,
    gate = 2,
    fade = 3,
    clipped = 4,
    soft_lock = 5,
    spring = 6,
    damper = 7,
    friction = 8,
    slip_angle = 9,
    aligning = 10,
    yaw_rate = 11,
    grip_use = 12,
    grip_limit = 13,
    rear_slip = 14,
    rear_slide = 15,
    vibration = 16,
    vibration_hz = 17,
    impact = 18,
    thump = 19,
    in_air = 20,
    wheel_slip = 21,
    wheelspin = 22,
    road = 23,
    surface = 24,
    engine_buzz = 25,
    shift_kick = 26,
    rev_limiter = 27,
    cue = 28,
    centering = 29,
    speed_damper = 30,
    rim_speed = 31,
    load_factor = 32,
    front_load = 33,
    rest_load = 34,
    downforce = 35,
    counter = 36,
    torque_steer = 37,
    pull = 38,
    bump = 39,
    throttle_out = 40,
    rev_cut = 41,
}

-- Status and identity.
function Plugin.version()
    return try(function() return Game.Dryverpunk_Version() end)
end
-- ok, and the status text or the error.
function Plugin.status()
    return pcall(function() return Game.Dryverpunk_Status() end)
end
function Plugin.wheel()
    return try(function() return Game.Dryverpunk_Wheel() end)
end
function Plugin.wheelRotation()
    return try(function() return Game.Dryverpunk_WheelRotation() end)
end
-- A setting's value as text ("1"/"0" for switches).
function Plugin.setting(key)
    return try(function() return Game.Dryverpunk_Setting(key) end)
end
function Plugin.settingsWarning()
    return try(function() return Game.Dryverpunk_SettingsWarning() end)
end
function Plugin.inputMode()
    return try(function() return Game.Dryverpunk_InputMode() end)
end
-- How many times the record key was pressed since the plugin loaded.
function Plugin.recordPresses()
    return try(function() return Game.Dryverpunk_RecordPresses() end)
end

-- What the plugin reads.
function Plugin.steer()
    return try(function() return Game.Dryverpunk_Steer() end)
end
-- 0 throttle, 1 brake, 2 clutch.
function Plugin.pedal(i)
    return try(function() return Game.Dryverpunk_Pedal(i) end)
end
-- One value by its Plugin.HUD index.
function Plugin.hud(i)
    return try(function() return Game.Dryverpunk_Hud(i) end)
end
-- One value by its Plugin.FFB index.
function Plugin.ffb(i)
    return try(function() return Game.Dryverpunk_Ffb(i) end)
end
-- The car physics read from memory: the column names (comma-separated), a value by index, and
-- the surface under wheel `w` (0..3).
function Plugin.physNames()
    return try(function() return Game.Dryverpunk_PhysNames() end)
end
function Plugin.phys(i)
    return try(function() return Game.Dryverpunk_Phys(i) end)
end
function Plugin.physSurface(w)
    return try(function() return Game.Dryverpunk_PhysSurface(w) end)
end

-- What the plugin needs from the game's scripts.
function Plugin.setInMenu(on)
    return try(function() return Game.Dryverpunk_SetInMenu(on) end)
end
function Plugin.setOverlayOpen(on)
    return try(function() return Game.Dryverpunk_SetOverlayOpen(on) end)
end
function Plugin.setMaxWheelTurn(deg)
    return try(function() return Game.Dryverpunk_SetMaxWheelTurn(deg) end)
end
function Plugin.setRefs(gear, rpm)
    return try(function() return Game.Dryverpunk_SetRefs(gear, rpm) end)
end
function Plugin.setInWater(on)
    return try(function() return Game.Dryverpunk_SetInWater(on) end)
end
function Plugin.setRpmRange(idle, max)
    return try(function() return Game.Dryverpunk_SetRpmRange(idle, max) end)
end
function Plugin.setTireScales(slipAngle, slipRatio)
    return try(function() return Game.Dryverpunk_SetTireScales(slipAngle, slipRatio) end)
end
function Plugin.setTireFriction(axle, coef, lateral, longitudinal)
    return try(function() return Game.Dryverpunk_SetTireFriction(axle, coef, lateral, longitudinal) end)
end
function Plugin.setManualGearbox(on)
    return try(function() return Game.Dryverpunk_SetManualGearbox(on) end)
end
function Plugin.setGearCount(n)
    return try(function() return Game.Dryverpunk_SetGearCount(n) end)
end
-- The forward gears' values, 1st first, as "a;b;c" text.
function Plugin.setGearMinSpeeds(text)
    return try(function() return Game.Dryverpunk_SetGearMinSpeeds(text) end)
end
function Plugin.setGearMaxSpeeds(text)
    return try(function() return Game.Dryverpunk_SetGearMaxSpeeds(text) end)
end
function Plugin.setGearMaxRpms(text)
    return try(function() return Game.Dryverpunk_SetGearMaxRpms(text) end)
end
-- `generation` from Plugin.vehicleGeneration(): the plugin keeps the info only for the
-- vehicle it saw last, so a push read before it saw a change is dropped.
function Plugin.setVehicleInfo(name, recordId, generation)
    return try(function() return Game.Dryverpunk_SetVehicleInfo(name, recordId, generation) end)
end
function Plugin.vehicleGeneration()
    return try(function() return Game.Dryverpunk_VehicleGeneration() end)
end

-- The memory scan (docs/internals/memory-scan.md).
function Plugin.memscanSet(on)
    return try(function() return Game.Dryverpunk_MemscanSet(on) end)
end
function Plugin.memscanToggle()
    return try(function() return Game.Dryverpunk_MemscanToggle() end)
end
function Plugin.memscanStatus()
    return try(function() return Game.Dryverpunk_MemscanStatus() end)
end
-- Applies poke lines; returns the errors as text ("" if none).
function Plugin.memscanPoke(text)
    return try(function() return Game.Dryverpunk_MemscanPoke(text) end)
end
function Plugin.memscanPokeText()
    return try(function() return Game.Dryverpunk_MemscanPokeText() end)
end

return Plugin
