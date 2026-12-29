-- Lunarc · TEMPORARY VISUAL TEST. Run manually in the command bar of
-- a Studio Play client only, on a copy. This script does not save or publish.
-- Stop Play if the client closes or an external script interrupts the test.
local mode = "__MODE__"
local seconds = __SECONDS__
local run = game:GetService("RunService")
assert(run:IsStudio() and run:IsRunning() and run:IsClient() and game:GetService("Players").LocalPlayer,
	"Abre una copia en Play y selecciona el cliente local en Studio.")
local key = "LunarcLightingTrial1"
assert(shared[key] == nil,"Espera a que termine la prueba de luz anterior.")
local lighting = game:GetService("Lighting")
local world = game:GetService("Workspace")
local changes = {}

local function plan(obj,field,nextValue)
	local old = obj[field]
	if old == nextValue then return end
	table.insert(changes,{obj=obj,field=field,old=old,nextValue=nextValue})
end

if mode == "exposure" then
	plan(lighting,"ExposureCompensation",math.max(-5,lighting.ExposureCompensation-0.5))
elseif mode == "sun" then
	plan(lighting,"Brightness",lighting.Brightness*0.85)
elseif mode == "glare" then
	local air = lighting:FindFirstChildOfClass("Atmosphere")
	if air and air.Haze>0 then plan(air,"Glare",0) end
elseif mode == "reflection" then
	local selected = game:GetService("Selection"):Get()
	assert(#selected==1 and selected[1]:IsA("BasePart") and not selected[1]:IsA("Terrain")
		and selected[1]:IsDescendantOf(world),"Selecciona una sola pieza de Workspace en el cliente.")
	plan(selected[1],"Reflectance",0)
else
	local classes = {bloom="BloomEffect",correction="ColorCorrectionEffect",rays="SunRaysEffect"}
	local class = assert(classes[mode],"Modo no válido.")
	for _, parent in {lighting,world.CurrentCamera} do
		for _, effect in parent:GetChildren() do
			if effect.ClassName==class and effect:IsA("PostEffect") and effect.Enabled then
				plan(effect,"Enabled",false)
			end
		end
	end
end
assert(#changes>0,"No hay valores que cambien en esta prueba.")
assert(#changes<=64,"Demasiados efectos para una sola prueba.")
local ticket = {}
local function restore()
	if shared[key] ~= ticket then return end
	local skipped=0
	for i=#changes,1,-1 do
		local item=changes[i]
		if not item.started then continue end
		local ok,done=pcall(function()
			local current=item.obj[item.field]
			if current==item.old then return true end
			-- A script or designer may have changed the value during the trial.
			if current~=item.applied then return false end
			item.obj[item.field]=item.old
			return item.obj[item.field]==item.old
		end)
		if not ok or not done then skipped+=1 end
	end
	shared[key]=nil
	if skipped>0 then
		warn("Lunarc · Sin restaurar "..skipped.." de "..#changes..". Revisa los cambios externos y detén Play.")
	else
		print("Lunarc · Valores originales restaurados en el cliente.")
	end
end

-- Schedule cleanup before changing the first property. The callback checks
-- the ticket so an earlier failure can never undo a subsequent experiment.
task.delay(seconds,restore)
shared[key]=ticket
local ok=pcall(function()
	for _,item in changes do
		assert(item.obj[item.field]==item.old)
		item.started=true
		item.applied=item.nextValue
		item.obj[item.field]=item.nextValue
		local actual=item.obj[item.field]
		if typeof(actual)=="number" then
			assert(math.abs(actual-item.nextValue)<0.00001)
		else
			assert(actual==item.nextValue)
		end
		item.applied=actual
	end
end)
if not ok then
	restore()
	error("No se completó la prueba de luz. Revisa el cliente antes de repetir.")
end
local first=changes[1]
print(string.format("Lunarc · %s durante %d s · %s de %s a %s · Cambios %d",mode,seconds,first.field,tostring(first.old),tostring(first.nextValue),#changes))
