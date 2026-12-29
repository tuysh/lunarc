-- Executed with the same inputs by Lune and by the Studio command.
-- Never evaluate a name, attribute, StringValue or Source as code.
local function reject(reason)
	error("LunarcScene/" .. reason, 0)
end

local function usable(value)
	return #value > 0 and #value <= 512 and not string.find(value, "%c") and utf8.len(value) ~= nil
end

local function escape(name)
	return (string.gsub(string.gsub(string.gsub(name, "~", "~0"), "/", "~1"), "#", "~2"))
end

local function isPart(obj)
	return obj:IsA("BasePart") and not obj:IsA("Terrain")
end

local function movable(obj)
	return isPart(obj) or obj:IsA("Model")
end

local function block(obj)
	return (obj.ClassName == "Part" and obj.Shape.Name == "Block")
		or obj.ClassName == "SpawnLocation" or obj.ClassName == "Seat"
end

-- Paths are relative to Workspace. Suffixes appear only on repeated sibling
-- names, and are resolved again on every operation. Never FindFirstChild().
local byPath, byObject, objects, solids, ambiguous = {}, {}, {}, {}, {}
local function index(parent, prefix, depth)
	if depth > 96 then reject("tooDeep") end
	local children = parent:GetChildren()
	if #objects + #children > 100000 then reject("tooLarge") end
	local counts, seen = {}, {}
	for _, child in children do
		counts[child.Name] = (counts[child.Name] or 0) + 1
	end
	for ordinal, child in children do
		local name = child.Name
		local path = prefix .. escape(name)
		if counts[name] > 1 then
			ambiguous[path] = true
			seen[name] = (seen[name] or 0) + 1
			path ..= "#" .. seen[name]
		end
		-- Empty names are not selectable. Still include any physical
		-- descendants when checking clearance.
		local addressable = usable(path) and usable(name) and (parent == world or byObject[parent].addressable)
		local entry = {obj = child, path = path, index = ordinal, serial = #objects + 1, addressable = addressable}
		if #objects >= 100000 or #path > 4096 then reject("tooLarge") end
		table.insert(objects, entry)
		byObject[child] = entry
		if addressable then byPath[path] = child end
		if isPart(child) then
			table.insert(solids, child)
			if #solids > 30000 then reject("tooLarge") end
		end
		index(child, path .. "/", depth + 1)
	end
end
index(world, "", 1)

local function pathOf(obj)
	local entry = byObject[obj]
	if not entry or not entry.addressable then return "?" end
	return entry.path
end

-- Recognize the script-free layout produced by model map, including older
-- bundles. These pairs are only a warning. They never authorize a second edit.
local partners = {}
local visual, physical = byPath.Maqueta, byPath.Colisiones
if visual and physical and visual:IsA("Model") and physical:IsA("Model") then
	for _, area in physical:GetChildren() do
		local group = byPath["Maqueta/" .. escape(area.Name)]
		if group and group:IsA("Model") and area:IsA("Model")
			and byPath["Colisiones/" .. escape(area.Name)] == area then
			for _, part in area:GetChildren() do
				if isPart(part) and (string.match(part.Name,"^COL_") or string.match(part.Name,"^SPAWN_")) then
					partners[group], partners[area] = area, group
					partners[visual], partners[physical] = physical, visual
					break
				end
			end
		end
	end
end

local function pair(obj)
	while obj and obj ~= world do
		if partners[obj] then return obj, partners[obj] end
		if obj.Parent == visual or obj.Parent == physical then break end
		obj = obj.Parent
	end
	return nil, nil
end

local function selectPath(path)
	if ambiguous[path] then reject("ambiguous") end
	local obj = byPath[path]
	if not obj then reject("notFound") end
	return obj
end

local function xyz(p)
	return {p.X, p.Y, p.Z}
end

local function attachment(obj)
	if not obj:IsA("Attachment") or obj:IsA("Bone") or not isPart(obj.Parent) then
		reject("attachment")
	end
	return obj.Parent.CFrame * obj.CFrame
end

local function finite(v)
	return v == v and math.abs(v) < 10000000
end

local function validFrame(cf)
	for _, value in {cf:GetComponents()} do
		if not finite(value) then reject("invalidTransform") end
	end
	local x, y, z = cf.XVector, cf.YVector, cf.ZVector
	if math.abs(x.Magnitude - 1) > 0.001 or math.abs(y.Magnitude - 1) > 0.001
		or math.abs(z.Magnitude - 1) > 0.001 or (x:Cross(y) - z).Magnitude > 0.001 then
		reject("invalidTransform")
	end
	return cf
end

local function treeParts(root)
	local parts = {}
	if isPart(root) then table.insert(parts, root) end
	for _, obj in root:GetDescendants() do
		if isPart(obj) then table.insert(parts, obj) end
	end
	if #parts == 0 then reject("empty") end
	return parts
end

local function radius(axes, half, n)
	return math.abs(axes[1]:Dot(n)) * half.X + math.abs(axes[2]:Dot(n)) * half.Y
		+ math.abs(axes[3]:Dot(n)) * half.Z
end

local function interval(parts, delta, n)
	local lo, hi = math.huge, -math.huge
	for _, part in parts do
		local cf = delta * part.CFrame
		local center = n:Dot(cf.Position)
		local r = radius({cf.XVector, cf.YVector, cf.ZVector}, part.Size * 0.5, n)
		lo, hi = math.min(lo, center - r), math.max(hi, center + r)
	end
	return lo, hi
end

local function midpoint(parts, delta)
	local ax, bx = interval(parts, delta, V3.new(1, 0, 0))
	local ay, by = interval(parts, delta, V3.new(0, 1, 0))
	local az, bz = interval(parts, delta, V3.new(0, 0, 1))
	return V3.new(ax + bx, ay + by, az + bz) / 2, V3.new(bx - ax, by - ay, bz - az)
end

local identity = CF.new()
local function pivot(obj, parts)
	if live then return validFrame(obj:GetPivot()) end
	local primary = if isPart(obj) then obj else obj.PrimaryPart
	if primary then
		if obj ~= primary and not primary:IsDescendantOf(obj) then reject("externalLink") end
		return validFrame(primary.CFrame * primary.PivotOffset)
	end
	local ok, value = pcall(function() return obj.WorldPivotData end)
	if ok and value then return validFrame(value) end
	local found, cf = pcall(function() return obj.WorldPivot end)
	if found and cf then return validFrame(cf) end
	local center = midpoint(parts, identity)
	return CF.new(center)
end

local function centerOf(obj)
	if obj:IsA("Attachment") then return attachment(obj).Position end
	if not movable(obj) then reject("target") end
	local center = midpoint(treeParts(obj), identity)
	return center
end

local function browse()
	local root = if request.under then selectPath(request.under) else world
	local needle = if request.find then string.lower(request.find) else nil
	local items, count = {}, 0
	for _, entry in objects do
		local obj = entry.obj
		local matched = if needle then (root == world or obj:IsDescendantOf(root))
			and string.find(string.lower(obj.Name), needle, 1, true) else obj.Parent == root
		if matched and entry.addressable and (movable(obj) or obj:IsA("Attachment") or obj:IsA("Folder")) then
			count += 1
			if count > request.offset and #items < request.limit then
				local row = {path = entry.path, class = obj.ClassName}
				local group, partner = pair(obj)
				if group then
					row.group = pathOf(group)
					row.pairedWith = pathOf(partner)
				end
				if isPart(obj) then row.support = block(obj) end
				if movable(obj) then
					local all = obj:GetDescendants()
					local parts = if isPart(obj) then {obj} else {}
					for _, child in all do
						if isPart(child) then table.insert(parts, child) end
					end
					row.parts = #parts
					if #parts > 0 then
						local center, size = midpoint(parts, identity)
						row.center, row.size = xyz(center), xyz(size)
					end
				elseif obj.ClassName == "Attachment" and isPart(obj.Parent) then
					row.center = xyz(attachment(obj).Position)
				end
				table.insert(items, row)
			end
		end
	end
	return {ok = true, action = "list", count = count, items = items}
end
if request.action == "list" then return browse() end
