-- The "Dryverpunk mixer" window (debug builds only): a strip per force feedback track, to tune
-- them while driving. The strips last until the game closes; values that feel right go into
-- crates/core/src/ffb/sounds.rs.

local Plugin = require("plugin_bridge")

local MixerWindow = {}

local GAIN_KEY = "ffb.gain"
local SLIDER_WIDTH = 130
local METER_WIDTH = 100
local LONGEST_NAME = "Landing thump"
local LOWEST_HZ, HIGHEST_HZ = 1.0, 60.0 -- PITCH_RANGE_HZ in natives/mixer.rs

local SHAPES = { "Sin", "Sqr", "Saw" } -- as in natives/mixer.rs

local strips = {} -- in track order, empty without the plugin's mixer
local masterPeak = 0
local gain = nil
local leads = {} -- how many vibrations play in full, and the volume of the rest

-- Game thread, while the overlay is open.
function MixerWindow.poll()
    strips = {}
    local text = Plugin.mixer()
    if type(text) ~= "string" or text == "" then return end
    local total, most, defaultCount, count, defaultRest, rest =
        text:match("^([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\n]*)")
    masterPeak = tonumber(total) or 0
    leads = {
        most = tonumber(most),
        defaultCount = tonumber(defaultCount),
        count = tonumber(count),
        defaultRest = tonumber(defaultRest),
        rest = tonumber(rest),
    }
    gain = tonumber(Plugin.setting(GAIN_KEY) or "")
    for line in text:gmatch("\n([^\n]*)") do
        local name, defaultVolume, volume, defaultHz, hz, defaultShape, shape, muted, solo, peak =
            line:match("^" .. string.rep("([^\t]*)\t", 9) .. "(.*)$")
        table.insert(strips, {
            name = name,
            defaultVolume = tonumber(defaultVolume),
            volume = tonumber(volume),
            defaultHz = tonumber(defaultHz), -- nil without a pitch of its own
            hz = tonumber(hz),
            defaultShape = defaultShape, -- "" for a steady force
            shape = shape,
            muted = muted == "1",
            solo = solo == "1",
            peak = tonumber(peak),
        })
    end
end

-- A release build of the plugin has no mixer.
function MixerWindow.available() return #strips > 0 end

local function send(track, strip)
    Plugin.setMixerStrip(track - 1, strip.volume, strip.hz or 0, strip.shape, strip.muted, strip.solo)
end

local function volumeChanged(strip) return math.abs(strip.volume - strip.defaultVolume) > 0.0005 end

local function hzChanged(strip) return strip.hz ~= nil and math.abs(strip.hz - strip.defaultHz) > 0.005 end

local function shapeChanged(strip) return strip.shape ~= strip.defaultShape end

local function changed(strip) return volumeChanged(strip) or hzChanged(strip) or shapeChanged(strip) end

local function toDefaults(strip)
    strip.volume, strip.hz, strip.shape = strip.defaultVolume, strip.defaultHz, strip.defaultShape
end

local function meter(peak)
    ImGui.ProgressBar(math.max(0, math.min(1, peak)), METER_WIDTH, 0, string.format("%.2f", peak))
end

local function volumeSlider(label, value)
    ImGui.SetNextItemWidth(SLIDER_WIDTH)
    return ImGui.SliderFloat(label, value, 0.0, 1.0, "%.3f")
end

-- Whether another wave was chosen.
local function shapeButtons(id, strip)
    local pressed = false
    for _, shape in ipairs(SHAPES) do
        ImGui.SameLine()
        if ImGui.RadioButton(shape .. id, strip.shape == shape) then
            strip.shape, pressed = shape, true
        end
    end
    return pressed
end

-- The first column. The next widget goes on the same line.
local function label(name)
    ImGui.Text(name)
    ImGui.SameLine(ImGui.CalcTextSize(LONGEST_NAME) + 20)
end

local function drawStrip(track, strip)
    local id = "##" .. track
    label(strip.name)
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
    local shapePressed = strip.shape ~= "" and shapeButtons(id, strip)
    local reset = false
    if changed(strip) then
        ImGui.SameLine()
        reset = ImGui.SmallButton("Reset" .. id)
        if reset then toDefaults(strip) end
    end
    if mutePressed or soloPressed or volumeUsed or hzUsed or shapePressed or reset then send(track, strip) end
end

local function sendLeads() Plugin.setMixerLeads(leads.count, leads.rest) end

local function drawLeads()
    label("Leading")
    local countUsed, restUsed
    ImGui.SetNextItemWidth(SLIDER_WIDTH)
    leads.count, countUsed = ImGui.SliderInt("##leads", leads.count, 1, leads.most)
    ImGui.SameLine()
    ImGui.Text("the rest at")
    ImGui.SameLine()
    leads.rest, restUsed = volumeSlider("##rest", leads.rest)
    if countUsed or restUsed then sendLeads() end
end

local function resetAll()
    leads.count, leads.rest = leads.defaultCount, leads.defaultRest
    sendLeads()
    for track, strip in ipairs(strips) do
        toDefaults(strip)
        strip.muted, strip.solo = false, false
        send(track, strip)
    end
end

local function changesText()
    local lines = {}
    if gain then table.insert(lines, string.format("Master gain: %.3f", gain)) end
    if leads.count ~= leads.defaultCount then
        table.insert(lines, string.format("Leading: %d -> %d", leads.defaultCount, leads.count))
    end
    if math.abs(leads.rest - leads.defaultRest) > 0.0005 then
        table.insert(lines, string.format("The rest at: %.3f -> %.3f", leads.defaultRest, leads.rest))
    end
    for _, strip in ipairs(strips) do
        if volumeChanged(strip) then
            table.insert(lines, string.format("%s volume: %.3f -> %.3f", strip.name, strip.defaultVolume, strip.volume))
        end
        if hzChanged(strip) then
            table.insert(lines, string.format("%s pitch: %.1f -> %.1f Hz", strip.name, strip.defaultHz, strip.hz))
        end
        if shapeChanged(strip) then
            table.insert(lines, string.format("%s wave: %s -> %s", strip.name, strip.defaultShape, strip.shape))
        end
    end
    return table.concat(lines, "\n")
end

function MixerWindow.draw()
    if gain then
        label("Master gain")
        local value, used = volumeSlider("##gain", gain)
        if used then
            gain = value
            Plugin.setSetting(GAIN_KEY, string.format("%.3f", value))
        end
        ImGui.SameLine()
        meter(masterPeak)
    end
    drawLeads()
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
