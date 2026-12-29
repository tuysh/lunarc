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

local function separate(a, b, diff, axis, margin)
	local length = axis.Magnitude
	if length < 0.00001 then return false end
	return math.abs(diff:Dot(axis)) - margin * length >= radius(a.axes,a.half,axis) + radius(b.axes,b.half,axis)
end

-- Positive margin includes touching faces. A negative margin ignores
-- sub-millistud roundoff and lets adjacent boxes rest on one another.
local function overlaps(a, b, margin)
	local pad = math.max(0, margin)
	if a.lo.X >= b.hi.X + pad or a.lo.Y >= b.hi.Y + pad or a.lo.Z >= b.hi.Z + pad
		or b.lo.X >= a.hi.X + pad or b.lo.Y >= a.hi.Y + pad or b.lo.Z >= a.hi.Z + pad then return false end
	local diff = a.cf.Position - b.cf.Position
	for _, axis in a.axes do if separate(a, b, diff, axis, margin) then return false end end
	for _, axis in b.axes do if separate(a, b, diff, axis, margin) then return false end end
	for _, x in a.axes do
		for _, y in b.axes do if separate(a, b, diff, x:Cross(y), margin) then return false end end
	end
	return true
end

local count = request.count or 1
local function copyName(i)
	return if count > 1 then request.copy .. " " .. i else request.copy
end
local root = selectPath(request.object)
local other = if request.with then selectPath(request.with) else nil
if not movable(root) or (other and not movable(other)) then reject("target") end
if other and (other == root or other:IsDescendantOf(root) or root:IsDescendantOf(other)
	or (request.copy and other.Parent == root.Parent)) then reject("group") end

local roots, poses, moving, parts = {root}, {}, {}, {}
if other then table.insert(roots, other) end
for _, group in roots do
	local zone, peer = pair(group)
	if zone and (group ~= zone or peer ~= (if group == root then other else root)) then
		return {
			action = "place", ok = false, applied = false, reason = "linkedZone",
			group = pathOf(zone), pairedWith = pathOf(peer),
		}
	end
	if request.copy then
		for i = 1, count do
			if group.Parent:FindFirstChild(copyName(i)) then reject("duplicate") end
		end
	end
	local own = treeParts(group)
	if (#parts + #own) * count > 512 then reject("tooManyParts") end
	poses[group] = pivot(group, own)
	for _, part in own do table.insert(parts, part) end
	moving[group] = group
	for _, child in group:GetDescendants() do moving[child] = group end
end
if request.copy then
	local added = 0
	for _ in moving do added += count end
	if #objects + added > 100000 or #solids + #parts * count > 30000 then reject("tooLarge") end
end
local initial = poses[root]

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
	elseif request.copy and moving[obj] and obj:IsA("ObjectValue") then
		a = obj.Value
	end
	if (a and moving[a] or b and moving[b] or moving[obj] and (a or b))
		and ((a and not moving[a]) or (b and not moving[b]) or not moving[obj]) then
		reject("externalLink")
	end
	if request.copy and moving[obj] and ((a and moving[a] ~= moving[obj]) or (b and moving[b] ~= moving[obj])) then
		reject("externalLink")
	end
end

local function fixed(path)
	local obj = selectPath(path)
	if moving[obj] or root:IsDescendantOf(obj) or (other and other:IsDescendantOf(obj)) then reject("selfReference") end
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

-- An external collider is one contact even if several feet touch it.
-- A copy leaves all previous contacts in place. Invisible triggers and
-- non-colliding decoration do not count as structural support.
local sceneObstacles = #obstacles
local checks, original = 0, {}
if not request.copy then
	for i, part in parts do
		if part.CanCollide then original[i] = box(part) end
	end
end

local function inspectBoxes(delta)
	local found, boxes, lost = {}, {}, {}
	local contacts, missing = 0, 0
	for _, part in parts do table.insert(boxes, box(part, delta)) end
	for _, b in obstacles do
		local adjacent = false
		local inspect = b.part.CanCollide and not request.copy
		local blocked = false
		for i, a in boxes do
			checks += 1
			if checks > 3000000 then reject("tooManyChecks") end
			if overlaps(a, b, -tolerance) then
				if not b.alias or not table.find(found,b.alias) then table.insert(found, b.alias or pathOf(b.part)) end
				blocked = true
				if #found == 5 then return found end
				break
			end
			if inspect and original[i] then
				if b.contact == nil and overlaps(original[i], b, tolerance) then b.contact = true end
				if not adjacent and overlaps(a, b, tolerance) then adjacent = true end
			end
		end
		-- Cache a negative only after testing the whole moving set.
		if inspect and not blocked and b.contact == nil then b.contact = false end
		if b.contact then
			contacts += 1
			if not adjacent then
				missing += 1
				if #lost < 5 then table.insert(lost, pathOf(b.part)) end
			end
		end
	end
	if #found > 0 or request.copy then return found end
	return found, {count=contacts, missing=missing, paths=lost}
end

local function tangent(vector, up)
	local v = vector - vector:Dot(up) * up
	if v.Magnitude <= tolerance then reject("direction") end
	return v.Unit
end

local target = if request.face then centerOf(fixed(request.face)) else nil
-- Front can be a real feature of the asset (door, headlight, etc.).
-- Project the direction from the object's own center into its pivot plane.
local frontAxis, correction = V3.new(0,0,-1), identity
if request.front then
	local marker = selectPath(request.front)
	if moving[marker] ~= root or marker == root or not (isPart(marker) or marker:IsA("Attachment")) then
		reject("front")
	end
	local offset = initial:VectorToObjectSpace(centerOf(marker) - centerOf(root))
	local flat = V3.new(offset.X,0,offset.Z)
	if flat.Magnitude <= tolerance then reject("front") end
	frontAxis = flat.Unit
	local vertical = V3.new(0,1,0)
	correction = CF.fromMatrix(V3.new(), frontAxis:Cross(vertical), vertical, -frontAxis):Inverse()
end
local turn = CF.Angles(0, math.rad(request.turn or 0), 0)
local function orientation(center, up)
	if not target and not request.on then return initial.Rotation * turn end
	local look = if target then target - center else initial.LookVector
	if target and look:Cross(up).Magnitude <= tolerance then return nil end
	if not target and look:Cross(up).Magnitude <= tolerance then
		look = up:Cross(initial.XVector)
	end
	local forward = tangent(look, up)
	return CF.fromMatrix(V3.new(), forward:Cross(up), up, -forward) * correction * turn
end

local function alignment()
	if request.snap then
		local origin = selectPath(request.snap)
		if moving[origin] ~= root then reject("socket") end
		local dest = attachment(fixed(request.to))
		local flip = if request.opposed then CF.Angles(0, math.pi, 0) else identity
		return dest * flip * attachment(origin):Inverse()
	end
	local direction = orientation(initial.Position, initial.YVector)
	if not direction then reject("direction") end
	local cf = CF.new(initial.Position) * direction
	return cf * initial:Inverse()
end

local segment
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
	elseif request.from then
		local function project(obj)
			local offset = centerOf(fixed(obj)) - top
			return top + offset - up * offset:Dot(up)
		end
		local a,b = project(request.from),project(request.to)
		if (b-a).Magnitude <= tolerance then reject("segment") end
		segment = {a,b}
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
	local function candidate(horizontal, vertical, index)
		local point = if segment then segment[1]:Lerp(segment[2], (index or 1)/(count+1)) else start + horizontal * across + vertical * along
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
