-- Run inside a private staging directory. Deserialize place data, never its scripts.
local fs = require("@lune/fs")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")
local settings = serde.decode("json", fs.readFile("settings.json"))
local game = roblox.deserializePlace(fs.readFile("original"))
local source = fs.readFile("observer.luau")
local name = "LunarcSmoke_" .. settings.id
for _, child in game:GetDescendants() do
	if child:GetAttribute("LunarcSmoke") ~= nil or child.Name == name then error("Nested smoke test") end
end

local function install(service, class, expected)
	local observer = roblox.Instance.new(class)
	observer.Name = name
	observer.Source = source
	observer.Disabled = false
	observer:SetAttribute("LunarcSmoke", settings.id)
	observer:SetAttribute("Seconds", settings.seconds)
	observer:SetAttribute("Expected", expected)
	observer.Parent = game:GetService(service)
end

install("ServerScriptService", "Script", settings.server)
install("ReplicatedFirst", "LocalScript", settings.client)
local data = roblox.serializePlace(game, settings.xml)
local copy = roblox.deserializePlace(data)

-- Check structure and every packaged script including both observers after the round trip.
local function verify(a, b)
	local before = a:GetChildren()
	local after = b:GetChildren()
	assert(#before == #after)
	for i, child in before do
		local rebuilt = after[i]
		assert(child.ClassName == rebuilt.ClassName and child.Name == rebuilt.Name)
		if child:IsA("LuaSourceContainer") then
			assert(child.Source == rebuilt.Source)
			if child:IsA("BaseScript") then assert(child.Disabled == rebuilt.Disabled) end
			if child.Name == name then
				for _, attr in { "LunarcSmoke", "Seconds", "Expected" } do
					assert(child:GetAttribute(attr) == rebuilt:GetAttribute(attr))
				end
			end
		end
		verify(child, rebuilt)
	end
end
verify(game, copy)
fs.writeFile("trial", data)
