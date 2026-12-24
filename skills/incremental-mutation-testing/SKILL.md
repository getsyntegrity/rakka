---
name: incremental-mutation-testing
description: Cuándo y cómo correr una campaña dirigida y temporal de mutantes con scripts/mutate, y cómo clasificar sus resultados.
---

# Mutation testing incremental

Adaptada de la skill homónima de SimLab. TDD, revisión independiente y autorización del Owner siguen mandando.

Los mutantes son temporales. Se conservan las pruebas de regresión y la evidencia, incluido el parche o una descripción reproducible de cada mutante; el código mutado y los entornos temporales se descartan. No hay catálogo.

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
    D --> E[Campaña temporal]
    E --> F[Evidencia y limpieza]
    C --> G[Suite de regresion ampliada]
    F --> G
    G --> H[Siguiente capacidad]
```

## Quién elige

El revisor independiente, nunca quien implementó. El encargo nombra riesgos y contratos, no mutantes. Orientación: 5 a 20 por campaña, es decir por alcance de cambio (el diff de un candidato y sus consumidores afectados), no por archivo, módulo ni agente; no es una cuota ni un mínimo. Más de 20 exige una justificación de riesgo documentada. Un mutante por mecanismo de fallo; nada para inflar una métrica.

## Manifiesto

Un directorio temporal, fuera del repositorio: el archivo `plan` y los parches que nombra. Una línea por mutante:

    mutant <id> <parche> <paquete>/<target>/<nombre-completo-del-test> [más selectores]

`target`: `lib`, `bin:<nombre>` o `test:<archivo>`. La hipótesis de defecto va en notas aparte y en el PR.

## Ejecución

    python3.12 tools/certify/gate_pr.py start --worktree DIR --sha SHA
    scripts/mutate --validated <dir-de-evidencia-del-gate> <SHA> <dir-del-plan>
    scripts/mutate --status <run-dir>

`gate_pr.py` sólo acepta un worktree descartable `rakka-cert-<sha12>` (`git worktree add --detach`, con `--branch <rama>`); exige el SHA publicado en origin y el árbol limpio, borra su `target/` para certificar siempre en frío, y corre en segundo plano (`gate_pr.py status`). `request` vuelve enseguida: no esperarlo en un bucle del modelo. Corre la copia de `scripts/mutate` de la rama de integración, sobre un export limpio del árbol exacto, sin tocar el checkout.

- Presupuesto: ver [Presupuesto](#presupuesto).
- Aislamiento (macOS, `sandbox-exec`): escribe sólo en su directorio de trabajo; sin red, sin servicios Mach (Keychain, LaunchServices), sin jobs de launchd, sin leer HOME salvo el toolchain de Rust.
- Al terminar cada experimento se mata todo proceso que siga dentro de su sandbox, aunque haya cambiado de sesión o directorio; si alguno sobrevive la corrida no puede dar PASS.
- Límites conocidos: la limpieza final queda fuera del límite; `state.json` del gate no está firmado; sólo macOS.

## Presupuesto

Política del Owner (2026-12-09): tres niveles para el gate PR y un máximo combinado con la campaña; se aplican a la vez:

| Límite | Qué mide | Dónde |
|---|---|---|
| 300 s | objetivo de optimización del gate PR | `PR_TARGET_SECONDS` en `tools/certify/gate_pr.py` |
| 600 s | presupuesto operativo del gate PR: de 301 a 600 s es aceptable si todo pasa; de 601 a 900 s es BLOCKED salvo excepción explícita del Owner | `PR_OPERATIVE_SECONDS` |
| 900 s | máximo absoluto del gate PR (BLOCKED siempre) y máximo combinado gate + campaña | `PR_ABSOLUTE_SECONDS` y `LIMIT` en `scripts/mutate` |

- Un gate de más de 300 s se anota como defecto a corregir; hasta 600 s sigue siendo `APPROVED` y `scripts/mutate` descuenta su duración real de los 900 s. Un gate `BLOCKED` no alimenta una campaña. Agotar el presupuesto antes de completar los controles obligatorios es BLOCKED.
- La «certificación completa: máximo 600 s» de Q-X-32 (aceptada) es la certificación incremental, gate PR más mutantes; la política del Owner de 2026-12-09 la fija en 900 s combinados (Q-X-33, aceptada por el Owner el 2026-12-09). La certificación de release es una política independiente («Full certification» de las reglas generales del Owner, máximo 30 min, antes de promover a la rama de release) y no cambia.
- 120 s por experimento. Si no entra, se reduce el alcance o se informa al Owner, con el resultado incompleto. No se relanza ni se parte para esquivarlo.
- Certificación incremental, reintentos, campañas extraordinarias y evidencia histórica son cosas distintas. Una campaña extraordinaria (incluida una completa) exige justificación técnica, alcance, presupuesto de tiempo y de mutantes y autorización expresa del Owner, todo antes de empezar.
- Nada se reclasifica a posteriori para obtener `PASS`. Una excepción del Owner vale sólo para el candidato que nombra: no es automática ni reutilizable (registro y excepción del 2026-12-08: Q-X-32 en `docs/decisions.md`).
- Reintentos sobre el mismo candidato (SHA) se acumulan: cada campaña anterior descuenta su `total_seconds`, o todo su `max_seconds` si no lo registró (en curso, perdida o vencida). Como gate se descuenta el `validate_seconds` más alto entre el actual y los de esas campañas. Un registro sin `class` cuenta como incremental; la evidencia anterior no se edita ni se reclasifica.
- Campaña extraordinaria: sólo con autorización del Owner dada antes de correr, `scripts/mutate --extraordinary <referencia> <segundos> --validated ...`. Queda en su registro (`class`, `authorization`), tiene presupuesto propio (acumulado por referencia y candidato; un reintento no puede cambiarlo) y no consume el incremental. `--status` muestra `class` y la referencia: un `PASS` extraordinario no es certificación incremental. El script no verifica la autorización: la referencia es para auditarla.

Estado de las decisiones (2026-12-08): Q-X-20 está aceptada (Owner, 2026-11-21). Q-X-31 está aceptada con cambios y Q-X-32 aceptada (Owner, 2026-12-08, `docs/decisions/owner-decisions.tsv`). Las garantías de aislamiento y presupuesto que no están implementadas siguen pendientes.

## Resultados

| Resultado | Significado |
|---|---|
| `KILLED` | un test declarado falla: detectado |
| `STATICALLY_REJECTED` | clippy lo rechaza; cuenta sólo si el lint corresponde al defecto |
| `COMPILE_ERROR` | bloquea hasta que revisor y auditor lo clasifiquen (`TYPE_REJECTED` o `INVALID`) |
| `SURVIVED` | pasa todo: bloquea |
| `INVALID` | el parche no aplica o no cambia nada: nunca cuenta |
| `REDUNDANT` | el mismo mecanismo de fallo ya evaluado: justificar la exclusión |
| `NOT_APPLICABLE` | fuera del contrato o del alcance: justificar la exclusión |
| `TIMEOUT`, `ERROR`, no ejecutado | sin resolver: nunca cuenta como detección. `TIMEOUT` incluye el límite del experimento y el de un proceso hijo lanzado por un test |

**Timeout de un proceso hijo.** Un test que ejecuta su escenario en un hijo con límite propio, al matarlo por ese límite, emite una línea que es exactamente `RAKKA_TEST_INFRA_CHILD_TIMEOUT` (`eprintln!`, desde el proceso padre) antes de fallar; el texto para humanos va en otra línea. Significa sólo «el helper mató al hijo por tiempo», nunca un fallo de aserción. `scripts/mutate` la busca en stdout y stderr antes de mirar qué tests fallaron: línea exacta, `TIMEOUT`; el marcador dentro de otro texto o evidencia que no se puede leer, `ERROR`. No escribirlo con `std::io::stderr()` directo: saltea la captura de libtest y un test que espera el timeout ensuciaría toda la campaña. Un helper que no lo emite sigue produciendo falsos `KILLED`.

Las categorías son excluyentes y cada mutante se clasifica una vez, en este orden: `INVALID`; `REDUNDANT` o `NOT_APPLICABLE` si se excluye antes de ejecutar; sin resolver; el primer control que lo detiene; `SURVIVED`. Las exclusiones las justifica alguien independiente de quien implementó y no se suman a las detecciones.

Veredicto: `FAIL` con algún sobreviviente; `INCOMPLETE` con algo sin resolver, sin detecciones, baseline roto o corrida perdida; si no, `PASS`.

Un sobreviviente relevante se resuelve con una prueba o una corrección (TDD) sobre un candidato nuevo. Declararlo equivalente exige justificación escrita y aceptada por un revisor independiente.

## Evidencia

En el PR: SHA candidato, la línea de `--status` (con `record_sha256`), hipótesis, parche o descripción reproducible y resultado de cada mutante, justificación si son más de 20, tiempos y exclusiones justificadas. El registro queda en `~/.local/state/rakka/mutation/`. No se crea otro almacén.

## Lo que `scripts/mutate` no controla

Lo cumplen el revisor y el auditor:

- No limita ni pide justificar la cantidad de mutantes.
- No conoce `REDUNDANT`, `NOT_APPLICABLE`, `TYPE_REJECTED` ni equivalentes: las exclusiones van fuera del `plan`, en el PR.
- Copia el plan y los parches al directorio local de la corrida, pero no los publica ni garantiza que se conserven.
- El presupuesto incremental es por rama: cuentan las campañas de todos los commits desde la base de integración hasta el candidato (`BASE..CAND`), así que un commit nuevo no recupera lo gastado; las de la base y de otras ramas no cuentan. El presupuesto extraordinario sigue siendo por candidato.
- Los registros se buscan por SHA de commit: un rebase o amend da SHA nuevos y excluye el consumo ya registrado. Reescribir la historia para recuperar presupuesto está prohibido por la política operativa de la Factory (Owner, 2026-12-09, Q-X-34); es una restricción procedimental, no una frontera técnicamente impuesta, y no hay persistencia, identidad de rama ni de árbol que la haga cumplir.
- Sólo ve los registros del directorio de estado local: otro `XDG_STATE_HOME`, otra máquina, borrarlos o usar una copia anterior del script reinicia la cuenta.
- No verifica la autorización: una referencia nueva obtiene un presupuesto nuevo.
- No tiene lock: dos pedidos simultáneos ven el mismo saldo.
- Una corrida del gate sin campaña asociada (incluidas las `BLOCKED`) no se cobra.
