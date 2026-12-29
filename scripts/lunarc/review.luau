-- Private input for syncback --base. Rust reads this stream from an anonymous
-- temporary file. Only an explicit patch needs the incoming script bodies.
local process = require("@lune/process")
local serde = require("@lune/serde")
local stdio = require("@lune/stdio")
local inventory = require("./inventory")
local names = {}
local includeSource = process.args[2] == "--include-source"

local function unique(parent, name)
	if not names[parent] then
		local counts = {}
		for _, child in parent:GetChildren() do
			counts[child.Name] = (counts[child.Name] or 0) + 1
		end
		names[parent] = counts
	end
	return names[parent][name] == 1
end

local ok = pcall(inventory, process.args[1], function(obj, parts, valid)
	local path, classes = {}, {}
	for _, part in parts do
		table.insert(path, part[2])
		table.insert(classes, part[1])
	end
	local cursor = obj
	local ambiguous = false
	for _ = 1, #parts do
		if not unique(cursor.Parent, cursor.Name) then
			ambiguous = true
			break
		end
		cursor = cursor.Parent
	end
	-- Rojo normalizes CRLF on import. Match local text independently of the
	-- platform on which the place was last saved.
	local source = obj.Source:gsub("\r\n", "\n")
	local script = {
		path = path, classes = classes, ambiguous = ambiguous, syntaxOk = valid,
		sha256 = serde.hash("sha256", source),
		text = utf8.len(source) ~= nil and not source:find("[%z\1-\8\11-\31\127]")
			and not source:find("\194[\128-\159]"),
	}
	if obj.ClassName ~= "ModuleScript" then
		script.disabled = obj.Disabled
		script.runContext = obj.RunContext.Name
	end
	if includeSource and script.text then
		script.source = source
	end
	stdio.write(serde.encode("json", script) .. "\n")
end)
if not ok then
	stdio.ewrite("Lunarc · No se pudieron leer los scripts del lugar. Comprueba la copia guardada.\n")
	process.exit(2)
end
