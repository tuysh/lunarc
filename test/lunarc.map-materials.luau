-- Real binary and XML round trips with fabricated texture IDs. No Studio access.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local folder = require("@lune/process").args[1] .. "/"
local map = serde.decode("json", fs.readFile(folder .. "map.json"))
local spec = map.zones[1].meshes[1]
local part = roblox.Instance.new("MeshPart")
part.Name = spec.id .. " " .. spec.name
part.Anchored = true
part.Size = roblox.Vector3.new(table.unpack(spec.size))
part.CFrame = roblox.CFrame.new(table.unpack(spec.center))
local surface = roblox.Instance.new("SurfaceAppearance")
surface.Parent = part
local sample = "rbxassetid://123456789"
surface.ColorMap = sample
local withAlpha = table.find(spec.textureChannels, "alpha")
if withAlpha then
	surface.AlphaMode = roblox.Enum.AlphaMode.Transparency
else
	surface.NormalMap = sample
	surface.MetalnessMap = sample
	surface.RoughnessMap = sample
end
local editor = {}
function editor:GetService(name)
	assert(name == "Selection")
	return {Get = function() return {part} end}
end
local environment = {
	game = editor, Vector3 = roblox.Vector3, string = string, math = math,
	tostring = tostring, typeof = typeof, type = type, pcall = pcall,
	print = function() end, warn = function() end,
}
local source = fs.readFile(folder .. "Comprobar.luau")
local function check(label, failures)
	local output = luau.load(source, { environment = environment, injectGlobals = false })()
	assert(output.checked == 1 and output.textureChecks == #spec.textureChannels)
	assert(output.textureFailures == failures and output.failures == failures, label)
	fs.writeFile(folder .. label .. ".rbxm", roblox.serializeModel({part}, false))
	fs.writeFile(folder .. label .. ".rbxmx", roblox.serializeModel({part}, true))
end
check("correct", 0)
if withAlpha then
	surface.AlphaMode = roblox.Enum.AlphaMode.Overlay
else
	surface.NormalMap = ""
end
check("fault", 1)
surface:Destroy()
part.TextureID = sample
check("color-only", #spec.textureChannels - 1)
part.TextureID = ""
check("missing", #spec.textureChannels)
