-- Studio Play Solo only. Never execute project code here or persist test state.
local run = game:GetService("RunService")
if not run:IsStudio() or not run:IsRunning() then return end
-- LocalScript derives from Script, so IsA("Script") matches both observers.
local server = script.ClassName == "Script"
if server and not run:IsServer() or not server and not run:IsClient() then return end

local errors = false
local listening = game:GetService("LogService").MessageOut:Connect(function(_, level)
	if level == Enum.MessageType.MessageError then errors = true end
end)
local players = game:GetService("Players")
local storage = game:GetService("ReplicatedStorage")
local id = script:GetAttribute("LunarcSmoke")
local seconds = script:GetAttribute("Seconds")
local path = script:GetAttribute("Expected")
local channel = "LunarcSmoke_" .. id

local function observe()
	if errors then return "error" end
	if path == "" then return "ok" end
	local parts = string.split(path, "/")
	local root = parts[1]
	local node
	if root == "PlayerGui" then
		node = players.LocalPlayer and players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
	else
		node = game:FindFirstChildOfClass(root)
	end
	if not node then return "missing" end
	for index = 2, #parts do
		local nextNode
		for _, child in node:GetChildren() do
			if child.Name == parts[index] then
				if nextNode then return "ambiguous" end
				nextNode = child
			end
		end
		if not nextNode then return "missing" end
		node = nextNode
	end
	return "ok"
end

if not server then
	local limit = os.clock() + 60
	while not game:IsLoaded() or not players.LocalPlayer do
		if os.clock() >= limit then listening:Disconnect() return end
		task.wait(0.1)
	end
	local remote = storage:WaitForChild(channel, math.max(0.1, limit - os.clock()))
	if not remote or not remote:IsA("RemoteEvent") then listening:Disconnect() return end
	local ticket
	local connection = remote.OnClientEvent:Connect(function(token)
		if type(token) == "string" then ticket = token end
	end)
	remote:FireServer("ready")
	while not ticket and os.clock() < limit do task.wait(0.05) end
	connection:Disconnect()
	if ticket then
		task.wait(seconds)
		if remote.Parent == storage then remote:FireServer(ticket, observe()) end
	end
	listening:Disconnect()
	return
end

local guid = game:GetService("HttpService"):GenerateGUID(false):lower():gsub("-", "")
local prefix = "LunarcSmoke1/" .. id .. "/" .. guid .. "/"
print(prefix .. "start")
if storage:FindFirstChild(channel) then
	listening:Disconnect()
	print(prefix .. "conflict")
	return
end
local remote = Instance.new("RemoteEvent")
remote.Name = channel
local participant, started
local joined, leaving
local done = false
local function finish(state)
	if done then return end
	done = true
	if joined then joined:Disconnect() end
	if leaving then leaving:Disconnect() end
	listening:Disconnect()
	remote:Destroy()
	print(prefix .. state)
end
local initial = players:GetPlayers()
if #initial > 1 then finish("conflict") return end
local sole = initial[1]
joined = players.PlayerAdded:Connect(function(player)
	if sole and sole ~= player then finish("conflict") else sole = player end
end)
leaving = players.PlayerRemoving:Connect(function() finish("conflict") end)
remote.OnServerEvent:Connect(function(player, token, result)
	if done then return end
	if #players:GetPlayers() ~= 1 or (sole and player ~= sole) then finish("conflict") return end
	sole = player
	if not participant and token == "ready" then
		participant = player
		started = os.clock()
		print(prefix .. "ready")
		remote:FireClient(player, guid)
	elseif player ~= participant or token ~= guid then
		finish("conflict")
	elseif result ~= "ok" and result ~= "missing" and result ~= "error" and result ~= "ambiguous" then
		finish("conflict")
	else
		-- Do not shorten the observation interval even with different client and server clocks.
		local remaining = seconds - (os.clock() - started)
		if remaining > 0 then task.wait(remaining) end
		if player.Parent ~= players or #players:GetPlayers() ~= 1 then
			finish("conflict")
		else
			finish("result/" .. observe() .. "/" .. result)
		end
	end
end)
remote.Parent = storage
task.delay(60 + seconds, function() finish("timeout") end)
