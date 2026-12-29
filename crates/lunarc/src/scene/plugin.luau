-- Lunarc v__VERSION__ · Local placement review for Roblox Studio
-- Only install this source as a local plugin. The JSON field is data.
-- No network calls, script imports, game saving or publishing.
if not plugin or not game:GetService("RunService"):IsStudio() then return end

local function executeScene(params,guard)
-- LUNARC_ENGINE
end

local jsonService = game:GetService("HttpService")
-- LUNARC_INPUT

local host = plugin :: any
local toolbar = host:CreateToolbar("Lunarc")
local launch = toolbar:CreateButton("LunarcPlace","Revisar una colocación de Lunarc","","Colocar")
launch.ClickableWhenViewportHidden = true
local settings = DockWidgetPluginGuiInfo.new(Enum.InitialDockState.Right,false,false,440,708,366,574)
local panel = host:CreateDockWidgetPluginGuiAsync("Lunarc.Scene.v1",settings)
panel.Title = "Lunarc · Colocar modelos"
panel.Name = "LunarcScene"

local rgb = Color3.fromRGB
local bg,ink,subtle = rgb(246,247,244),rgb(18,47,57),rgb(69,92,99)
local accent,white,muted = rgb(0,107,88),rgb(255,255,255),rgb(223,232,229)
local alert = rgb(168,51,32)
local function element(class,parent,id,x,y,width,height)
	local ui = Instance.new(class)
	ui.Name = id
	ui.BorderSizePixel = 0
	ui.Position = UDim2.new(0,x,0,y)
	ui.Size = UDim2.new(0,width,0,height)
	ui.BackgroundColor3 = bg
	ui.Parent = parent
	return ui
end
local function rounded(ui,n)
	local corner = Instance.new("UICorner")
	corner.CornerRadius = UDim.new(0,n)
	corner.Parent = ui
end
local surface = element("Frame",panel,"Panel",0,0,0,0)
surface.Size = UDim2.fromScale(1,1)
local function caption(id,text,y,h,fontSize,bold)
	local ui = element("TextLabel",surface,id,14,y,0,h)
	ui.Size = UDim2.new(1,-28,0,h)
	ui.BackgroundTransparency = 1
	ui.TextXAlignment = Enum.TextXAlignment.Left
	ui.TextColor3 = if bold then ink else subtle
	ui.TextSize = fontSize
	ui.Font = if bold then Enum.Font.BuilderSansBold else Enum.Font.BuilderSans
	ui.TextWrapped = true
	ui.TextTruncate = Enum.TextTruncate.AtEnd
	ui.Text = text
	return ui
end
local function control(parent,id,text)
	local ui = element("TextButton",parent,id,0,0,0,28)
	ui.TextSize = 13
	ui.Font = Enum.Font.BuilderSansBold
	ui.TextColor3 = ink
	ui.BackgroundColor3 = muted
	ui.Text = text
	rounded(ui,7)
	return ui
end
local function row(y,n,h)
	return function(i,id,text)
		local item = control(surface,id,text)
		item.Position = UDim2.new((i-1)/n,12-18*(i-1)/n,0,y)
		item.Size = UDim2.new(1/n,-6-18/n,0,h)
		return item
	end
end
local heading = caption("Title","LUNARC  /  ESCENA",6,34,14,true)
heading.TextColor3 = accent
heading.Size = UDim2.new(1,-244,0,34)
local function topButton(id,text,x,w)
	local ui = control(surface,id,text)
	ui.Position,ui.Size = UDim2.new(1,x,0,10), UDim2.fromOffset(w,26)
	return ui
end
local openFile = topButton("Open","Abrir JSON",-225,81)
local sample = topButton("Example","Ejemplo",-138,65)
local clear = topButton("Clear","Vaciar",-67,55)
local body = element("ScrollingFrame",surface,"Scroll",12,46,0,105)
body.Size = UDim2.new(1,-24,0,105)
body.BackgroundColor3 = white
body.AutomaticCanvasSize = Enum.AutomaticSize.Y
body.CanvasSize = UDim2.fromOffset(0,0)
body.ScrollBarThickness = 5
body.ScrollBarImageColor3 = subtle
rounded(body,8)
local input = element("TextBox",body,"Intent",9,7,0,90) :: TextBox
input.Size = UDim2.new(1,-22,0,90)
input.AutomaticSize = Enum.AutomaticSize.Y
input.BackgroundTransparency = 1
input.Text, input.PlaceholderText = "", "Pega la petición JSON de tu agente o usa la selección."
input.PlaceholderColor3,input.TextColor3 = subtle,ink
input.MultiLine,input.ClearTextOnFocus,input.TextWrapped = true,false,true
input.TextXAlignment,input.TextYAlignment = Enum.TextXAlignment.Left,Enum.TextYAlignment.Top
input.Font,input.TextSize = Enum.Font.Code,15

local pickLabel = caption("PickLabel","Usar la selección como",155,24,13,false)
pickLabel.Size = UDim2.new(1,-178,0,24)
local role = row(182,6,28)
local slots = {{"object","Objeto"},{"on","Apoyo"},{"near","Cerca"},{"face","Mira a"},{"front","Frente"},{"with","+Grupo"}}
local pickers = {}
for i, pair in {{"from","Inicio A"},{"to","Fin B"}} do
	local btn = control(surface,pair[1],pair[2])
	btn.Position,btn.Size=UDim2.new(1,-158+76*(i-1),0,154),UDim2.fromOffset(70,26)
	pickers[pair[1]] = btn
end
for i,entry in slots do pickers[entry[1]] = role(i,entry[1],entry[2]) end
local viewport = element("ViewportFrame",surface,"Preview",12,222,0,0) :: ViewportFrame
viewport.Size = UDim2.new(1,-24,1,-405)
viewport.BackgroundColor3 = rgb(30,47,60)
viewport.Ambient = rgb(182,200,210)
viewport.LightColor = rgb(235,240,237)
viewport.LightDirection = Vector3.new(-0.42,-1,-0.65)
rounded(viewport,10)
local placeholder = element("TextLabel",viewport,"Placeholder",0,0,0,0)
placeholder.Size = UDim2.fromScale(1,1)
placeholder.BackgroundTransparency = 1
placeholder.TextColor3 = rgb(193,214,221)
placeholder.TextSize,placeholder.Font = 15,Enum.Font.BuilderSansMedium
placeholder.Text = "Revisa la propuesta para ver los volúmenes"

local controls = row(0,3,27)
local top = controls(1,"Top","Planta")
local orbit = controls(2,"Orbit","Girar vista")
local toggle = controls(3,"Before","Ver origen")
for _,btn in {top,orbit,toggle} do btn.Position = UDim2.new(btn.Position.X.Scale,btn.Position.X.Offset,1,-175) end
local summary = caption("Summary","",0,40,15,true)
summary.Position = UDim2.new(0,14,1,-143)
local feedback = caption("Details","",0,43,13,false)
feedback.Position = UDim2.new(0,14,1,-103)
local action = row(0,2,37)
local review = action(1,"Review","Revisar")
local apply = action(2,"Apply","Aplicar en Studio")
review.Position,apply.Position = UDim2.new(0,12,1,-49),UDim2.new(0.5,3,1,-49)
review.BackgroundColor3,review.TextColor3 = ink,white

-- LUNARC_VIEW

local engine = game:GetService("RunService")
local idleText = "Revisa la posición antes de aplicar."
local reminder = "Las cajas aproximan la forma. Comprueba terreno y recorrido en Studio."
local problems = {
	notFound = "Busca las rutas correctas desde Workspace con el Explorador.",
	ambiguous = "Nombre repetido. Usa la selección o añade el sufijo #N.",
	front = "Usa como frente una pieza del modelo apartada de su centro.",
	editOnly = "Detén Play o la simulación y vuelve a revisar.",
	support = "Usa una pieza rectangular como apoyo.",
	target = "Elige un modelo o pieza de referencia.",
	group = "Elige grupos independientes. Los duplicados necesitan padres distintos.",
	linkedZone = "Incluye el modelo de la zona y sus colisiones con +Grupo.",
	attachment = "Elige dos Attachment directamente bajo piezas.",
	socket = "El conector de origen debe estar dentro del objeto principal.",
	unsafeCopy = "No se duplican jerarquías con código u objetos no archivables.",
	duplicate = "Ya existe ese nombre de copia.",
	locked = "Hay una pieza bloqueada en la selección.",
	selfReference = "La referencia debe quedar fuera del objeto y sus antecesores.",
	externalLink = "Hay una unión con otro objeto. Revisa el modelo.",
	lostContacts = "Se perderían contactos. Revisa los apoyos o elige otro destino.",
	segment = "Elige dos extremos separados sobre el apoyo.",
	collision = "Hay obstáculos. Cambia la referencia o prueba findFree.",
	outside = "El objeto sobresale de la base. Busca una posición más cerca del centro.",
	direction = "No hay una dirección definida. Elige otra referencia o usa near.",
	noRevision = "No se pudo comprobar la identidad de los objetos. Usa la copia local.",
	history = "Studio no inició el historial. No se movió nada.",
	cancelled = "Se canceló el cambio. Revisa la escena antes de repetir.",
	stale = "Cambió la escena. Vuelve a revisar antes de aplicar.",
	uncertain = "Comprueba la escena y el historial antes de repetir.",
}
local pending, lastReport
local busy = false
local function message(title,text,tint)
	summary.Text,summary.TextColor3 = title,tint or ink
	feedback.Text = text or reminder
end
local function arm(value)
	pending = value
	local ready = value ~= nil and not before
	apply.Active = ready
	apply.AutoButtonColor = ready
	apply.BackgroundColor3 = if ready then accent else muted
	apply.TextColor3 = if ready then white else subtle
end
local function invalidate(title,text,tint)
	arm(nil)
	lastReport = nil
	before = false
	toggle.Text = "Ver origen"
	placeholder.Visible = true
	drawScene(nil)
	message(title or idleText,text,tint)
end
local function fail(reason)
	invalidate("Revisa la petición",reason,alert)
end
local function isEdit()
	return panel.Enabled and engine:IsStudio() and engine:IsEdit() and not engine:IsRunning()
end
local function operation(args)
	local title = if args.copy then "Duplicar " .. args.object .. " → " .. args.copy else "Mover " .. args.object
	if args.count and args.count > 1 then title ..= " × " .. args.count end
	if args.with then title ..= "  +  " .. args.with end
	return title
end
local function inspect()
	if busy then return end
	invalidate()
	if not isEdit() then
		fail(problems.editOnly)
		return
	end
	local args, issue = parseIntent(input.Text)
	if not args then
		fail(issue)
		return
	end
	local response = executeScene(args,nil)
	lastReport = response
	if response.boxes then
		drawScene(response)
		placeholder.Visible = false
	end
	if not response.ok then
		local reason = problems[response.reason] or "Revisa los objetos, sus dimensiones y los límites de la escena."
		if response.reason == "collision" and response.segment then
			reason = "Mueve las marcas o reduce el número de copias. No se ha colocado ninguna pieza."
		end
		local first = if response.blockers then response.blockers[1] elseif response.lostContacts then response.lostContacts[1] else response.pairedWith
		local prefix = if response.failedIndex then "Posición " .. response.failedIndex .. " · " else "Revisar · "
		message(if first then prefix .. first else prefix .. "Sin colocación válida",reason,alert)
		return
	end
	if not response.revision then
		message("Solo vista previa",problems.noRevision,alert)
		return
	end
	local point = response.after
	local description = string.format("%d piezas · Centro (%.2f, %.2f, %.2f) studs",response.parts,point[1],point[2],point[3])
	if response.placements then description = string.format("%d posiciones · %d piezas · Un solo cambio",#response.placements,response.parts) end
	if response.clipped then description ..= " · Vista parcial" end
	if response.lostContacts then
		message(operation(args),string.format("Pérdidas de contacto · %d de %d\n%s",response.lostCount,response.contactCount,response.lostContacts[1]),alert)
	else
		message(operation(args),description .. "\nRevisa mallas y terreno. Deshacer revierte el cambio.",accent)
	end
	arm({source=input.Text,revision=response.revision})
end
local function performReview()
	local checked = pcall(inspect)
	if not checked then fail("No se pudo calcular la propuesta en este lugar.") end
end
local function commit()
	if busy or not pending or before then return end
	local proposal = pending
	arm(nil)
	if input.Text ~= proposal.source or not isEdit() then
		fail(problems.stale)
		return
	end
	local args, issue = parseIntent(proposal.source)
	if not args then
		fail(issue)
		return
	end
	args.draw = false
	busy = true
	local complete, result = pcall(executeScene,args,proposal.revision)
	busy = false
	if not complete then
		invalidate("Resultado sin confirmar",problems.uncertain,alert)
		return
	end
	if not result.ok or not result.applied or result.history ~= "committed" then
		local problem = problems[result.reason]
		invalidate(if problem and result.reason ~= "uncertain" then "Cambio interrumpido" else "Revisa la escena",
			problem or problems.uncertain,alert)
		return
	end
	local name = if result.placements then #result.placements .. " posiciones" else result.destination
	invalidate("Cambio registrado · " .. name,"Comprueba la escena. En Studio puedes usar Deshacer para revertir.",accent)
end

for key,button in pickers do
	button.MouseButton1Click:Connect(function()
		if busy then return end
		local path,problem = fromSelection()
		if not path then
			fail(problem)
			return
		end
		local values,issue = decode(if string.find(input.Text,"%S") then input.Text else "{}")
		if not values then
			fail(issue)
			return
		end
		values[key] = path
		input.Text = jsonService:JSONEncode(values)
	end)
end

openFile.MouseButton1Click:Connect(function()
	if busy then return end
	invalidate()
	busy = true
	local read,bodyText = pcall(function()
		local service = game:GetService("StudioService") :: any
		local file = service:PromptImportFileAsync({"json"})
		if not file then return nil end
		assert(file.Size > 0 and file.Size <= maxBytes)
		return file:GetBinaryContents()
	end)
	busy = false
	if not read then
		fail("Elige un archivo JSON de hasta 12 KiB o pega sus campos.")
		return
	end
	if bodyText then
		local valid,issue = decode(bodyText)
		if not valid then
			fail(issue)
			return
		end
		input.Text = bodyText
	end
end)

sample.MouseButton1Click:Connect(function()
	if not busy then
		input.Text = '{"object":"Banco","copy":"Banco Este","on":"Plaza","beside":"Camino","side":"right","gap":1,"face":"Fuente","findFree":true}'
	end
end)
clear.MouseButton1Click:Connect(function() if not busy then input.Text = "" end end)
input:GetPropertyChangedSignal("Text"):Connect(function() invalidate() end)
review.MouseButton1Click:Connect(performReview)
apply.MouseButton1Click:Connect(commit)
top.MouseButton1Click:Connect(function()
	above = not above
	top.Text = if above then "Vista 3D" else "Planta"
	focus()
end)
orbit.MouseButton1Click:Connect(function()
	angle += math.pi/4
	above = false
	top.Text = "Planta"
	focus()
end)
toggle.MouseButton1Click:Connect(function()
	if not lastReport or not lastReport.boxes then return end
	before = not before
	toggle.Text = if before then "Ver destino" else "Ver origen"
	arm(pending)
	drawScene(lastReport)
end)

launch.Click:Connect(function() panel.Enabled = not panel.Enabled end)
panel:GetPropertyChangedSignal("Enabled"):Connect(function()
	launch:SetActive(panel.Enabled)
	invalidate()
end)
local watching = engine.Heartbeat:Connect(function()
	if pending and not isEdit() then invalidate("Solo en edición",problems.editOnly,alert) end
end)
host.Unloading:Connect(function()
	watching:Disconnect()
	panel:Destroy()
end)
launch:SetActive(panel.Enabled)
invalidate()
