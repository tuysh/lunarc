-- Check Rojo's packaged scripts without executing code from either place.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")

local function inventory(path)
	local place = roblox.deserializePlace(fs.readFile(path))
	local entries = {}
	for _, obj in place:GetDescendants() do
		local class = obj.ClassName
		if class ~= "Script" and class ~= "LocalScript" and class ~= "ModuleScript" then
			continue
		end
		local label = obj:GetFullName()
		local ok, reason = pcall(luau.load, obj.Source, { debugName = label })
		assert(ok, `{path} · {label} · {reason}`)

		-- Keep names containing dots and duplicate siblings unambiguous.
		local parts = {}
		local cursor = obj
		while cursor and cursor ~= place do
			table.insert(parts, 1, { cursor.ClassName, cursor.Name })
			cursor = cursor.Parent
		end
		if class ~= "ModuleScript" then
			table.insert(parts, { tostring(obj.RunContext), obj.Disabled })
		end
		table.insert(entries, serde.encode("json", parts))
	end
	place:Destroy()
	assert(#entries > 0, `{path} no contiene scripts`)
	table.sort(entries)
	return entries
end

local reference = inventory(process.args[1])
local candidate = inventory(process.args[2])
for index = 1, math.max(#reference, #candidate) do
	if reference[index] ~= candidate[index] then
		error(`Diferencia en los scripts\nReferencia {reference[index]}\nCandidato {candidate[index]}`)
	end
end
print(`Coinciden las rutas, clases y opciones de ejecución de {#reference} scripts. Lune pudo cargar ambas versiones.`)
