-- Dryverpunk settings window: on/off switches for each FFB category, so effects can be
-- tested one at a time. The categories and their order come from the plugin
-- (Dryverpunk_FfbCategories, ffb.rs `Category`); the plugin gets the on/off bitmask every
-- tick (Dryverpunk_SetFfbEnabled). Choices are saved to settings.txt in the mod's folder
-- (one "label=0|1" line each, by label so a reordered list keeps them); all on by default.

local Settings = {}

local FILE = "settings.txt"

local state = { labels = nil, on = {}, loaded = false, visible = false }

local function try(f)
    local ok, result = pcall(f)
    if ok then return result end
    return nil
end

local function load()
    local saved = {}
    local file = io.open(FILE, "r")
    if file then
        for line in file:lines() do
            local label, value = line:match("^(.-)=([01])$")
            if label then saved[label] = value == "1" end
        end
        file:close()
    end
    for i, label in ipairs(state.labels) do
        state.on[i] = saved[label] ~= false
    end
end

local function save()
    local file = io.open(FILE, "w")
    if not file then return end
    for i, label in ipairs(state.labels) do
        file:write(label, "=", state.on[i] and "1" or "0", "\n")
    end
    file:close()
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

-- Each tick (game thread): the category list once the plugin answers, then the mask.
function Settings.update()
    if not state.labels then
        local text = try(function() return Game.Dryverpunk_FfbCategories() end)
        if type(text) ~= "string" or text == "" then return end
        state.labels = {}
        for label in text:gmatch("[^\n]+") do state.labels[#state.labels + 1] = label end
        load()
    end
    try(function() return Game.Dryverpunk_SetFfbEnabled(mask()) end)
end

function Settings.draw()
    if not state.visible then return end
    if ImGui.Begin("Dryverpunk settings", ImGuiWindowFlags.AlwaysAutoResize) then
        if not state.labels then
            ImGui.Text("waiting for the plugin")
        else
            ImGui.Text("Force feedback categories")
            local changed = false
            for i, label in ipairs(state.labels) do
                local on, pressed = ImGui.Checkbox(label, state.on[i])
                if pressed then
                    state.on[i] = on
                    changed = true
                end
            end
            if ImGui.Button("All on") then
                for i = 1, #state.labels do state.on[i] = true end
                changed = true
            end
            ImGui.SameLine()
            if ImGui.Button("All off") then
                for i = 1, #state.labels do state.on[i] = false end
                changed = true
            end
            if changed then save() end
        end
    end
    ImGui.End()
end

return Settings
