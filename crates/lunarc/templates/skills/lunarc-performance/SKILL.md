---
name: lunarc-performance
description: Medir tirones, FPS, física y memoria en Roblox con lunarc profile, revisar regresiones de Play y aislar picos con MicroProfiler.
---

# Aislar el coste de una escena

1. Pregunta qué recorrido empeora. Mantén iguales dispositivo, motor, calidad, cámara, jugadores y caché. Cambia un único factor. Empieza con tres vueltas por revisión. A 60 FPS cada fotograma dispone de unos 16,7 ms.
2. Si ya hay un informe, usa `lunarc_profile` con `{}` o `lunarc context --from Datos/profile.json`. Comprueba `example`, `ok` y las vueltas. Un ejemplo solo comprueba la herramienta.
3. Para medir usa `lunarc profile probe --side client --scene Puente --setup Linux --build Base --runs 3 -o Base.luau`. Con permiso ejecuta la consulta en la barra del cliente de Play. Para el servidor genera otra con `--side server`. Repite con `--build Nueva` y otro archivo.
4. Compara las líneas de Output con `lunarc profile diff Sesion.log --base Base --candidate Nueva --min-runs 3 -o Datos`. Aplica `--max-regression-ms` solo con un presupuesto acordado.
5. Compara p50, p95, intervalos y memoria. FrameTime mide el fotograma y HeartbeatTime las tareas del servidor. No sumes la física al tiempo principal. Si las vueltas varían mucho, repite.
6. Para localizar la causa usa [MicroProfiler](https://create.roblox.com/docs/performance-optimization/microprofiler). Acota código con `debug.profilebegin` y `debug.profileend` sin esperas. Para fugas comprueba conexiones e instancias tras varias reapariciones. Usa `lunarc model check MODELO` si sospechas de la geometría.

Entrega una medida, el cambio reversible y la siguiente comprobación. Evita atribuir un pico a un script sin evidencia.
