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

local function install(container, class, expected)
	local observer = roblox.Instance.new(class)
	observer.Name = name
	observer.Source = source
	observer.Disabled = false
	observer:SetAttribute("LunarcSmoke", settings.id)
	observer:SetAttribute("Seconds", settings.seconds)
	observer:SetAttribute("Expected", expected)
	observer.Parent = container
	return observer
end

-- Populating an empty ReplicatedFirst removes the default loading screen early.
-- StarterPlayerScripts runs once per player and leaves the loading policy alone.
local starter = game:GetService("StarterPlayer")
local clients = starter:FindFirstChildOfClass("StarterPlayerScripts")
if not clients then
	clients = roblox.Instance.new("StarterPlayerScripts")
	clients.Parent = starter
end
local server = install(game:GetService("ServerScriptService"), "Script", settings.server)
local client = install(clients, "LocalScript", settings.client)
if settings.xml and not fs.isFile("trial") then
	-- Serialize only the new scripts. Unrecognized terrain data and other
	-- properties in the original XML must never pass through an encoder.
	local function export(observer, key)
		local xml = roblox.serializeModel({ observer }, true)
		local item = assert(xml:match("^<roblox[^>]*>%s*(<Item .*</Item>)%s*</roblox>%s*$"))
		local ref = name .. "_" .. key
		local replaced, n = item:gsub('referent="[^"]*"', 'referent="' .. ref .. '"', 1)
		assert(n == 1)
		fs.writeFile(key .. ".xml", replaced)
	end
	export(server, "server")
	export(client, "client")
	return
end
local data = if settings.xml then fs.readFile("trial") else roblox.serializePlace(game, false)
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
if not settings.xml then fs.writeFile("trial", data) end
