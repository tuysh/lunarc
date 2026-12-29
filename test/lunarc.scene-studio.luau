--!nocheck
-- Load the exact Studio command with a closed set of globals. Lune supplies
-- the instance tree, references, CFrames and file format. Model the Studio
-- security, Edit, history and PivotTo APIs that are absent from Lune.
local fs = require("@lune/fs")
local serde = require("@lune/serde")
local luau = require("@lune/luau")
local r = require("@lune/roblox")
local env = require("@lune/process").env
local scene = r.deserializePlace(fs.readFile(env.STUDIO_PLACE))
local world = scene:GetService("Workspace")
local source = fs.readFile(env.STUDIO_QUERY)
local mode = env.STUDIO_MODE
local editing = string.find(source, "TryBeginRecording", 1, true) ~= nil
local trace, identifiers = {}, {}
-- Every mock tool call deserializes the place again. Make Lune's process-local
-- GetDebugId values stable for this window just as they are across calls in Edit.
identifiers[world:GetDebugId(32)] = "Workspace"
for n, obj in world:GetDescendants() do identifiers[obj:GetDebugId(32)] = "id-" .. n end
if mode == "changed" and editing then
	local support = world:FindFirstChild("Plaza")
	support.Size += r.Vector3.new(0.5, 0, 0)
end

local strings = table.clone(string)
function strings.pack(format, value, ...)
	if format == "<s4" and identifiers[value] then
		assert(mode ~= "no-id")
		return string.pack(format, identifiers[value])
	end
	return string.pack(format, value, ...)
end
local function pivot(obj)
	local part = if obj:IsA("BasePart") then obj else obj.PrimaryPart
	return if part then part.CFrame * part.PivotOffset else obj.WorldPivotData
end
r.implementMethod("PVInstance", "GetPivot", pivot)
r.implementMethod("PVInstance", "PivotTo", function(obj, target)
	table.insert(trace,"PivotTo")
	local delta = target * pivot(obj):Inverse()
	if obj:IsA("Model") and not obj.PrimaryPart then obj.WorldPivotData = target end
	if obj:IsA("BasePart") then obj.CFrame = delta * obj.CFrame end
	for _, part in obj:GetDescendants() do
		if part:IsA("BasePart") then part.CFrame = delta * part.CFrame end
	end
	if mode == "pivot-failure" and #trace == 2 then error("simulated failure during a move") end
	if mode == "second-failure" and #trace == 3 then error("second group failed") end
end)

local services = {
	Workspace = world,
	RunService = {
		IsStudio = function() return mode ~= "outside" end,
		IsEdit = function() return mode ~= "paused" end,
		IsRunning = function() return mode == "run" end,
	},
	HttpService = {
		GenerateGUID = function() return "sample" end,
		JSONDecode = function(_, text) return serde.decode("json", text) end,
		JSONEncode = function(_, obj) return serde.encode("json", obj) end,
	},
	EncodingService = {
		ComputeStringHash = function(_, text, algorithm)
			return (serde.hash(algorithm, text):gsub("%x%x", function(hex) return string.char(tonumber(hex, 16)) end))
		end,
	},
	ChangeHistoryService = {
		TryBeginRecording = function()
			table.insert(trace,"Begin")
			if mode == "no-history" then return nil end
			return "recording"
		end,
		FinishRecording = function(_, recording, kind)
			assert(recording == "recording")
			table.insert(trace,kind)
			if mode == "failed-commit" then error("unconfirmed state") end
		end,
	},
}
local globals = {
	game = {PlaceId = 42, GameId = 11, GetService = function(_, name) return assert(services[name]) end},
	Enum = {HashAlgorithm = {Sha256 = "sha256"}, FinishRecordingOperation = {Commit = "Commit", Cancel = "Cancel"}},
	Vector3 = r.Vector3, CFrame = r.CFrame, assert = assert, error = error,
	pcall = function(...)
		local result = table.pack(pcall(...))
		if not result[1] then fs.writeFile(env.STUDIO_FAILURE, tostring(result[2])) end
		return table.unpack(result,1,result.n)
	end,
	tostring = tostring, string = strings, table = table, utf8 = utf8, math = math,
}
local verifyPanel
if env.STUDIO_PLUGIN == "test" then
	verifyPanel = require("./lunarc.scene-panel")(globals, services, trace)
end
local execute = luau.load(source, {environment = globals, injectGlobals = false, debugName = "LunarcScene"})
local initialCount = #world:GetDescendants()
local answer = execute()
if trace[#trace] == "Cancel" then assert(#world:GetDescendants() == initialCount, "partial row left in Workspace") end
if verifyPanel then
	verifyPanel()
	return
end
if trace[#trace] == "Commit" and mode ~= "failed-commit" then
	fs.writeFile(env.STUDIO_PLACE, r.serializePlace(scene, true))
end
fs.writeFile(env.STUDIO_TRACE, if #trace > 0 then serde.encode("json", trace) else "[]")
print(answer)
