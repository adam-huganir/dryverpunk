-- The Dryverpunk window, shown only while the CET overlay is open: the plugin's status
-- (Dryverpunk_Status: wheel, FFB, input path, gearbox), the wheel and its mapping
-- (Dryverpunk_Wheel), and with the debug tools on (debug.enabled) the telemetry controls
-- (telemetry.lua) and the export telemetry section (export_telemetry.lua).
--
-- version.lua is not in the repo: deploy and the release write it from the plugin DLL's
-- version (scripts/stamp_cet_version.ps1), so the window shows which build these files are.

local Plugin = require("plugin_bridge")
local Telemetry = require("telemetry")
local ExportTelemetry = require("export_telemetry")
local Gearbox = require("gearbox")

local Window = {}

local okVersion, modVersion = pcall(require, "version")
if not okVersion or type(modVersion) ~= "string" then
    modVersion = "unknown (no version.lua; not installed by task deploy or a release)"
end

local state = {
    pluginVersion = nil, -- Dryverpunk_Version(), read once the plugin answers
    statusText = "Dryverpunk: waiting for the plugin",
    wheelText = nil,
    settingsWarning = nil,
    drawError = nil,
}

-- Each tick (game thread): fetch what the window shows. The wheel text only while it's open.
function Window.poll(overlayOpen)
    if state.pluginVersion == nil then
        local v = Plugin.version()
        if type(v) == "string" then state.pluginVersion = v end
    end
    local ok, result = Plugin.status()
    if ok and result ~= nil then
        state.statusText = result
    else
        state.statusText = "Dryverpunk plugin not reachable: " .. tostring(result)
    end
    if overlayOpen then
        state.wheelText = Plugin.wheel()
        local w = Plugin.settingsWarning()
        state.settingsWarning = (type(w) == "string" and #w > 0) and w or nil
    end
end

-- The window's contents. Called inside pcall from Window.draw, so an error here can't skip
-- ImGui.End(): an unclosed window breaks the overlay for every window drawn after it.
local function drawContents(debug, telemetryError)
    ImGui.TextWrapped("Dryverpunk " .. modVersion)
    if state.pluginVersion and state.pluginVersion ~= modVersion then
        ImGui.TextWrapped("plugin DLL is " .. state.pluginVersion .. ": redeploy so both match")
    end
    if state.settingsWarning then
        ImGui.PushStyleColor(ImGuiCol.Text, 1.0, 0.78, 0.25, 1.0)
        ImGui.TextWrapped("WARNING: " .. state.settingsWarning)
        ImGui.PopStyleColor()
        ImGui.Separator()
    end
    ImGui.TextWrapped(state.statusText)
    ImGui.TextWrapped("Wheel: " .. tostring(state.wheelText or "waiting for the plugin"))
    if Gearbox.message() then ImGui.TextWrapped(Gearbox.message()) end
    if telemetryError then ImGui.TextWrapped("telemetry error: " .. telemetryError) end
    ImGui.TextWrapped("Settings: game menu, Mod Settings, Dryverpunk / Dryverpunk: Advanced.")
    ImGui.Separator()
    if debug then
        Telemetry.drawControls()
        ExportTelemetry.draw(Telemetry)
    else
        ImGui.TextWrapped("Debug tools are off (Mod Settings, Dryverpunk: Advanced, Debug).")
    end
end

-- onDraw: the window, with its contents' errors shown in it.
function Window.draw(debug, telemetryError)
    ImGui.SetNextWindowSize(420, 520, ImGuiCond.FirstUseEver)
    if ImGui.Begin("Dryverpunk") then
        local ok, err = pcall(drawContents, debug, telemetryError)
        if not ok then
            -- Logged once per distinct error (dryverpunk.log), shown while it lasts.
            if tostring(err) ~= state.drawError then print("[dryverpunk] draw error: " .. tostring(err)) end
            state.drawError = tostring(err)
            ImGui.TextWrapped("draw error: " .. state.drawError)
        else
            state.drawError = nil
        end
    end
    ImGui.End()
end

return Window
