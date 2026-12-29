# Comparar el rendimiento de dos versiones

Acabas de añadir faroles a un puente. Al cruzarlo notas algún tirón. Con `lunarc profile` puedes comprobar si los fotogramas lentos duran más, aunque el tiempo típico apenas cambie. Studio mide durante Play. Linux reconstruye cada vuelta, comprueba las condiciones y genera un informe local. La herramienta funciona fuera de un proyecto.

## Probar el informe

```bash
lunarc profile diff --example -o Ejemplo
lunarc context --from Ejemplo/profile.json --max-bytes 512
```

Abre `Ejemplo/Comparar.html`. El ejemplo simula tres vueltas por versión. El p50 sigue en 14,1 ms. El p95 pasa de 17,1 a 19,6 ms. Para ver cómo fallaría una comprobación en integración continua, ejecuta `lunarc profile diff --example --max-regression-ms 2`. La diferencia es de 2,5 ms, así que la salida es 1. Los datos simulados llevan `example: true`.

## Medir un cambio en Studio

1. Define el recorrido y decide qué comparar. Fija la máquina, perfil de Wine, resolución, calidad gráfica, jugadores y estado de caché. Mantén la misma cámara. Para un recorrido repetible mueve al personaje por la misma ruta durante cada medición. Si vas a medir una vista estática deja la cámara quieta.
2. Prepara dos consultas. Usa `--scene` para el recorrido y `--setup` para las condiciones de tu equipo. Estas etiquetas las eliges tú. `--build` distingue los cambios. Usa entre 1 y 48 caracteres ASCII, con letras, números, puntos, guiones o subrayados. Evita nombres privados.

```bash
prueba=(profile probe --side client --scene Puente --setup Linux-Alto
        --frames 300 --warmup 60 --runs 3)
lunarc "${prueba[@]}" --build Base -o Base.luau
lunarc "${prueba[@]}" --build Faroles -o Faroles.luau
```

3. Revisa el primer archivo. Abre la versión base del juego en Studio, inicia Play y selecciona el contexto del cliente. Ejecuta el contenido completo de `Base.luau` en la barra de comandos. La consulta comprueba el modo de Studio, lee [la versión del motor](https://create.roblox.com/docs/reference/engine/classes/DebugSettings#RobloxVersion) y observa [Stats](https://create.roblox.com/docs/reference/engine/classes/Stats). Necesita el permiso de la barra de comandos para leer la versión. No hace peticiones de red ni instala scripts.
4. Deja que termine. Cada vuelta empieza con 60 fotogramas de calentamiento y mide los siguientes 300. Las tres vueltas tardan unos 18 segundos a 60 FPS. Las líneas `LunarcPerf1` salen al final para que la impresión no altere las muestras. Repite con `Faroles.luau` y la versión modificada en las mismas condiciones. Si se interrumpe la prueba, cambia la ventana o entra otro jugador, vuelve a medir.
5. Para localizar el archivo de Studio usa `lunarc logs --list`. También puedes guardar solo las líneas completas que empiezan por `LunarcPerf1 `. Si Studio está en otro equipo, basta con traer esas líneas. Evita compartir el registro completo, que puede contener datos privados.

Si cada versión tiene su propio archivo, ejecuta lo siguiente.

```bash
lunarc profile diff Base.log Faroles.log --min-runs 3 -o Datos
```

Si ambas están en el mismo registro, elige sus etiquetas. En esta modalidad puedes usar `-` con una tubería. Los nombres de las dos revisiones deben ser distintos.

```bash
lunarc profile diff Sesion.log --base Base --candidate Faroles \
  --min-runs 3 --max-regression-ms 2 --max-p95-ms 20 -o Comparacion
```

Para medir el servidor cambia `--side client` por `--side server`, elige otros archivos y ejecuta ambas consultas en el contexto de servidor de Play. No mezcles registros de cliente y servidor. Con `--return` el código devuelve las líneas a un cliente que permita ejecutar Luau durante Play. Comprueba los límites de tiempo y longitud de ese cliente. `profile probe` solo genera el código y no abre Studio ni inicia la prueba.

## Interpretar el resultado

| Medida | Qué significa |
| --- | --- |
| `FrameTime` | Tiempo del último fotograma del cliente. A 60 FPS se dispone de unos 16,7 ms por fotograma. |
| `HeartbeatTime` | Tiempo de actualización de las tareas del servidor. La señal Heartbeat sirve de reloj para tomar las muestras. |
| `PhysicsStepTime` | Duración de la actualización de física que informa el motor. Puede coincidir con otras tareas. No sumes este tiempo al principal. |
| `GetTotalMemoryUsageMb()` | Memoria de la sesión al principio y al final de la vuelta. El sistema operativo puede excluir memoria paginada a disco. Un aumento aislado no confirma una fuga. |

En cada vuelta se ordenan los tiempos y se toma el valor de la posición `ceil(n × p)`, contando desde 1. Para 300 muestras el p95 es la número 285. Compara la **mediana de los p95 de las vueltas**. Con cantidades pares se promedian los dos valores centrales y se redondea hacia arriba al microsegundo. El intervalo es el mínimo y el máximo entre vueltas. Si la variación es grande, repite en sesiones independientes. Las vueltas consecutivas pueden compartir caché.

El informe JSON incluye las medidas resumidas de cada vuelta, en microsegundos y milésimas de MB. `mainP95Us.delta` es la mediana candidata menos la mediana base. Un número positivo significa más tiempo. Usa [MicroProfiler](https://create.roblox.com/docs/performance-optimization/microprofiler) para investigar el origen de un pico. Este comparador consume las medidas de `profile probe`. No interpreta volcados del MicroProfiler ni atribuye el cambio automáticamente a un script o commit.

## Presupuestos y límites

| Opción | Cuándo falla |
| --- | --- |
| `--min-runs 3` | Alguna revisión tiene menos de tres vueltas. El mínimo inicial es una. |
| `--max-regression-ms 2` | La mediana del p95 principal aumenta más de 2 ms. |
| `--max-p95-ms 20` | La mediana del p95 principal de la candidata supera 20 ms. |
| `--max-physics-ms 4.5` | La mediana del p95 de física de la candidata supera 4,5 ms. |

Sin límite de tiempo explícito la comparación es informativa. Los límites admiten hasta tres decimales y el valor exacto se acepta. La salida 0 indica que cumple, 1 que incumple algún criterio y 2 que no se pudo comparar. `--json` imprime el resultado. `-o` crea una carpeta nueva con `profile.json` y `Comparar.html`, incluso cuando falla el presupuesto.

Cada consulta mide de 1 a 9 vueltas, con 60 a 3600 muestras y de 0 a 1800 pulsos de calentamiento por vuelta. Se pueden reunir hasta 30 vueltas por versión y 32 MiB de registros. Lunarc reordena fragmentos intercalados y rechaza repeticiones, vueltas parciales y condiciones incompatibles. Compara los contextos, las etiquetas de recorrido y equipo, la versión de Studio, el tamaño de la ventana del cliente, el número de jugadores, el calentamiento y las muestras. No verifica por sí solo el hardware, la calidad gráfica, que recorriste el mismo trayecto o que las etiquetas correspondan a las revisiones reales.

## Compartir el diagnóstico con la IA

```bash
lunarc context --from Datos/profile.json --max-bytes 512
lunarc agent MiJuego --profile Datos --config zed
```

Usa la segunda orden desde la carpeta que contiene `MiJuego` y `Datos`, o adapta las rutas. La [configuración de agente](agentes.md) permite consultar solo ese `profile.json` con `lunarc_profile` y `{}`. El agente recibe cifras y avisos. No recibe los registros, nombres de equipos, nombres de revisiones ni el identificador de la vuelta. Lunarc vuelve a calcular las diferencias y las decisiones de presupuesto con los resúmenes. Esto comprueba la coherencia del informe. La procedencia de las medidas depende de quien aportó los registros.

Prueba a pedir «Dime si cambió el p95 aunque el p50 siga estable. Comprueba cuánto varían las vueltas y propón la siguiente medición sin asumir todavía la causa». La guía opcional se consulta con `lunarc skills show lunarc-performance`.
