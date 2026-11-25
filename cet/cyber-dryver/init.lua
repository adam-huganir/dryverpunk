-- cyber-dryver overlays for Cyber Engine Tweaks.
--
-- 1. "cyber-dryver": the RED4ext plugin's live status, read through the global native
--    function CyberDryver_Status.
-- 2. "cyber-dryver telemetry": the vehicle telemetry explorer (telemetry.lua).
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

registerForEvent("onUpdate", function(deltaTime)
    local ok, result = pcall(function() return Game.CyberDryver_Status() end)
    if ok and result ~= nil then
        statusText = result
    else
        statusText = "cyber-dryver plugin not reachable: " .. tostring(result)
    end

    local updated, err = pcall(Telemetry.update, deltaTime)
    telemetryError = (not updated) and tostring(err) or nil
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
