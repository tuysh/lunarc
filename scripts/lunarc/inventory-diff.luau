-- Multiset comparison preserves duplicate names. Only unique, unchanged scripts
-- can be classified as moves. Ambiguous copies remain additions and removals.
local serde = require("@lune/serde")

local function location(entry)
	return serde.encode("json", entry.path)
end

local function fingerprint(entry)
	return serde.encode("json", { entry.sha256, entry.className, entry.runContext or "", entry.disabled or false })
end

local function key(entry)
	return serde.encode("json", { entry.path, entry.classes, fingerprint(entry) })
end

local function sort(entries)
	local keys = {}
	for _, entry in entries do
		keys[entry] = key(entry)
	end
	table.sort(entries, function(a, b)
		return keys[a] < keys[b]
	end)
end

local function unique(entries)
	local result = {}
	for _, entry in entries do
		local identity = fingerprint(entry)
		result[identity] = result[identity] == nil
	end
	return result
end

local function pair(before, after, identity, visit)
	local groups = {}
	for i = #after, 1, -1 do
		local entry = after[i]
		local id = identity(entry)
		if id then
			groups[id] = groups[id] or {}
			table.insert(groups[id], entry)
		end
	end
	local matched, left, right = {}, {}, {}
	for _, entry in before do
		local id = identity(entry)
		local candidates = id and groups[id]
		if candidates and #candidates > 0 then
			local nextEntry = table.remove(candidates)
			matched[nextEntry] = true
			if visit then
				visit(entry, nextEntry)
			end
		else
			table.insert(left, entry)
		end
	end
	for _, entry in after do
		if not matched[entry] then
			table.insert(right, entry)
		end
	end
	return left, right
end

local function compare(before, after)
	local changes = {}
	local oldUnique, newUnique = unique(before), unique(after)
	local left, right = pair(before, after, key)
	left, right = pair(left, right, location, function(old, new)
		local fields = {}
		for _, name in { "sha256", "className", "runContext", "disabled" } do
			if old[name] ~= new[name] then
				table.insert(fields, if name == "sha256" then "source" else name)
			end
		end
		if serde.encode("json", old.classes) ~= serde.encode("json", new.classes) and old.className == new.className then
			table.insert(fields, "classes")
		end
		table.insert(changes, { kind = "modified", before = old, after = new, fields = fields })
	end)
	left, right = pair(left, right, function(entry)
		local id = fingerprint(entry)
		return if oldUnique[id] and newUnique[id] then id else nil
	end, function(old, new)
		table.insert(changes, { kind = "moved", before = old, after = new })
	end)
	for _, entry in left do
		table.insert(changes, { kind = "removed", before = entry })
	end
	for _, entry in right do
		table.insert(changes, { kind = "added", after = entry })
	end
	return changes
end

return { compare = compare, sort = sort }
