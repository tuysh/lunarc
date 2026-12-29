---
name: lunarc-lighting
description: Diagnostica blancos quemados al sol, halos de Bloom, reflejos y materiales de aspecto plástico en Roblox.
---

# Conservar detalle en luz y sombra

1. En una copia, fija cámara, hora, calidad y resolución. Guarda un antes del blanco al sol, otro en sombra y otro interior. Elige un detalle que deba verse, como la junta entre dos ladrillos. Anota los valores originales y qué puede cambiar.
2. Consulta `lunarc_lighting` si está habilitado o `lunarc lighting audit --input Mapa.rbxlx --json`. En Play usa `lunarc lighting probe` desde el cliente para incluir su cámara. Una propiedad aislada no demuestra pérdida de detalle.
3. Prueba **una variable cada vez** y restaura el valor si no explica el síntoma. Para ensayos temporales, revisa `lunarc lighting trial exposure` y úsalo solo en el cliente de Play con autorización. Practica en `lunarc lighting kit -o TallerLuz`.
   - **Blanco plano**. Aísla las correcciones de color. Ensaya −0,5 EV respecto al valor actual. Si se apaga el interior, vuelve atrás y compara solo `Lighting.Brightness` al sol.
   - **Halo**. Desactiva temporalmente los Bloom activos de `Lighting` y `CurrentCamera`. Si el velo sigue al sol, comprueba rayos y atmósfera.
   - **Parece plástico**. Observa a ras y de frente. Aísla una pieza y revisa `Reflectance`, material, rugosidad y metal. En GLB consulta `lunarc_pbr` o `lunarc lighting pbr Mapa.glb --focus P1`. Conserva agua, cristales, metal y emisores intencionales.
4. Consulta [luz y cámara](references/luz.md), [materiales](references/materiales.md) o [verificación](references/pruebas.md) solo si lo necesitas. No oscurezcas todos los blancos ni elimines todos los reflejos.
5. Repite las tres vistas con la misma calidad y comprueba otra calidad de juego. Entrega evidencia, propiedad, valor anterior y nuevo, resultado y reversión. Sin capturas comparables deja la mejora visual pendiente.
