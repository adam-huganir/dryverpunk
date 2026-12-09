-- The Memory scan section of the Dryverpunk debug window (debug tools; docs/internals/memory-scan.md):
-- the plugin's scan status, and the poke lines that hold or watch values.

local Plugin = require("plugin_bridge")

local MemscanUi = {}

local state = {
    pokeText = "",
    pokeError = nil,
}

-- `findLines`: the current car's tire values find (VehicleData.wheelFindLines); `inVehicle`:
-- whether to say why it's missing.
function MemscanUi.draw(findLines, inVehicle)
    if not ImGui.CollapsingHeader("Memory scan (docs/internals/memory-scan.md)") then return end
    if ImGui.Button("Start / stop memory scan alone") then Plugin.memscanToggle() end
    -- Read-only text box, so find results and values can be selected and copied.
    local memStatus = Plugin.memscanStatus() or "plugin not reachable"
    ImGui.InputTextMultiline(
        "##memscanstatus",
        memStatus,
        #memStatus + 1,
        -1,
        160,
        ImGuiInputTextFlags and ImGuiInputTextFlags.ReadOnly or 0
    )
    -- Poke lines, one per line: path;kind[;value] (format in the label below).
    ImGui.Text("poke lines: path;kind[;value]  (kinds i32 u32 i8 u8 i16 f32 u64; no value = watch; clear)")
    state.pokeText = ImGui.InputTextMultiline("##poke", state.pokeText, 4000, -1, 90)
    if ImGui.Button("Apply") then state.pokeError = Plugin.memscanPoke(state.pokeText) end
    ImGui.SameLine()
    if ImGui.Button("Clear all") then state.pokeError = Plugin.memscanPoke("clear") end
    ImGui.SameLine()
    if ImGui.Button("Copy current to box") then state.pokeText = Plugin.memscanPokeText() or state.pokeText end
    -- The tire values find is built from the current car's TweakDB wheel presets
    -- (vehicle_data.lua): find where the engine keeps its copy of them. Read only. It searches a
    -- few thousand blocks once, so park first; expect a short hitch. It replaces whatever is held.
    if findLines and #findLines > 0 then
        if ImGui.Button("Find this car's TweakDB tire values (read only, park first)") then
            local lines = table.concat(findLines, "\n")
            state.pokeText = lines
            state.pokeError = Plugin.memscanPoke("clear\n" .. lines)
        end
    elseif inVehicle then
        ImGui.Text("TweakDB tire values: no wheel presets read for this car; see the Drive model section")
    end
    if state.pokeError and state.pokeError ~= "" then ImGui.Text(state.pokeError) end
end

return MemscanUi
