-- Run the bundled verifier in a private temporary folder. Do not require any
-- modules or scripts from the place, the Blender delivery or a game checkout.
local fs = require("@lune/fs")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local Vector3 = roblox.Vector3
local input = serde.decode("json", fs.readFile("spec.json"))

-- LUNARC_GEOMETRY

local function roots()
	local bytes = fs.readFile("copy")
	if input.model then
		return roblox.deserializeModel(bytes)
	end
	local place = roblox.deserializePlace(bytes)
	local workspace = place:FindFirstChildOfClass("Workspace")
	if not workspace then return {} end
	return {workspace}
end

local function visit(objects, callback)
	for _, obj in objects do
		callback(obj)
		for _, child in obj:GetDescendants() do callback(child) end
	end
end

local function selectObjects()
	local objects = roots()
	if not input.root then return objects end
	local found = {}
	visit(objects, function(obj)
		if obj.Name == input.root then table.insert(found, obj) end
	end)
	if #found ~= 1 then return nil end
	return found
end

local results = {
	expected = 0, checked = 0, missing = 0, duplicates = 0, unexpected = 0,
	failures = 0, omitted = 0,
}
local issues = {}
local function issue(key, code, message)
	results.failures += 1
	if #issues == 50 then
		results.omitted += 1
		return
	end
	table.insert(issues, { severity = "error", object = key, code = code, message = message })
end

local function checkMarker(key, obj, spec)
	if obj.ClassName ~= spec.class then
		issue(key, "MAP_CLASS", "Se esperaba una pieza de clase " .. spec.class .. ".")
		return
	end
	local center = Vector3.new(table.unpack(spec.center))
	local size = Vector3.new(table.unpack(spec.size))
	local frame = roblox.CFrame.new(center.X, center.Y, center.Z, table.unpack(spec.rotation))
	local cf = obj.CFrame
	if not ((cf.Position - center).Magnitude <= 0.01) then
		issue(key, "MAP_CENTER", "El marcador se desplazó. Centro esperado en studs " .. tostring(center))
	end
	if not ((obj.Size - size).Magnitude <= 0.01) then
		issue(key, "MAP_SIZE", "Revisa las dimensiones del marcador. Tamaño en studs " .. tostring(size))
	end
	if not ((cf.XVector - frame.XVector).Magnitude <= 0.001 and (cf.YVector - frame.YVector).Magnitude <= 0.001
		and (cf.ZVector - frame.ZVector).Magnitude <= 0.001) then
		issue(key, "MAP_ROTATION", "Revisa la orientación del marcador.")
	end
	if not obj.Anchored then issue(key, "MAP_ANCHORED", "El marcador está sin anclar.") end
	if not obj.CanCollide then issue(key, "MAP_COLLIDE", "El marcador no es sólido.") end
	if spec.class == "SpawnLocation" and not (obj.Enabled and obj.Neutral and obj.CanTouch) then
		issue(key, "MAP_SPAWN", "Revisa Enabled, Neutral y CanTouch en la aparición.")
	end
end

local specs, ordered, seen = {}, {}, {}
local function expect(key, spec)
	specs[key] = spec
	table.insert(ordered, key)
	results.expected += 1
end

for _, zone in input.zones do
	if input.scope ~= "markers" then
		for _, spec in zone.meshes do expect(spec.id, spec) end
	end
	if input.scope ~= "meshes" then
		for _, spec in zone.markers do expect(spec.name, spec) end
	end
end

local function inspect(obj)
	if not obj:IsA("BasePart") then return end
	local name = obj.Name
	local key
	if input.scope ~= "meshes" and (string.match(name, "^COL_") or string.match(name, "^SPAWN_")) then
		if input.zone and not specs[name] then return end
		key = name
	elseif input.scope ~= "markers" and obj:IsA("MeshPart") then
		local zone = string.match(name, "^(Z%d+)_%d+")
		if input.zone and zone ~= input.zone then return end
		key = string.match(name, "^(Z%d+_%d+)")
	end
	if not key then return end
	local spec = specs[key]
	if not spec then
		results.unexpected += 1
		issue(key, "MAP_UNEXPECTED", "Este identificador no figura en el mapa. Comprueba la versión.")
		return
	end
	if seen[key] then
		results.duplicates += 1
		issue(key, "MAP_DUPLICATE", "Pieza repetida o dividida al importar. Comprueba Merge Meshes y el origen.")
		return
	end
	seen[key] = true
	results.checked += 1
	if spec.class then
		checkMarker(key, obj, spec)
	else
		checkMesh(key, obj, Vector3.new(table.unpack(spec.center)), Vector3.new(table.unpack(spec.size)), issue)
	end
end

local function compare()
	local selected = selectObjects()
	if not selected then return {error = "ROOT"} end
	visit(selected, inspect)
	for _, key in ordered do
		if not seen[key] then
			results.missing += 1
			issue(key, "MAP_MISSING", "Falta la pieza o ha cambiado su identificador.")
		end
	end
	return { comparison = results, issues = if #issues > 0 then issues else nil }
end

local ok, result = pcall(compare)
fs.writeFile("result.json", serde.encode("json", if ok then result else {error = "INPUT"}))
