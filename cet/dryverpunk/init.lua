-- Dryverpunk for Cyber Engine Tweaks: the game-side work the plugin can't do itself, and one
-- window, shown only while the CET overlay is open.
--
-- The window shows the RED4ext plugin's status (Dryverpunk_Status: wheel, FFB, input path,
-- gearbox) and the wheel and its mapping (Dryverpunk_Wheel). With the debug tools on
-- (debug.enabled) also the input mode, recording (F6: the CSV and the memory scan together),
-- the memory scan and poke, the vehicle method dump, the drive model and gear table, a few
-- plots and the export telemetry section (export_telemetry.lua). Vehicle values are read by
-- telemetry.lua.
--
-- The settings are on the Dryverpunk page of Mod Settings in the game menu
-- (redscript/dryverpunk/settings.reds, docs/settings.md); this mod reads the two it needs
-- from the plugin (Dryverpunk_Setting): debug.enabled, and gearbox.manual for the game option
-- gearbox.lua sets.
--
-- Data is fetched in onUpdate (game thread) and only drawn in onDraw. The window follows the
-- overlay through onOverlayOpen/onOverlayClose, so after "Reload all mods" (clicked with the
-- overlay open) it shows once the overlay is closed and opened again.
--
-- Installed by `task deploy` to bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk/.
-- version.lua is not in the repo: deploy and the release write it from the plugin DLL's
-- version (scripts/stamp_cet_version.ps1), so the window shows which build these files are.

local Telemetry = require("telemetry")
local StartupTweaks = require("startup_tweaks")
local ExportTelemetry = require("export_telemetry")
local Gearbox = require("gearbox")

local okVersion, modVersion = pcall(require, "version")
if not okVersion or type(modVersion) ~= "string" then
    modVersion = "unknown (no version.lua; not installed by task deploy or a release)"
end
local pluginVersion = nil -- Dryverpunk_Version(), read once the plugin answers

local overlayOpen = false
local statusText = "Dryverpunk: waiting for the plugin"
local wheelText = nil
local telemetryError = nil
local debug = false -- debug.enabled, read each tick in onUpdate

registerForEvent("onOverlayOpen", function() overlayOpen = true end)
registerForEvent("onOverlayClose", function() overlayOpen = false end)

-- Whether the debug tools are on (the plugin setting debug.enabled). Game thread only.
local function readDebug()
    local ok, value = pcall(function() return Game.Dryverpunk_Setting("debug.enabled") end)
    return ok and value == "1"
end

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
    if seenRecordPresses and record > seenRecordPresses and debug then Telemetry.toggleRecording() end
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

    if overlayOpen then
        local okWheel, w = pcall(function() return Game.Dryverpunk_Wheel() end)
        wheelText = okWheel and w or nil
    end

    debug = readDebug()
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
        pcall(function() return Game.Dryverpunk_SetGearCount(0) end)
    end
    if not followed then telemetryError = "gearbox: " .. tostring(followErr) end
    pcall(pollPluginKeys)
    -- Hub menus (map, inventory, progress...) for the plugin's FFB gate; it can't read
    -- script blackboards itself and ignores the flag if this stops arriving.
    pcall(function()
        local ui = GetAllBlackboardDefs().UI_System
        Game.Dryverpunk_SetInMenu(Game.GetBlackboardSystem():Get(ui):GetBool(ui.IsInMenu))
    end)
end)

-- The window's contents. Called inside pcall from onDraw, so an error here can't skip
-- ImGui.End(): an unclosed window breaks the overlay for every window drawn after it.
local drawError = nil
local function drawWindow()
    ImGui.TextWrapped("Dryverpunk " .. modVersion)
    if pluginVersion and pluginVersion ~= modVersion then
        ImGui.TextWrapped("plugin DLL is " .. pluginVersion .. ": redeploy so both match")
    end
    ImGui.TextWrapped(statusText)
    ImGui.TextWrapped("Wheel: " .. tostring(wheelText or "waiting for the plugin"))
    if Gearbox.message() then ImGui.TextWrapped(Gearbox.message()) end
    if telemetryError then ImGui.TextWrapped("telemetry error: " .. telemetryError) end
    ImGui.TextWrapped("Settings: game menu, Mod Settings, Dryverpunk.")
    ImGui.Separator()
    if debug then
        Telemetry.drawControls()
        ExportTelemetry.draw(Telemetry)
    else
        ImGui.TextWrapped("Debug tools are off (Mod Settings, Dryverpunk, Debug).")
    end
end

registerForEvent("onDraw", function()
    if not overlayOpen then return end
    ImGui.SetNextWindowSize(420, 520, ImGuiCond.FirstUseEver)
    if ImGui.Begin("Dryverpunk") then
        local ok, err = pcall(drawWindow)
        if not ok then
            -- Logged once per distinct error (dryverpunk.log), shown while it lasts.
            if tostring(err) ~= drawError then print("[dryverpunk] draw error: " .. tostring(err)) end
            drawError = tostring(err)
            ImGui.TextWrapped("draw error: " .. drawError)
        else
            drawError = nil
        end
    end
    ImGui.End()
end)

registerForEvent("onShutdown", function()
    Gearbox.shutdown()
    Telemetry.shutdown()
end)
