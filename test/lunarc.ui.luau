-- Execute the exact generated read-only probe against fixtures in Core UI coordinates.
-- These numbers are synthetic, not a layout engine or a recording of a Roblox client.
local fs = require("@lune/fs")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local luau = require("@lune/luau")
local source, mode = table.unpack(require("@lune/process").args)
local new = roblox.Vector2.new
local enums = roblox.Enum
local function box(x, y, right, bottom)
	return {Min = new(x, y), Max = new(right, bottom)}
end
local function node(class, name, x, children)
	local data = {
		Name = name, Active = true, Interactable = true, Visible = true, Enabled = true,
		TextFits = true, ClipsDescendants = false, ClipToDeviceSafeArea = true,
		ScreenInsets = enums.ScreenInsets.CoreUISafeInsets,
		AbsolutePosition = new(x, 9), AbsoluteRotation = 0, AbsoluteSize = new(80, 46),
		GetChildren = function() return children or {} end,
		IsA = function(_, wanted)
			return wanted == class or (wanted == "GuiObject" and class ~= "ScreenGui")
				or (wanted == "GuiButton" and class == "TextButton")
		end,
	}
	return setmetatable(data, { __index = function(_, key)
		if key == "Text" or key == "ContentText" or key == "PlaceholderText" then
			error("PRIVATE_NEVER_READ")
		end
		error("Unexpected property " .. key)
	end })
end
local first = node("TextButton", "Comprar", 20)
local second = node("TextButton", "Salir", 120)
local count = node("TextLabel", "Puntos", 218)
local targets = {first, second, count}
local frame = node(if mode == "list" then "ScrollingFrame" else "Frame", "Tienda", 0, targets)
frame.AbsoluteSize = new(733, 100)
local panel = node("ScreenGui", "Mercado", 0, {frame})
local gui = node("PlayerGui", "PlayerGui", 0, {panel})
local full = box(-59, -58, 792, 334)
local device = box(0, -58, 733, 313)
local safe = box(0, 0, 733, 313)
if mode == "desktop" then
	full = box(0, -58, 1920, 1022)
	device, safe = full, box(0, 0, 1920, 1022)
elseif mode == "over" then
	first.AbsolutePosition = new(665, 9)
elseif mode == "off" then
	panel.ScreenInsets = enums.ScreenInsets.None
	first.AbsolutePosition = new(-17, 9)
elseif mode == "disabled" then
	first.Interactable = false
	second.Active = false
	count.TextFits = false
elseif mode == "collision" then
	second.AbsolutePosition = new(97, 10)
elseif mode == "clip" or mode == "list" then
	frame.ClipsDescendants = true
	frame.AbsoluteSize = new(285, 90)
	frame.AbsoluteWindowSize = new(270, 90)
	frame.VerticalScrollBarPosition = enums.VerticalScrollBarPosition.Left
elseif mode == "rotated" then
	frame.AbsoluteRotation = 9
elseif mode == "hidden" then
	frame.Visible = false
elseif mode == "ambiguous" then
	table.insert(targets, first)
elseif mode == "missing" then
	table.remove(targets, 1)
end
local insets = enums.ScreenInsets
local services = {
	RunService = {
		IsStudio = function() return mode ~= "live" end,
		IsRunning = function() return mode ~= "edit" end,
		IsClient = function() return mode ~= "server" end,
	},
	Players = {
		LocalPlayer = {FindFirstChildOfClass = function(_, name)
			assert(name == "PlayerGui")
			return gui
		end},
	},
	GuiService = {GetInsetArea = function(_, area)
		if area == insets.CoreUISafeInsets then return safe end
		if area == insets.DeviceSafeInsets then return device end
		assert(area == insets.None)
		return full
	end},
	HttpService = {JSONEncode = function(_, v) return serde.encode("json", v) end},
}
local emitted = false
local env = {
	game = {GetService = function(_, key) return services[key] end},
	string = string, math = math, assert = assert, Vector2 = roblox.Vector2, Enum = enums,
	print = function(line)
		assert(not emitted)
		emitted = true
		print("2026-01-10T11:11:11Z,1,ff0a,6 [FLog::Output] [Client] " .. line)
	end,
}
local observe = luau.load(fs.readFile(source), {environment = env, injectGlobals = false})
local ok, reason = pcall(observe)
if mode == "server" or mode == "edit" or mode == "live" then
	assert(not ok and not emitted and string.find(tostring(reason), "Play de Studio"))
else
	assert(ok, reason)
	assert(emitted)
end
