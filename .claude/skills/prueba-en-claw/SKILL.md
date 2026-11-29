---
name: prueba-en-claw
description: Prepara instrucciones paso a paso para que el usuario pruebe en la MSI Claw un .exe compilado por GitHub Actions - qué descargar, qué hacer, qué observar y qué devolver. Úsala cuando un cambio toque el mando (leer o cambiar modo, luces, botón MSI) y haya que probarlo en el hardware.
---

# Prueba en la Claw

La Claw solo descarga y ejecuta el `.exe` del CI; el desarrollo se hace en la torre.

Antes de escribir los pasos:
- Comprueba que el commit está en `main` y que el CI ha pasado (`gh run list --branch main --limit 1`). Si no, dilo y no prepares la prueba.
- Si la prueba envía comandos HID, confirma que están verificados (skill `verificar-hid`).

Escribe la prueba así, breve y numerada:

1. **Descargar**: el artefacto `claw-control` del último run de CI (enlace al run).
2. **Antes de empezar**: estado inicial esperado (modo actual, luces) y cómo volver atrás si algo sale mal (p. ej. cerrar la app; MSI Center M sigue instalado).
3. **Pasos**: una acción por paso.
4. **Qué observar** en cada paso: lo que debería pasar y lo que sería un fallo. Recuerda que cambiar de modo desconecta y reconecta el USB unos segundos; eso es normal.
5. **Qué devolver**: el texto exacto del log o de la ventana, fotos si hay luces, y si Moonlight perdió el foco.

Una sola prueba cada vez; no encadenes cambios sin el resultado de la anterior.
