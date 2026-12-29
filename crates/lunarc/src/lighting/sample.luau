-- Lunarc · Measure the current state only. No script source, texture
-- identifiers, names, coordinates, object references or edits are returned.
local function measure(root, live, selection)
	local function property(obj, key)
		local ok, value = pcall(function() return obj[key] end)
		if ok then return value end
		return nil
	end

	local function rounded(value)
		if value == nil then return nil end
		assert(math.abs(value) < 1000000, "Medida fuera de rango")
		return math.round(value * 10000) / 10000
	end

	local function effects(parent)
		local info = {bloom=0, rays=0, corrections=0, positiveBrightness=0, positiveContrast=0}
		if parent then
			for _, effect in parent:GetChildren() do
				if not effect:IsA("PostEffect") or not effect.Enabled then continue end
				if effect:IsA("BloomEffect") and effect.Intensity > 0 and effect.Size > 0 then
					info.bloom += 1
					info.minThreshold = rounded(math.min(info.minThreshold or math.huge, effect.Threshold))
					info.maxIntensity = rounded(math.max(info.maxIntensity or 0, effect.Intensity))
				elseif effect:IsA("ColorCorrectionEffect") then
					info.corrections += 1
					if effect.Brightness > 0 then info.positiveBrightness += 1 end
					if effect.Contrast > 0 then info.positiveContrast += 1 end
				elseif effect:IsA("SunRaysEffect") and effect.Intensity > 0 then
					info.rays += 1
				end
			end
		end
		return info
	end

	local function sky(service)
		if not service then return nil end
		local atmo = service:FindFirstChildOfClass("Atmosphere")
		local clock = property(service,"ClockTime")
		if clock == nil then
			local hour,minute,second = string.match(service.TimeOfDay,"^(%d+):(%d+):(%d+)$")
			if hour then clock = tonumber(hour) + tonumber(minute)/60 + tonumber(second)/3600 end
		end
		local style = property(service,"LightingStyle")
		return {
			hour=rounded(clock), exposure=rounded(service.ExposureCompensation), brightness=rounded(service.Brightness),
			specular=rounded(service.EnvironmentSpecularScale), diffuse=rounded(service.EnvironmentDiffuseScale),
			shadows=service.GlobalShadows, realistic=if style then style.Name=="Realistic" else nil,
			haze=if atmo then rounded(atmo.Haze) else nil, glare=if atmo then rounded(atmo.Glare) else nil,
			sunY=if live then rounded(service:GetSunDirection().Y) else nil,
		}
	end

	-- A binding says nothing about load success or the values of the pixels.
	-- Older string properties can require PluginSecurity. Never expose a URI.
	local function source(obj, key, old)
		local content = property(obj,key.."Content")
		if content then
			local sourceType = content.SourceType.Name
			if sourceType == "Uri" or sourceType == "Object" then return true end
			if sourceType ~= "None" then return nil end
			if live then return false end
		end
		local legacy = property(obj,old or key)
		if typeof(legacy) == "string" then return legacy ~= "" end
		if content then return false end
		return nil
	end

	local world = root:FindFirstChildOfClass("Workspace")
	assert(world, "Falta Workspace")
	local lighting = root:FindFirstChildOfClass("Lighting")
	local camera = if live then world.CurrentCamera else nil
	local summary = {
		parts=0, plastic=0, whitePlastic=0, reflective=0, neon=0, variants=0, lights=0,
		pbr=0, roughness=0, metalness=0, unknownRoughness=0, unknownMetalness=0, emission=0,
	}
	local function material(part)
		if part.Transparency >= 1 or (live and (property(part,"LocalTransparencyModifier") or 0) >= 1) then return end
		summary.parts += 1
		local materialName = part.Material.Name
		if part.Reflectance > 0 then summary.reflective += 1 end
		if materialName == "Neon" then summary.neon += 1 end
		if part.MaterialVariant ~= "" then summary.variants += 1 end
		local appearance = if part:IsA("MeshPart") then part:FindFirstChildOfClass("SurfaceAppearance") else nil
		if appearance then
			summary.pbr += 1
			for _, binding in {"Roughness","Metalness"} do
				local hasMap=source(appearance,binding.."Map")
				if hasMap == nil then
					local k="unknown"..binding
					summary[k]+=1
				elseif hasMap then
					local k=string.lower(binding)
					summary[k]+=1
				end
			end
			if source(appearance,"EmissiveMask") and (property(appearance,"EmissiveStrength") or 0)>0 then
				summary.emission += 1
			end
		elseif (materialName=="Plastic" or materialName=="SmoothPlastic") and part.MaterialVariant == "" then
			if part:IsA("MeshPart") and source(part,"Texture","TextureID") ~= false then return end
			if part:FindFirstChildWhichIsA("DataModelMesh") or part:FindFirstChildWhichIsA("Decal")
				or part:FindFirstChildWhichIsA("SurfaceGui") then return end
			summary.plastic+=1
			local c = part.Color
			if math.min(c.R,c.G,c.B) >= 239.5/255 then summary.whitePlastic+=1 end
		end
	end

	local visited,n={},0
	local function walk(obj)
		if visited[obj] then return end
		visited[obj]=true
		n+=1
		assert(n<=100000,"Demasiados objetos. Usa una selección más pequeña.")
		if obj:IsA("BasePart") and not obj:IsA("Terrain") then
			material(obj)
		elseif obj:IsA("Light") and obj.Enabled and obj.Brightness>0 then
			summary.lights+=1
		end
	end
	for _, group in selection or {world} do
		assert(group==world or group:IsDescendantOf(world),"Selecciona objetos de Workspace.")
		walk(group)
		for _, child in group:GetDescendants() do walk(child) end
	end
	return {
		studio=live, selected=selection~=nil, sky=sky(lighting), lighting=effects(lighting),
		camera=if camera then effects(camera) else nil, materials=summary,
	}
end
