-- Static review of packaged scripts. No script body is returned to the caller.
local process = require("@lune/process")
local serde = require("@lune/serde")
local stdio = require("@lune/stdio")
local inventory = require("./inventory")
local diff = require("./inventory-diff")

local usage = [[Uso: lunarc inspect LUGAR.rbxlx [opciones]
  --diff REFERENCIA   Compara un lugar anterior con el archivo actual
  --fail-on-change    Devuelve código 1 si --diff encuentra diferencias
  --shared            Limita el informe a contenedores replicados habituales
  --summary           Resume totales sin enumerar el inventario
  --max-bytes N       Limita los bytes de código de los scripts seleccionados
  --json              Imprime un informe sin incluir el código fuente

Admite .rbxl y .rbxlx. Los contenedores solo describen la estructura estática.]]

local function fail(message)
	stdio.ewrite(`Lunarc · {message}\n`)
	process.exit(2)
end

local function args()
	local options = {}
	local i = 1
	while i <= #process.args do
		local key = process.args[i]
		if key == "--help" or key == "-h" then
			print(usage)
			process.exit(0)
		elseif key == "--json" or key == "--shared" or key == "--summary" or key == "--fail-on-change" then
			options[key] = true
		elseif key == "--diff" or key == "--max-bytes" then
			i += 1
			local value = process.args[i]
			if not value or value == "" or value:sub(1, 2) == "--" or options[key] then
				fail(`Indica un solo valor para {key}.`)
			end
			if key == "--max-bytes" then
				if not value:match("^%d+$") or tonumber(value) > 9007199254740991 then
					fail("Usa un número entero de bytes entre 0 y 9007199254740991.")
				end
				options[key] = tonumber(value)
			else
				options[key] = value
			end
		elseif key:sub(1, 1) == "-" or options.file then
			fail(usage)
		else
			options.file = key
		end
		i += 1
	end
	if not options.file or (options["--fail-on-change"] and not options["--diff"]) then
		fail(usage)
	end
	return options
end

local containers = {
	ServerScriptService = "server", ServerStorage = "server",
	ReplicatedStorage = "shared", ReplicatedFirst = "shared", StarterPlayer = "shared",
	StarterGui = "shared", StarterPack = "shared", Workspace = "shared",
}

local function read(file, shared)
	local entries = {}
	local totals = { scripts = 0, sourceBytes = 0, syntaxErrors = 0, byService = {}, byClass = {} }
	local ok = pcall(inventory, file, function(obj, parts, valid)
		local service = parts[1][1]
		local scope = containers[service] or "other"
		if shared and scope ~= "shared" then
			return
		end
		local path, classes = {}, {}
		for _, part in parts do
			table.insert(path, part[2])
			table.insert(classes, part[1])
		end
		local source = obj.Source
		local entry = {
			path = path, classes = classes, className = obj.ClassName, container = scope,
			sha256 = serde.hash("sha256", source), sourceBytes = #source, syntaxOk = valid,
		}
		if obj.ClassName ~= "ModuleScript" then
			entry.runContext = obj.RunContext.Name
			entry.disabled = obj.Disabled
		end
		table.insert(entries, entry)
		totals.scripts += 1
		totals.sourceBytes += #source
		if not valid then
			totals.syntaxErrors += 1
		end
		totals.byClass[obj.ClassName] = (totals.byClass[obj.ClassName] or 0) + 1
		local group = totals.byService[service] or { scripts = 0, sourceBytes = 0 }
		group.scripts += 1
		group.sourceBytes += #source
		totals.byService[service] = group
	end)
	if not ok then
		fail(`No se pudo inspeccionar {serde.encode("json", file)}. Comprueba la ruta y el formato del lugar.`)
	end
	diff.sort(entries)
	return entries, totals
end

local function array(entries)
	-- Lune encodes an empty table as {}, even when it represents a sequence.
	return if #entries > 0 then serde.encode("json", entries) else "[]"
end

local function describe(scriptInfo)
	local names = {}
	for _, segment in scriptInfo.path do
		local safe = segment:gsub("%c", "?")
		table.insert(names, if safe:find("/", 1, true) then serde.encode("json", safe) else safe)
	end
	local context = if scriptInfo.runContext then ` · {scriptInfo.runContext}` else ""
	local disabled = if scriptInfo.disabled then " · desactivado" else ""
	local invalid = if not scriptInfo.syntaxOk then " · error de sintaxis" else ""
	return `{table.concat(names, "/")} · {scriptInfo.className}{context}{disabled} · {scriptInfo.sourceBytes} B{invalid}`
end

local function show(change)
	if change.kind == "removed" then
		print(`- {describe(change.before)}`)
	elseif change.kind == "added" then
		print(`+ {describe(change.after)}`)
	elseif change.kind == "moved" then
		print(`→ {describe(change.before)} → {describe(change.after)}`)
	else
		print(`~ {describe(change.after)} · {table.concat(change.fields, ", ")}`)
	end
end

local options = args()
local scripts, totals = read(options.file, options["--shared"])
local reference = options["--diff"]
local changes
if reference then
	local previous, original = read(reference, options["--shared"])
	changes = diff.compare(previous, scripts)
	totals.deltaBytes = totals.sourceBytes - original.sourceBytes
	totals.changes = #changes
end
local maxBytes = options["--max-bytes"]
local exceeded = maxBytes ~= nil and totals.sourceBytes > maxBytes
local ok = totals.syntaxErrors == 0 and not exceeded and not (options["--fail-on-change"] and #changes > 0)
if options["--json"] then
	local fields = {
		`"ok":{tostring(ok)}`,
		`"summary":{serde.encode("json", totals)}`,
	}
	if not options["--summary"] then
		table.insert(fields, `"scripts":{array(scripts)}`)
		if changes then
			table.insert(fields, `"changes":{array(changes)}`)
		end
	end
	if maxBytes then
		table.insert(fields, `"maxBytes":{maxBytes}`)
	end
	print("{" .. table.concat(fields, ",") .. "}")
else
	local unit = if totals.scripts == 1 then "script" else "scripts"
	local errors = if totals.syntaxErrors == 1 then "error" else "errores"
	print(`{totals.scripts} {unit} · {totals.sourceBytes} B de código · {totals.syntaxErrors} {errors} de sintaxis`)
	if changes then
		local change = if #changes == 1 then "cambio" else "cambios"
		print(`{#changes} {change} · diferencia de {totals.deltaBytes} B`)
	end
	if options["--summary"] then
		for _, entry in scripts do
			if not entry.syntaxOk then
				print(describe(entry))
			end
		end
	elseif changes then
		for _, change in changes do
			show(change)
		end
	else
		for _, entry in scripts do
			print(describe(entry))
		end
	end
	if exceeded then
		stdio.ewrite(`Se superó el límite de {maxBytes} B.\n`)
	end
end
if not ok then
	process.exit(1)
end
