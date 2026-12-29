# Experimentos para mejorar el desarrollo de Roblox en Linux

Estas propuestas quedan abiertas a pruebas. Para consultar los comandos disponibles, revisa la [guía de uso](lunarc.md) y el [historial de cambios](../CHANGELOG.md).

## Experimentos incorporados

En `v0.3.0` puedes probar la [instalación ligera](lunarc.md#preparar-el-entorno), [trabajar desde una terminal](lunarc.md#trabajar-en-una-sola-terminal) y [averiguar dónde aparece un archivo](lunarc.md#averiguar-dónde-aparece-un-archivo). Las pruebas de desarrollo cubren dos copias del juego con puertos en conflicto, interrupciones de SSH y la limpieza de procesos. El [diagnóstico para compartir](lunarc.md#diagnosticar-un-proyecto) permite omitir información local al pedir ayuda.

Desde `v0.4.0` puedes [previsualizar la importación](lunarc.md#importar-un-juego), [comparar inventarios y fijar límites de bytes](lunarc.md#revisar-los-lugares-antes-de-abrir-studio) y [revisar los cambios guardados en Studio](lunarc.md#revisar-cambios-guardados-en-studio). Las pruebas de `syncback` comparan el contenido de las carpetas antes y después de una vista previa.

Desde `v0.5.0` puedes crear una [primera misión](lunarc.md#tu-primera-misión) en Luau o TypeScript. Las pruebas simulan contactos de dos jugadores en las tres plataformas y comprueban el contador leyendo los scripts del lugar empaquetado. Hay que validar los saltos y la presentación de la interfaz en Play.

También puedes [ir de una traza a la línea original](lunarc.md#ir-de-output-a-la-línea-original), con pruebas para nombres ambiguos y mapas de fuentes desactualizados.

Desde `v0.6.0`, las [reglas para lugares empaquetados](lunarc.md#reglas-para-el-lugar-empaquetado) permiten comprobar clases, rutas, scripts privados y límites de bytes. Las pruebas mueven y duplican un módulo fuera del servidor y validan archivos guardados con nombres de instancia repetidos. La [reparación del cliente MCP](studio.md#si-cambias-el-proyecto-o-lunarc-de-carpeta) cubre los cambios de ruta sin reutilizar conexiones SSH.

Desde `v0.7.0`, la [sincronización protegida](lunarc.md#mantener-la-última-revisión-válida) mantiene la última revisión válida de Luau. Las pruebas consultan el árbol de dos servidores de Rojo antes y después de guardar un error, corregirlo y mover archivos.

El [informe visual sin conexión](lunarc.md#informe-visual-sin-conexión) permite localizar cambios y repeticiones en un lugar. Incluye búsqueda por ruta, filtros por servicio y un modo resumido que omite los nombres de las instancias.

Desde `v0.8.0`, con el [ensayo local](lunarc.md#ensayar-sin-una-cuenta) puedes reproducir un error al guardar y un corte del túnel en dos mapas temporales. El informe indica la etapa que falló. Para preparar un segundo equipo, también puedes [reutilizar las descargas verificadas](lunarc.md#verificar-las-descargas-o-instalar-sin-conexión).

Desde `v0.9.0`, la [segunda misión del tutorial](lunarc.md#reproducir-una-ronda-con-retrasos) combina la reproducción de una ronda a partir de datos con el ensayo de redes inestables. Puedes repetir la misma entrega con un reloj virtual y cambiar los retrasos, duplicados y desconexiones del archivo de prueba. [Las pruebas al guardar](lunarc.md#probar-al-guardar) permiten ver el resultado de cada cambio.

Desde `v0.10.0`, puedes [comprobar tipos y pruebas al guardar](lunarc.md#comprobar-tipos-y-pruebas-al-guardar). La misión de saltos permite ver cómo una revisión que compila puede fallar por las reglas del juego. Prueba también a corregir solo un archivo de datos de `tests/` mientras Rojo sigue conectado.

Desde `v0.11.0`, la [revisión de vuelta desde Studio](lunarc.md#comparar-los-scripts-con-el-original-y-con-linux) permite detectar una edición simultánea y preparar un parche de Git. La prueba abre una copia de la misión, modifica la distancia y verifica que el parche conserva un cambio independiente del servidor.

Desde `v0.12.0`, [la consulta de ventanas de Studio](studio.md#revisar-y-subir-un-modelo-desde-linux) permite identificar el lugar antes de revisar una subida. La prueba con dos ventanas exige elegir una. La [consulta de permisos](studio.md#si-studio-devuelve-una-lista-de-carpetas-vacía) permite investigar una lista vacía sin subir nada.

El [taller de modelado](modelado.md) de `v0.13.0` y las [skills de desarrollo](skills.md) de `v0.14.0` se combinan desde `v0.15.0` en el [flujo de mapas](mapas.md). De `v0.16.0` a `v0.19.0` incorporamos pruebas para [localizar cambios de forma y textura](fidelidad.md) y [preguntar solo por una pieza](contexto.md#un-mapa-con-texturas). En `v0.20.0` el [patrón de calibración](fidelidad.md#calibrar-el-importador) permite probar el importador con un cubo de un stud, un dibujo orientado y un relieve de referencia.

Desde `v0.21.0`, el [seguimiento de Output](lunarc.md#seguir-output-en-directo) permite aislar una traza en una sesión local o analizar una copia del registro remoto. Las pruebas reproducen escritura parcial, cambio de archivo, pilas de dos hilos y una fuente TypeScript modificada.

Desde `v0.22.0` la [publicación por entorno](open-cloud.md) comprueba el lugar y el destino antes de guardar o publicar. En `v0.23.0` la [sincronización de recursos](open-cloud.md#sincronizar-recursos) aprovecha los contenidos ya subidos y genera referencias tipadas. Los ensayos se hacen con respuestas simuladas y HTTPS local. Para probar permisos y moderación hace falta una cuenta de Roblox.

En `v0.24.0`, el [MCP local de Lunarc](agentes.md) expone las revisiones y el catálogo de guías a agentes sin acceso a una terminal. Las pruebas usan los cuatro formatos de cliente y comprueban que el agente solo reciba las trazas nuevas de un registro elegido por la persona que desarrolla el juego.

Desde `v0.25.0` los [paquetes para Linux](portatil.md) permiten empezar con Luau sin instalar Rust. La prueba con una carpeta de usuario nueva verifica el asistente, los resúmenes para agentes y el ensayo de dos lugares en Linux x86‑64. La comprobación de ARM64 ejecuta el gestor mediante QEMU.

En `v0.26.0` la [prueba de arranque en Play](arranque.md) requiere un intercambio entre servidor y cliente y permite verificar objetos que crea el propio juego. Las pruebas locales simulan el intercambio con los scripts del lugar empaquetado. La confirmación en el motor requiere una sesión de Studio. Al revisar la prueba se corrigieron la pérdida de propiedades de terreno en XML y la reutilización de un resultado al comenzar otra sesión.

En `v0.27.0` la [comparación de pantallas](interfaz.md) usa el diseño calculado por el cliente. En el ejemplo de cuatro tamaños detecta un botón que rebasa 12 px el área segura en horizontal y un texto que deja de caber en vertical. Un agente puede investigar uno de ellos sin pedir capturas de imagen.

En `v0.28.0` los [perfiles de Zed y Neovim](editores.md) permiten alternar lugares del mismo juego. En las pruebas se reemplazó el mapa durante la sesión y se comprobó que el servidor de Luau detectaba el cambio. Neovim también resolvió una traza a una línea local.

Con `v0.29.0` el [diagnóstico del editor](editores.md#diagnosticar-el-editor) distingue un lugar equivocado de un árbol desactualizado. En Linux se probó el inicio del servidor MCP local desde Zed 1.33 con la configuración generada.

En `v0.30.0` la [colocación por relaciones](escenas.md) evita que el agente calcule coordenadas. La prueba de la plaza desplaza una copia del banco para evitar una farola y comprueba que se conserva el pivote. Otras pruebas cubren un arco, una rampa, dos barras giradas y un encaje entre dos Attachment.

En `v0.31.0` el agente puede [preparar un cambio en Studio](escenas.md#trabajar-en-una-ventana-de-studio) y aplicarlo si se le ha dado permiso. La simulación cubre ventanas distintas, ediciones concurrentes, rollback y desconexiones. Falta validar los permisos de la API y Deshacer en Studio.

## Cómo elegimos las próximas herramientas

Priorizamos acciones del ciclo diario que puedan repetirse desde una terminal, un editor o un agente. Cada operación de escritura en Roblox necesita una vista previa local y una confirmación vinculada a lo revisado. Para leer datos basta con un comando acotado y una salida que permita decidir el siguiente paso.

| Prioridad | Qué probar | Cómo saber si funciona |
| --- | --- | --- |
| Prueba remota | Ampliar la comprobación de Play a una versión concreta de un lugar privado de pruebas. | El informe identifica la versión, el motor y qué comprobaciones aún requieren un cliente. [Luau Execution](https://create.roblox.com/docs/cloud/reference/features/luau-execution) permite ejecutar una tarea de servidor. La interfaz y la replicación necesitan pruebas con cliente. |
| Rendimiento | Comparar dos capturas del mismo recorrido en hardware equivalente. | Separar un cambio reproducible de las diferencias de escena, caché o dispositivo. |

Un visor 3D editable, la recarga de módulos en Play y un simulador de físicas requieren otras garantías. Antes de editar un lugar desde un visor hay que comprobar que cada cambio conserva los objetos y propiedades que no se ven. Para recargar módulos hay que verificar que no queden dos conexiones al mismo evento. Un simulador necesita comparaciones contra el motor real para conocer sus límites. Mientras tanto, la [vista de modelos](modelado.md), las [pruebas al guardar](lunarc.md#probar-al-guardar) y la [reproducción de rondas](lunarc.md#reproducir-una-ronda-con-retrasos) ya cubren parte del trabajo.

## Próximos experimentos

### Entender un juego sin abrir Studio

- **Atribución de tamaño.** Detectar dependencias duplicadas entre mapas y atribuir un aumento de bytes al módulo correcto. Medir el rendimiento y la memoria en Play por separado.
- **Una partida de diez segundos.** Reducir una ronda larga eliminando eventos que no influyen en el fallo. El caso mínimo debe conservar la misma causa, la misma semilla y las conexiones necesarias para reproducirlo.
- **Historial de un lugar.** Comparar varias versiones guardadas y señalar en qué revisión se movió un script a un contenedor compartido. Probar con dos scripts idénticos para evitar atribuirles un movimiento incierto.

### Trabajar entre Linux y Studio

- **Ensayo de latencia en Play.** Comparar los tiempos del reloj virtual con una grabación de prueba hecha de forma explícita en Studio. Usar jugadores ficticios y limitar los datos a identificadores de sesión temporales y acciones del ejercicio.
- **Medir el recorrido con un avatar.** Recorrer las mismas puertas, rampas y puentes en la maqueta y en la importación detallada. Registrar dónde se atasca el avatar y comparar la pieza con sus volúmenes de colisión.
