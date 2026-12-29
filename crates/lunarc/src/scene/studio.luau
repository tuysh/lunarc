-- LunarcScene1. Only the explicitly selected Edit data model is eligible.
local run = game:GetService("RunService")
local http = game:GetService("HttpService")
local world = game:GetService("Workspace")
local request = __REQUEST__
local expected = __EXPECTED__
local V3, CF, live = Vector3, CFrame, true

local function reply(report)
	report.protocol = "LunarcScene1"
	return __REPLY__
end

local function failed(reason)
	return reply({ok = false, action = request.action, applied = false, reason = reason})
end

if not run:IsStudio() or not run:IsEdit() or run:IsRunning() then return failed("editOnly") end
local function solve()
	-- LUNARC_SCENE
end

local ok, result, context = pcall(solve)
if not ok then
	return failed(string.match(tostring(result), "^LunarcScene/(%w+)$") or "studioError")
end
if request.action == "list" or not result.ok then return reply(result) end

-- Hash the resolved geometry locally. Neither instance IDs nor this
-- inventory are returned. Use fixed-width floats and length-prefixed text.
local function snapshot()
	local bytes = {}
	local function text(s)
		table.insert(bytes, string.pack("<s4", s))
	end
	local function frame(cf)
		table.insert(bytes, string.pack("<ffffffffffff", cf:GetComponents()))
	end
	local function identity(obj)
		text(obj:GetDebugId(32))
		text(obj.ClassName)
		text(obj.Name)
	end
	text(tostring(game.PlaceId))
	text(tostring(game.GameId))
	identity(world)
	for _, root in context.roots do
		identity(root)
		frame(context.poses[root])
	end
	frame(context.desired)
	for _,site in context.sites do
		text(site.name or "")
		frame(site.delta)
	end
	for _, item in context.objects do
		local obj = item.obj
		if context.moving[obj] or obj:IsA("BasePart") and not obj:IsA("Terrain")
			or obj:IsA("Model") or obj:IsA("Attachment") then
			identity(obj)
			text(item.path)
			if obj:IsA("BasePart") then
				frame(obj.CFrame)
				frame(obj.PivotOffset)
				table.insert(bytes, string.pack("<ffffBB", obj.Size.X,obj.Size.Y,obj.Size.Z,obj.Transparency,
					if obj.CanCollide then 1 else 0, if obj.Locked then 1 else 0))
			elseif obj:IsA("Model") then
				frame(obj:GetPivot())
				text(if obj.PrimaryPart then obj.PrimaryPart:GetDebugId(32) else "")
			elseif obj:IsA("Attachment") then
				frame(obj.CFrame)
			end
		end
	end
	local digest = game:GetService("EncodingService"):ComputeStringHash(table.concat(bytes), Enum.HashAlgorithm.Sha256)
	assert(#digest == 32)
	return (string.gsub(digest, ".", function(byte) return string.format("%02x", string.byte(byte)) end))
end

local measured, revision = pcall(snapshot)
if not measured then
	if expected then return failed("noRevision") end
	result.editable = false
	result.warning = "noRevision"
	return reply(result)
end
result.revision = revision
result.editable = true
-- LUNARC_COMMIT
return reply(result)
