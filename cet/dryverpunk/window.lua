-- The Dryverpunk windows, shown only while the CET overlay is open.
--
-- "Dryverpunk": a short, plain-language summary for players: the version, any settings
-- warning, the wheel, whether force feedback is on (or why it's paused), the steering range,
-- the gearbox and where the settings are. Built from the plugin's setting values
-- (Dryverpunk_Setting), its HUD and FFB values and the first line of Dryverpunk_Wheel.
--
-- "Dryverpunk debug", only with the debug tools on (debug.enabled): the plugin's full status
-- text (Dryverpunk_Status: rates, focus, FFB gate and output, input path, pad, pedals,
-- gearbox, telemetry out), the wheel's full mapping, telemetry errors, the telemetry controls
-- (telemetry.lua: recording, method dump, memory scan, drive model) and the export telemetry
-- section (export_telemetry.lua).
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

-- The FFB gate (Plugin.FFB.gate, the plugin's ffb::Gate number) in the player's words.
local GATE_TEXT = {
    [0] = "on",
    [1] = "waiting for the wheel",
    [2] = "paused (the game isn't focused)",
    [3] = "ready (starts when you drive)",
    [4] = "paused (game paused or loading)",
    [5] = "off (turned off with the Pause key or the wheel's FFB button)",
    [6] = "paused (menu, slow motion or photo mode)",
}

local state = {
    pluginVersion = nil, -- Dryverpunk_Version(), read once the plugin answers
    pluginReachable = false,
    statusText = "Dryverpunk: waiting for the plugin",
    wheelText = nil,
    settingsWarning = nil,
    summary = {}, -- the main window's lines, built in Window.poll
    drawErrors = {}, -- per window title
}

local function onOff(key) return Plugin.setting(key) == "1" end

local function number(v) return (type(v) == "number" and v == v) and v or nil end

-- The main window's lines (game thread, while the overlay is open).
local function buildSummary()
    local lines = {}
    if not state.pluginReachable then
        table.insert(lines, "The Dryverpunk plugin isn't running. Check that RED4ext and the plugin are installed.")
        return lines
    end
    if not onOff("general.enabled") then
        table.insert(lines, "Dryverpunk is off (Mod Settings, Dryverpunk, Enabled).")
        return lines
    end

    -- The wheel: the first line of Dryverpunk_Wheel is the device and its profile.
    local wheel = type(state.wheelText) == "string" and state.wheelText:match("^[^\n]*") or ""
    if wheel == "" or wheel == "no wheel" then
        table.insert(lines, "Wheel: not found. Plug it in; it's picked up while the game runs.")
    else
        -- Without the USB IDs ("Name (046D:C266), profile ..."); the debug window has them.
        table.insert(lines, "Wheel: " .. wheel:gsub(" %(%x%x%x%x:%x%x%x%x%)", "", 1))
    end

    -- Force feedback: the setting first (off is not a gate), then the gate.
    local ffb
    if not onOff("ffb.enabled") then
        ffb = "off (Mod Settings)"
    else
        local gate = number(Plugin.ffb(Plugin.FFB.gate))
        ffb = gate and GATE_TEXT[math.floor(gate)] or "unknown"
        local gain = number(tonumber(Plugin.setting("ffb.gain") or ""))
        if gate == 0 and gain then ffb = string.format("on, strength %d%%", math.floor(gain * 100 + 0.5)) end
    end
    table.insert(lines, "Force feedback: " .. ffb)

    local range = number(Plugin.hud(Plugin.HUD.steer_range_deg))
    local rotation = number(Plugin.wheelRotation())
    if range and rotation then
        table.insert(
            lines,
            string.format("Steering range: %.0f° lock to lock (the wheel turns %.0f°)", range, rotation)
        )
    end

    if onOff("gearbox.manual") then
        -- A choice setting reads as its index (settings/schema.rs: shifter, paddles, both).
        local how = ({ ["0"] = "H-shifter", ["1"] = "paddles", ["2"] = "H-shifter and paddles" })[Plugin.setting(
            "gearbox.shift_mode"
        ) or ""]
        -- The H-shifter as a handbrake chooses no gears: the plugin shifts with the paddles.
        if onOff("handbrake.h_shifter") then how = "paddles" end
        table.insert(lines, "Gearbox: manual" .. (how and (" (" .. how .. ")") or ""))
    else
        table.insert(lines, "Gearbox: automatic")
    end
    if onOff("handbrake.h_shifter") then table.insert(lines, "Handbrake: on the H-shifter") end
    return lines
end

-- Each tick (game thread): fetch what the windows show. Most of it only while they're open.
function Window.poll(overlayOpen)
    if state.pluginVersion == nil then
        local v = Plugin.version()
        if type(v) == "string" then state.pluginVersion = v end
    end
    local ok, result = Plugin.status()
    state.pluginReachable = ok and result ~= nil
    if state.pluginReachable then
        state.statusText = result
    else
        state.statusText = "Dryverpunk plugin not reachable: " .. tostring(result)
    end
    if overlayOpen then
        state.wheelText = Plugin.wheel()
        local w = Plugin.settingsWarning()
        state.settingsWarning = (type(w) == "string" and #w > 0) and w or nil
        local built, lines = pcall(buildSummary)
        state.summary = built and lines or { "Couldn't read the plugin's state: " .. tostring(lines) }
    end
end

local function warning(text)
    ImGui.PushStyleColor(ImGuiCol.Text, 1.0, 0.78, 0.25, 1.0)
    ImGui.TextWrapped(text)
    ImGui.PopStyleColor()
end

-- The main window's contents: for players, no debug values.
local function drawMain(debug, telemetryError)
    ImGui.TextWrapped("Dryverpunk " .. modVersion)
    if state.pluginVersion and state.pluginVersion ~= modVersion then
        warning("The plugin is version " .. state.pluginVersion .. ": reinstall the mod so both match.")
    end
    if state.settingsWarning then warning("WARNING: " .. state.settingsWarning) end
    ImGui.Separator()
    for _, line in ipairs(state.summary) do
        ImGui.TextWrapped(line)
    end
    -- The gearbox message is the game option the manual gearbox needs; the player can retry it.
    if Gearbox.message() then warning("Manual gearbox: " .. Gearbox.message()) end
    if telemetryError and not debug then
        warning("Something went wrong reading the car. Turn on Debug (Mod Settings, Dryverpunk: Advanced) for details.")
    end
    ImGui.Separator()
    ImGui.TextWrapped("Settings: game menu, Mod Settings, Dryverpunk and Dryverpunk: Advanced.")
end

-- The debug window's contents.
local function drawDebug(_, telemetryError)
    ImGui.TextWrapped("mod " .. modVersion .. ", plugin " .. tostring(state.pluginVersion or "?"))
    if telemetryError then warning("telemetry error: " .. telemetryError) end
    if ImGui.CollapsingHeader("Plugin status", ImGuiTreeNodeFlags and ImGuiTreeNodeFlags.DefaultOpen or 0) then
        ImGui.TextWrapped(state.statusText)
    end
    if ImGui.CollapsingHeader("Wheel mapping") then
        ImGui.TextWrapped(tostring(state.wheelText or "waiting for the plugin"))
    end
    ImGui.Separator()
    Telemetry.drawControls()
    ExportTelemetry.draw(Telemetry)
end

-- One window, with its contents' errors shown in it. The contents run inside pcall so an
-- error can't skip ImGui.End(): an unclosed window breaks the overlay for every window drawn
-- after it.
local function drawWindow(title, width, height, contents, debug, telemetryError)
    ImGui.SetNextWindowSize(width, height, ImGuiCond.FirstUseEver)
    if ImGui.Begin(title) then
        local ok, err = pcall(contents, debug, telemetryError)
        if not ok then
            -- Logged once per distinct error (dryverpunk.log), shown while it lasts.
            if tostring(err) ~= state.drawErrors[title] then
                print("[dryverpunk] " .. title .. " draw error: " .. tostring(err))
            end
            state.drawErrors[title] = tostring(err)
            ImGui.TextWrapped("draw error: " .. state.drawErrors[title])
        else
            state.drawErrors[title] = nil
        end
    end
    ImGui.End()
end

-- onDraw: the main window, and the debug window with the debug tools on.
function Window.draw(debug, telemetryError)
    drawWindow("Dryverpunk", 380, 260, drawMain, debug, telemetryError)
    if debug then drawWindow("Dryverpunk debug", 460, 560, drawDebug, debug, telemetryError) end
end

return Window
