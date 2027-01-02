-- The "Dryverpunk mixer" window (debug builds only): a strip per force feedback track, to tune
-- them while driving. The strips last until the game closes; values that feel right go into
-- crates/core/src/ffb/sounds.rs.

local Plugin = require("plugin_bridge")

local MixerWindow = {}

local GAIN_KEY = "ffb.gain"
local SLIDER_WIDTH = 130
local METER_WIDTH = 100
local LOWEST_HZ, HIGHEST_HZ = 1.0, 60.0 -- PITCH_RANGE_HZ in natives/mixer.rs

local strips = {} -- in track order, empty without the plugin's mixer
local masterPeak = 0
local gain = nil

-- Game thread, while the overlay is open.
function MixerWindow.poll()
    strips = {}
    local text = Plugin.mixer()
    if type(text) ~= "string" or text == "" then return end
    masterPeak = tonumber(text:match("^[^\n]*")) or 0
    gain = tonumber(Plugin.setting(GAIN_KEY) or "")
    for name, defaultVolume, volume, defaultHz, hz, muted, solo, peak in
        text:gmatch("\n([^\t\n]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\n]*)")
    do
        table.insert(strips, {
            name = name,
            defaultVolume = tonumber(defaultVolume),
            volume = tonumber(volume),
            defaultHz = tonumber(defaultHz), -- nil without a pitch of its own
            hz = tonumber(hz),
            muted = muted == "1",
            solo = solo == "1",
            peak = tonumber(peak),
        })
    end
end

-- A release build of the plugin has no mixer.
function MixerWindow.available() return #strips > 0 end

local function send(track, strip) Plugin.setMixerStrip(track - 1, strip.volume, strip.hz or 0, strip.muted, strip.solo) end

local function volumeChanged(strip) return math.abs(strip.volume - strip.defaultVolume) > 0.0005 end

local function hzChanged(strip) return strip.hz ~= nil and math.abs(strip.hz - strip.defaultHz) > 0.005 end

local function toDefaults(strip)
    strip.volume, strip.hz = strip.defaultVolume, strip.defaultHz
end

local function meter(peak)
    ImGui.ProgressBar(math.max(0, math.min(1, peak)), METER_WIDTH, 0, string.format("%.2f", peak))
end

local function volumeSlider(label, value)
    ImGui.SetNextItemWidth(SLIDER_WIDTH)
    return ImGui.SliderFloat(label, value, 0.0, 1.0, "%.3f")
end

local function drawStrip(track, strip)
    local id = "##" .. track
    local mutePressed, soloPressed, volumeUsed
    strip.muted, mutePressed = ImGui.Checkbox("M" .. id, strip.muted)
    ImGui.SameLine()
    strip.solo, soloPressed = ImGui.Checkbox("S" .. id, strip.solo)
    ImGui.SameLine()
    strip.volume, volumeUsed = volumeSlider("##volume" .. track, strip.volume)
    ImGui.SameLine()
    meter(strip.peak)
    ImGui.SameLine()
    local hzUsed = false
    if strip.hz then
        ImGui.SetNextItemWidth(SLIDER_WIDTH)
        strip.hz, hzUsed = ImGui.SliderFloat("##hz" .. track, strip.hz, LOWEST_HZ, HIGHEST_HZ, "%.1f Hz")
    else
        ImGui.Dummy(SLIDER_WIDTH, 1)
    end
    ImGui.SameLine()
    ImGui.Text(strip.name)
    local reset = false
    if volumeChanged(strip) or hzChanged(strip) then
        ImGui.SameLine()
        reset = ImGui.SmallButton("Reset" .. id)
        if reset then toDefaults(strip) end
    end
    if mutePressed or soloPressed or volumeUsed or hzUsed or reset then send(track, strip) end
end

local function resetAll()
    for track, strip in ipairs(strips) do
        toDefaults(strip)
        strip.muted, strip.solo = false, false
        send(track, strip)
    end
end

local function changesText()
    local lines = {}
    if gain then table.insert(lines, string.format("Master gain: %.3f", gain)) end
    for _, strip in ipairs(strips) do
        if volumeChanged(strip) then
            table.insert(lines, string.format("%s volume: %.3f -> %.3f", strip.name, strip.defaultVolume, strip.volume))
        end
        if hzChanged(strip) then
            table.insert(lines, string.format("%s pitch: %.1f -> %.1f Hz", strip.name, strip.defaultHz, strip.hz))
        end
    end
    return table.concat(lines, "\n")
end

function MixerWindow.draw()
    if gain then
        local value, used = volumeSlider("##gain", gain)
        if used then
            gain = value
            Plugin.setSetting(GAIN_KEY, string.format("%.3f", value))
        end
        ImGui.SameLine()
        meter(masterPeak)
        ImGui.SameLine()
        ImGui.Text("Master gain")
    end
    ImGui.Separator()
    for track, strip in ipairs(strips) do
        drawStrip(track, strip)
    end
    ImGui.Separator()
    if ImGui.Button("Reset all tracks") then resetAll() end
    ImGui.SameLine()
    if ImGui.Button("Copy changes") then ImGui.SetClipboardText(changesText()) end
    ImGui.TextWrapped("M mutes, S plays only the soloed tracks. Lasts until the game closes.")
end

return MixerWindow
