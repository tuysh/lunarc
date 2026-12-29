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

-- Only check the presence of a local binding. A saved place cannot prove the
-- remote image is accessible or that it has the correct pixels.
local function hasImage(obj, name)
	if not obj then return false end
	local ok, value = pcall(function() return obj[name] end)
	if not ok then return false end
	if typeof(value) == "Content" then
		if value.SourceType.Name == "Object" then return value.Object ~= nil end
		value = value.Uri
	end
	return type(value) == "string" and string.find(value, "%S") ~= nil
		and value ~= "rbxassetid://0" and value ~= "rbxassetid://"
end

local properties = {
	normal = "NormalMap", metalness = "MetalnessMap", roughness = "RoughnessMap",
	emissive = "EmissiveMaskContent", color = "ColorMap",
}

local function checkTextures(key, obj, channels, issue)
	if not channels or #channels == 0 then return 0, 0 end
	local surface = obj:FindFirstChildOfClass("SurfaceAppearance")
	local failed = 0
	for _, name in channels do
		local label = properties[name]
		local present
		if name == "alpha" then
			present = surface and surface.AlphaMode.Name == "Transparency"
				and (hasImage(surface, "ColorMap") or hasImage(surface, "ColorMapContent"))
			label = "ColorMap y AlphaMode.Transparency"
		elseif name == "color" and not surface then
			present = hasImage(obj, "TextureID") or hasImage(obj, "TextureContent")
			label = "ColorMap o TextureID"
		else
			present = hasImage(surface, label) or (name ~= "emissive" and hasImage(surface, label .. "Content"))
		end
		if not present then
			failed += 1
			issue(key, if name == "alpha" then "MAP_ALPHA" else "MAP_TEXTURE",
				"Revisa " .. label .. " en Studio. Consulta Materiales en Vista.html si está disponible.", name)
		end
	end
	return #channels, failed
end
