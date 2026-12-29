-- A commit is a separate request. It solves and measures the scene again
-- before the first change, without yielding to a frame between the two.
if revision ~= expected then return failed("stale") end
if not run:IsEdit() or run:IsRunning() then return failed("editOnly") end
local history = game:GetService("ChangeHistoryService")
local started, recording = pcall(function()
	return history:TryBeginRecording(http:GenerateGUID(false), "Lunarc · Colocar modelo")
end)
if not started or not recording then return failed("history") end

local copy, attempted
local originals = {}
local function close(actual, expected)
	-- Compare the axes directly. A small rounding error in their lengths
	-- must not look like a rotation when testing a serialized CFrame.
	return (actual.Position - expected.Position).Magnitude <= 0.003
		and (actual.XVector - expected.XVector).Magnitude <= 0.0001
		and (actual.YVector - expected.YVector).Magnitude <= 0.0001
		and (actual.ZVector - expected.ZVector).Magnitude <= 0.0001
end
local function perform()
	local obj = context.root
	if request.copy then
		copy = assert(obj:Clone())
		copy.Name = request.copy
		obj = copy
	end
	if obj:IsA("BasePart") then originals[obj] = obj.CFrame end
	for _, child in obj:GetDescendants() do
		if child:IsA("BasePart") then originals[child] = child.CFrame end
	end
	attempted = true
	obj:PivotTo(context.desired)
	if copy then copy.Parent = context.root.Parent end
	assert(close(obj:GetPivot(), context.desired))
	local total = 0
	for part, original in originals do
		assert(close(part.CFrame, context.delta * original))
		total += 1
	end
	assert(total == result.parts)
end

local changed = pcall(perform)
if not changed then
	local restored = pcall(function()
		if copy then
			copy:Destroy()
		elseif attempted then
			context.root:PivotTo(context.initial)
			assert(close(context.root:GetPivot(), context.initial))
			for part, original in originals do assert(close(part.CFrame, original)) end
		end
	end)
	local cancelled = pcall(function()
		history:FinishRecording(recording, Enum.FinishRecordingOperation.Cancel)
	end)
	return failed(if restored and cancelled then "cancelled" else "uncertain")
end
local committed = pcall(function()
	history:FinishRecording(recording, Enum.FinishRecordingOperation.Commit)
end)
if not committed then return failed("uncertain") end
result.applied = true
result.history = "committed"
