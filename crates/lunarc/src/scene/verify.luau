-- A verification pass on the patched, still private, place. Refuse to
-- deliver a copy unless the intended instance really moved and the other
-- instances kept their positions. No project sources are run.
local fs = require("@lune/fs")
local r = require("@lune/roblox")
local serde = require("@lune/serde")
local function workspace(name)
	return assert(r.deserializePlace(fs.readFile(name)):FindFirstChildOfClass("Workspace"))
end
local before, after = workspace("original"), workspace("trial")
local request = serde.decode("json", fs.readFile("request.json"))
local edits = serde.decode("json", fs.readFile("edits.json"))
local rootSlots, wanted = {}, {}
for _, edit in edits do
	if edit.root then rootSlots[edit.slot] = true end
	if edit.frame then wanted[edit.slot] = r.CFrame.new(table.unpack(edit.frame)) end
end
local function close(a,b)
	local first, last = {a:GetComponents()}, {b:GetComponents()}
	for i = 1, 12 do
		assert(math.abs(first[i]-last[i]) <= (if i <= 3 then 0.002 else 0.0003))
	end
end
local checked, found = 0, 0
local function compare(a, b, slot, moved, copy)
	assert(a.ClassName == b.ClassName)
	assert(b.Name == (if rootSlots[slot] and copy then request.copy else a.Name))
	if a:IsA("BasePart") and not a:IsA("Terrain") then
		assert(a.Size == b.Size)
		if moved then
			close(assert(wanted[slot]), b.CFrame)
			checked += 1
		else close(a.CFrame, b.CFrame) end
	elseif a:IsA("Model") and moved then
		if a.PrimaryPart then
			assert(b.PrimaryPart and b.PrimaryPart:IsDescendantOf(b))
		elseif wanted[slot] then
			close(wanted[slot], b.WorldPivotData or b.WorldPivot)
		end
	end
	local left, right = a:GetChildren(), b:GetChildren()
	local j = 0
	for _, child in left do
		j += 1
		local nextSlot = slot + 1
		local match = rootSlots[nextSlot]
		if match then found += 1 end
		slot = compare(child, assert(right[j]), nextSlot, moved or (match and not request.copy), copy)
		if match and request.copy then
			j += 1
			assert(compare(child, assert(right[j]), nextSlot, true, true) == slot)
		end
	end
	assert(j == #right)
	return slot
end
compare(before, after, 0, false, false)
assert(found == (if request.with then 2 else 1))
assert(checked == serde.decode("json",fs.readFile("report.json")).parts)
fs.writeFile("checked", "ok")
