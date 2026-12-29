-- Exercise the generated Command Bar code without a live place or a network.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local html = fs.readFile(require("@lune/process").args[1])
local raw = assert(string.match(html, '<script id="frames" type="application/json">(.-)</script>'))
local frames = serde.decode("json", raw)
local CFrame, Vector3 = roblox.CFrame, roblox.Vector3
local modes = {
	ProjectionType = { Perspective = {Name = "Perspective"}, Orthographic = {Name = "Orthographic"} },
	OrthographicMode = { MaxAxis = {Name = "MaxAxis"}, Vertical = {Name = "Vertical"}, Horizontal = {Name = "Horizontal"} },
}

local function verify(item, landscape)
	local source = item.command
	local reference = item.studioCamera
	local original = {
		ProjectionType = modes.ProjectionType.Perspective,
		OrthographicMode = modes.OrthographicMode.MaxAxis,
		OrthographicSize = 73, ViewStretch = 0.75, FieldOfView = 62,
		ViewportSize = if landscape then {X = 1024, Y = 768} else {X = 768, Y = 1024},
		CFrame = CFrame.new(3.5, 15, 7) * CFrame.Angles(0.3, 0.6, -0.2), Focus = CFrame.new(0, 0, -9),
	}
	local camera = table.clone(original)
	local service = { studio = true, edit = true }
	function service:IsStudio() return self.studio end
	function service:IsEdit() return self.edit end
	local output = {}
	local environment = {
		game = { GetService = function(_, name) assert(name == "RunService") return service end },
		workspace = { CurrentCamera = camera }, Enum = modes, CFrame = CFrame,
		assert = assert, pcall = pcall, string = string, table = table,
		print = function(text) table.insert(output, text) end,
	}
	local function run(text)
		luau.load(text, { environment = environment, injectGlobals = false, debugName = "Encuadre" })()
	end
	for _, field in {"edit", "studio"} do
		service[field] = false
		assert(not pcall(run, source))
		service[field] = true
	end
	camera.ProjectionType = nil
	assert(not pcall(run, source))
	camera.ProjectionType = original.ProjectionType
	for key, value in original do assert(camera[key] == value, key) end
	assert(#output == 0)
	run(source)
	assert(#output == 2)
	assert(camera.ProjectionType == modes.ProjectionType.Orthographic)
	assert(camera.OrthographicMode == (if landscape then modes.OrthographicMode.Vertical else modes.OrthographicMode.Horizontal))
	assert(math.abs(camera.OrthographicSize - reference.span) < reference.span * 1e-6)
	assert(camera.ViewStretch == 1 and camera.FieldOfView == original.FieldOfView)
	local expected = CFrame.new(table.unpack(reference.cframe))
	assert((camera.CFrame.Position - expected.Position).Magnitude < 1e-3)
	local look = camera.CFrame.LookVector
	assert(look:Dot((camera.Focus.Position - camera.CFrame.Position).Unit) > 0.99999)
	if item.view == "top" then
		assert(look:Dot(Vector3.new(0,-1,0)) > 0.99999)
		-- A straight-down track can use either pole. Keep Blender's roll.
		assert(math.abs(camera.CFrame.UpVector.Z) > 0.99999)
		assert(camera.CFrame.UpVector:Dot(expected.UpVector) > 0.99999)
	else
		local sign = if item.view == "iso" then -1 else 1
		assert(look.Y < 0 and look.X * sign > 0 and look.Z * sign > 0)
	end
	run(output[2])
	for key, value in original do assert(camera[key] == value, "Restore " .. key) end
end

assert(#frames == 3)
for _, item in frames do
	verify(item, true)
	verify(item, false)
end
print("Checked three camera commands and restored both viewport orientations")
