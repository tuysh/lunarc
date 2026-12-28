-- This script is embedded in the launcher and read from stdin. Never load or run user code here.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local process = require("@lune/process")
local serde = require("@lune/serde")
local stdio = require("@lune/stdio")

for _, file in process.args do
	local read, source = pcall(fs.readFile, file)
	local ok, err = false, source
	if read then
		ok, err = pcall(luau.compile, source, { optimizationLevel = 0 })
	end
	if not ok then
		local first = string.match(tostring(err), "^[^\n]+") or "Error de sintaxis"
		local number, message = string.match(first, "^syntax error: (%d+): (.+)$")
		stdio.write(serde.encode("json", {
			code = if read then "LuauSyntax" else "LuauSource",
			severity = "error",
			file = file,
			line = tonumber(number or "1") or 1,
			col = 1,
			message = message or first,
		}) .. "\n")
	end
end
