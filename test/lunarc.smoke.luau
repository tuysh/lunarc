-- Execute ONLY the two test observers in a place built by the integration suite.
-- No Roblox connection. Messages, replication, players and time are simulated.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")
local file, mode = table.unpack(require("@lune/process").args)
local tree = roblox.deserializePlace(fs.readFile(file))
local scripts = {}
for _, item in tree:GetDescendants() do
	if item:GetAttribute("LunarcSmoke") ~= nil then
		assert(not scripts[item.ClassName] and not item.Disabled)
		scripts[item.ClassName] = item
	end
end
assert(scripts.Script.Parent.ClassName == "ServerScriptService")
assert(scripts.LocalScript.Parent.ClassName == "StarterPlayerScripts")
assert(scripts.LocalScript.Parent.Parent.ClassName == "StarterPlayer")
assert(not tree:FindFirstChildOfClass("ReplicatedFirst"))
assert(scripts.Script.Source == scripts.LocalScript.Source)

local function event()
	local signal = {}
	function signal:Connect(callback)
		assert(not self.send)
		self.send = callback
		return { Disconnect = function() self.send = nil end }
	end
	return signal
end
local function object(name, children)
	return { Name = name, GetChildren = function() return children or {} end }
end
local now, remote, timeout = 0, nil, nil
local serverLog, clientLog = event(), event()
local beacon = object("Linterna")
local lamp = object("TresMareas", if mode == "missing" then {} else { beacon })
local board = object("Bitacora")
local screen = object("Rumbo", if mode == "ambiguous" then { board, board } else { board })
local players = { PlayerAdded = event(), PlayerRemoving = event() }
local person = {
	Parent = players, FindFirstChildOfClass = function(_, name)
		assert(name == "PlayerGui")
		return object(name, { screen })
	end
}
players.LocalPlayer = person
function players:GetPlayers()
	return if mode == "two" then { person, {} } else { person }
end
local storage = {
	FindFirstChild = function() return nil end,
	WaitForChild = function(self, name)
		assert(name == remote.Name and self == remote.Parent)
		return remote
	end,
}
local function create(name)
	assert(name == "RemoteEvent")
	remote = {
		OnServerEvent = event(), OnClientEvent = event(),
		Destroy = function(self) self.Parent = nil end,
		IsA = function(_, kind) return kind == name end,
		FireServer = function(self, first, result)
			if mode == "drop" and result then return end
			if mode == "wrong" and result then first = "unknown" end
			self.OnServerEvent.send(person, first, result)
		end,
		FireClient = function(self, player, ticket)
			assert(player == person)
			self.OnClientEvent.send(ticket)
		end,
	}
	return remote
end
local function execute(class)
	local server = class == "Script"
	local services = {
		Players = players, ReplicatedStorage = storage, Workspace = object("Workspace", { lamp }),
		LogService = { MessageOut = if server then serverLog else clientLog },
		RunService = {
			IsStudio = function() return mode ~= "live" end,
			IsRunning = function() return mode ~= "edit" end,
			IsServer = function() return server end,
			IsClient = function() return not server end,
		},
		HttpService = { GenerateGUID = function() return "11111111-22AA-33BB-44CC-555555555555" end },
	}
	local environment = {
		game = {
			GetService = function(_, key) return services[key] end,
			FindFirstChildOfClass = function(_, key) return services[key] end,
			IsLoaded = function() return true end,
		},
		script = scripts[class], Instance = { new = create }, Enum = roblox.Enum,
		os = { clock = function() return now end }, math = math, type = type, string = string,
		print = function(value)
			assert(server)
			print("2026-01-10T11:11:11Z,1,ff0a,6 [FLog::Output] " .. value)
		end,
		task = {
			wait = function(dt)
				assert(not server and dt == 5)
				now += dt
				if mode == "fleeting" then players.PlayerAdded.send({}) end
				if mode == "left" then players.PlayerRemoving.send(person) end
				local channel = if mode == "server-error" then serverLog else clientLog
				local level = if mode == "server-error" or mode == "client-error" then "MessageError" else "MessageWarning"
				channel.send("Private text", roblox.Enum.MessageType[level])
			end,
			delay = function(seconds, cb) assert(seconds == 65) timeout = cb end,
		},
	}
	luau.load(scripts[class].Source, { environment = environment, injectGlobals = false, debugName = class })()
end
execute("Script")
if mode ~= "alone" and mode ~= "two" then execute("LocalScript") end
if mode == "live" or mode == "edit" then
	assert(not remote and not timeout)
else
	if mode == "two" then assert(not timeout) else timeout() end
	assert(not remote.Parent)
end
assert(not serverLog.send and not clientLog.send)
assert(not players.PlayerAdded.send and not players.PlayerRemoving.send)
