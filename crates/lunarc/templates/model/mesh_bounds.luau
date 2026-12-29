-- Use the same world-space bounds in Studio and in a saved copy on Linux.
local function absolute(v)
	return Vector3.new(math.abs(v.X), math.abs(v.Y), math.abs(v.Z))
end

local function checkMesh(key, obj, center, size, issue)
	local cf, localSize = obj.CFrame, obj.Size
	local extent = absolute(cf.XVector) * localSize.X + absolute(cf.YVector) * localSize.Y + absolute(cf.ZVector) * localSize.Z
	local tolerance = math.max(0.05, size.Magnitude * 0.001)
	if not ((extent - size).Magnitude <= tolerance) then
		issue(key, "MAP_SIZE", "Revisa orientación y Scale Unit. Dimensiones esperadas en studs " .. tostring(size))
	end
	if not ((cf.Position - center).Magnitude <= tolerance) then
		issue(key, "MAP_CENTER", "Revisa Insert Using Scene Position. Centro esperado en studs " .. tostring(center))
	end
	if not obj.Anchored then issue(key, "MAP_ANCHORED", "La pieza está sin anclar.") end
end
