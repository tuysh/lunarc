-- Only flat, declarative arguments from lunarc_place. In particular,
-- no code, Studio/window ID, confirmation, output path or action flag.
local maxBytes = 12288
local textFields = {
	object=true, with=true, on=true, at=true, near=true, beside=true,
	from=true, side=true, face=true, front=true, copy=true, snap=true, to=true,
}
local numericFields = {count={1,16}, step={0.05,100}, turn={-360,360}, gap={0,10000}}
local sides = {left=true, right=true, front=true, back=true}
local function validText(value)
	return type(value) == "string" and #value <= 512 and utf8.len(value)
		and not string.find(value, "%c") and string.find(value, "%S")
end
local function decode(body)
	if #body > maxBytes or not utf8.len(body) or not string.match(body,"^%s*{") then
		return nil,"Usa un objeto JSON de hasta 12 KiB."
	end
	local parsed, fields = pcall(function() return jsonService:JSONDecode(body) end)
	if not parsed or type(fields) ~= "table" then return nil,"Revisa la sintaxis del JSON." end
	-- Count keys in the original flat object. Do not silently accept null
	-- or duplicate fields that a decoder could drop (e.g. the copy name).
	local quoted, slash, count = false,false,0
	for i = 1, #body do
		local char = string.sub(body,i,i)
		if slash then
			slash = false
		elseif quoted and char == "\\" then
			slash = true
		elseif char == '"' then
			quoted = not quoted
		elseif not quoted and char == ":" then
			count += 1
		end
	end
	for field, value in fields do
		count -= 1
		if textFields[field] then
			if not validText(value) then return nil,"Revisa el texto de " .. field .. "." end
		elseif numericFields[field] then
			local range = numericFields[field]
			if type(value)~="number" or value~=value or value<range[1] or value>range[2] then
				return nil,"Revisa el número de " .. field .. "."
			end
		elseif field == "findFree" or field == "opposed" or field == "keepContacts" then
			if type(value) ~= "boolean" then return nil,"Usa true o false para " .. field .. "." end
		else
			return nil,"Solo se admiten los campos de lunarc_place."
		end
	end
	if count ~= 0 then return nil,"Revisa las claves repetidas o con valor null." end
	return fields
end

local function parseIntent(body)
	local args, problem = decode(body)
	if not args then return nil,problem end
	if not args.object then return nil,"Elige un objeto o modelo." end
	if args.with == args.object then return nil,"El segundo grupo debe ser independiente." end
	if args.copy and args.keepContacts then return nil,"keepContacts solo se aplica al mover." end
	if args.copy and (#args.copy > 100 or string.match(args.copy,"^%s") or string.match(args.copy,"%s$")) then
		return nil,"Usa un nombre de copia de hasta 100 bytes sin espacios en los extremos."
	end
	if args.near then
		if args.beside or args.at then return nil,"Elige solo una referencia entre at, near y beside." end
		args.at, args.near, args.findFree = args.near, nil, true
	end
	if args.from then
		if not args.on or not args.to or args.from == args.to or args.at or args.beside or args.findFree or args.step or args.snap or args.opposed then
			return nil,"Usa on, from y to con dos puntos distintos sin otra ubicación ni búsqueda."
		end
		if args.count and (args.count%1~=0 or (args.count>1 and (not args.copy or #args.copy+1+#tostring(args.count)>100))) then
			return nil,"Usa count entero de 1 a 16 y copy con espacio para la numeración."
		end
	elseif args.count then
		return nil,"Usa count con from y to."
	elseif args.snap or args.to or args.opposed then
		if not args.snap or not args.to or args.face or args.turn or args.on then
			return nil,"Para encajar usa snap y to sin face, turn ni on."
		end
	end
	if args.front and not args.face then return nil,"Elige hacia dónde mirar con face." end
	if args.beside then
		if args.at or not sides[args.side] then return nil,"Usa beside con side y sin at." end
	elseif args.side or args.gap then
		return nil,"Indica beside para elegir un lado o margen."
	end
	if not args.on and (args.beside or args.at or args.findFree) then return nil,"Falta la superficie de apoyo on." end
	if args.step and not args.findFree then return nil,"step necesita near o findFree." end
	if not (args.snap or args.on or args.face or args.turn) then return nil,"Elige apoyo, orientación o encaje." end
	args.action, args.draw = "place", true
	return args
end

-- Use the same escaping rules as scene list, counting exact sibling names.
local function fromSelection()
	local set = game:GetService("Selection"):Get()
	if #set ~= 1 then return nil,"Selecciona un único objeto en el Explorador." end
	local cursor = set[1]
	local path, depth = "",0
	local workspaceRoot = game:GetService("Workspace")
	while cursor and cursor ~= workspaceRoot do
		depth += 1
		local parent,name = cursor.Parent,cursor.Name
		if not parent or depth > 96 or not validText(name) then break end
		local element = string.gsub(string.gsub(string.gsub(name, "~","~0"),"/","~1"),"#","~2")
		local count,index = 0,0
		for _, obj in parent:GetChildren() do
			if obj.Name == name then
				count += 1
				if obj == cursor then index = count end
			end
		end
		if count>1 then element ..= "#" .. index end
		path = if path=="" then element else element .. "/" .. path
		cursor = parent
	end
	if cursor ~= workspaceRoot or not validText(path) then return nil,"Elige un objeto dentro de Workspace." end
	return path
end
