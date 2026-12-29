-- Geometry-only preview. The camera and every Part live inside the plugin's
-- ViewportFrame. No selections, terrain, scripts or meshes are cloned here.
local camera = Instance.new("Camera")
camera.FieldOfView = 36
camera.Parent = viewport
viewport.CurrentCamera = camera
local model = Instance.new("WorldModel")
model.Parent = viewport
local angle, above, before = math.pi/4,false,false
local showing
local palette = {
	base = {Color3.fromRGB(136,157,150),0.46},
	context = {Color3.fromRGB(166,183,184),0.60},
	reference = {Color3.fromRGB(90,145,197),0.15},
	blocked = {Color3.fromRGB(255,169,60),0},
	before = {Color3.fromRGB(91,110,238),0.12},
	after = {Color3.fromRGB(14,183,147),0.04},
	conflict = {Color3.fromRGB(225,81,68),0.12},
	arrow = {Color3.fromRGB(247,255,247),0},
}

local function previewPart(name, transform, size)
	local material = palette[name]
	if not material then return end
	local shape = Instance.new("Part")
	shape.Name, shape.Anchored = name, true
	shape.CanCollide,shape.CanTouch,shape.CanQuery = false,false,false
	shape.CastShadow = false
	shape.Material = Enum.Material.SmoothPlastic
	shape.CFrame,shape.Size = transform,size
	shape.Color,shape.Transparency = material[1],material[2]
	shape.Parent = model
end

local function focus()
	if not showing then return end
	local size = viewport.AbsoluteSize
	local ratio = math.max(size.X,1) / math.max(size.Y,1)
	local distance = showing.radius * 1.12 / math.sin(math.rad(camera.FieldOfView / 2)) / math.min(1,ratio)
	local offset = if above then Vector3.new(0,1,0) else Vector3.new(math.sin(angle),0.76,math.cos(angle)).Unit
	local up = if above then Vector3.new(0,0,-1) else Vector3.new(0,1,0)
	camera.CFrame = CFrame.lookAt(showing.center+offset*distance,showing.center,up)
end

local function drawScene(report)
	model:ClearAllChildren()
	showing = nil
	if not report or not report.boxes then return end
	local center = Vector3.new(table.unpack(if before then report.before else report.after))
	if report.placements and not before then
		center = center:Lerp(Vector3.new(table.unpack(report.placements[#report.placements].after)),0.5)
	end
	local radius = 0.5
	local top = -math.huge
	local state = if before then "before" else "after"
	for _, box in report.boxes do
		if box.kind == state then
			local point = Vector3.new(box.frame[1],box.frame[2],box.frame[3])
			local range = Vector3.new(table.unpack(box.size)).Magnitude/2
			radius = math.max(radius,(point-center).Magnitude+range)
			local height = math.abs(box.frame[7])*box.size[1] + math.abs(box.frame[8])*box.size[2] + math.abs(box.frame[9])*box.size[3]
			top = math.max(top,point.Y + height/2)
		end
	end
	if top == -math.huge then return end
	for _, box in report.boxes do
		local kind = box.kind
		if kind == state or (kind ~= "before" and kind ~= "after") then
			local position = CFrame.new(table.unpack(box.frame))
			local size = Vector3.new(table.unpack(box.size))
			if (position.Position-center).Magnitude <= radius*6 + size.Magnitude/2 then
				local conflict = not report.ok and kind=="after" and (not report.failedIndex or box.slot == report.failedIndex)
				previewPart(if conflict then "conflict" else kind,position,size)
			end
		end
	end
	if not before then
		local length = if report.placements then Vector3.new(table.unpack(report.size)).Magnitude/2 else radius
		for _, site in report.placements or {report} do
			local front = Vector3.new(table.unpack(site.forward))
			local flat = Vector3.new(front.X,0,front.Z)
			if flat.Magnitude > 0.001 then
				local start = Vector3.new(site.after[1],top+0.035*length,site.after[3])
				local arrow = CFrame.lookAt(start,start+flat.Unit)
				previewPart("arrow",arrow*CFrame.new(0,0,-length*0.26), Vector3.new(0.045,0.025,0.52)*length)
				for _, sign in {-1,1} do
					local tip=arrow*CFrame.new(0,0,-0.52*length)*CFrame.Angles(0,sign*0.60,0)*CFrame.new(0,0,0.10*length)
					previewPart("arrow",tip,Vector3.new(0.048,0.025,0.21)*length)
				end
			end
		end
	end
	showing = {center=center,radius=radius}
	focus()
end
viewport:GetPropertyChangedSignal("AbsoluteSize"):Connect(focus)
