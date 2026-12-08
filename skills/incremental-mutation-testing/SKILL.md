---
name: incremental-mutation-testing
description: Cuándo y cómo correr una campaña dirigida y temporal de mutantes con scripts/mutate, y cómo clasificar sus resultados.
---

# Mutation testing incremental

Adaptada de la skill homónima de SimLab. TDD, revisión independiente y autorización del Owner siguen mandando.

Los mutantes son temporales. Se conservan las pruebas de regresión y la evidencia; los mutantes se descartan. No hay catálogo.

```mermaid
flowchart TD
    A[Slice con TDD] --> B[Revisor independiente]
    B --> C{Riesgo semantico relevante}
    C -->|No| H[Gate PR externo]
    C -->|Si| H2[Gate PR externo APPROVED]
    H2 --> E[Revisor: manifiesto temporal]
    E --> F[scripts/mutate aislado y acotado]
    F --> G{Resultado}
    G -->|Sobrevive o incompleto| I[Corregir pruebas o codigo] --> B
    G -->|PASS| J[Evidencia en el PR, mutantes descartados]
```

## Cuándo

Cuando el riesgo del cambio lo justifica: condiciones y límites, lifecycle, orden de mensajes, concurrencia, supervisión, mailbox, dispatch, scheduler, actor refs, serialización, configuración o compatibilidad con Pekko. No es obligatorio en cada PR; si el revisor lo aplica u omite en un cambio de ese tipo, dice por qué.

## Selección incremental

Elegir defectos plausibles en el comportamiento nuevo o cambiado, los consumidores afectados, los contratos entre componentes, los invariantes críticos y las regresiones conocidas. Revisar el diff completo y el impacto en dependencias, no sólo las líneas cambiadas. Preferir un representante por cada mecanismo de fallo distinto; no generar variantes sólo para subir una métrica.

La evidencia histórica queda atada a su candidato original. Reevaluar las mutaciones afectadas cuando cambien la implementación, el contrato, las dependencias, las pruebas, el oráculo o los controles que detectan. Las pruebas de regresión aplicables siguen corriendo aunque no se vuelvan a ejecutar las mutaciones históricas. Un impacto desconocido exige investigar o un veredicto bloqueado, no una exención.

```mermaid
flowchart LR
    A[Suite de regresion existente] --> B[Capacidad nueva]
    B --> C[Agregar escenarios de regresion]
    B --> D[Elegir mutaciones nuevas e impactadas]
    D --> E[Campana temporal]
    E --> F[Evidencia y limpieza]
    C --> G[Suite de regresion ampliada]
    F --> G
    G --> H[Siguiente capacidad]
```

## Quién elige

El revisor independiente, nunca quien implementó. El encargo nombra riesgos y contratos, no mutantes. Orientación: 5 a 20 por campaña, sin mínimo. Un mutante por mecanismo de fallo; nada para inflar una métrica.

## Manifiesto

Un directorio temporal, fuera del repositorio: el archivo `plan` y los parches que nombra. Una línea por mutante:

    mutant <id> <parche> <paquete>/<target>/<nombre-completo-del-test> [más selectores]

`target`: `lib`, `bin:<nombre>` o `test:<archivo>`. La hipótesis de defecto va en notas aparte y en el PR.

## Ejecución

    python3.12 tools/certify/gate_pr.py start --worktree DIR --sha SHA
    scripts/mutate --validated <dir-de-evidencia-del-gate> <SHA> <dir-del-plan>
    scripts/mutate --status <run-dir>

`gate_pr.py` sólo acepta un worktree descartable `rakka-cert-<sha12>` (`git worktree add --detach`, con `--branch <rama>`); exige el SHA publicado en origin y el árbol limpio, borra su `target/` para certificar siempre en frío, y corre en segundo plano (`gate_pr.py status`). `request` vuelve enseguida: no esperarlo en un bucle del modelo. Corre la copia de `scripts/mutate` de la rama de integración, sobre un export limpio del árbol exacto, sin tocar el checkout.

- Presupuesto: **600 s en total, gate incluido** (objetivo 3-5 min), 120 s por experimento. Si no entra, se reduce el alcance o se informa al Owner. No se relanza ni se parte para esquivarlo. No hay campañas exhaustivas.
- Aislamiento (macOS, `sandbox-exec`): escribe sólo en su directorio de trabajo; sin red, sin servicios Mach (Keychain, LaunchServices), sin jobs de launchd, sin leer HOME salvo el toolchain de Rust.
- Al terminar cada experimento se mata todo proceso que siga dentro de su sandbox, aunque haya cambiado de sesión o directorio; si alguno sobrevive la corrida no puede dar PASS.
- Límites conocidos: la limpieza final queda fuera del límite; `state.json` del gate no está firmado; sólo macOS.

## Resultados

| Resultado | Significado |
|---|---|
| `KILLED` | un test declarado falla: detectado |
| `STATICALLY_REJECTED` | clippy lo rechaza; cuenta sólo si el lint corresponde al defecto |
| `COMPILE_ERROR` | bloquea hasta que revisor y auditor lo clasifiquen (`TYPE_REJECTED` o `INVALID`) |
| `SURVIVED` | pasa todo: bloquea |
| `INVALID` | el parche no aplica o no cambia nada: nunca cuenta |
| `TIMEOUT`, `ERROR`, no ejecutado | sin resolver: nunca cuenta como detección |

Veredicto: `FAIL` con algún sobreviviente; `INCOMPLETE` con algo sin resolver, sin detecciones, baseline roto o corrida perdida; si no, `PASS`.

Un sobreviviente relevante se resuelve con una prueba o una corrección (TDD) sobre un candidato nuevo. Declararlo equivalente exige justificación escrita y aceptada por un revisor independiente.

## Evidencia

En el PR: SHA candidato, la línea de `--status` (con `record_sha256`), hipótesis y resultado de cada mutante, tiempos y exclusiones justificadas. El registro queda en `~/.local/state/rakka/mutation/`. No se crea otro almacén.
