-- Patio de mediodía. A deliberately bright, script-free Roblox place.
-- The same slab profile appears in three tones. A deep porch provides
-- a dark control in the same frame. No external assets or terrain.
local r = require("@lune/roblox")
local fs = require("@lune/fs")
local CF,V3,RGB = r.CFrame,r.Vector3,r.Color3.fromHex
local scene = r.Instance.new("DataModel")
local world=scene:GetService("Workspace")

local function add(parent,class,name)
	local obj=r.Instance.new(class)
	obj.Name,obj.Parent=name,parent
	return obj
end

local function block(parent,name,x,y,z,w,h,d,hex,material)
	local p=add(parent,"Part",name)
	p.Anchored=true
	p.Size,p.CFrame=V3.new(w,h,d),CF.new(x,y,z)
	p.Color=RGB(hex)
	p.Material=r.Enum.Material[material or "SmoothPlastic"]
	p.TopSurface,p.BottomSurface=r.Enum.SurfaceType.Smooth,r.Enum.SurfaceType.Smooth
	return p
end

local warm="d8c8ad"
local terracotta="af5330"
local dark="183941"
local teal="147671"
local cream="e9dfc9"
local stage=add(world,"Folder","Patio")
block(stage,"Suelo",0,-0.5,0,58,1,58,"b9a68c","Concrete")
for i=-5,5 do
	block(stage,"Junta",i*4,0.006,6,0.035,0.012,32,"93816b","Concrete")
end
for i=0,5 do
	block(stage,"Junta",0,0.009,2+i*4,44,0.012,0.035,"93816b","Concrete")
end
-- Sunlit facade, stepped parapets and a terracotta edge.
block(stage,"Muro de cal",-6,4.75,-3.5,18,9.5,1,warm,"Concrete")
block(stage,"Remate",-6,9.7,-3.45,18.4,0.4,1.4,terracotta)
block(stage,"Franja",-6,1.12,-2.93,18,2.24,0.14,terracotta)
block(stage,"Piedra",-6,0.26,-2.79,18,0.52,0.16,"7a4f3b","Concrete")
block(stage,"Línea",-6,2.28,-2.91,18,0.08,0.2,cream)

-- Keep the relief and spacing identical for all three base colors.
local tones=add(world,"Model","Blancos")
for i,level in {255,235,210} do
	local x=-11.8+(i-1)*5.9
	local hex=string.format("%02x%02x%02x",level,level,level)
	local test=add(tones,"Model","Panel "..level)
	local plate=block(test,"Fondo",x,5.65,-2.79,4.55,5.35,0.42,hex)
	test.PrimaryPart=plate
	for j=-3,3 do
		block(test,"Relieve",x+j*0.55,5.72,-2.46,0.39,4.53,0.24,hex)
	end
	block(test,"Alféizar",x,2.87,-2.52,4.84,0.23,1.04,cream,"Concrete")
	for j=1,i do
		block(test,"Marca",x+0.27*(j-(i+1)/2),2.57,-2.8,0.14,0.14,0.12,dark)
	end
end

-- Real depth behind the entrance. The warm steps should stay legible.
local porch=add(world,"Model","Interior")
block(porch,"Cubierta",8.15,8.72,-4.62,11.3,0.7,13.24,warm,"Concrete")
block(porch,"Cornisa",8.15,9.15,-4.62,11.6,0.19,13.5,terracotta)
block(porch,"Fondo",8.15,4.2,-10.86,11,8.4,0.73,"a68c70","Concrete")
for _,x in {3.16,13.14} do
	block(porch,"Pared",x,4.2,-6.28,0.74,8.4,9.1,warm,"Concrete")
	block(porch,"Pilar",x,4.2,1,0.79,8.4,0.79,cream,"Concrete")
	block(porch,"Zócalo",x,0.75,1,0.9,1.5,0.9,teal)
end
block(porch,"Dintel",8.15,7.99,1.3,10,0.78,0.6,teal)
block(porch,"Marco",8.15,4,-10.4,5,7.3,0.35,dark)
block(porch,"Puerta",8.15,3.94,-10.16,4.4,6.7,0.18,teal,"Wood")
block(porch,"Tirador",9.63,3.58,-10,0.18,1.1,0.22,"dca956","Metal")
for i=1,3 do
	block(porch,"Escalón",8.15,0.21+(i-1)*0.42,-6.4-(i-1)*0.68,7,0.42,7.28-(i-1)*1.36,"bb936d","Concrete")
end
for i=1,6 do
	block(porch,"Listón",8.15,8.22,0.7-i*1.55,9.5,0.29,0.28,"78402a","Wood")
end
block(porch,"Baliza",8.15,6.93,1.02,2.38,0.23,0.26,"fac474","Neon")
local lamp=block(porch,"Aplique",8.15,6.98,-7.1,1.55,0.12,0.35,"ffdda3","Neon")
local point=add(lamp,"PointLight","Luz de paso")
point.Color,point.Range,point.Brightness=RGB("ffd99d"),12,0.65

-- Same sphere, same angle, one variable. The metal is a control.
local spheres=add(world,"Model","Reflejos")
for i,label in {"Mate","Brillante","Metal"} do
	local x=-9.15+(i-1)*4.05
	block(spheres,"Base",x,0.71,4.45,2.54,1.42,2.54,dark,"Concrete")
	block(spheres,"Tapa",x,1.52,4.45,2.73,0.2,2.73,cream)
	local sample=block(spheres,label,x,2.8,4.45,2.36,2.36,2.36,if i==3 then "c1bca6" else teal,if i==3 then "Metal" else "SmoothPlastic")
	sample.Shape=r.Enum.PartType.Ball
	sample.Reflectance=if i==2 then 0.42 else 0
end
local light=scene:GetService("Lighting")
light.Brightness,light.ExposureCompensation=3.5,0.75
light.TimeOfDay,light.GeographicLatitude="12:30:00",35
light.GlobalShadows=true
light.Ambient,light.OutdoorAmbient=RGB("3d4050"),RGB("6a7588")
light.EnvironmentDiffuseScale,light.EnvironmentSpecularScale=0.35,1
local bloom=add(light,"BloomEffect","Halo de ensayo")
bloom.Enabled,bloom.Size,bloom.Threshold,bloom.Intensity=true,24,0.85,0.7
local cc=add(light,"ColorCorrectionEffect","Contraste de ensayo")
cc.Enabled,cc.Brightness,cc.Contrast=true,0.03,0.12
local rays=add(light,"SunRaysEffect","Sol de ensayo")
rays.Enabled,rays.Intensity=true,0.08
local air=add(light,"Atmosphere","Velo de ensayo")
air.Density,air.Haze,air.Glare=0.25,1.5,0.25
local spawn=add(world,"SpawnLocation","Observación")
spawn.Size,spawn.CFrame=V3.new(4,0.2,4),CF.new(0,0.08,17)
spawn.Anchored,spawn.Neutral,spawn.Transparency,spawn.Duration=true,true,1,0
local cam=world.CurrentCamera
cam.CFrame=CF.lookAt(V3.new(0,6.2,23),V3.new(-0.5,4,0))
cam.Focus,cam.FieldOfView=CF.new(-0.5,4,0),46
fs.writeFile("Patio.rbxlx",r.serializePlace(scene,true))
