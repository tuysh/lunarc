-- Walk a deserialized place and check syntax without executing any of its scripts.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")

local function inventory(file, visit)
	local place = roblox.deserializePlace(fs.readFile(file))
	for _, obj in place:GetDescendants() do
		local class = obj.ClassName
		if class ~= "Script" and class ~= "LocalScript" and class ~= "ModuleScript" then
			continue
		end
		local parts = {}
		local cursor = obj
		while cursor and cursor ~= place do
			table.insert(parts, 1, { cursor.ClassName, cursor.Name })
			cursor = cursor.Parent
		end
		local ok, reason = pcall(luau.load, obj.Source, { debugName = obj:GetFullName() })
		visit(obj, parts, ok, if ok then nil else reason)
	end
	place:Destroy()
end

return inventory
