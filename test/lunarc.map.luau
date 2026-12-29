-- Exercise the exact Command Bar source in a read-only, local selection fixture.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local folder = require("@lune/process").args[1] .. "/"
local data = serde.decode("json", fs.readFile(folder .. "map.json"))
local game = roblox.deserializePlace(fs.readFile(folder .. "Maqueta.rbxlx"))
local root = game:GetService("Workspace")

local function assertPlain(parent)
	for _, object in parent:GetDescendants() do
		if object.ClassName == "Part" or object.ClassName == "SpawnLocation" then
			assert(object.Anchored, object.Name)
		else
			assert(object.ClassName == "Model", object.ClassName)
		end
	end
end
assertPlain(root)

local count = 0
local model = roblox.deserializeModel(fs.readFile(folder .. "Colisiones.rbxmx"))[1]
assertPlain(model)
for _, object in model:GetDescendants() do
	if object:IsA("BasePart") then
		local copy = root.Colisiones:FindFirstChild(object.Name, true)
		assert(object.CanCollide and copy.Size == object.Size and copy.CFrame == object.CFrame)
		if object:IsA("SpawnLocation") then assert(object.Neutral and object.Duration == 0) end
		count += 1
	end
end
assert(count == data.collisions + data.spawns)
local visual = root.Maqueta
-- Compare the physical stairs with the independently measured mesh bounds
-- in the packaged place. A regular fourth step used to miss the landing.
local function edge(part, axis, direction)
	return part.CFrame.Position[axis] + direction * part.Size[axis] / 2
end
local stairs = visual["03 Faro"]["02 Escalinata"]
local door = visual["03 Faro"]["07 Puerta"]
local tower = root.Colisiones:FindFirstChild("COL_Torre", true)
local previous
for i = 0, 3 do
	local step = root.Colisiones:FindFirstChild("COL_Peldaño_" .. i, true)
	assert(math.abs(edge(step, "Y", -1) - edge(stairs, "Y", -1)) < 0.001, "uneven ground")
	if previous then
		assert(edge(step, "X", -1) <= edge(previous, "X", 1), "gap between stair colliders")
		assert(edge(step, "Y", 1) > edge(previous, "Y", 1), "steps out of order")
	else
		assert(math.abs(edge(step, "X", -1) - edge(stairs, "X", -1)) < 0.001, "first step starts late")
	end
	previous = step
end
assert(math.abs(edge(previous, "Y", 1) - edge(door, "Y", -1)) < 0.001, "landing below the doorway")
assert(math.abs(edge(previous, "X", 1) - edge(tower, "X", -1)) < 0.001, "gap under the doorway")
local meshes = {}
local channels = 0
local properties = {
	color = "ColorMap", normal = "NormalMap", roughness = "RoughnessMap", metalness = "MetalnessMap",
}
for _, zone in data.zones do
	for _, mesh in zone.meshes do
		local box = visual[zone.name][mesh.name]
		assert(not box.CanCollide)
		local frame = box.CFrame
		local size = roblox.Vector3.new(table.unpack(mesh.size))
		assert((frame.Position - roblox.Vector3.new(table.unpack(mesh.center))).Magnitude < 0.0001)
		local part = roblox.Instance.new("MeshPart")
		part.Name = mesh.id .. " " .. mesh.name
		part.Anchored = true
		part.Size = size
		part.CFrame = frame
		if mesh.textureChannels and #mesh.textureChannels > 0 then
			local surface = roblox.Instance.new("SurfaceAppearance")
			for _, channel in mesh.textureChannels do
				channels += 1
				if channel == "alpha" then
					surface.AlphaMode = roblox.Enum.AlphaMode.Transparency
				else
					surface[assert(properties[channel], channel)] = "rbxassetid://123456789"
				end
			end
			surface.Parent = part
		end
		table.insert(meshes, part)
	end
end

local source = fs.readFile(folder .. "Comprobar.luau")
local function run(parts)
	local selection = {}
	function selection:Get()
		return parts
	end
	local editor = {}
	function editor:GetService(name)
		assert(name == "Selection")
		return selection
	end
	local environment = {
		game = editor, Vector3 = roblox.Vector3, math = math, string = string,
		typeof = typeof, type = type, pcall = pcall,
		print = function() end, warn = function() end, tostring = tostring,
	}
	return luau.load(source, { environment = environment, injectGlobals = false, debugName = "Comprobar" })()
end

assert(#meshes == data.meshCount and #meshes > 2)
assert(run({}) == nil)
local valid = run(meshes)
assert(valid.checked == #meshes and valid.failures == 0 and valid.missing == 0 and valid.other == 0)
assert(valid.textureChecks == channels and valid.textureFailures == 0)
local node = roblox.Instance.new("Model")
node.Name = meshes[1].Name .. "_Node"
local nested = meshes[1]:Clone()
nested.Name = "Primitive0"
nested.Parent = node
assert(run({node}).checked == 1 and run({node}).failures == 0)
nested:Clone().Parent = node
assert(run({node}).failures == 1, "two primitives must never validate as a single mesh")
local part = meshes[1]
local original = part.CFrame
local size = part.Size
local repeated = run({part, part})
assert(repeated.checked == 1 and repeated.failures == 0 and repeated.missing == #meshes - 1)
local rotated = part:Clone()
rotated.Size = roblox.Vector3.new(size.Z, size.Y, size.X)
rotated.CFrame = original * roblox.CFrame.Angles(0, math.pi / 2, 0)
assert(run({rotated}).failures == 0, "world-space size must account for rotation")
local duplicate = part:Clone()
part.CFrame = original + roblox.Vector3.new(1, 0, 0)
local wrong = run({part})
assert(wrong.failures == 1 and part.CFrame ~= original)
part.CFrame = original
part.Size = size * 2
assert(run({part}).failures == 1)
part.Size = size
part.Anchored = false
assert(run({part}).failures == 1 and not part.Anchored)
part.Anchored = true
assert(run({part, duplicate}).failures == 1)
duplicate.Name = "Otra"
assert(run({part, duplicate}).other == 1)
print("Verified", count, "markers and", #meshes, "mesh bounds and read-only Studio checks")
