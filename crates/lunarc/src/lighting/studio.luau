local http=game:GetService("HttpService")
local selected = __SELECTION__
assert(not selected or #selected>0,"Selecciona al menos un objeto en Workspace.")
local payload=http:JSONEncode(measure(game,true,selected))
local id=http:GenerateGUID(false)
local lines={}
local total=math.ceil(#payload/__CHUNK__)
for i=1,total do
	local chunk=string.sub(payload,1+(i-1)*__CHUNK__,i*__CHUNK__)
	table.insert(lines,string.format("LUNARC_LIGHT_1 %s %d/%d %s !",id,i,total,chunk))
end
__OUTPUT__
