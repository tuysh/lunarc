-- A candidate is one rigid transform of the entire hierarchy. Use oriented
-- boxes per part. Empty space in an arch or between table legs stays empty.
local tolerance = 0.001
local function box(part, delta)
	local cf = if delta then delta * part.CFrame else part.CFrame
	validFrame(cf)
	local axes = {cf.XVector, cf.YVector, cf.ZVector}
	local half = part.Size * 0.5
	if not finite(half.X) or not finite(half.Y) or not finite(half.Z) or math.min(half.X,half.Y,half.Z) <= 0 then
		reject("invalidTransform")
	end
	local span = V3.new(radius(axes, half, V3.new(1,0,0)), radius(axes, half, V3.new(0,1,0)), radius(axes, half, V3.new(0,0,1)))
	return {part = part, cf = cf, axes = axes, half = half, lo = cf.Position - span, hi = cf.Position + span}
end

local function separate(a, b, diff, axis)
	local length = axis.Magnitude
	if length < 0.00001 then return false end
	return math.abs(diff:Dot(axis)) + tolerance * length >= radius(a.axes,a.half,axis) + radius(b.axes,b.half,axis)
end

local function overlaps(a, b)
	if a.lo.X >= b.hi.X or a.lo.Y >= b.hi.Y or a.lo.Z >= b.hi.Z
		or b.lo.X >= a.hi.X or b.lo.Y >= a.hi.Y or b.lo.Z >= a.hi.Z then return false end
	local diff = a.cf.Position - b.cf.Position
	for _, axis in a.axes do if separate(a, b, diff, axis) then return false end end
	for _, axis in b.axes do if separate(a, b, diff, axis) then return false end end
	for _, x in a.axes do
		for _, y in b.axes do if separate(a, b, diff, x:Cross(y)) then return false end end
	end
	return true
end

local function block(obj)
	return (obj.ClassName == "Part" and obj.Shape.Name == "Block")
		or obj.ClassName == "SpawnLocation" or obj.ClassName == "Seat"
end

local root = selectPath(request.object)
if not movable(root) then reject("target") end
local parts = treeParts(root)
if #parts > 512 then reject("tooManyParts") end
local initial = pivot(root, parts)
local moving = {[root] = true}
for _, child in root:GetDescendants() do moving[child] = true end
if request.copy and root.Parent:FindFirstChild(request.copy) then reject("duplicate") end

-- Never drag another assembly or leave an external joint under tension.
-- Cloning code would run a new script in the next Play session.
for _, entry in objects do
	local obj = entry.obj
	if moving[obj] then
		if isPart(obj) and obj.Locked then reject("locked") end
		if request.copy and (not obj.Archivable or obj:IsA("LuaSourceContainer")) then reject("unsafeCopy") end
	end
	local a, b
	if obj:IsA("JointInstance") or obj:IsA("WeldConstraint") or obj:IsA("NoCollisionConstraint") then
		a, b = obj.Part0, obj.Part1
	elseif obj:IsA("Constraint") then
		a, b = obj.Attachment0, obj.Attachment1
	end
	if (a and moving[a] or b and moving[b] or moving[obj] and (a or b))
		and ((a and not moving[a]) or (b and not moving[b]) or not moving[obj]) then
		reject("externalLink")
	end
end

local function fixed(path)
	local obj = selectPath(path)
	if moving[obj] or root:IsDescendantOf(obj) then reject("selfReference") end
	return obj
end

local approximate = false
local obstacles = {}
for _, obj in solids do
	if not block(obj) then approximate = true end
	if (not moving[obj] or request.copy) and (obj.CanCollide or obj.Transparency < 1) then
		table.insert(obstacles, box(obj))
	end
end

local checks = 0
local function blockers(delta)
	local found, seen, boxes = {}, {}, {}
	for _, part in parts do table.insert(boxes, box(part, delta)) end
	for _, b in obstacles do
		for _, a in boxes do
			checks += 1
			if checks > 3000000 then reject("tooManyChecks") end
			if overlaps(a, b) then
				if not seen[b.part] then table.insert(found, pathOf(b.part)) end
				seen[b.part] = true
				if #found == 5 then return found end
				break
			end
		end
	end
	return found
end

local function tangent(vector, up)
	local v = vector - vector:Dot(up) * up
	if v.Magnitude <= tolerance then reject("direction") end
	return v.Unit
end

local target = if request.face then centerOf(fixed(request.face)) else nil
local turn = CF.Angles(0, math.rad(request.turn or 0), 0)
local function orientation(center, up)
	if not target and not request.on then return initial.Rotation * turn end
	local look = if target then target - center else initial.LookVector
	if target and look:Cross(up).Magnitude <= tolerance then return nil end
	if not target and look:Cross(up).Magnitude <= tolerance then
		look = up:Cross(initial.XVector)
	end
	local forward = tangent(look, up)
	return CF.fromMatrix(V3.new(), forward:Cross(up), up, -forward) * turn
end

local function alignment()
	if request.snap then
		local origin = selectPath(request.snap)
		if not moving[origin] then reject("socket") end
		local dest = attachment(fixed(request.to))
		local flip = if request.opposed then CF.Angles(0, math.pi, 0) else identity
		return dest * flip * attachment(origin):Inverse()
	end
	local direction = orientation(initial.Position, initial.YVector)
	if not direction then reject("direction") end
	local cf = CF.new(initial.Position) * direction
	return cf * initial:Inverse()
end

local function supportPlane()
	local support = fixed(request.on)
	if not isPart(support) or not block(support) then reject("support") end
	local floor = support.CFrame
	local up, x, z = floor.YVector, floor.XVector, floor.ZVector
	local top = floor.Position + up * (support.Size.Y / 2)
	local start, across, along = top, x, z
	local near, edge
	if request.beside then
		local anchor = fixed(request.beside)
		if not movable(anchor) or anchor == support then reject("target") end
		near = treeParts(anchor)
		if #near > 512 then reject("tooManyParts") end
		local frame = pivot(anchor, near)
		local dir = ({right = frame.XVector, left = -frame.XVector, front = frame.LookVector, back = frame.ZVector})[request.side]
		across = tangent(dir, up)
		along = across:Cross(up)
		local _, far = interval(near, identity, across)
		local a, b = interval(near, identity, along)
		edge = far + (request.gap or 0)
		start = top:Dot(up) * up + ((a+b) / 2) * along + edge * across
	elseif request.at then
		local point = centerOf(fixed(request.at))
		start += point - top - (point - top):Dot(up) * up
	end
	local function fits(delta)
		for i, axis in {x, z} do
			local lo, hi = interval(parts, delta, axis)
			local extent = (if i == 1 then support.Size.X else support.Size.Z) / 2
			local base = top:Dot(axis)
			if lo < base - extent - tolerance or hi > base + extent + tolerance then return false end
		end
		return true
	end
	-- When facing a target, rotating the box changes the width to reserve
	-- beside the landmark. Refine that distance, keeping the exact gap.
	local function candidate(horizontal, vertical)
		local point = start + horizontal * across + vertical * along
		local guess = point
		local rotation, a, b
		for _ = 1, (if near and target then 12 else 1) do
			local direction = orientation(guess, up)
			if not direction then return nil end
			rotation = direction * initial.Rotation:Inverse() * CF.new(-initial.Position)
			a, b = interval(parts, rotation, across)
			if not near then break end
			local changed = point + ((b-a)/2) * across
			if (changed-guess).Magnitude <= tolerance then break end
			guess = changed
		end
		local c, d = interval(parts, rotation, along)
		local height = interval(parts, rotation, up)
		local position = point - across * (if near then a else (a+b)/2) - along * ((c+d)/2) - up * height
		local delta = CF.new(position) * rotation
		return delta, fits(delta)
	end
	return candidate
end
