--!nocheck
-- Exercise the exact query in a closed environment. Lune supplies the
-- instances and colors. No Roblox account, remote assets or game code.
local fs=require("@lune/fs")
local r=require("@lune/roblox")
local serde=require("@lune/serde")
local luau=require("@lune/luau")
local query, mode=table.unpack(require("@lune/process").args)
local scene=r.Instance.new("DataModel")
local world=scene:GetService("Workspace")
local lighting=scene:GetService("Lighting")
local camera=world.CurrentCamera
local function add(parent,class,properties)
	local obj=r.Instance.new(class)
	obj.Name="PRIVATE-STUDIO-NAME"
	for key,value in properties do obj[key]=value end
	obj.Parent=parent
	return obj
end
lighting.ExposureCompensation=0.75
lighting.Brightness=3.5
lighting.TimeOfDay="12:30:00"
lighting.EnvironmentSpecularScale=0.65
lighting.GlobalShadows=true
add(lighting,"Atmosphere",{Glare=1.5,Haze=if mode=="clear" then 0 else 2})
add(lighting,"BloomEffect",{Intensity=0.2,Threshold=0.95,Size=8})
add(lighting,"BloomEffect",{Intensity=1,Enabled=false})
add(lighting,"BloomEffect",{Intensity=0})
add(lighting,"BloomEffect",{Intensity=1,Size=0})
add(lighting,"ColorCorrectionEffect",{Brightness=0.1,Contrast=0.2})
add(lighting,"ColorCorrectionEffect",{Brightness=-0.3,Contrast=0.5})
add(add(lighting,"Folder",{}),"BloomEffect",{Intensity=1})
add(camera,"BloomEffect",{Intensity=0.8,Threshold=0.78,Size=20})
add(camera,"SunRaysEffect",{Intensity=0.5})
add(add(world,"Camera",{}),"BloomEffect",{Intensity=0.9})
local house=add(world,"Model",{})
local wall=add(house,"Part",{Color=r.Color3.fromRGB(253,245,240),Material=r.Enum.Material.SmoothPlastic,Reflectance=0.4})
add(house,"Part",{Color=r.Color3.fromRGB(255,255,239),Material=r.Enum.Material.Plastic})
add(house,"Part",{Color=r.Color3.fromRGB(255,255,255),Transparency=1})
add(world,"Part",{Material=r.Enum.Material.Neon,Color=r.Color3.fromRGB(255,255,255)})
local coated=add(world,"Part",{Material=r.Enum.Material.Plastic,Color=r.Color3.fromRGB(255,255,255)})
add(coated,"Decal",{})
add(wall,"PointLight",{Brightness=3})
add(wall,"PointLight",{Enabled=false})
local mesh=add(house,"MeshPart",{Color=r.Color3.fromRGB(255,255,255)})
local surface=add(mesh,"SurfaceAppearance",{})
surface.RoughnessMapContent=r.Content.fromUri("rbxassetid://123456789")
add(scene:GetService("ServerStorage"),"Part",{Color=r.Color3.fromRGB(255,255,255)})
add(world,"Script",{Source="error('PRIVATE-GAME-CODE')"})
if not query then
	fs.writeFile("Luz.rbxlx",r.serializePlace(scene,true))
	fs.writeFile("Luz.rbxl",r.serializePlace(scene,false))
	return
end
-- Lune lazily creates a new camera when CurrentCamera is read after
-- assigning nil. Model the interval between two cameras without that side effect.
local noCamera={
	IsA=function(_,key)return world:IsA(key)end,
	GetDescendants=function()return world:GetDescendants()end,
}
r.implementMethod("Lighting","GetSunDirection",function()return r.Vector3.new(0,if mode=="night" then -1 else 1,0) end)
local services={
	HttpService={
		JSONEncode=function(_,v)return serde.encode("json",v)end,
		GenerateGUID=function()return "3af4b630-a517-4b8e-a06a-28a6d3f10600" end,
	},
	Selection={Get=function()
		if mode=="empty" then return {} end
		return {house,wall}
	end},
}
local lines={}
local globals={
	game={
		GetService=function(_,key)return assert(services[key])end,
		FindFirstChildOfClass=function(_,key)
			if key=="Workspace" and mode=="no-camera" then return noCamera end
			return scene:FindFirstChildOfClass(key)
		end,
	},
	math=math,table=table,tostring=tostring,tonumber=tonumber,pcall=pcall,typeof=typeof,
	string=string,assert=assert,print=function(v)table.insert(lines,v)end,
}
local initial=r.serializePlace(scene,true)
local run=luau.load(fs.readFile(query),{environment=globals,injectGlobals=false})
local text=run()
assert(initial==r.serializePlace(scene,true),"query mutated a property")
assert((#lines>0)==(text==nil))
print(text or table.concat(lines,"\n"))
