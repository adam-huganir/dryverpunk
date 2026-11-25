-- cyber-dryver overlays for Cyber Engine Tweaks.
--
-- 1. "cyber-dryver": the RED4ext plugin's live status, read through the global native
--    function CyberDryver_Status.
-- 2. "cyber-dryver telemetry": the vehicle telemetry explorer (telemetry.lua). F6 starts
--    and stops CSV recording, F7 dumps the vehicle methods.
-- 3. "cyber-dryver export telemetry": dashboard values with stable ids (export_telemetry.lua).
--
-- Data is fetched in onUpdate (game thread) and only drawn in onDraw. Both windows show
-- even with the CET overlay closed; bind the toggles in CET's Bindings tab to hide them.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/cyber-dryver/.

local Telemetry = require("telemetry")
local StartupTweaks = require("startup_tweaks")
local ExportTelemetry = require("export_telemetry")

local statusVisible = true
local statusText = "cyber-dryver: waiting for the plugin"
local telemetryError = nil

registerHotkey("toggle_status", "Toggle cyber-dryver status", function()
    statusVisible = not statusVisible
end)

registerHotkey("toggle_telemetry", "Toggle cyber-dryver telemetry", function()
    Telemetry.toggle()
end)

registerHotkey("toggle_export_telemetry", "Toggle cyber-dryver export telemetry", function()
    ExportTelemetry.toggle()
end)

-- F6 (record CSV) and F7 (dump methods) are read by the plugin, because CET hotkeys can't
-- have default keys. There are deliberately no CET hotkeys for them: binding one to the
-- same key fired the action twice per press, so F6 acted like hold-to-record.

-- Last seen plugin press counters; nil until the first read, so presses made before
-- this mod loaded don't fire.
local seenRecordPresses, seenDumpPresses = nil, nil

local function pollPluginKeys()
    local record = Game.CyberDryver_RecordPresses()
    local dump = Game.CyberDryver_DumpPresses()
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
    local ok, result = pcall(function() return Game.CyberDryver_Status() end)
    if ok and result ~= nil then
        statusText = result
    else
        statusText = "cyber-dryver plugin not reachable: " .. tostring(result)
    end

    local updated, err = pcall(Telemetry.update, deltaTime)
    telemetryError = (not updated) and tostring(err) or nil
    if updated then
        local exported, exportErr = pcall(ExportTelemetry.update, Telemetry)
        if not exported then telemetryError = "export: " .. tostring(exportErr) end
    end
    pcall(pollPluginKeys)
end)

registerForEvent("onDraw", function()
    if statusVisible then
        if ImGui.Begin("cyber-dryver", ImGuiWindowFlags.AlwaysAutoResize) then
            ImGui.Text(statusText)
            ImGui.Text(StartupTweaks.summary)
            if telemetryError then ImGui.Text("telemetry error: " .. telemetryError) end
        end
        ImGui.End()
    end
    Telemetry.draw()
    ExportTelemetry.draw(Telemetry)
end)

registerForEvent("onShutdown", function()
    Telemetry.shutdown()
end)
