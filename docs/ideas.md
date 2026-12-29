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

## Entender un juego sin abrir Studio

- **Atribución de tamaño.** Detectar dependencias duplicadas entre mapas y atribuir un aumento de bytes al módulo correcto. Medir el rendimiento y la memoria en Play por separado.
- **Volver a jugar una partida a partir de datos.** Combinar [las semillas de las pruebas](lunarc.md#reproducir-una-secuencia-de-prueba) con un reloj virtual y eventos grabados. Introducir una recompensa duplicada y verificar que la misma secuencia reproduce el fallo en Lune.
- **Ensayo de redes inestables.** Inyectar retrasos, duplicados y desconexiones en una interfaz de transporte de prueba. Confirmar que una compra simulada se registra una sola vez. Contrastar después los resultados con el comportamiento de Roblox.
