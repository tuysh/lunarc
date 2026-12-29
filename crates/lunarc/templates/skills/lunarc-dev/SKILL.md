---
name: lunarc-dev
description: Desarrollar y depurar juegos de Roblox en Luau o TypeScript con Lunarc, Rojo y Lune en Linux. Usar para localizar scripts, revisar cambios y probar mapas.
---

# Trabajar en el juego

1. Lee las instrucciones del repositorio y `lunarc.toml`. Desde el proyecto consulta `lunarc list --json`. Identifica el lenguaje, las fuentes y el mapa antes de editar. Para diagnosticar el equipo usa `lunarc doctor`. Si vas a compartir el resultado fuera del proyecto, usa `lunarc doctor --share`.
2. Usa `lunarc why RUTA` o `lunarc why INSTANCIA --instance` para seguir la relación entre el árbol de Rojo y el disco. Una carpeta compartida puede afectar a varios lugares. Edita las fuentes, conserva el trabajo local y evita modificar salidas generadas. Si el cambio nació en Studio, compara una copia con `lunarc syncback --input COPIA --base ORIGINAL` antes de proponer cambios en Luau.
3. Mantén la autoridad del juego en el servidor. Valida tipos, límites, permisos y frecuencia de los mensajes de cliente. Separa la lógica pura de los servicios de Studio y añade una prueba que reproduzca el problema.
4. Comprueba la sintaxis o tipos con `lunarc check`. En Luau usa también `lunarc analyze` para comprobar la API de Roblox. En un proyecto de confianza ejecuta `lunarc verify` para revisar pruebas, mapas y contratos. Si falla una prueba anota su semilla y repítela con `lunarc test --seed N`.
5. Ante un error de Output, pasa la traza a `lunarc trace` por la entrada estándar. Indica el archivo fuente, la línea y el mapa. Distingue las pruebas locales de los comportamientos que aún necesitan una sesión real de Studio.

No abras sesiones persistentes, sincronices cambios a un lugar ni publiques recursos sin que el usuario lo pida. Para la conexión interactiva de Luau con rutas en el TOML puedes proponer `lunarc dev --safe-sync --with-types --with-tests`. Comprueba primero que el usuario confía en los scripts de prueba.
