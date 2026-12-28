-- Compare structure and execution options, deliberately ignoring source changes.
local process = require("@lune/process")
local serde = require("@lune/serde")
local inventory = require("./inventory")

local function keys(path)
	local entries = {}
	inventory(path, function(obj, parts, ok, reason)
		assert(ok, `{path} · {obj:GetFullName()} · {reason}`)
		if obj.ClassName ~= "ModuleScript" then
			table.insert(parts, { tostring(obj.RunContext), obj.Disabled })
		end
		table.insert(entries, serde.encode("json", parts))
	end)
	assert(#entries > 0, `{path} no contiene scripts`)
	table.sort(entries)
	return entries
end

local reference = keys(process.args[1])
local candidate = keys(process.args[2])
for index = 1, math.max(#reference, #candidate) do
	if reference[index] ~= candidate[index] then
		error(`Diferencia en los scripts\nReferencia {reference[index]}\nCandidato {candidate[index]}`)
	end
end
print(`Coinciden las rutas, clases y opciones de ejecución de {#reference} scripts. Lune pudo cargar ambas versiones.`)
