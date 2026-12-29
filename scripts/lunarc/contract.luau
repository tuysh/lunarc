-- Only deserialize and compare. Source bodies never reach the report.
local fs = require("@lune/fs")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local stdio = require("@lune/stdio")
local containers = require("./containers")

local file, rulesFile, alias, style, review = table.unpack(process.args)
local rules = serde.decode("json", fs.readFile(rulesFile))
local json = style == "--json"
local ok, place = pcall(function()
	return roblox.deserializePlace(fs.readFile(file))
end)
if not ok then
	stdio.ewrite("Lunarc · No se pudo leer el lugar para revisar el contrato. Comprueba el formato.\n")
	process.exit(2)
end

local summary = { rules = 0, violations = 0, sourceBytes = 0, sharedBytes = 0, truncated = false }
local issues, used = {}, 0
local function issue(section, index, kind, message, path, expected, actual)
	summary.violations += 1
	if not json then
		local target = if path then " · " .. serde.encode("json", path) else ""
		print(`ERROR · contract.{section} #{index} · {message}{target}`)
		return
	end
	if not summary.truncated then
		local item = serde.encode("json", {
			section = section, index = index, kind = kind, path = path, expected = expected, actual = actual,
		})
		used += #item + 1
		-- Leave room for the other fields below the runner's 64 KiB output cap.
		if used <= 48 * 1024 then
			table.insert(issues, item)
		else
			summary.truncated = true
		end
	end
end

local function applies(rule)
	if rule.place == nil or rule.place == alias then
		summary.rules += 1
		return true
	end
	return false
end

-- A duplicate ancestor also makes lookup by name ambiguous. For a forbidden
-- path, check every branch so an earlier, empty sibling cannot hide a match.
local function find(parts)
	local parents, ambiguous = { place }, false
	for _, name in parts do
		local matches = {}
		for _, parent in parents do
			for _, child in parent:GetChildren() do
				if child.Name == name then
					table.insert(matches, child)
				end
			end
		end
		if #matches > 1 then
			ambiguous = true
		end
		parents = matches
		if #parents == 0 then break end
	end
	return parents[1], ambiguous
end

local function isScript(instance)
	local class = instance.ClassName
	return class == "Script" or class == "LocalScript" or class == "ModuleScript"
end

local function scope(instance)
	local top = instance
	while top.Parent and top.Parent ~= place do
		top = top.Parent
	end
	return containers[top.ClassName]
end

local function pathOf(instance)
	local parts = {}
	while instance and instance ~= place do
		table.insert(parts, 1, instance.Name)
		instance = instance.Parent
	end
	return parts
end

local private = {}
for index, rule in rules.require do
	if not applies(rule) then continue end
	local instance, ambiguous = find(rule.path)
	if not instance then
		issue("require", index, "missing", "Falta una instancia", rule.path)
		continue
	elseif ambiguous then
		issue("require", index, "ambiguous", "Hay nombres duplicados en la ruta", rule.path)
		continue
	end
	local class = instance.ClassName
	if rule.class and class ~= rule.class then
		local expected = serde.encode("json", rule.class)
		issue("require", index, "class", `Se esperaba {expected} y se encontró {serde.encode("json", class)}`,
			rule.path, rule.class, class)
	end
	if rule.enabled ~= nil then
		if class ~= "Script" and class ~= "LocalScript" then
			issue("require", index, "notRunnable", "enabled requiere Script o LocalScript", rule.path)
		elseif rule.enabled == instance.Disabled then
			local message = if rule.enabled then "El script está desactivado" else "El script está activado"
			issue("require", index, "enabled", message, rule.path, rule.enabled, not instance.Disabled)
		end
	end
	if rule.private then
		if not isScript(instance) or scope(instance) ~= "server" then
			issue("require", index, "notPrivate", "Se esperaba un script en ServerStorage o ServerScriptService", rule.path)
		elseif #instance.Source > 0 then
			private[instance.Source] = index
		end
	end
end

for index, rule in rules.forbid do
	if applies(rule) and find(rule.path) then
		issue("forbid", index, "forbidden", "La instancia debe quedar fuera del lugar", rule.path)
	end
end

-- The place publishing API does not update all instance types. Report
-- presence, never infer which instances changed relative to a remote version.
local limited = { EditableImage = true, EditableMesh = true, SurfaceAppearance = true }
local classes, counts = {}, {}
for _, instance in place:GetDescendants() do
	if review == "--cloud" then
		if isScript(instance) and instance:GetAttribute("LunarcSmoke") ~= nil then
			summary.smokeCopy = true
		end
		local class = instance.ClassName
		if classes[class] == nil then
			classes[class] = limited[class] == true or instance:IsA("PartOperation") or instance:IsA("BaseWrap")
		end
		if classes[class] then
			counts[class] = (counts[class] or 0) + 1
		end
	end
	if not isScript(instance) then continue end
	local source, container = instance.Source, scope(instance)
	summary.sourceBytes += #source
	if container == "shared" then
		summary.sharedBytes += #source
	end
	local owner = private[source]
	if owner and container ~= "server" then
		issue("require", owner, "privateCopy", "Copia exacta de código privado fuera del servidor", pathOf(instance))
	end
end

for index, rule in rules.budget do
	if not applies(rule) then continue end
	local limit = rule.max_bytes
	local shared = rule.max_shared_bytes
	if limit and summary.sourceBytes > limit then
		issue("budget", index, "maxBytes", `{summary.sourceBytes} B en total, máximo {limit} B`, nil, limit, summary.sourceBytes)
	end
	if shared and summary.sharedBytes > shared then
		issue("budget", index, "maxSharedBytes", `{summary.sharedBytes} B compartidos, máximo {shared} B`,
			nil, shared, summary.sharedBytes)
	end
end

place:Destroy()
if review == "--cloud" then
	summary.studioOnly = counts
end
local passed = summary.violations == 0
if json then
	print('{"ok":' .. tostring(passed) .. ',"place":' .. serde.encode("json", alias) .. ',"summary":'
		.. serde.encode("json", summary) .. ',"issues":[' .. table.concat(issues, ",") .. ']}')
else
	print(`Contrato · {alias} · reglas revisadas {summary.rules} · incumplimientos {summary.violations}`)
end
if not passed then process.exit(1) end
