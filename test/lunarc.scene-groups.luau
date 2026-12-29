-- Blender mock-up layout. The visible structure and gameplay bounds are
-- deliberately separate, with a door facing -X and a primary part offset.
local fs = require("@lune/fs")
local r = require("@lune/roblox")
local CF, V3 = r.CFrame,r.Vector3
local game = r.Instance.new("DataModel")
local world = game:GetService("Workspace")
local function model(parent,name)
	local obj = r.Instance.new("Model")
	obj.Name, obj.Parent = name,parent
	return obj
end
local function part(parent,name,x,y,z,w,h,d)
	local obj = r.Instance.new("Part")
	obj.Name,obj.Parent,obj.Anchored = name,parent,true
	obj.CFrame,obj.Size = CF.new(x,y,z),V3.new(w,h,d)
	return obj
end
local visuals = model(world,"Maqueta")
local physical = model(world,"Colisiones")
local building = model(visuals,"Casa")
local bounds = model(physical,"Casa")
local wall = part(building,"Pared",-24,2,5,4,4,6)
local door = part(building,"Puerta",-26,1.5,5,0.25,3,2)
local collision = part(bounds,"COL_Pared",-24,2,5,4,4,6)
wall.CanCollide,door.CanCollide = false,false
wall.PivotOffset = CF.new(1,0,0)
collision.PivotOffset = CF.new(0,1,0)
building.PrimaryPart,bounds.PrimaryPart = wall,collision
visuals.WorldPivotData,physical.WorldPivotData = CF.new(),CF.new()
part(world,"Plaza",0,-0.5,0,64,1,48)
part(world,"Torre",0,3,-12,2,6,2)
part(world,"Marca A",-22,3,12,1,1,1)
part(world,"Marca B",22,8,12,1,1,1)
fs.writeFile("Scene.rbxlx",r.serializePlace(game,true))
