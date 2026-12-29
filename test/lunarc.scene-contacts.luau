--!nocheck
-- A crate touches both the floor and one face of a pillar. Apply the same
-- non-axis-aligned transform to all parts, including the tilted support.
local r = require("@lune/roblox")
local fs = require("@lune/fs")
local game = r.Instance.new("DataModel")
local world = game:GetService("Workspace")
local origin = r.CFrame.new(42,5,10) * r.CFrame.Angles(0.11,0.4,0.09)
local function add(name, x,y,z, w,h,d, guide)
	local p = r.Instance.new("Part")
	p.Name, p.Parent = name, world
	p.Size, p.CFrame = r.Vector3.new(w,h,d), origin * r.CFrame.new(x,y,z)
	p.Anchored, p.CanCollide = true, not guide
	if guide then p.Transparency = 1 end
	return p
end
add("Piso",    0,-0.5,0, 30,1,30)
add("Pilar",   0,1,0, 2,2,2)
add("Caja",    2,1,0, 2,2,2)
add("Señal",   4,1,1, 1,1,1, true)
add("Guía",    2,3,0, 2,2,2, true)
add("Esquina", 2,1,-2.01, 2,2,2)
fs.writeFile("Caja.rbxlx",r.serializePlace(game,true))
