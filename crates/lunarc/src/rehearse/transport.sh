#!/bin/sh
# Only installed inside the rehearsal's private PATH. No SSH or network calls.
set -eu
case " $* " in
	*" -R "*)
		for port in "$FIRST" "$SECOND"; do
			case " $* " in
				*" -R 127.0.0.1:$port:127.0.0.1:$port "*) ;;
				*) exit 40 ;;
			esac
		done
		: >"$HOME/connected"
		while [ ! -f "$HOME/disconnect" ]; do /bin/sleep 0.05; done
		exit 41
		;;
esac
expect_message() {
	IFS= read -r line || exit 42
	case "$line" in
		*"\"method\":\"$1\""*) ;;
		*) exit 43 ;;
	esac
}
expect_message initialize
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-11-25","serverInfo":{"name":"lunarc-demo","version":"1"},"capabilities":{"tools":{}}}}'
expect_message notifications/initialized
expect_message tools/list
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"list_roblox_studios","inputSchema":{"type":"object"}}]}}'
