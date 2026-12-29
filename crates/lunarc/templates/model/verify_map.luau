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
local visited, seen = {}, {}
local function issue(key, message)
	failures += 1
	if failures <= 12 then
		warn(key .. " · " .. message)
	end
end

local function absolute(v)
	return Vector3.new(math.abs(v.X), math.abs(v.Y), math.abs(v.Z))
end

local function inspect(obj)
	if visited[obj] or not obj:IsA("MeshPart") then return end
	visited[obj] = true
	local key = string.match(obj.Name, "^(Z%d+_%d+)")
	local spec = expected[key]
	if not spec then
		other += 1
		return
	end
	if seen[key] then
		issue(key, "Pieza repetida o dividida al importar. Revisa la selección.")
		return
	end
	seen[key] = true
	checked += 1
	local cf, size = obj.CFrame, obj.Size
	local extent = absolute(cf.XVector) * size.X + absolute(cf.YVector) * size.Y + absolute(cf.ZVector) * size.Z
	local tolerance = math.max(0.05, spec[2].Magnitude * 0.001)
	if (extent - spec[2]).Magnitude > tolerance then
		issue(key, "Revisa orientación y Scale Unit. Dimensiones esperadas en studs " .. tostring(spec[2]))
	end
	if (cf.Position - spec[1]).Magnitude > tolerance then
		issue(key, "Revisa Insert Using Scene Position. Centro esperado en studs " .. tostring(spec[1]))
	end
	if not obj.Anchored then issue(key, "La pieza está sin anclar.") end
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
return { checked = checked, failures = failures, missing = missing, other = other }
