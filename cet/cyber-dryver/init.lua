-- cyber-dryver status overlay for Cyber Engine Tweaks.
--
-- Shows the live status text the RED4ext plugin publishes through the global native
-- function CyberDryver_Status. The text is fetched in onUpdate (game thread) and only
-- drawn in onDraw. The window shows even with the CET overlay closed; bind
-- "Toggle cyber-dryver status" in CET's Bindings tab to hide it.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/cyber-dryver/.

local visible = true
local text = "cyber-dryver: waiting for the plugin"

registerHotkey("toggle_status", "Toggle cyber-dryver status", function()
    visible = not visible
end)

registerForEvent("onUpdate", function()
    local ok, result = pcall(function() return Game.CyberDryver_Status() end)
    if ok and result ~= nil then
        text = result
    else
        text = "cyber-dryver plugin not reachable: " .. tostring(result)
    end
end)

registerForEvent("onDraw", function()
    if not visible then return end
    if ImGui.Begin("cyber-dryver", ImGuiWindowFlags.AlwaysAutoResize) then
        ImGui.Text(text)
    end
    ImGui.End()
end)
