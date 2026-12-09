-- Dryverpunk for Cyber Engine Tweaks: the game-side work the plugin can't do itself, and its
-- windows (window.lua), shown only while the CET overlay is open: "Dryverpunk" for players,
-- and "Dryverpunk debug" with the debug tools on (debug.enabled).
--
-- Each tick: the manual gearbox follows its setting (gearbox.lua), the vehicle is read
-- (telemetry.lua, vehicle_data.lua), the export channels are built (export_telemetry.lua), the
-- gear table goes to the plugin, the record key is polled and the hub menu flag is passed on.
-- Every call to the plugin goes through plugin_bridge.lua.
--
-- The settings are on the Dryverpunk page of Mod Settings in the game menu
-- (redscript/dryverpunk/settings.reds, docs/using/settings.md); this mod reads the two it needs
-- from the plugin (Dryverpunk_Setting): debug.enabled, and gearbox.manual for the game option
-- gearbox.lua sets.
--
-- Data is fetched in onUpdate (game thread) and only drawn in onDraw. The window follows the
-- overlay through onOverlayOpen/onOverlayClose, so after "Reload all mods" (clicked with the
-- overlay open) it shows once the overlay is closed and opened again.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/.

local Plugin = require("plugin_bridge")
local Telemetry = require("telemetry")
local StartupTweaks = require("startup_tweaks")
local ExportTelemetry = require("export_telemetry")
local Gearbox = require("gearbox")
local Window = require("window")

local overlayOpen = false
local telemetryError = nil
local debug = false -- debug.enabled, read each tick in onUpdate

-- The record key (the CSV and the memory scan together; keys.record, F6 by default) is read
-- by the plugin, because CET hotkeys can't have default keys. Don't also bind a CET hotkey
-- to it: both would fire on each press. The last count seen is nil until the first read, so
-- presses made before this mod loaded don't fire.
local seenRecordPresses = nil

local function pollRecordKey()
    local record = Plugin.recordPresses()
    if type(record) ~= "number" then return end
    -- The plugin only counts the record key with the debug tools on.
    if seenRecordPresses and record > seenRecordPresses and debug then Telemetry.toggleRecording() end
    seenRecordPresses = record
end

registerForEvent("onOverlayOpen", function() overlayOpen = true end)
registerForEvent("onOverlayClose", function() overlayOpen = false end)

-- Before any save loads: drive-model steering for every car (flats are read at spawn).
registerForEvent("onInit", function()
    StartupTweaks.apply() -- not in pcall: SetFlat fails inside pcall (startup_tweaks.lua)
end)

registerForEvent("onUpdate", function(deltaTime)
    Window.poll(overlayOpen)
    debug = Plugin.setting("debug.enabled") == "1"
    -- The manual gearbox follows its setting whatever telemetry does, so it can always be
    -- turned off (which unblocks the automatic).
    local followed, followErr = pcall(Gearbox.follow)
    local updated, err = pcall(Telemetry.update, deltaTime, debug)
    telemetryError = (not updated) and tostring(err) or nil
    if updated then
        local exported, exportErr = pcall(ExportTelemetry.update, Telemetry, debug)
        if not exported then telemetryError = "export: " .. tostring(exportErr) end
        local geared, gearErr = pcall(Gearbox.update, Telemetry)
        if not geared then telemetryError = "gearbox: " .. tostring(gearErr) end
    else
        -- The gear table may be stale: no gear count, so the plugin gearbox writes nothing.
        Plugin.setGearCount(0)
    end
    if not followed then telemetryError = "gearbox: " .. tostring(followErr) end
    pcall(pollRecordKey)
    -- CET overlay state for the plugin's privacy gates (keyboard capture stays off while open).
    Plugin.setOverlayOpen(overlayOpen)
    -- Hub menus (map, inventory, progress...) for the plugin's FFB gate; it can't read
    -- script blackboards itself and ignores the flag if this stops arriving.
    pcall(function()
        local ui = GetAllBlackboardDefs().UI_System
        Plugin.setInMenu(Game.GetBlackboardSystem():Get(ui):GetBool(ui.IsInMenu))
    end)
end)

registerForEvent("onDraw", function()
    if overlayOpen then Window.draw(debug, telemetryError) end
end)

registerForEvent("onShutdown", function()
    Gearbox.shutdown()
    Telemetry.shutdown()
end)
