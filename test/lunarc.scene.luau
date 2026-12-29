--!nocheck
-- Geometry deliberately awkward for world-axis bounds or pivot arithmetic.
local r = require("@lune/roblox")
local fs = require("@lune/fs")
local cf, v3 = r.CFrame, r.Vector3
local game = r.Instance.new("DataModel")
local world = game:GetService("Workspace")

local function node(class, name, parent)
	local obj = r.Instance.new(class)
	obj.Name = name
	obj.Parent = parent or world
	return obj
end

local function piece(name, frame, size, parent)
	local obj = node("Part", name, parent)
	obj.Anchored, obj.CFrame, obj.Size = true, frame, size
	return obj
end

local arch = node("Model","Arco")
piece("Suelo", cf.new(0,-0.5,0), v3.new(20,1,20))
piece("Pilar", cf.new(-2,2,0), v3.new(1,4,1),arch)
piece("Pilar", cf.new(2,2,0), v3.new(1,4,1),arch)
piece("Dintel", cf.new(0,4.5,0), v3.new(5,1,1),arch)
piece("Caja", cf.new(10,8,5), v3.new(2,2,2))
local ramp = cf.new(-36,14,9) * cf.Angles(0, math.rad(35), math.rad(20))
piece("Rampa",ramp,v3.new(14,1,12))
local skew = cf.new(50,1,52) * cf.Angles(0, math.rad(45), 0)
piece("Barra", skew, v3.new(9,2,1))
piece("Vecina",skew * cf.new(0,0,1.1), v3.new(9,2,1))
local sign = node("Model","Cartel")
piece("Palo", cf.new(30,2,0), v3.new(0.5,4,0.5),sign)
piece("Panel", cf.new(30,3,0.5), v3.new(4,2,0.5),sign)
sign.WorldPivotData = cf.new(31,1,-3)
local special = piece("P/#~", cf.new(24,1,0), v3.new(2,2,2))
special.Locked = true
local unsafe = piece("Robot", cf.new(24,1,9), v3.new(2,2,2))
node("Script","Test",unsafe).Source = 'error("MUST_NOT_RUN")'
local tied = piece("Atada",cf.new(4,8,20),v3.new(1,1,1))
local welded = node("WeldConstraint","Union", tied)
welded.Part0 = tied
welded.Part1 = special
fs.writeFile("Cases.rbxlx",r.serializePlace(game,true))
fs.writeFile("Cases.rbxl",r.serializePlace(game,false))
