# Claw Control — instrucciones para Claude

App de bandeja para Windows, en Rust, que sustituye a MSI Center M en una
MSI Claw 8 AI+ A2VM: cambiar el modo del mando (XInput / DInput / escritorio)
con aviso en pantalla, luces RGB según el modo y avisos de actualizaciones.

## Reglas que no se rompen

- **Nunca escribir firmware en el mando.** Las actualizaciones de firmware se
  hacen con MSI Center M. Si un comando HID pudiera ser de firmware, parar y preguntar.
- **Cada comando HID que se envíe se contrasta antes, byte a byte, con al menos
  una fuente** documentada en `docs/protocolo-hid.md`. Sin fuente, no se envía.
- No copiar código de otros proyectos: estudiar y reimplementar. Anotar licencia
  y crédito de cada fuente en `docs/protocolo-hid.md`.
- No interferir con Moonlight: el aviso en pantalla nunca roba el foco.
- Cambiar de modo provoca una desconexión USB y re-enumeración: todo el código
  de `platform` debe tolerar que el dispositivo desaparezca y vuelva.

## Dónde se hace cada cosa

- Desarrollo en la **torre** (este equipo). La Claw solo descarga y ejecuta el
  `.exe` que compila GitHub Actions.
- Lo que toca el mando (leer modo, cambiar modo, luces) lo prueba el usuario en la
  Claw, paso a paso. Dar instrucciones claras de qué probar y qué observar.

## Arquitectura

- `crates/core`: lógica pura, sin Windows ni E/S. El protocolo son funciones
  bytes → bytes. El hardware se abstrae con traits para poder simularlo en tests.
- `crates/platform`: adaptadores de Windows (HID, Raw Input del botón MSI,
  reconexión USB, arranque con Windows).
- `crates/app`: ejecutable, bandeja, aviso en pantalla y ajustes con Slint.

Toda lógica nueva va en `core` con tests, salvo que sea imposible.

## Antes de dar algo por terminado

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

El CI (`.github/workflows/ci.yml`) ejecuta lo mismo en Windows.

## Flujo de trabajo: siempre con PR

- `main` está protegida: nada de push directo. Cada cambio va en su rama
  (`feat/…`, `fix/…`, `chore/…`, `docs/…`) desde `main` actualizada.
- Antes de abrir el PR: skill `check` en verde y una revisión del diff con
  `/code-review` (o la skill `review` de OMC). Arreglar lo importante; lo que
  quede, anotarlo en la descripción del PR.
- Un hook (`.claude/hooks/proteger-main.mjs`) bloquea `git push` a `main` y los
  push forzados. Si lo bloquea, no intentar saltarlo: preguntar al usuario.
- Un PR por cambio, pequeño. Título y descripción en español: qué y por qué.
- Se fusiona solo con el CI en verde, y **lo fusiona el usuario**, no Claude.
- Tras fusionar: volver a `main`, `git pull` y borrar la rama local.

## Sobre el usuario

- Programador con experiencia, pero **nuevo en Rust**. Explicar los conceptos
  propios de Rust (ownership, borrowing, lifetimes, traits, `Result`/`?`, macros…)
  la primera vez que aparezcan en el código, breve y con el ejemplo concreto.
  No soltar teoría de golpe.
- Prioridades: eficiente, rápido, testeable y bonito.
- Responder en español.

## Estado del proyecto

| Fase | Qué | Dónde | Estado |
|---|---|---|---|
| 1 | Herramientas, repo, estudio del protocolo HID | Torre | Repo y CI listos; falta el estudio del protocolo |
| 2 | Leer el modo actual del mando, sin cambiar nada | Claw | Pendiente |
| 3 | Cambiar el modo, luego las luces | Claw | Pendiente |
| 4 | Avisos de actualizaciones (API de soporte de MSI) | Torre | Pendiente |
| 5 | Quitar MSI Center M del arranque | Claw | Pendiente |

Actualizar esta tabla al cerrar cada paso.

## Datos de referencia

- Mando USB `VID_0DB0 PID_1901`: MI_00 = Xbox 360; MI_01 = HID de fabricante
  (modo y RGB); MI_02 = teclado/ratón/consumer (botón MSI).
- API de soporte de MSI (JSON):
  `https://www.msi.com/api/v1/product/support/panel?product=Claw-8-AI-plus-A2VMX&type=bios`
  (también `type=driver` y `type=utility`). Requiere cabeceras de navegador.
- Versiones a 29/11/2026: BIOS `E1T52IMS.114`, ME `20.0.11.1815`,
  Bluetooth `24.50.0.4`, MSI Center M `3.0.2610.0701`.
