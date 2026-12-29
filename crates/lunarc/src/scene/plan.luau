local attempts = 0
local candidate = if request.on then supportPlane() else alignment
local delta, hits, inside, fit, contact
local best = -1
local function try(x, y)
	attempts += 1
	local d, valid = candidate(x, y)
	-- A point directly above the facing target has no direction. Other
	-- positions can still be valid when searching around that landmark.
	if not d then return false end
	validFrame(d)
	local collisions, tested = {}, nil
	if valid ~= false then collisions, tested = inspectBoxes(d) end
	local detached = request.keepContacts and tested and tested.missing > 0
	local rank = if valid == false then 0 elseif #collisions > 0 then 1 elseif detached then 2 else 3
	if rank > best then
		best, delta, hits, inside, contact = rank, d, collisions, valid ~= false, tested
	end
	return rank == 3
end
fit = try(0, 0)
if not fit and request.findFree then
	local step = request.step or 1
	if request.beside then
		-- Keep the requested side and gap. Search along the edge.
		for i = 1, 64 do
			if try(0, i * step) or try(0, -i * step) then
				fit = true
				break
			end
		end
	else
		-- Use nearest grid distance first. Break ties with stable local
		-- coordinates so adjacent cells precede the corners of a ring.
		local cells = {}
		for y = -8, 8 do
			for x = -8, 8 do
				if x ~= 0 or y ~= 0 then table.insert(cells, {x=x, y=y, d=x*x+y*y}) end
			end
		end
		table.sort(cells, function(a,b)
			if a.d ~= b.d then return a.d < b.d end
			if a.y ~= b.y then return a.y < b.y end
			return a.x < b.x
		end)
		for _, cell in cells do
			if try(cell.x * step, cell.y * step) then
				fit = true
				break
			end
		end
	end
end
if not delta then reject("direction") end

local function destination(group, i)
	if not request.copy then return pathOf(group) end
	local parent = if group.Parent == world then "" else pathOf(group.Parent) .. "/"
	local path = parent .. escape(copyName(i))
	if not usable(path) then reject("tooDeep") end
	return path
end
local resultPath = destination(root,1)
local originalCenter = midpoint(parts, identity)
local center, size = midpoint(parts, delta)
local desired = validFrame(delta * initial)
local report = {
	action = "place", ok = fit, object = request.object, destination = resultPath,
	parts = #parts, attempts = attempts, before = xyz(originalCenter), after = xyz(center), size = xyz(size),
	pivot = {desired:GetComponents()}, previousPivot = {initial:GetComponents()},
	delta = {delta:GetComponents()}, approximate = approximate, applied = false,
	forward = xyz(desired:VectorToWorldSpace(frontAxis)),
}
if other then
	report.with = request.with
	report.withDestination = destination(other,1)
end
if contact then
	report.contactCount = contact.count
	if contact.missing > 0 then
		report.lostCount = contact.missing
		report.lostContacts = contact.paths
	end
end
if not fit then
	report.reason = if best == 2 then "lostContacts" elseif inside then "collision" else "outside"
	if #hits > 0 then report.blockers = hits end
end

-- Interior slots, equally spaced after projection. Keep the first site
-- in the usual fields. Validate all sites before any copy can be applied.
local sites = {{delta = delta, name = copyName(1)}}
if segment then
	report.segment = {xyz(segment[1]), xyz(segment[2])}
end
if count > 1 then
	report.placements = {}
	report.parts = #parts * count
	report.attempts = count
	local function reserve(d, slot)
		for _, part in parts do
			if part.CanCollide or part.Transparency < 1 then
				local space = box(part,d)
				space.alias = destination(moving[part],slot)
				table.insert(obstacles,space)
			end
		end
	end
	for slot = 1,count do
		local d = delta
		if slot > 1 then
			local nextDelta, valid = candidate(0,0,slot)
			if not nextDelta then reject("direction") end
			d = validFrame(nextDelta)
			local collisions = if valid ~= false then inspectBoxes(d) else {}
			if report.ok and (valid == false or #collisions > 0) then
				report.ok = false
				report.reason = if valid == false then "outside" else "collision"
				hits = collisions
				if #hits > 0 then report.blockers = hits end
			end
			table.insert(sites,{delta=d,name=copyName(slot)})
		end
		if not report.ok and not report.failedIndex then report.failedIndex = slot end
		local pos = midpoint(parts,d)
		local item = {
			destination=destination(root,slot), after=xyz(pos),
			forward=xyz((d * initial):VectorToWorldSpace(frontAxis)),
		}
		if other then item.withDestination = destination(other,slot) end
		table.insert(report.placements,item)
		if slot < count then reserve(d,slot) end
	end
end

-- The optional plan view contains geometry only. It is kept out of MCP
-- summaries and never includes text, asset IDs or arbitrary project properties.
if request.draw then
	local boxes = {}
	local function add(part, transform, kind, slot)
		local cf = if transform then transform * part.CFrame else part.CFrame
		table.insert(boxes, {kind = kind, slot = slot, frame = {cf:GetComponents()}, size = xyz(part.Size)})
	end
	local highlighted = {}
	if request.on then highlighted[selectPath(request.on)] = "base" end
	for _, key in {"beside", "face", "at"} do
		if request[key] then
			local obj = selectPath(request[key])
			if movable(obj) then
				for _, part in treeParts(obj) do highlighted[part] = "reference" end
			end
		end
	end
	if segment then
		for _, key in {"from","to"} do
			local ref = selectPath(request[key])
			if movable(ref) then
				for _, part in treeParts(ref) do highlighted[part] = "reference" end
			end
		end
	end
	for i = 1,sceneObstacles do
		local b = obstacles[i]
		if table.find(hits, pathOf(b.part)) or (contact and table.find(contact.paths, pathOf(b.part))) then
			highlighted[b.part] = "blocked"
		end
	end
	-- Reserve space for collisions and lost contacts even when the first
	-- few hundred items in Workspace are scenery.
	for _, kind in {"blocked", "base", "reference", "context"} do
		for i = 1,sceneObstacles do
			local b = obstacles[i]
			if (highlighted[b.part] or "context") ~= kind then continue end
			if kind == "context" then
				local dist = (center - b.cf.Position).Magnitude
				if segment then
					local axis = segment[2]-segment[1]
					local u = math.clamp((b.cf.Position-segment[1]):Dot(axis)/axis:Dot(axis),0,1)
					dist = (segment[1] + axis*u - b.cf.Position).Magnitude
				end
				if dist >= size.Magnitude * 4 + b.half.Magnitude + 20 then continue end
			end
			if #boxes >= 400 then
				report.clipped = true
				break
			end
			add(b.part, nil, kind)
		end
	end
	for _, part in parts do
		add(part, nil, "before")
		for i, site in sites do add(part, site.delta, "after", if count > 1 then i else nil) end
	end
	report.boxes = boxes
end

return report, {
	root = root, parts = parts, byObject = byObject, objects = objects, moving = moving, delta = delta, desired = desired,
	destination = resultPath, pathOf = pathOf, selectPath = selectPath, initial = initial, roots = roots, poses = poses, sites = sites,
}
