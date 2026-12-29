-- Use the same world-space bounds in Studio and in a saved copy on Linux.
-- The glTF importer can put the node name on a parent Model and give the
-- individual primitive another name. Never guess from geometry or order.
local function meshKey(obj)
	local key = string.match(obj.Name, "^(Z%d+_%d+)")
	if not key and obj.Parent and obj.Parent:IsA("Model") then
		key = string.match(obj.Parent.Name, "^(Z%d+_%d+)")
	end
	return key
end

local function absolute(v)
	return Vector3.new(math.abs(v.X), math.abs(v.Y), math.abs(v.Z))
end

local function checkMesh(key, obj, center, size, issue)
	local cf, localSize = obj.CFrame, obj.Size
	local extent = absolute(cf.XVector) * localSize.X + absolute(cf.YVector) * localSize.Y + absolute(cf.ZVector) * localSize.Z
	local tolerance = math.max(0.05, size.Magnitude * 0.001)
	if not ((extent - size).Magnitude <= tolerance) then
		issue(key, "MAP_SIZE", "Revisa orientación y Scale Unit. Tamaño en studs " .. tostring(extent) .. " · se esperaba " .. tostring(size))
	end
	if not ((cf.Position - center).Magnitude <= tolerance) then
		issue(key, "MAP_CENTER", "Revisa Insert Using Scene Position. Centro en studs " .. tostring(cf.Position) .. " · se esperaba " .. tostring(center))
	end
	if not obj.Anchored then issue(key, "MAP_ANCHORED", "La pieza está sin anclar.") end
	return extent
end
