# Experimentos para mejorar el desarrollo de Roblox en Linux

Estas propuestas quedan abiertas a pruebas. Para consultar los comandos disponibles, revisa la [guía de uso](lunarc.md) y el [historial de cambios](../CHANGELOG.md).

## Experimentos incorporados

En `v0.3.0` puedes probar la [instalación ligera](lunarc.md#preparar-el-entorno), [trabajar desde una terminal](lunarc.md#trabajar-en-una-sola-terminal) y [averiguar dónde aparece un archivo](lunarc.md#averiguar-dónde-aparece-un-archivo). Las pruebas de desarrollo cubren dos copias del juego con puertos en conflicto, interrupciones de SSH y la limpieza de procesos. El [diagnóstico para compartir](lunarc.md#diagnosticar-un-proyecto) permite omitir información local al pedir ayuda.

Desde `v0.4.0` puedes [previsualizar la importación](lunarc.md#importar-un-juego), [comparar inventarios y fijar límites de bytes](lunarc.md#revisar-los-lugares-antes-de-abrir-studio) y [revisar los cambios guardados en Studio](lunarc.md#revisar-cambios-guardados-en-studio). Las pruebas de `syncback` comparan el contenido de las carpetas antes y después de una vista previa.

En desarrollo puedes crear una [primera misión](lunarc.md#tu-primera-misión) en Luau o TypeScript. Las pruebas simulan contactos de dos jugadores en las tres plataformas y comprueban el contador leyendo los scripts del lugar empaquetado. Hay que validar los saltos y la presentación de la interfaz en Play.

## Entender un juego sin abrir Studio

- **De una traza al editor.** Pegar la traza de Output, localizar el script en el árbol de Rojo y traducir la línea de Luau a TypeScript cuando haya un mapa de fuentes. Probar nombres con puntos, rutas repetidas y lugares distintos. Si hay ambigüedad, mostrar las coincidencias.
- **Contratos de publicación.** Declarar qué módulos y eventos deben estar en cada contenedor. Mover un módulo privado a `ReplicatedStorage` en un lugar de prueba y comprobar que la revisión falla antes de publicar. Las instancias creadas durante la partida requieren pruebas en Studio.
- **Presupuesto por lugar.** Detectar dependencias duplicadas entre mapas y atribuir un aumento de bytes al módulo correcto. Medir el rendimiento y la memoria en Play por separado.
- **Volver a jugar una partida a partir de datos.** Combinar [las semillas de las pruebas](lunarc.md#reproducir-una-secuencia-de-prueba) con un reloj virtual y eventos grabados. Introducir una recompensa duplicada y verificar que la misma secuencia reproduce el fallo en Lune.
- **Ensayo de redes inestables.** Inyectar retrasos, duplicados y desconexiones en una interfaz de transporte de prueba. Confirmar que una compra simulada se registra una sola vez. Contrastar después los resultados con el comportamiento de Roblox.

## Trabajar entre equipos

- **Sincronizar la última revisión válida.** Servir a Rojo una copia temporal del último código que pasó las comprobaciones. Provocar un error de sintaxis, verificar que el juego conserva la revisión anterior y corregir el archivo sin reiniciar la sesión.
- **Ensayo de desconexión.** Arrancar dos servidores de Rojo y un servidor MCP de prueba en el propio equipo, interrumpir el túnel y comprobar que todos los procesos y puertos se liberan. El resultado debe identificar qué fase falló.
- **Historial visual de un lugar.** Comparar los inventarios de dos compilaciones en un informe local. Detectar script añadido, movido, desactivado o editado sin incluir su código fuente en el informe.
