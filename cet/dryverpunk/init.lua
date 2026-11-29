-- Dryverpunk overlays for Cyber Engine Tweaks.
--
-- 1. "Dryverpunk": the RED4ext plugin's status (Dryverpunk_Status: wheel, FFB, input path,
--    gearbox) and the settings button. With the debug tools on (the settings' Debug group,
--    debug.enabled) also the input mode, recording (F6: the CSV and the memory scan
--    together), the memory scan and poke,
--    the vehicle method dump, the drive model and gear table, and a few plots. Vehicle values
--    are read by telemetry.lua.
-- 2. "Dryverpunk export telemetry" (debug tools only): dashboard values with stable ids
--    (export_telemetry.lua).
-- 3. "Dryverpunk settings" (settings.lua): the wheel and its mapping, the plugin's settings
--    (input mode, steering, FFB gain, gearbox values), the manual gearbox switch
--    (gearbox.lua) and on/off switches for each FFB category; saved in settings.txt.
--
-- Data is fetched in onUpdate (game thread) and only drawn in onDraw. Both windows show
-- even with the CET overlay closed; bind the toggles in CET's Bindings tab to hide them.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/.
-- version.lua is not in the repo: deploy and the release write it from the plugin DLL's
-- version (scripts/stamp_cet_version.ps1), so the window shows which build these files are.

local Telemetry = require("telemetry")
local StartupTweaks = require("startup_tweaks")
local ExportTelemetry = require("export_telemetry")
local Gearbox = require("gearbox")
local Settings = require("settings")

local okVersion, modVersion = pcall(require, "version")
if not okVersion or type(modVersion) ~= "string" then
    modVersion = "unknown (no version.lua; not installed by task deploy or a release)"
end
local pluginVersion = nil -- Dryverpunk_Version(), read once the plugin answers

local statusVisible = true
local statusText = "Dryverpunk: waiting for the plugin"
local telemetryError = nil

registerHotkey("toggle_status", "Toggle Dryverpunk window", function()
    statusVisible = not statusVisible
end)

registerHotkey("toggle_settings", "Toggle Dryverpunk settings", function()
    Settings.toggle()
end)

registerHotkey("toggle_export_telemetry", "Toggle Dryverpunk export telemetry", function()
    ExportTelemetry.toggle()
end)

-- F6 (record the CSV and the memory scan together) is read by the plugin, because CET
-- hotkeys can't have default keys. There is deliberately no CET hotkey for it: binding one to
-- the same key fired the action twice per press, so F6 acted like hold-to-record.

-- Last seen plugin press counters; nil until the first read, so presses made before
-- this mod loaded don't fire.
local seenRecordPresses = nil

local function pollPluginKeys()
    local record = Game.Dryverpunk_RecordPresses()

    if type(record) ~= "number" then return end
    -- The plugin only counts F6 with the debug tools on.
    if seenRecordPresses and record > seenRecordPresses and Settings.debug() then Telemetry.toggleRecording() end
    seenRecordPresses = record
end

-- Before any save loads: drive-model steering for every car (task 4; flats are read at spawn).
registerForEvent("onInit", function()
    StartupTweaks.apply() -- not in pcall: SetFlat failed inside pcall (startup_tweaks.lua)
end)

registerForEvent("onUpdate", function(deltaTime)
    if pluginVersion == nil then
        local okPlugin, v = pcall(function() return Game.Dryverpunk_Version() end)
        if okPlugin and type(v) == "string" then pluginVersion = v end
    end

    local ok, result = pcall(function() return Game.Dryverpunk_Status() end)
    if ok and result ~= nil then
        statusText = result
    else
        statusText = "Dryverpunk plugin not reachable: " .. tostring(result)
    end

    local debug = Settings.debug()
    local updated, err = pcall(Telemetry.update, deltaTime, debug)
    telemetryError = (not updated) and tostring(err) or nil
    if updated then
        local exported, exportErr = pcall(ExportTelemetry.update, Telemetry, debug)
        if not exported then telemetryError = "export: " .. tostring(exportErr) end
        local geared, gearErr = pcall(Gearbox.update, Telemetry)
        if not geared then telemetryError = "gearbox: " .. tostring(gearErr) end
    else
        -- The gear table may be stale: no gear count, so the plugin gearbox writes nothing.
        pcall(function() return Game.Dryverpunk_SetGearCount(0) end)
    end
    pcall(pollPluginKeys)
    pcall(Settings.update)
    -- Hub menus (map, inventory, progress...) for the plugin's FFB gate; it can't read
    -- script blackboards itself and ignores the flag if this stops arriving.
    pcall(function()
        local ui = GetAllBlackboardDefs().UI_System
        Game.Dryverpunk_SetInMenu(Game.GetBlackboardSystem():Get(ui):GetBool(ui.IsInMenu))
    end)
end)

registerForEvent("onDraw", function()
    if statusVisible then
        ImGui.SetNextWindowSize(380, 420, ImGuiCond.FirstUseEver)
        if ImGui.Begin("Dryverpunk") then
            ImGui.TextWrapped("Dryverpunk " .. modVersion)
            if pluginVersion and pluginVersion ~= modVersion then
                ImGui.TextWrapped("plugin DLL is " .. pluginVersion .. ": redeploy so both match")
            end
            ImGui.TextWrapped(statusText)
            if telemetryError then ImGui.TextWrapped("telemetry error: " .. telemetryError) end
            ImGui.Separator()
            if ImGui.Button("Settings...") then Settings.toggle() end
            if Settings.debug() then
                Telemetry.drawControls()
            else
                ImGui.TextWrapped("Debug tools are off (Settings, Debug).")
            end
        end
        ImGui.End()
    end
    ExportTelemetry.draw(Telemetry, Settings.debug())
    Settings.draw()
end)

registerForEvent("onShutdown", function()
    Settings.shutdown()
    Gearbox.shutdown()
    Telemetry.shutdown()
end)
