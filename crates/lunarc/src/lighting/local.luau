local fs = require("@lune/fs")
local scene = require("@lune/roblox").deserializePlace(fs.readFile("original"))
local result = measure(scene, false, nil)
fs.writeFile("sample.json",require("@lune/serde").encode("json",result))
