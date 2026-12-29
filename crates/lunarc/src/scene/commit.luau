-- A commit is a separate request. It solves and measures the scene again
-- before the first change, without yielding to a frame between the two.
if revision ~= expected then return failed("stale") end
if not run:IsEdit() or run:IsRunning() then return failed("editOnly") end
local history = game:GetService("ChangeHistoryService")
local started, recording = pcall(function()
	return history:TryBeginRecording(http:GenerateGUID(false), "Lunarc · Colocar modelo")
end)
if not started or not recording then return failed("history") end

local changes, originals = {}, {}
local function close(actual, expected)
	-- Compare the axes directly. A small rounding error in their lengths
	-- must not look like a rotation when testing a serialized CFrame.
	return (actual.Position - expected.Position).Magnitude <= 0.003
		and (actual.XVector - expected.XVector).Magnitude <= 0.0001
		and (actual.YVector - expected.YVector).Magnitude <= 0.0001
		and (actual.ZVector - expected.ZVector).Magnitude <= 0.0001
end
local function perform()
	-- Clone every member of the row before attaching any of them to the
	-- world. A single cancelled recording removes all of these instances.
	local function remember(obj, delta)
		if obj:IsA("BasePart") then originals[obj] = {frame=obj.CFrame, delta=delta} end
	end
	for _,site in context.sites do
		for _, root in context.roots do
			local obj = if request.copy then assert(root:Clone()) else root
			local initial = context.poses[root]
			local change = {obj = obj, root = root, initial = initial, desired = site.delta * initial, attempted = false}
			table.insert(changes, change)
			if request.copy then obj.Name = site.name end
			remember(obj,site.delta)
			for _, child in obj:GetDescendants() do remember(child,site.delta) end
		end
	end
	for _, change in changes do
		change.attempted = true
		change.obj:PivotTo(change.desired)
		if request.copy then change.obj.Parent = change.root.Parent end
	end
	for _, change in changes do
		assert(close(change.obj:GetPivot(), change.desired))
		assert(change.obj.Parent == change.root.Parent)
	end
	local total = 0
	for part, original in originals do
		assert(close(part.CFrame, original.delta * original.frame))
		total += 1
	end
	assert(total == result.parts)
end

local changed = pcall(perform)
if not changed then
	local restored = true
	for i = #changes, 1, -1 do
		local item = changes[i]
		local undone = pcall(function()
			if request.copy then
				item.obj:Destroy()
			elseif item.attempted then
				item.obj:PivotTo(item.initial)
				assert(close(item.obj:GetPivot(), item.initial))
			end
		end)
		restored = undone and restored
	end
	if not request.copy then
		restored = pcall(function()
			for part, original in originals do assert(close(part.CFrame, original.frame)) end
		end) and restored
	end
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
