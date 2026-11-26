-- Dryverpunk overlays for Cyber Engine Tweaks.
--
-- 1. "Dryverpunk": config and debug. The RED4ext plugin's status (Dryverpunk_Status: wheel,
--    FFB gate, input path), the input mode, CSV recording (F6), the vehicle method dump (F7),
--    the drive model and a few plots. Vehicle values are read by telemetry.lua.
-- 2. "Dryverpunk export telemetry": dashboard values with stable ids (export_telemetry.lua).
--
-- Data is fetched in onUpdate (game thread) and only drawn in onDraw. Both windows show
-- even with the CET overlay closed; bind the toggles in CET's Bindings tab to hide them.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/.

local Telemetry = require("telemetry")
local StartupTweaks = require("startup_tweaks")
local ExportTelemetry = require("export_telemetry")

local statusVisible = true
local statusText = "Dryverpunk: waiting for the plugin"
local telemetryError = nil

registerHotkey("toggle_status", "Toggle Dryverpunk window", function()
    statusVisible = not statusVisible
end)

registerHotkey("toggle_export_telemetry", "Toggle Dryverpunk export telemetry", function()
    ExportTelemetry.toggle()
end)

-- F6 (record CSV) and F7 (dump methods) are read by the plugin, because CET hotkeys can't
-- have default keys. There are deliberately no CET hotkeys for them: binding one to the
-- same key fired the action twice per press, so F6 acted like hold-to-record.

-- Last seen plugin press counters; nil until the first read, so presses made before
-- this mod loaded don't fire.
local seenRecordPresses, seenDumpPresses = nil, nil

local function pollPluginKeys()
    local record = Game.Dryverpunk_RecordPresses()
    local dump = Game.Dryverpunk_DumpPresses()
    if type(record) ~= "number" or type(dump) ~= "number" then return end
    if seenRecordPresses and record > seenRecordPresses then Telemetry.toggleCsv() end
    if seenDumpPresses and dump > seenDumpPresses then Telemetry.dump() end
    seenRecordPresses, seenDumpPresses = record, dump
end

-- Before any save loads: drive-model steering for every car (task 4; flats are read at spawn).
registerForEvent("onInit", function()
    StartupTweaks.apply() -- not in pcall: SetFlat failed inside pcall (startup_tweaks.lua)
end)

registerForEvent("onUpdate", function(deltaTime)
    local ok, result = pcall(function() return Game.Dryverpunk_Status() end)
    if ok and result ~= nil then
        statusText = result
    else
        statusText = "Dryverpunk plugin not reachable: " .. tostring(result)
    end

    local updated, err = pcall(Telemetry.update, deltaTime)
    telemetryError = (not updated) and tostring(err) or nil
    if updated then
        local exported, exportErr = pcall(ExportTelemetry.update, Telemetry)
        if not exported then telemetryError = "export: " .. tostring(exportErr) end
    end
    pcall(pollPluginKeys)
    -- Hub menus (map, inventory, progress...) for the plugin's FFB gate; it can't read
    -- script blackboards itself and ignores the flag if this stops arriving.
    pcall(function()
        local ui = GetAllBlackboardDefs().UI_System
        Game.Dryverpunk_SetInMenu(Game.GetBlackboardSystem():Get(ui):GetBool(ui.IsInMenu))
    end)
end)

registerForEvent("onDraw", function()
    if statusVisible then
        if ImGui.Begin("Dryverpunk", ImGuiWindowFlags.AlwaysAutoResize) then
            ImGui.Text(statusText)
            ImGui.Text(StartupTweaks.summary)
            if telemetryError then ImGui.Text("telemetry error: " .. telemetryError) end
            ImGui.Separator()
            Telemetry.drawControls()
        end
        ImGui.End()
    end
    ExportTelemetry.draw(Telemetry)
end)

registerForEvent("onShutdown", function()
    Telemetry.shutdown()
end)
