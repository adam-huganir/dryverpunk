-- The telemetry CSV: one row per tick of every field the collector (telemetry.lua) read, written
-- to telemetry-<date>-<time>.csv in this mod's folder. The columns are fixed at the start, from
-- the fields read on the tick before.

local Util = require("util")

local CsvRecorder = {}

local state = {
    file = nil,
    path = nil,
    columns = nil,
    rows = 0,
}

function CsvRecorder.recording() return state.file ~= nil end
function CsvRecorder.path() return state.path end
function CsvRecorder.rows() return state.rows end

-- Start a file with a column per field in `order` whose value in `values` is a number, flag or
-- text. `time` names the file if the date can't be read. Returns a message.
function CsvRecorder.start(order, values, time)
    local stamp = Util.try(function() return os.date("%Y%m%d-%H%M%S") end) or tostring(math.floor(time))
    state.path = "telemetry-" .. stamp .. ".csv"
    state.file = io.open(state.path, "w")
    if state.file == nil then return "could not open " .. state.path end
    state.columns = { "time" }
    for _, name in ipairs(order) do
        local v = values[name]
        if type(v) == "number" or type(v) == "boolean" or type(v) == "string" then table.insert(state.columns, name) end
    end
    state.file:write(table.concat(state.columns, ",") .. "\n")
    state.rows = 0
    return "recording " .. state.path
end

-- One row: `time` and the values of the columns.
function CsvRecorder.write(values, time)
    local row = { string.format("%.4f", time) }
    for i = 2, #state.columns do
        local v = values[state.columns[i]]
        if type(v) == "boolean" then v = v and 1 or 0 end
        -- NaN (an unreadable plugin value) is written empty; text is quoted.
        if type(v) == "string" then
            row[i] = '"' .. v:gsub('"', '""') .. '"'
        else
            row[i] = (type(v) == "number" and v == v) and string.format("%.6g", v) or ""
        end
    end
    state.file:write(table.concat(row, ",") .. "\n")
    state.rows = state.rows + 1
    if state.rows % 120 == 0 then state.file:flush() end
end

-- Close the file. Returns a message.
function CsvRecorder.stop()
    if state.file then state.file:close() end
    state.file = nil
    return string.format("saved %s (%d rows)", state.path or "?", state.rows)
end

return CsvRecorder
