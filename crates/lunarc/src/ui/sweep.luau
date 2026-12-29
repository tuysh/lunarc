-- Only start on the normal Studio window. Switching devices clears any
-- session-specific DPI/resolution overrides, so never replace a running preset.
local simulator = game:GetService("StudioDeviceSimulatorService")
local ids = simulator:GetDeviceListAsync()
assert(table.find(ids, phone), "ID de móvil desconocido. Consulta lunarc ui devices.")
assert(not tablet or table.find(ids, tablet), "ID de tableta desconocido. Consulta lunarc ui devices.")
local function selected(id)
	assert(simulator:GetDeviceAsync() == id, "Cambió la simulación. Comprueba el dispositivo en Studio.")
end
selected("default")

-- Compare values, not encoded text. JSON object member order is unspecified.
local function same(a, b)
	if a == b then return true end
	if type(a) ~= "table" or type(b) ~= "table" then return false end
	for key, value in a do
		if not same(value, b[key]) then return false end
	end
	for key in b do
		if a[key] == nil then return false end
	end
	return true
end

local lines = {}
local runId = game:GetService("HttpService"):GenerateGUID(false):gsub("-", "")
local expected = if tablet then 4 else 3
local lastWidth, lastHeight

-- Studio can acknowledge SetDeviceAsync before the GUI has been laid out.
-- Wait for a different viewport even if both devices are in landscape.
-- Compare aspect ratios, as DPI may change physical pixels per UI unit.
local function matchesDevice(w, h, orientation, resolution)
	if not orientation then return true end
	if w == lastWidth and h == lastHeight then return false end
	local short = math.min(resolution.X, resolution.Y)
	local long = math.max(resolution.X, resolution.Y)
	if short <= 0 or long <= short then return false end
	local portrait = orientation == Enum.ScreenOrientation.Portrait
	if (portrait and h <= w) or (not portrait and w <= h) then return false end
	return math.abs(math.max(w, h) * short / long - math.min(w, h)) <= 1
end

local function record(label, id, orientation)
	task.wait(0.35)
	local previous, matches = nil, 0
	for _ = 1, 20 do
		task.wait(0.1)
		local resolution = if orientation then simulator:GetResolutionAsync() else nil
		local view = measure(label)
		local w, h = view.screen[1], view.screen[2]
		if matchesDevice(w, h, orientation, resolution) then
			matches = if same(previous, view) then matches + 1 else 1
			if matches >= 3 then
				selected(id)
				assert(not orientation or simulator:GetOrientationAsync() == orientation,
					"Cambió la orientación. Repite la medición.")
				view.sweep = {id = runId, index = #lines + 1, total = expected}
				table.insert(lines, encode(view))
				lastWidth, lastHeight = w, h
				return
			end
			previous = view
		else
			previous, matches = nil, 0
		end
	end
	error("No se estabilizó " .. label .. ". Usa lunarc ui probe para medir manualmente.")
end

record("Ventana", "default", nil)
local portrait = Enum.ScreenOrientation.Portrait
local landscape = Enum.ScreenOrientation.LandscapeLeft
local touched = false
local ok, problem = pcall(function()
	selected("default")
	touched = true
	simulator:SetDeviceAsync(phone)
	selected(phone)
	simulator:SetOrientationAsync(portrait)
	record("Móvil vertical", phone, portrait)
	selected(phone)
	simulator:SetOrientationAsync(landscape)
	record("Móvil horizontal", phone, landscape)
	if tablet then
		selected(phone)
		simulator:SetDeviceAsync(tablet)
		selected(tablet)
		simulator:SetOrientationAsync(landscape)
		record("Tableta", tablet, landscape)
	end
end)
-- Buffer every line until cleanup succeeds, including after measurement errors.
if touched then
	local restored = pcall(function()
		local active = simulator:GetDeviceAsync()
		if active == "default" then return end
		assert(active == phone or active == tablet)
		simulator:StopSimulationAsync()
		selected("default")
	end)
	assert(restored, "Comprueba el simulador y vuelve a la ventana normal en Studio. Sin resultados.")
end
if not ok then error(problem) end
