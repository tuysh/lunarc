-- Only for places built from the tutorial fixtures in this suite.
-- Run the packed scripts with simulated contact and attribute events, without Studio.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")

local function signal()
	local s = {}
	function s:Connect(callback)
		self.fire = callback
	end
	return s
end

local function player()
	local changed = signal()
	return {
		GetAttribute = function(self, name) return self[name] end,
		SetAttribute = function(self, name, value)
			self[name] = value
			if changed.fire then changed.fire() end
		end,
		GetAttributeChangedSignal = function() return changed end,
		WaitForChild = function(_, name) return name end,
	}
end

local first, second = player(), player()
local objects = {}
local world = {}
local services = {
	Workspace = world,
	ReplicatedStorage = {
		WaitForChild = function()
			return { WaitForChild = function(_, name) return name end }
		end,
	},
	Players = {
		LocalPlayer = first,
		GetPlayerFromCharacter = function(_, character) return character.owner end,
	},
}
local environment = {
	type = type,
	game = { GetService = function(_, name) return services[name] end },
	workspace = world,
	Instance = {
		new = function(class)
			local obj = { ClassName = class, Touched = signal() }
			table.insert(objects, obj)
			return obj
		end,
	},
}
for _, key in { "Color3", "Enum", "UDim", "UDim2", "Vector2", "Vector3" } do
	environment[key] = roblox[key]
end
local sources = {}
local place = roblox.deserializePlace(fs.readFile("dist/main.rbxlx"))
for _, item in place:GetDescendants() do
	if item.Name == "config" or item.Name == "main" then
		sources[item.ClassName] = item.Source
	end
end
local function execute(class)
	return luau.load(sources[class], { environment = environment, injectGlobals = false, debugName = class })()
end
local config = execute("ModuleScript")
environment.require = function(name)
	if name == "RuntimeLib" then
		return { import = function(_, _, folder, module)
			assert(folder == "Shared" and module == "config")
			return config
		end }
	end
	assert(name == "config")
	return config
end
execute("Script")
execute("LocalScript")

local islands, hint = {}, nil
for _, object in objects do
	if object.Parent == world then
		assert(object.Anchored)
		table.insert(islands, object)
	elseif object.ClassName == "TextLabel" and object.Parent.ClassName == "ScreenGui" then
		hint = object
	end
end
assert(#islands == 3 and islands[1].ClassName == "SpawnLocation")
for i = 2, 3 do
	local distance = islands[i-1].Position.Z - islands[i].Position.Z
	assert(distance == config.gap + islands[i].Size.Z)
end
local function touch(island, owner)
	islands[island].Touched.fire({ Parent = { owner = owner, IsA = function(_, name) return name == "Model" end } })
end
assert(hint.Name == "Progreso" and hint.Parent.Name == "Mision")
assert(string.find(hint.Text, "0 / 2"))
touch(1, first)
touch(3, first)
touch(2, nil)
assert(first.Saltos == 0)
touch(2, first)
touch(2, first)
assert(first.Saltos == 1 and string.find(hint.Text, "1 / 2"))
touch(3, second)
assert(second.Saltos == 0)
touch(3, first)
assert(first.Saltos == 2 and string.find(hint.Text, "2 / 2"))
touch(1, first)
assert(first.Saltos == 0 and string.find(hint.Text, "0 / 2"))
place:Destroy()
