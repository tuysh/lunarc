-- Lunarc. Execute in the matching Studio Play context, never in a live server.
-- No network request or change to game objects. Print only after sampling.
local run = game:GetService("RunService")
local stats = game:GetService("Stats")
local players = game:GetService("Players")
local http = game:GetService("HttpService")
local side = "__SIDE__"
local scene, setup, build = __LABELS__
local frames, warmup, repetitions = __FRAMES__, __WARMUP__, __REPETITIONS__
local client = side == "client"
local clock = if client then run.PreRender else run.Heartbeat
local function check()
	assert(run:IsStudio() and run:IsRunning() and not run:IsEdit(), "Usa Studio en Play, sin pausar.")
	assert(run:IsClient()==client and run:IsServer()~=client, "Selecciona el contexto de " .. side .. " en Play.")
end
local function viewport()
	if not client then return 0,0 end
	local camera = assert(workspace.CurrentCamera, "Falta la cámara del cliente.")
	local size = camera.ViewportSize
	assert(size.X >= 1 and size.Y >= 1, "No se pudo medir la ventana.")
	return math.round(size.X),math.round(size.Y)
end
local function micros(seconds)
	assert(seconds >= 0 and seconds <= 60, "Duración no disponible en este contexto.")
	return math.round(seconds*1000000)
end
local function memory()
	local mb = stats:GetTotalMemoryUsageMb()
	assert(mb >= 0 and mb <= 1000000, "No hay una medida de memoria válida.")
	return math.round(mb*1000)
end
check()
local width,height = viewport()
-- This read requires Studio command bar permissions (PluginSecurity).
local accessible,engine = pcall(function() return (settings().Diagnostics :: any).RobloxVersion end)
assert(accessible and type(engine)=="string" and #engine>0, "Lee la versión del motor desde la barra de comandos de Studio.")
local count = #players:GetPlayers()
local changed = false
local function onChange()
	changed = true
end
local joined,leaving = players.PlayerAdded:Connect(onChange),players.PlayerRemoving:Connect(onChange)
local function verify()
	check()
	local w,h = viewport()
	assert(w==width and h==height, "Cambió el tamaño de la ventana. Repite la medición.")
	assert(not changed,"Cambió el grupo de jugadores. Repite la medición.")
end
local function sample()
	local batches = {}
	for round=1,repetitions do
		local data = table.create(frames*2)
		local id = http:GenerateGUID(false)
		for _=1,warmup do
			clock:Wait()
			verify()
		end
		local before = memory()
		for i=1,frames do
			clock:Wait()
			local elapsed = if client then stats.FrameTime else stats.HeartbeatTime
			data[i*2-1] = micros(elapsed)
			data[i*2] = micros(stats.PhysicsStepTime)
			verify()
		end
		-- GetPlayers allocates a table. Keep it off the measured path.
		assert(#players:GetPlayers()==count,"Cambió el número de jugadores. Repite la medición.")
		table.insert(batches, {id=id,before=before,finish=memory(),data=data})
	end
	return batches
end
local ok,batches = pcall(sample)
joined:Disconnect()
leaving:Disconnect()
if not ok then error(batches,0) end
local lines = {}
local conditions = {frames=frames, warmup=warmup, scene=scene, setup=setup, side=side, engine=engine,
	width=width, height=height, players=count}
for _,batch in batches do
	for start=1,frames,__BLOCK__ do
		local last = math.min(frames,start+__BLOCK__-1)
		local chunk = {
			run=batch.id, offset=start-1, build=build, conditions=conditions,
			memory={batch.before,batch.finish},
			us=table.move(batch.data,2*start-1,2*last,1,{}),
		}
		table.insert(lines, "LunarcPerf1 " .. http:JSONEncode(chunk))
	end
end
