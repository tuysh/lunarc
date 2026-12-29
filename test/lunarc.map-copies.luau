-- Synthetic imports, not Roblox Studio. Exercise the binary/XML decoders and
-- the verifier against exact placements, a rotated mesh and deliberate faults.
local fs = require("@lune/fs")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local args = require("@lune/process").args
local src, out = args[1] .. "/", args[2] .. "/"
local data = serde.decode("json", fs.readFile(src .. "map.json"))
local game = roblox.deserializePlace(fs.readFile(src .. "Maqueta.rbxlx"))
local world = game:GetService("Workspace")
local CFrame, Vector3 = roblox.CFrame, roblox.Vector3
world.Maqueta:Destroy()

local function add(parent, class, name)
	local obj = roblox.Instance.new(class)
	obj.Name = name
	obj.Parent = parent
	return obj
end

local map = add(world, "Model", "Costa")
world.Colisiones.Parent = map
local meshes = {}
for _, zone in data.zones do
	local collection = add(map, "Model", zone.name)
	for _, spec in zone.meshes do
		local part = add(collection, "MeshPart", spec.id .. " " .. spec.name)
		part.Anchored = true
		part.Size = Vector3.new(table.unpack(spec.size))
		part.CFrame = CFrame.new(table.unpack(spec.center))
		table.insert(meshes, part)
	end
end
local rotated = meshes[1]
local container = add(rotated.Parent, "Model", rotated.Name .. "_Node")
rotated.Parent = container
rotated.Name = "Primitive0"
rotated.Size = Vector3.new(rotated.Size.Z, rotated.Size.Y, rotated.Size.X)
rotated.CFrame = rotated.CFrame * CFrame.Angles(0, math.pi / 2, 0)
local ignore = add(world, "MeshPart", "Árbol de otro mapa")
ignore.Anchored = false
local script = add(world, "Script", "privado")
script.Source = "require('@lune/fs').writeFile(" .. string.format("%q", out .. "executed") .. ", 'SENTINEL_PRIVATE_SOURCE')"
fs.writeFile(out .. "saved.rbxlx", roblox.serializePlace(game, true))
fs.writeFile(out .. "saved.rbxl", roblox.serializePlace(game, false))
fs.writeFile(out .. "saved.rbxmx", roblox.serializeModel({map}, true))
fs.writeFile(out .. "saved.rbxm", roblox.serializeModel({map}, false))

local translated = map:Clone()
for _, obj in translated:GetDescendants() do
	if obj:IsA("MeshPart") then
		obj.Size *= 2
		obj.CFrame = CFrame.new(obj.CFrame.Position * 2 + Vector3.new(-3, 2, 7)) * obj.CFrame.Rotation
	elseif obj:IsA("BasePart") then
		obj.CFrame += Vector3.new(1, 2, 3)
	end
end
fs.writeFile(out .. "translated.rbxm", roblox.serializeModel({translated}, false))
translated:FindFirstChildWhichIsA("MeshPart", true).CFrame += Vector3.new(5, 1, 6)
fs.writeFile(out .. "mixed.rbxm", roblox.serializeModel({translated}, false))

local outside = add(world, "Model", "Otra escena")
local extra = add(outside, "MeshPart", "Z999_0001 extra")
extra.Anchored = true
fs.writeFile(out .. "outside.rbxlx", roblox.serializePlace(game, true))
outside.Name = "Costa"
fs.writeFile(out .. "ambiguous.rbxlx", roblox.serializePlace(game, true))
outside:Destroy()

local part = meshes[#meshes]
part.Anchored = false
part.Size *= 2
part.CFrame += Vector3.new(2, 0, 0)
meshes[2]:Clone().Parent = map
meshes[3]:Destroy()
local spawn = map:FindFirstChildWhichIsA("SpawnLocation", true)
spawn.Enabled = false
local marker = map.Colisiones:FindFirstChildWhichIsA("Part", true)
marker.CanCollide = false
marker.CFrame *= CFrame.Angles(math.pi / 4, 0, 0)
fs.writeFile(out .. "wrong.rbxl", roblox.serializePlace(game, false))
fs.writeFile(out .. "wrong.rbxmx", roblox.serializeModel({map}, true))
