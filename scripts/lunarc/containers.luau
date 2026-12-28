-- Service classes, never instance names. This is a static classification only.
return table.freeze({
	ServerScriptService = "server", ServerStorage = "server",
	ReplicatedStorage = "shared", ReplicatedFirst = "shared", StarterPlayer = "shared",
	StarterGui = "shared", StarterPack = "shared", Workspace = "shared",
})
