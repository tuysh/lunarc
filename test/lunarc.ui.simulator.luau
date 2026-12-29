-- Contract test for the generated Studio commands. All devices and timings
-- are synthetic. No renderer, real Play, Studio permissions or game scripts.
local source, mode, api = table.unpack(require("@lune/process").args)
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local vec = roblox.Vector2.new
local enums = roblox.Enum
local portrait = enums.ScreenOrientation.Portrait
local landscape = enums.ScreenOrientation.LandscapeLeft
local phone = 'Phone "7"'
local tablet = "Pad grande"
local ids = {phone, tablet}
local device = if mode == "active" then "Mi dispositivo" else "default"
local orientation = landscape
local changed, stopped, ticks, pending = 0, 0, 0, 0
local width, height = 1440, 900
local function update()
	if device == "default" then
		width, height = 1440, 900
	elseif device == tablet then
		width, height = 1024, 768
	elseif orientation == portrait then
		width, height = 390, 844
	else
		width, height = 844, 390
	end
end
local simulator = {}
function simulator:GetDeviceListAsync()
	if mode == "unsupported" then error("Unavailable") end
	if mode == "absent" then return {phone} end
	return ids
end
function simulator:GetDeviceAsync() return device end
function simulator:GetOrientationAsync() return orientation end
function simulator:GetResolutionAsync()
	-- Simulate a DPI scale of two and a service that reports the preset
	-- immediately, before the actual GUI starts using those dimensions.
	if device == tablet then return vec(2048, 1536) end
	return vec(1688, 780)
end
local function transition()
	if device ~= tablet then return 3 end
	if mode == "late" then return 8 end
	if mode == "stuck" then return 50 end
	return 3
end
function simulator:SetDeviceAsync(id)
	changed += 1
	device = id
	pending = transition()
	if mode == "partial" and id == tablet then error("Changed before throwing") end
end
function simulator:SetOrientationAsync(value)
	assert(device ~= "default" and (value == portrait or value == landscape))
	if mode == "refused" and device == phone and value == landscape then error("Refused") end
	if mode == "foreign" and device == phone then device = "Otro" end
	orientation = value
	pending = transition()
end
function simulator:StopSimulationAsync()
	assert(device == phone or device == tablet)
	if mode == "restore" then error("Cannot restore") end
	stopped += 1
	device = "default"
	update()
end

local label = {
	Name = "Progreso", Visible = true, AbsoluteSize = vec(120, 40), AbsoluteRotation = 0,
	TextFits = true, AbsolutePosition = vec(16, 16),
	IsA = function(_, t) return t == "GuiObject" or t == "TextLabel" end,
}
local gui = {
	Name = "Mision", Enabled = true, ClipToDeviceSafeArea = false,
	IsA = function(_, t) return t == "ScreenGui" end,
	GetChildren = function() return {label} end,
}
local root = {GetChildren = function() return {gui} end}
local services = {
	StudioDeviceSimulatorService = simulator,
	RunService = {
		IsStudio = function() return mode ~= "live" end,
		IsRunning = function() return mode ~= "edit" end,
		IsClient = function() return mode ~= "server" end,
	},
	Players = {LocalPlayer = {FindFirstChildOfClass = function() return root end}},
	GuiService = {GetInsetArea = function()
		return { Min = vec(0, 0), Max = vec(width, height) }
	end},
	HttpService = {
		JSONEncode = function(_, v) return serde.encode("json", v) end,
		GenerateGUID = function(_, braces)
			assert(not braces)
			return "1e5b0000-1111-4111-8111-e04044444444"
		end,
	},
}
local out = {}
local env = {
	game = {GetService = function(_, name) return services[name] end},
	task = {wait = function()
		ticks += 1
		assert(ticks <= 100, "Simulation never settled")
		if pending > 0 then pending -= 1 end
		if pending == 0 then update() end
		if mode == "unstable" and device == phone then label.AbsolutePosition = vec(ticks, 16) end
		label.TextFits = if mode == "late" then width ~= 1024 else width ~= 390
	end},
	string = string, math = math, table = table, assert = assert, pcall = pcall,
	type = type, error = error, Vector2 = roblox.Vector2, Enum = enums,
	print = function(line)
		assert(api == "output")
		assert(device == "default", "Measurements leaked before restoring Studio")
		table.insert(out, line)
	end,
}
local run = luau.load(fs.readFile(source), {environment = env, injectGlobals = false})
local ok, result = pcall(run)
if mode == "ok" or mode == "late" or mode == "short" or mode == "devices" or mode == "probe" then
	assert(ok, result)
	local sweep = mode == "ok" or mode == "late" or mode == "short"
	assert(device == "default" and stopped == (if sweep then 1 else 0))
	assert(changed == (if mode == "ok" or mode == "late" then 2 elseif mode == "short" then 1 else 0))
	if api == "return" then
		assert(#out == 0 and type(result) == "string")
		print(result)
	else
		assert(#out > 0 and result == nil)
		for _, line in out do print(line) end
	end
	return
end
assert(not ok and #out == 0, "Partial data after failure: " .. mode)
if mode == "restore" then
	assert(device == tablet and stopped == 0 and string.find(tostring(result), "Sin resultados"))
elseif mode == "foreign" then
	assert(device == "Otro" and stopped == 0)
elseif mode == "partial" or mode == "unstable" or mode == "stuck" or mode == "refused" then
	assert(device == "default" and stopped == 1)
	if mode == "unstable" then assert(string.find(tostring(result), "estabiliz")) end
else
	assert(changed == 0 and stopped == 0)
	assert(device == (if mode == "active" then "Mi dispositivo" else "default"))
end
