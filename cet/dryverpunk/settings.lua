-- Dryverpunk settings window (docs/settings.md). Everything here is saved to settings.txt in
-- the mod's folder, one "key=value" line each, and comes back on the next start.
--
-- - The detected wheel and the profile and mapping in use (Dryverpunk_Wheel).
-- - Plugin settings: the plugin describes them (Dryverpunk_SettingsSchema, settings.rs) and
--   this window builds a control for each, grouped. The full "key=value" text goes to the
--   plugin (Dryverpunk_SetSettings) once the schema arrives and on every change.
-- - The manual gearbox switch (gearbox.lua; it sets a game option, so it lives in Lua),
--   saved as gearbox.manual. When saved on, it's turned back on at start, retried each tick
--   for a while if the game option can't be set yet; the saved choice only changes when the
--   switch is used.
-- - On/off switches for each FFB category, for testing effects one at a time. The
--   categories come from the plugin (Dryverpunk_FfbCategories, ffb.rs `Category`) and the
--   bitmask goes to it every tick (Dryverpunk_SetFfbEnabled); saved by label ("label=0|1"),
--   all on by default.

local Gearbox = require("gearbox")

local Settings = {}

local FILE = "settings.txt"
local DEBUG_KEY = "debug.enabled" -- the debug tools switch (a plugin setting)
local SAVE_EVERY = 1.0 -- seconds between saves while values change (slider drags)
local GEARBOX_RESTORE_TRIES = 600 -- ticks to keep turning a saved manual gearbox back on

local state = {
    visible = false,
    saved = nil, -- settings.txt as key -> text, read once
    labels = nil, on = {}, -- FFB categories
    defs = nil, groups = nil, values = {}, -- plugin settings
    sendPending = false, sendError = nil,
    dirty = false, lastSave = 0,
    gearboxWanted = nil, -- the saved or last chosen switch state
    gearboxTries = 0,
    wheel = nil,
}

local function try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

local function readFile()
    local saved = {}
    -- A crash between save()'s remove and rename leaves only the .tmp file.
    local file = io.open(FILE, "r") or io.open(FILE .. ".tmp", "r")
    if file then
        for line in file:lines() do
            local key, value = line:match("^(.-)=(.*)$")
            if key then saved[key] = value end
        end
        file:close()
    end
    return saved
end

-- Written to a temporary file and moved over the old one, so a crash mid-save can't leave a
-- truncated settings.txt (Windows rename won't replace a file, hence the remove first; a
-- crash in between leaves only the .tmp, which readFile falls back to). A failed save waits
-- SAVE_EVERY before the next try instead of retrying every tick.
local function save()
    state.lastSave = os.clock()
    local temp = FILE .. ".tmp"
    local file = io.open(temp, "w")
    if not file then return end
    for _, def in ipairs(state.defs or {}) do
        file:write(def.key, "=", tostring(state.values[def.key]), "\n")
    end
    file:write("gearbox.manual=", state.gearboxWanted and "1" or "0", "\n")
    for i, label in ipairs(state.labels or {}) do
        file:write(label, "=", state.on[i] and "1" or "0", "\n")
    end
    -- Keep lines this version doesn't know (a setting from another build).
    local known = { ["gearbox.manual"] = true }
    for _, def in ipairs(state.defs or {}) do known[def.key] = true end
    for _, label in ipairs(state.labels or {}) do known[label] = true end
    for key, value in pairs(state.saved or {}) do
        if not known[key] then file:write(key, "=", value, "\n") end
    end
    local flushed = file:flush()
    if not (file:close() and flushed) then
        os.remove(temp) -- incomplete (disk full...): keep the old settings.txt
        return
    end
    os.remove(FILE)
    if not os.rename(temp, FILE) then return end
    state.dirty = false
end

local function split(text, sep)
    local parts, start = {}, 1
    while true do
        local i = text:find(sep, start, true)
        if not i then
            parts[#parts + 1] = text:sub(start)
            return parts
        end
        parts[#parts + 1] = text:sub(start, i - 1)
        start = i + 1
    end
end

-- A value from settings.txt (or the schema's default) as the control's type, clamped.
local function parse(def, text)
    if text == nil then return nil end
    if def.kind == "bool" then
        if text == "1" or text == "true" then return 1 end
        if text == "0" or text == "false" then return 0 end
        return nil
    end
    local n = tonumber((text:gsub(",", ".")))
    if n == nil then return nil end
    if def.kind == "float" then return math.max(def.min, math.min(def.max, n)) end
    n = math.floor(n + 0.5)
    if def.kind == "int" then return math.max(def.min, math.min(def.max, n)) end
    return math.max(0, math.min(#def.choices - 1, n)) -- choice index
end

-- One schema line: key|group|label|kind|default|min|max|choices|help.
local function parseDef(line)
    local f = split(line, "|")
    if #f < 9 then return nil end
    local def = {
        key = f[1], group = f[2], label = f[3], kind = f[4],
        min = tonumber(f[6]), max = tonumber(f[7]),
        choices = f[8] ~= "" and split(f[8], ",") or {},
        help = table.concat(f, "|", 9),
    }
    def.default = parse(def, f[5])
    return def.default ~= nil and def or nil
end

local function loadSchema(text)
    local defs, groups, byGroup = {}, {}, {}
    for line in text:gmatch("[^\n]+") do
        local def = parseDef(line)
        if def then
            defs[#defs + 1] = def
            if not byGroup[def.group] then
                byGroup[def.group] = { name = def.group, defs = {} }
                groups[#groups + 1] = byGroup[def.group]
            end
            table.insert(byGroup[def.group].defs, def)
            local value = parse(def, state.saved[def.key])
            if value == nil then value = def.default end
            state.values[def.key] = value
        end
    end
    state.defs, state.groups = defs, groups
    state.sendPending = true
end

local function send()
    local lines = {}
    for _, def in ipairs(state.defs) do
        lines[#lines + 1] = def.key .. "=" .. tostring(state.values[def.key])
    end
    local result = try(function() return Game.Dryverpunk_SetSettings(table.concat(lines, "\n")) end)
    if type(result) == "string" then
        state.sendError = result ~= "" and result or nil
        state.sendPending = false
    end
end

local function changed()
    state.dirty = true
    state.sendPending = true
end

local function mask()
    local bits = 0
    for i = 1, #state.labels do
        if state.on[i] then bits = bits + 2 ^ (i - 1) end
    end
    return math.floor(bits)
end

function Settings.toggle()
    state.visible = not state.visible
end

-- Whether the debug tools are on: the plugin setting, or settings.txt until the schema arrives.
function Settings.debug()
    local value = state.values[DEBUG_KEY]
    if value == nil then return state.saved ~= nil and state.saved[DEBUG_KEY] == "1" end
    return value == 1
end

-- Each tick (game thread): the schema and categories once the plugin answers, then the
-- values when they changed, the category mask, and a save if due.
function Settings.update()
    if not state.saved then state.saved = readFile() end
    if not state.defs then
        local text = try(function() return Game.Dryverpunk_SettingsSchema() end)
        if type(text) == "string" and text ~= "" then loadSchema(text) end
    end
    if state.defs and state.sendPending then send() end
    if state.gearboxWanted == nil then state.gearboxWanted = state.saved["gearbox.manual"] == "1" end
    if state.gearboxWanted and not Gearbox.enabled() and state.gearboxTries < GEARBOX_RESTORE_TRIES then
        state.gearboxTries = state.gearboxTries + 1
        Gearbox.setEnabled(true)
    end
    if not state.labels then
        local text = try(function() return Game.Dryverpunk_FfbCategories() end)
        if type(text) == "string" and text ~= "" then
            state.labels = {}
            for label in text:gmatch("[^\n]+") do
                state.labels[#state.labels + 1] = label
                state.on[#state.labels] = state.saved[label] ~= "0"
            end
        end
    end
    if state.labels then
        try(function() return Game.Dryverpunk_SetFfbEnabled(mask()) end)
    end
    if state.visible then
        state.wheel = try(function() return Game.Dryverpunk_Wheel() end)
    end
    if state.dirty and os.clock() - state.lastSave >= SAVE_EVERY then save() end
end

function Settings.shutdown()
    if state.dirty then save() end
end

local function tooltip(text)
    if text and text ~= "" and ImGui.IsItemHovered() then ImGui.SetTooltip(text) end
end

local function drawSetting(def)
    local value = state.values[def.key]
    local new, used
    if def.kind == "float" then
        new, used = ImGui.SliderFloat(def.label, value, def.min, def.max, def.max > 20 and "%.0f" or "%.2f")
    elseif def.kind == "int" then
        new, used = ImGui.InputInt(def.label, value)
        if used then new = math.max(def.min, math.min(def.max, new)) end
    elseif def.kind == "bool" then
        local on
        on, used = ImGui.Checkbox(def.label, value == 1)
        new = on and 1 or 0
    else
        new, used = ImGui.Combo(def.label, value, def.choices, #def.choices)
    end
    tooltip(def.help)
    if used and new ~= value then
        state.values[def.key] = new
        changed()
    end
end

local function drawCategories()
    ImGui.Text("Effects (for testing one at a time)")
    local any = false
    for i, label in ipairs(state.labels) do
        local on, pressed = ImGui.Checkbox(label, state.on[i])
        if pressed then
            state.on[i] = on
            any = true
        end
    end
    if ImGui.Button("All on") then
        for i = 1, #state.labels do state.on[i] = true end
        any = true
    end
    ImGui.SameLine()
    if ImGui.Button("All off") then
        for i = 1, #state.labels do state.on[i] = false end
        any = true
    end
    if any then state.dirty = true end
end

function Settings.draw()
    if not state.visible then return end
    ImGui.SetNextWindowSize(460, 600, ImGuiCond.FirstUseEver)
    if ImGui.Begin("Dryverpunk settings") then
        ImGui.TextWrapped("Wheel: " .. tostring(state.wheel or "waiting for the plugin"))
        if state.sendError then ImGui.TextWrapped("plugin rejected: " .. state.sendError) end
        if not state.groups then
            ImGui.Text("waiting for the plugin")
        else
            for _, group in ipairs(state.groups) do
                if ImGui.CollapsingHeader(group.name, ImGuiTreeNodeFlags.DefaultOpen) then
                    if group.name == "Gearbox" then
                        local was = Gearbox.enabled()
                        Gearbox.draw()
                        if Gearbox.enabled() ~= was then
                            state.gearboxWanted = Gearbox.enabled()
                            state.gearboxTries = GEARBOX_RESTORE_TRIES -- the user chose; stop restoring
                            state.dirty = true
                        end
                    end
                    for _, def in ipairs(group.defs) do drawSetting(def) end
                    if group.name == "Force feedback" and state.labels then drawCategories() end
                    if ImGui.Button("Defaults##" .. group.name) then
                        for _, def in ipairs(group.defs) do state.values[def.key] = def.default end
                        changed()
                    end
                end
            end
        end
    end
    ImGui.End()
end

return Settings
