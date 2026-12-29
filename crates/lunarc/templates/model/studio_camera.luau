-- Lunarc · Solo para la barra de comandos de una copia en modo edición.
-- Requiere Orthographic Camera. Guarda la orden de restauración de Output.
local run = game:GetService("RunService")
assert(run:IsStudio() and run:IsEdit(), "Usa Studio en modo edición.")
local c = assert(workspace.CurrentCamera, "Falta la cámara del editor.")
local size = c.ViewportSize
assert(size.X > 0 and size.Y > 0, "Abre la vista 3D del lugar.")
local supported, projection = pcall(function() return c.ProjectionType end)
assert(supported and projection, "Comprueba Orthographic Camera en File → Beta Features.")
local function frame(value)
    local numbers = {value:GetComponents()}
    for i, n in numbers do numbers[i] = string.format("%.9g", n) end
    return "CFrame.new(" .. table.concat(numbers, ", ") .. ")"
end
-- Construye la orden inversa antes de tocar la cámara.
local restore = table.concat({
    'local r = game:GetService("RunService")',
    'assert(r:IsStudio() and r:IsEdit())',
    'local c = workspace.CurrentCamera',
    'c.ProjectionType = Enum.ProjectionType.' .. projection.Name,
    'c.OrthographicMode = Enum.OrthographicMode.' .. c.OrthographicMode.Name,
    'c.OrthographicSize = ' .. string.format("%.9g", c.OrthographicSize),
    'c.ViewStretch = ' .. string.format("%.9g", c.ViewStretch),
    'c.CFrame = ' .. frame(c.CFrame),
    'c.Focus = ' .. frame(c.Focus),
}, "\n")
print("Para volver a la cámara anterior, ejecuta estas líneas en la misma vista.")
print(restore)
c.ProjectionType = Enum.ProjectionType.Orthographic
c.OrthographicMode = if size.X >= size.Y then Enum.OrthographicMode.Vertical else Enum.OrthographicMode.Horizontal
c.OrthographicSize = __SPAN__
c.ViewStretch = 1
c.CFrame = CFrame.new(__CFRAME__)
c.Focus = CFrame.new(__FOCUS__)
