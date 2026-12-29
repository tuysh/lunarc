-- Lunarc · Comprobación local de una selección en la barra de comandos de Studio.
-- Solo lee las MeshParts seleccionadas y muestra diferencias. No modifica Workspace.
local expected = {
-- LUNARC_BOUNDS
}
local selection = game:GetService("Selection"):Get()
if #selection == 0 then
	warn("Selecciona el modelo importado o las zonas que quieras comprobar.")
	return
end

local checked, failures, missing, other = 0, 0, 0, 0
local textureChecks, textureFailures = 0, 0
local visited, seen = {}, {}
local function issue(key, _code, message)
	failures += 1
	if failures <= 12 then
		warn(key .. " · " .. message)
	end
end

-- LUNARC_GEOMETRY

local function inspect(obj)
	if visited[obj] or not obj:IsA("MeshPart") then return end
	visited[obj] = true
	local key = meshKey(obj)
	local spec = expected[key]
	if not spec then
		other += 1
		return
	end
	if seen[key] then
		issue(key, "MAP_DUPLICATE", "Pieza repetida o dividida al importar. Revisa la selección.")
		return
	end
	seen[key] = true
	checked += 1
	checkMesh(key, obj, spec[1], spec[2], issue)
	local channels, failed = checkTextures(key, obj, spec[3], issue)
	textureChecks += channels
	textureFailures += failed
end

for _, root in selection do
	inspect(root)
	for _, obj in root:GetDescendants() do inspect(obj) end
end
for key in expected do
	if not seen[key] then missing += 1 end
end
if other > 0 then warn("Mallas sin identificador reconocido en la selección", other) end
if missing > 0 then warn("Comprobación parcial. Piezas del mapa fuera de la selección o sin identificar", missing) end
print("Lunarc · mallas comprobadas", checked, "· diferencias", failures, "· pendientes", missing, "· otras", other)
if textureChecks > 0 then print("Lunarc · canales de textura revisados", textureChecks, "· diferencias", textureFailures) end
return { checked = checked, failures = failures, missing = missing, other = other,
	textureChecks = textureChecks, textureFailures = textureFailures }
