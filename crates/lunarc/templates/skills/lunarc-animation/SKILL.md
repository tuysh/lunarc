---
name: lunarc-animation
description: Llevar animaciones de Blender a Roblox Studio y revisar el rig, los pesos, el cierre del bucle y los desplazamientos antes de importar un clip GLB o FBX.
---

# Llevar una acción de Blender a Studio

1. Conserva el original. Identifica el rig de destino, la escala y si el personaje debe desplazarse. Lee `lunarc_motion` si hay un informe autorizado. Con terminal usa `lunarc model motion Ave.blend --list`. Para practicar, crea `lunarc model new Ave.blend --template bird`.
2. Aísla una acción con `--action Aleteo` o conserva la mezcla NLA con `--timeline`. Si hay varios rigs, indica `--armature Martin`. Para un humanoide revisa `--target r15`. No cambia los nombres ni adapta el movimiento. Revisa una sola raíz, pesos normalizados y hasta cuatro influencias por vértice.
3. Ensaya `lunarc model motion Ave.blend --action Aleteo --loop --in-place --json > Prueba.json`. Usa esos controles solo si debe cerrar y mantenerse en el sitio. `--anchor` elige el hueso de referencia. Lee `issues`, `sample` y `reimport`. Localiza el peor fotograma y el hueso con `lunarc context --from Prueba.json --focus J3`. Son muestras de Blender.
4. Si pasa, repite con `-o Aleteo.glb`. Para un esqueleto instalado prueba `--rig-only -o Aleteo.fbx` y vuelve a medir. Revisa ejes, reposo y texturas. No elimines pesos, claves ni desplazamientos sin acordarlo.
5. En una copia, usa Import 3D para un modelo nuevo. Para un rig existente, selecciónalo y abre Animation Clip Editor → Import → From File. Comprueba Rig Type, Rig Scale, Rest Pose Source y la pista. Reproduce lento el inicio, los contactos, el mayor error y dos vueltas completas. Comprueba pies, manos, alas y colisiones en Play. Distingue el resultado local de la validación en Studio. Publicar requiere autorización.
