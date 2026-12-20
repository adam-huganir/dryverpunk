-- The debug window's "Gearbox settings" section: the manual gearbox's switches and two of its
-- values, set for this session through the plugin (Dryverpunk_SetSetting), for testing without
-- Mod Settings. Mod Settings' page, where it's installed, sends its own values at its next
-- change, and those win.

local Plugin = require("plugin_bridge")

local GearboxSettings = {}

-- Switches, by setting key (crates/plugin/src/settings/schema.rs), in the order shown.
local SWITCHES = {
    { "gearbox.manual", "Manual gearbox" },
    { "gearbox.clutch_slip", "Clutch slip (experimental)" },
    { "gearbox.hill_start", "Hill start assist" },
    { "gearbox.free_roll", "Roll freely out of gear" },
    { "gearbox.shift_sound", "Gear-change sound" },
    { "gearbox.clutch_pull", "Clutch pulls the engine up" },
    { "gearbox.rev_match", "Rev matching" },
    { "gearbox.free_rev", "Free revving with the clutch in" },
    { "gearbox.strict_clutch", "Strict clutch" },
    { "gearbox.clutch_to_shift", "H-shifter needs the clutch" },
    { "gearbox.over_rev_guard", "Refuse gears that would over-rev" },
    { "gearbox.game_shift", "Game's own gear change (experimental)" },
}

-- The clutch pedal's bind (`wheel.clutch`), by the bind texts the plugin saves
-- (crates/plugin/src/input/bind.rs): unset it to test a wheel without a clutch pedal (strict clutch's
-- warning), or put it back at Profile.
local CLUTCH_KEY = "wheel.clutch"
local PROFILE = "Profile (Click to bind)"
local UNSET = "Unset (Click to bind)"

-- Values from 0 to 1, by setting key.
local SLIDERS = {
    { "gearbox.clutch_bite", "Clutch pedal counts as in past" },
    { "gearbox.stall_share", "Stall: highest share of the minimum speed" },
}

local lastError = nil

local function set(key, value)
    local err = Plugin.setSetting(key, value)
    lastError = (err and err ~= "") and err or nil
end

function GearboxSettings.draw()
    if not ImGui.CollapsingHeader("Gearbox settings (this session)") then return end
    ImGui.TextWrapped("Set here for this session. Mod Settings, if installed, sends its own values at its next change.")
    for _, row in ipairs(SWITCHES) do
        local key, label = row[1], row[2]
        local current = Plugin.setting(key)
        if current == nil or current == "" then
            ImGui.TextDisabled(label .. ": not in this plugin")
        else
            local value, pressed = ImGui.Checkbox(label, current == "1")
            if pressed then set(key, value and "1" or "0") end
        end
    end
    for _, row in ipairs(SLIDERS) do
        local key, label = row[1], row[2]
        local current = tonumber(Plugin.setting(key))
        if current then
            local value, used = ImGui.SliderFloat(label, current, 0.0, 1.0, "%.2f")
            if used then set(key, string.format("%.3f", value)) end
        end
    end
    local clutch = Plugin.setting(CLUTCH_KEY)
    if clutch and clutch ~= "" then
        ImGui.Separator()
        ImGui.TextWrapped("Clutch pedal: " .. clutch)
        if ImGui.Button("Unset the clutch pedal") then set(CLUTCH_KEY, UNSET) end
        ImGui.SameLine()
        if ImGui.Button("Clutch pedal at Profile") then set(CLUTCH_KEY, PROFILE) end
    end
    if lastError then ImGui.TextWrapped("error: " .. lastError) end
end

return GearboxSettings
