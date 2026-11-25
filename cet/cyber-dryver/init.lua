-- cyber-dryver overlays for Cyber Engine Tweaks.
--
-- 1. "cyber-dryver": the RED4ext plugin's live status, read through the global native
--    function CyberDryver_Status.
-- 2. "cyber-dryver telemetry": the vehicle telemetry explorer (telemetry.lua). F6 starts
--    and stops CSV recording, F7 dumps the vehicle methods.
--
-- Data is fetched in onUpdate (game thread) and only drawn in onDraw. Both windows show
-- even with the CET overlay closed; bind the toggles in CET's Bindings tab to hide them.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/cyber-dryver/.

local Telemetry = require("telemetry")

local statusVisible = true
local statusText = "cyber-dryver: waiting for the plugin"
local telemetryError = nil

registerHotkey("toggle_status", "Toggle cyber-dryver status", function()
    statusVisible = not statusVisible
end)

registerHotkey("toggle_telemetry", "Toggle cyber-dryver telemetry", function()
    Telemetry.toggle()
end)

-- F6 / F7 are read by the plugin (CET hotkeys can't have default keys); these CET
-- bindings are optional extras for the same actions.
registerHotkey("record_csv", "Start/stop telemetry CSV (also F6)", function()
    Telemetry.toggleCsv()
end)

registerHotkey("dump_methods", "Dump vehicle methods (also F7)", function()
    Telemetry.dump()
end)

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

registerForEvent("onUpdate", function(deltaTime)
    local ok, result = pcall(function() return Game.CyberDryver_Status() end)
    if ok and result ~= nil then
        statusText = result
    else
        statusText = "cyber-dryver plugin not reachable: " .. tostring(result)
    end

    local updated, err = pcall(Telemetry.update, deltaTime)
    telemetryError = (not updated) and tostring(err) or nil
    pcall(pollPluginKeys)
end)

registerForEvent("onDraw", function()
    if statusVisible then
        if ImGui.Begin("cyber-dryver", ImGuiWindowFlags.AlwaysAutoResize) then
            ImGui.Text(statusText)
            if telemetryError then ImGui.Text("telemetry error: " .. telemetryError) end
        end
        ImGui.End()
    end
    Telemetry.draw()
end)

registerForEvent("onShutdown", function()
    Telemetry.shutdown()
end)
