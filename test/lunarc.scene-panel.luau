-- A deterministic plugin host for the same Studio mock. This can exercise
-- handlers, camera motion, scene mutations and history, not Studio rendering.
local r = require("@lune/roblox")
local fs = require("@lune/fs")
local serde = require("@lune/serde")
local env = require("@lune/process").env
local function signal()
	local list = {}
	return {
		Connect = function(_,fn)
			list[fn]=true
			return {Disconnect=function() list[fn]=nil end}
		end,
		fire = function(...)
			for fn in list do fn(...) end
		end,
	}
end

return function(globals,services,trace)
	local ui, controls, props = {},{},{}
	local toolbar = {Click=signal(),SetActive=function(self,v) self.active=v end}
	local function element(kind)
		assert(table.find({"Frame","TextButton","TextBox","TextLabel","ScrollingFrame","UICorner","ViewportFrame","Camera","WorldModel","Part","DockWidgetPluginGui"},kind),kind)
		local changes = {}
		local fields = {ClassName=kind,Enabled=false,AbsoluteSize=r.Vector2.new(411,270),MouseButton1Click=signal()}
		function fields.GetPropertyChangedSignal(_,name)
			if not changes[name] then changes[name]=signal() end
			return changes[name]
		end
		local instance = setmetatable({},{
			__index=fields,
			__newindex=function(self,key,value)
				local changed = value ~= fields[key]
				fields[key]=value
				if key=="Name" and kind~="Part" then ui[value]=self end
				if key=="Parent" then
					if kind=="Part" and value then assert(value.ClassName=="WorldModel") end
					assert(value~=services.Workspace)
				end
				if changed and changes[key] then changes[key].fire() end
			end,
		})
		function fields.ClearAllChildren()
			for obj in props do
				if obj.Parent == instance then obj.Parent=nil end
			end
		end
		function fields.Destroy() fields.destroyed=true end
		if kind=="Part" then props[instance]=true end
		if kind=="TextButton" then table.insert(controls,instance) end
		return instance
	end
	local widget = element("DockWidgetPluginGui")
	globals.plugin = {
		Unloading=signal(),
		CreateToolbar=function() return {CreateButton=function() return toolbar end} end,
		CreateDockWidgetPluginGuiAsync=function() return widget end,
	}
	globals.type = type
	globals.Instance={new=element}
	globals.UDim,globals.UDim2,globals.Color3 = r.UDim,r.UDim2,r.Color3
	globals.DockWidgetPluginGuiInfo={new=function(...) return {...} end}
	local enums = globals.Enum
	for _,name in {"InitialDockState","Font","TextXAlignment","TextYAlignment","AutomaticSize","Material","TextTruncate"} do
		enums[name]=setmetatable({},{__index=function(_,k) return k end})
	end
	local world=services.Workspace
	local choice,body = {},fs.readFile(env.STUDIO_INTENT)
	services.Selection={Get=function() return choice end}
	services.StudioService={PromptImportFileAsync=function(_,extensions)
		assert(extensions[1]=="json")
		return {Size=#body,GetBinaryContents=function() return body end}
	end}
	local edit=true
	services.RunService.Heartbeat=signal()
	services.RunService.IsEdit=function() return edit end
	local function click(id)
		assert(ui[id],id).MouseButton1Click.fire()
	end
	local function previewCount(name)
		local n=0
		for obj in props do
			if obj.Parent then
				assert(obj.Parent.Parent==ui.Preview and obj.Anchored and not obj.CanCollide)
				if not name or obj.Name == name then n+=1 end
			end
		end
		return n
	end
	local function checkLayout(width,height)
		local frames = {}
		for _,control in controls do
			local pos, extent = control.Position,control.Size
			local x = pos.X.Scale*width + pos.X.Offset
			local y = pos.Y.Scale*height + pos.Y.Offset
			local w = extent.X.Scale*width + extent.X.Offset
			local h = extent.Y.Scale*height + extent.Y.Offset
			assert(x>=0 and y>=0 and x+w<=width and y+h<=height,control.Name)
			assert(w>=50 and h>=26,control.Name)
			for _,prev in frames do
				assert(x+w<=prev.x or y+h<=prev.y or prev.x+prev.w<=x or prev.y+prev.h<=y,control.Name)
			end
			table.insert(frames,{x=x,y=y,w=w,h=h})
		end
		local box = ui.Preview.Size
		assert(box.X.Scale*width+box.X.Offset>=330 and box.Y.Scale*height+box.Y.Offset>=165)
	end
	return function()
		local size=#world:GetDescendants()
		assert(#controls>=14 and not ui.Apply.Active and not widget.Enabled)
		checkLayout(366,574)
		checkLayout(440,708)
		checkLayout(720,820)
		toolbar.Click.fire()
		assert(widget.Enabled and toolbar.active)
		click("Apply")
		click("Example")
		click("Review")
		assert(ui.Apply.Active and previewCount()>4,ui.Details.Text)
		assert(#world:GetDescendants()==size and #trace==0)
		local camera=ui.Preview.CurrentCamera
		local original=camera.CFrame
		click("Top")
		assert(camera.CFrame~=original)
		click("Orbit")
		assert(camera.CFrame~=original)
		click("Before")
		assert(ui.Before.Text=="Ver destino" and previewCount()>0)
		assert(not ui.Apply.Active)
		click("Apply")
		assert(#trace==0)
		click("Before")
		assert(ui.Apply.Active)
		ui.Intent.Text ..= " "
		assert(not ui.Apply.Active and previewCount()==0)
		click("Apply")
		assert(#trace==0)
		ui.Intent.Text = '{"object":"Banco","on":"Plaza","copy":"Fila","count":3,"face":"Fuente"}'
		choice={world.Plaza.Inicio}
		click("from")
		choice={world.Plaza.Fin}
		click("to")
		click("Review")
		assert(ui.Apply.Active and string.find(ui.Details.Text,"3 posiciones"),ui.Details.Text)
		assert(previewCount("after")==12 and previewCount("arrow")==9 and previewCount("conflict")==0)
		click("Before")
		assert(previewCount("before")==4 and previewCount("after")==0 and previewCount("arrow")==0)
		click("Before")
		local row = serde.decode("json",ui.Intent.Text)
		row.count=5
		ui.Intent.Text=serde.encode("json",row)
		click("Review")
		assert(not ui.Apply.Active and string.find(ui.Summary.Text,"Posición 2"),ui.Summary.Text)
		assert(previewCount("conflict")==4 and previewCount("after")==16)
		click("Apply")
		assert(#world:GetDescendants()==size and #trace==0)
		ui.Intent.Text = '{"object":"Farol","snap":"Farol/Base","to":"Farola/Arriba"}'
		click("Review")
		assert(ui.Apply.Active and string.find(ui.Details.Text,"Plaza"),ui.Details.Text)
		ui.Intent.Text = '{"object":"Farol","snap":"Farol/Base","to":"Farola/Arriba","keepContacts":true}'
		click("Review")
		assert(not ui.Apply.Active and string.find(ui.Details.Text,"contactos"),ui.Details.Text)
		click("Apply")
		assert(#trace==0)
		for _,text in {
			'{"object":"Banco","on":"Plaza","from":"Plaza/Inicio"}',
			'{"object":"Banco","on":"Plaza","count":1}',
			'{"object":"Banco","on":"Plaza","from":"Plaza/Inicio","to":"Plaza/Fin","count":2}',
			'{"object":"Banco","on":"Plaza","from":"Plaza/Inicio","to":"Plaza/Fin","count":1.5,"copy":"Fila"}',
			'{"object":"Banco","on":"Plaza","from":"Plaza/Inicio","to":"Plaza/Fin","count":17,"copy":"Fila"}',
			'{"object":"Farol","turn":1,"keepContacts":1}',
			'{"object":"Farol","turn":1,"keepContacts":true,"copy":"Otro"}',
			'{"object":"Banco","on":"Plaza","code":"print(1)"}',
			'{"object":"Banco","on":"Plaza","confirmation":"token"}',
			'{"object":"Banco","on":"Plaza","copy":null}',
			'{"object":"Banco","on":"Plaza","copy":"Otro","copy":"Otro2"}',
			'{"object":"Banco","on":"Plaza","gap":-2}',
			'{"object":"Banco","on":"Plaza","step":"large"}',
			'{"object":"Banco","on":"Plaza","side":"right"}',
			'{"object":"Banco","on":"Plaza","front":"Banco/Asiento"}',
			'{"object":"Banco","on":"Plaza","near":"Fuente","at":"Camino"}',
			'{"object":"Banco","on":"Plaza","snap":"Farol/Base","to":"Farola/Arriba"}',
			"[]",string.rep("x",13000),
		} do
			ui.Intent.Text=text
			click("Review")
			click("Apply")
			assert(not ui.Apply.Active and #trace==0)
		end
		click("Clear")
		for _,item in {{"object",world.Banco},{"on",world.Plaza},{"near",world.Fuente},{"face",world.Fuente}} do
			choice = {item[2]}
			click(item[1])
		end
		click("Review")
		assert(ui.Apply.Active,ui.Details.Text)
		choice = {world.Banco:FindFirstChild("Pie")}
		click("front")
		assert(string.find(serde.decode("json",ui.Intent.Text).front,"Banco/Pie#"))
		click("Open")
		assert(ui.Intent.Text==body)
		click("Review")
		assert(ui.Apply.Active,ui.Details.Text)
		edit=false
		services.RunService.Heartbeat.fire()
		assert(not ui.Apply.Active)
		edit=true
		click("Review")
		toolbar.Click.fire()
		assert(not ui.Apply.Active and not widget.Enabled)
		toolbar.Click.fire()
		click("Review")
		local floor=world.Plaza
		floor.Size+=r.Vector3.new(0.2,0,0)
		click("Apply")
		assert(#trace==0 and not ui.Apply.Active and string.find(ui.Details.Text,"Cambió"),ui.Details.Text)
		click("Review")
		assert(ui.Apply.Active,ui.Details.Text)
		click("Apply")
		click("Apply")
		assert(table.concat(trace,",")=="Begin,PivotTo,Commit",table.concat(trace,","))
		assert(#world:GetDescendants()>size and world:FindFirstChild("Banco Este"))
		assert(not ui.Apply.Active and previewCount()==0)
		globals.plugin.Unloading.fire()
		assert(widget.destroyed)
		print("plugin review, preview, validation and commit passed")
	end
end
