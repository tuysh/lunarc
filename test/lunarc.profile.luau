--!nocheck
-- Run exactly the generated query with simulated Stats and Play signals.
-- Times are deterministic fixture values, never measurements from Studio.
local fs = require("@lune/fs")
local serde = require("@lune/serde")
local luau = require("@lune/luau")
local path,side,mode,prefix = table.unpack(require("@lune/process").args)
local client = side=="client"
local now,round,links = 0,0,0
local emitted = {}
local size = {X=1280,Y=720}
local stats = {GetTotalMemoryUsageMb=function() return 320.25+now*0.01 end}
local onChange
local event = {Connect=function(_,fn)
	links+=1
	onChange=fn
	return {Disconnect=function() links-=1 end}
end}
local clock = {Wait=function()
	now+=1
	if mode=="viewport" and now==8 then size.X+=10 end
	if mode=="players" and now==11 then onChange() end
	local t = if now%10==0 then 0.019 else 0.0155
	if now<=10 then t=0.350 end
	stats.FrameTime = if mode=="unavailable" then nil else t
	stats.HeartbeatTime = t/2
	stats.PhysicsStepTime = t/10
end}
local run={
	IsStudio=function() return mode~="live" end,
	IsEdit=function() return mode=="edit" end,
	IsRunning=function() return mode~="paused" end,
	IsClient=function() return client end,
	IsServer=function() return not client end,
	PreRender=if client then clock else nil,
	Heartbeat=if client then nil else clock,
}
local services = {
	RunService=run,
	Stats=stats,
	Players={GetPlayers=function() return {true,true} end,PlayerAdded=event,PlayerRemoving=event},
	HttpService={
		GenerateGUID=function(_,braces)
			assert(not braces)
			round+=1
			return string.format("%s-1234-4222-9090-%012d",prefix,round)
		end,
		JSONEncode=function(_,value) return serde.encode("json",value) end,
	},
}
local env={
	game={GetService=function(_,key) return assert(services[key],key) end},
	workspace={CurrentCamera=if client then {ViewportSize=size} else nil},
	settings=function()
		assert(mode~="forbidden")
		return {Diagnostics={RobloxVersion="0.671.0.1055"}}
	end,
	print=function(line)
		assert(links==0,"printed before the end of sampling")
		table.insert(emitted,line)
	end,
	assert=assert,math=math,type=type,pcall=pcall,error=error,table=table,
}
local sample=luau.load(fs.readFile(path),{environment=env,injectGlobals=false})
local ok,result=pcall(sample)
assert(links==0)
if mode=="normal" then
	assert(ok,result)
	assert(now==70*round and round>0)
	if result then
		assert(#emitted==0)
		print(result)
	else
		print(table.concat(emitted,"\n"))
	end
else
	assert(not ok and #emitted==0,"invalid context accepted or leaked partial data")
end
