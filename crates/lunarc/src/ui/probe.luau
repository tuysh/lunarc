-- Use in the Studio client after the interface has settled.
-- Only the paths listed above are measured. Never read player input or GUI text.
local run = game:GetService("RunService")
assert(run:IsStudio() and run:IsRunning() and run:IsClient(), "Usa el cliente en Play de Studio.")

local function measure(label)
	local player = game:GetService("Players").LocalPlayer
	local root = player and player:FindFirstChildOfClass("PlayerGui")
	assert(root, "Espera a que aparezca PlayerGui.")
	local service = game:GetService("GuiService")
	local screen = service:GetInsetArea(Enum.ScreenInsets.None)
	local safe = service:GetInsetArea(Enum.ScreenInsets.CoreUISafeInsets)
	local device = service:GetInsetArea(Enum.ScreenInsets.DeviceSafeInsets)

	local function xywh(a, b)
		local p = a - screen.Min
		return {p.X, p.Y, math.max(0, b.X - a.X), math.max(0, b.Y - a.Y)}
	end
	local function inspect(path)
		local node = root
		local top, bottom = screen.Min, screen.Max
		local scroll = false
		local parts = string.split(path, "/")
		local function unknown(reason)
			return {path = path, state = reason}
		end
		for i, name in parts do
			local found
			for _, child in node:GetChildren() do
				if child.Name == name then
					if found then return unknown("ambiguous") end
					found = child
				end
			end
			if not found then return unknown("missing") end
			if i == 1 then
				if not found:IsA("ScreenGui") then return unknown("unsupported") end
				if not found.Enabled then return unknown("hidden") end
				if found.ClipToDeviceSafeArea and found.ScreenInsets ~= Enum.ScreenInsets.None then
					top, bottom = device.Min, device.Max
				end
			elseif found:IsA("GuiObject") then
				if not found.Visible or (found:IsA("CanvasGroup") and found.GroupTransparency == 1) then
					return unknown("hidden")
				end
				if math.abs(found.AbsoluteRotation) > 0.001 then return unknown("rotated") end
				if i < #parts and found.ClipsDescendants then
					local p = found.AbsolutePosition
					local q = p + found.AbsoluteSize
					if found:IsA("ScrollingFrame") then
						scroll = true
						local window = found.AbsoluteWindowSize
						if found.VerticalScrollBarPosition == Enum.VerticalScrollBarPosition.Left then
							p = Vector2.new(q.X - window.X, p.Y)
						end
						q = p + window
					end
					top = Vector2.new(math.max(top.X, p.X), math.max(top.Y, p.Y))
					bottom = Vector2.new(math.min(bottom.X, q.X), math.min(bottom.Y, q.Y))
				end
			elseif not found:IsA("Folder") then
				return unknown("unsupported")
			end
			node = found
		end
		if not node:IsA("GuiObject") then return unknown("unsupported") end
		local item = unknown("visible")
		item.bounds = xywh(node.AbsolutePosition, node.AbsolutePosition + node.AbsoluteSize)
		item.clip = xywh(top, bottom)
		item.scroll = scroll
		if node:IsA("GuiButton") then item.button = node.Active and node.Interactable end
		if node:IsA("TextButton") or node:IsA("TextLabel") or node:IsA("TextBox") then
			item.textFits = node.TextFits
		end
		return item
	end

	local size = screen.Max - screen.Min
	local snapshot = {
		schema = "lunarc-ui-1",
		label = label,
		screen = {math.round(size.X), math.round(size.Y)},
		safe = xywh(safe.Min, safe.Max),
		controls = {},
	}
	for i, path in paths do
		snapshot.controls[i] = inspect(path)
	end
	return snapshot
end

local function encode(snapshot)
	return "LunarcUI1 " .. game:GetService("HttpService"):JSONEncode(snapshot)
end
