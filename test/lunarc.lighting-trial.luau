--!nocheck
-- Deterministic scheduler. Exercise the actual generated code on real Lune
-- instances with mocked Studio/Play state and property-write failures.
local fs=require("@lune/fs")
local r=require("@lune/roblox")
local luau=require("@lune/luau")
local mode,case=table.unpack(require("@lune/process").args)
local scene=r.Instance.new("DataModel")
local light=scene:GetService("Lighting")
local world=scene:GetService("Workspace")
local camera=world.CurrentCamera
local function item(kind,parent)
	local obj=r.Instance.new(kind)
	obj.Parent=parent
	return obj
end
local part,other=item("Part",world),item("Part",world)
part.Reflectance,other.Reflectance=0.5,0.99
light.Brightness,light.ExposureCompensation=4,0.25
local air=item("Atmosphere",light)
air.Glare,air.Haze=2,3
local bloom=item("BloomEffect",light)
local cBloom=item("BloomEffect",camera)
local off=item("BloomEffect",light)
off.Enabled=false
local nested=item("BloomEffect",item("Folder",light))
local rays=item("SunRaysEffect",camera)
local tone=item("ColorCorrectionEffect",light)
-- Store defaults explicitly so a restored Enabled=true has the same XML.
for _,effect in {bloom,cBloom,nested,rays,tone} do effect.Enabled=true end
local tableByMode={
	exposure={light,"ExposureCompensation",-0.25},sun={light,"Brightness",3.4},bloom={bloom,"Enabled",false},
	correction={tone,"Enabled",false},rays={rays,"Enabled",false},glare={air,"Glare",0},reflection={part,"Reflectance",0},
}
local target,key,wanted=table.unpack(tableByMode[mode])
local callbacks,sharedEnv,notes={}, {}, {}
local services={
	RunService={
		IsStudio=function() return case~="game" end,
		IsRunning=function()return case~="edit" end,
		IsClient=function()return case~="server" end,
	},
	Players={LocalPlayer=if case=="no-player" then nil else {}},
	Workspace=world,Lighting=light,
	Selection={Get=function()return if case=="many" then {part,other} else {part}end},
}
if case=="write-failure" then
	-- The first Bloom has been disabled when the second write fails.
	local blocked=setmetatable({},{
		__index=function(_,field)
			if field=="IsA" then return function(_,name)return cBloom:IsA(name)end end
			return cBloom[field]
		end,
		__newindex=function()error("access denied")end,
	})
	services.Workspace={CurrentCamera={GetChildren=function()return {blocked}end}}
end
local globals={
	game={GetService=function(_,name)return assert(services[name])end},
	task={delay=function(seconds,callback)
		assert(seconds==7)
		if case=="schedule-failure" then error("timer unavailable")end
		table.insert(callbacks,callback)
	end},
	shared=sharedEnv,assert=assert,error=error,pcall=pcall,tostring=tostring,typeof=typeof,table=table,string=string,math=math,
	print=function(msg)table.insert(notes,msg)end,warn=function(msg)table.insert(notes,msg)end,
}
local script=luau.load(fs.readFile(mode..".luau"),{environment=globals,injectGlobals=false})
local before=r.serializePlace(scene,true)
local ok,message=pcall(script)
if case=="normal" or case=="external" then
	assert(ok,message)
	assert(#callbacks==1 and #notes==1)
	if typeof(wanted)=="boolean" then assert(target[key]==wanted) else assert(math.abs(target[key]-wanted)<0.0001) end
	assert(nested.Enabled and not off.Enabled)
	assert(cBloom.Enabled==(mode~="bloom"))
	assert(not pcall(script),"two trials overlapped")
	assert(#callbacks==1)
	if case=="external" then light.Brightness=2.25 end
	callbacks[1]()
	assert(not next(sharedEnv))
	if case=="external" then
		assert(light.Brightness==2.25 and string.find(notes[#notes],"Sin restaurar"))
		light.Brightness=4
	else
		assert(string.find(notes[#notes],"restaurados"))
		script()
		callbacks[1]()
		assert(next(sharedEnv),"an old timer cancelled the next test")
		callbacks[2]()
	end
else
	assert(not ok)
	assert(not next(sharedEnv))
	assert(#callbacks==(if case=="write-failure" then 1 else 0),message)
	if callbacks[1] then callbacks[1]() end
end
assert(not next(sharedEnv) and r.serializePlace(scene,true)==before,"residual edits")
print("ok")
