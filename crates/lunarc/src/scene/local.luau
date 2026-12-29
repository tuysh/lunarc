local fs = require("@lune/fs")
local r = require("@lune/roblox")
local serde = require("@lune/serde")
local game = r.deserializePlace(fs.readFile("original"))
local world = assert(game:FindFirstChildOfClass("Workspace"))
local request = serde.decode("json", fs.readFile("request.json"))
local V3, CF, live = r.Vector3, r.CFrame, false
local function solve()
	-- LUNARC_SCENE
end

local ok, report, context = pcall(solve)
if not ok then
	local reason = string.match(tostring(report), "^LunarcScene/(%w+)$")
	if not reason then error(report) end
	report = {action = request.action, ok = false, reason = reason}
end
fs.writeFile("report.json", serde.encode("json", report))

-- Return a short list of property replacements, not a new serialization of
-- the game. Rust applies those to the XML, including internal references.
if ok and report.ok and request.edits then
	local changes = {}
	for obj in context.moving do
		local entry = context.byObject[obj]
		local edit = {slot = entry.serial, class = obj.ClassName, root = context.poses[obj] ~= nil}
		local cf
		if obj:IsA("BasePart") then
			cf = obj.CFrame
		elseif obj:IsA("Model") and not obj.PrimaryPart then
			local found, saved = pcall(function() return obj.WorldPivotData end)
			if found then cf = saved end
			if not cf then
				local hasWorld, worldPivot = pcall(function() return obj.WorldPivot end)
				if hasWorld then cf = worldPivot end
			end
			if context.poses[obj] then cf = context.poses[obj] end
		end
		if cf then edit.frame = {(context.delta * cf):GetComponents()} end
		table.insert(changes, edit)
	end
	table.sort(changes, function(a,b) return a.slot < b.slot end)
	fs.writeFile("edits.json", serde.encode("json", changes))
end
