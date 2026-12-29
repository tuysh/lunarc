-- An editable square with an occupied spot next to the path and a lamp socket.
local fs = require("@lune/fs")
local r = require("@lune/roblox")
local CF, V3 = r.CFrame, r.Vector3
local game = r.Instance.new("DataModel")
local world = game:GetService("Workspace")
local function part(parent, name, x, y, z, w, h, d, color)
	local p = r.Instance.new("Part")
	p.Name, p.Anchored, p.Parent = name, true, parent
	p.Size, p.CFrame = V3.new(w,h,d), CF.new(x,y,z)
	p.Color = r.Color3.fromHex(color)
	return p
end
local function socket(parent, name, y)
	local obj = r.Instance.new("Attachment")
	obj.Name, obj.Parent, obj.CFrame = name, parent, CF.new(0,y,0)
end

local plaza = part(world, "Plaza", 0,-0.5,0, 42,1,30, "a8c8a0")
for _, endPoint in {{"Inicio",-13},{"Fin",13}} do
	local marker = r.Instance.new("Attachment")
	marker.Name, marker.Parent, marker.CFrame = endPoint[1], plaza, CF.new(15,0.5,endPoint[2])
end
part(world, "Camino", 0,0.06,0, 6,0.12,30, "ecdbb8")
part(world, "Fuente", -9,1,0, 5,2,5, "3a9eb7")
local pole = part(world, "Farola", 5,3,0, 0.8,6,0.8, "3e5561")
socket(pole, "Arriba", 3)
local light = part(world, "Farol", -15,1,10, 2,2,2, "f5b749")
socket(light, "Base", -1)

local bench = r.Instance.new("Model")
bench.Name, bench.Parent = "Banco", world
local seat = part(bench,"Asiento", -12,1.75,-8, 5,0.5,2, "ae6942")
part(bench, "Respaldo", -12,2.9,-7.15, 5,1.8,0.3, "b87547")
for _, x in {-14,-10} do part(bench, "Pie", x,0.75,-8, 0.5,1.5,1.5, "3e5561") end
bench.PrimaryPart = seat
seat.PivotOffset = CF.new(1.5, 0.25, -0.5)
fs.writeFile("sample", r.serializePlace(game, true))
