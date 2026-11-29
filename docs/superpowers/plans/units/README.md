# Specs preliminares (generadas desde el inventario)

**Estado de las specs:** las 49 specs actuales son agrupaciones preliminares de filas del inventario. Aún requieren revisión de atomicidad y de dependencias antes de considerarse ejecutables; no empezar la implementación de una unidad hasta que esa revisión la apruebe.

Orden de ejecución, dependencias resueltas y estado. Regenerar con `python3 -I tools/package/generate.py` (ver `docs/inventory/README.md`).

| # | Spec | Filas | Tareas | Estado | Depende de |
|---|---|---|---|---|---|
| 01 | [AC-PATH-1](01-ac-path-1.md) | 3 | 1 | pendiente de decisiones | 02 |
| 02 | [AC-UTIL-1](02-ac-util-1.md) | 18 | 3 | pendiente de decisiones | 03, 20, 08, 15, 07 |
| 03 | [AC-CFG-1](03-ac-cfg-1.md) | 23 | 4 | pendiente de decisiones | 08, 15, 12, 19, 04, 13, 20, 18 |
| 04 | [AC-REF-1](04-ac-ref-1.md) | 29 | 5 | pendiente de decisiones | 05, 10, 03, 16, 08, 12, 11, 01, 20 |
| 05 | [AC-MBX-1](05-ac-mbx-1.md) | 23 | 4 | pendiente de decisiones | 10, 06, 08, 03, 18, 04 |
| 06 | [AC-DSP-1](06-ac-dsp-1.md) | 25 | 5 | pendiente de decisiones | 05, 03, 18, 08, 10 |
| 07 | [AC-SCH-1](07-ac-sch-1.md) | 16 | 3 | pendiente de decisiones | 06, 03, 10, 05 |
| 08 | [AC-EVT-1](08-ac-evt-1.md) | 24 | 4 | pendiente de decisiones | 02, 12, 14, 04, 03, 09, 10, 01, 17, 05, 23 |
| 09 | [AC-TK-1](09-ac-tk-1.md) | 27 | 5 | pendiente de decisiones | 06, 12, 13, 03, 15, 08, 04, 10, 05, 17, 07, 23, 20, 21 |
| 10 | [AC-CELL-1](10-ac-cell-1.md) | 30 | 5 | pendiente de decisiones | 13, 05, 08, 04, 14, 07, 06, 03 |
| 11 | [AC-CELL-2](11-ac-cell-2.md) | 5 | 1 | pendiente de decisiones | 04, 20, 10, 05 |
| 12 | [AC-SYS-1](12-ac-sys-1.md) | 25 | 5 | pendiente de decisiones | 03, 15, 08, 10, 13, 19, 06, 09, 14, 07, 05, 18, 01, 04, 16, 20, 02 |
| 13 | [AC-SUP-1](13-ac-sup-1.md) | 17 | 3 | pendiente de decisiones | 10, 08, 05, 03, 12 |
| 14 | [AC-DW-1](14-ac-dw-1.md) | 6 | 1 | pendiente de decisiones | 04, 10, 15, 05 |
| 15 | [AC-EXT-1](15-ac-ext-1.md) | 5 | 1 | pendiente de decisiones | 12, 03 |
| 16 | [AC-ASK-1](16-ac-ask-1.md) | 30 | 5 | pendiente de decisiones | 02, 12, 04, 07, 03, 15, 13 |
| 17 | [AC-FSM-1](17-ac-fsm-1.md) | 11 | 2 | pendiente de decisiones | 10, 18, 07, 03 |
| 18 | [AC-RT-1](18-ac-rt-1.md) | 22 | 4 | pendiente de decisiones | 04, 16, 13, 10, 03, 05, 20, 07, 06 |
| 19 | [AC-CS-1](19-ac-cs-1.md) | 15 | 3 | pendiente de decisiones | 03, 07, 12 |
| 20 | [AC-SER-1](20-ac-ser-1.md) | 23 | 4 | pendiente de decisiones | 03, 04, 12, 22, 15 |
| 21 | [AC-IO-1](21-ac-io-1.md) | 30 | 5 | pendiente de decisiones | 12, 15, 22, 03, 06, 13 |
| 22 | [AC-IO-2](22-ac-io-2.md) | 5 | 1 | pendiente de decisiones | 21, 06 |
| 23 | [AC-JAPI-1](23-ac-japi-1.md) | 21 | 4 | pendiente de decisiones | 10, 17, 13, 04, 08, 12, 07, 16, 20, 21, 02 |
| 24 | [AT-BEH-1](24-at-beh-1.md) | 26 | 5 | pendiente de decisiones | 25, 35, 33, 36, 31, 32, 26 |
| 25 | [AT-SIG-1](25-at-sig-1.md) | 8 | 2 | pendiente de decisiones | 33, 29, 24 |
| 26 | [AT-REF-1](26-at-ref-1.md) | 7 | 2 | pendiente de decisiones | 45, 24, 39, 38 |
| 27 | [AT-TK-1](27-at-tk-1.md) | 30 | 5 | pendiente de decisiones | 03, 30, 28, 29, 39, 44, 36, 40, 31, 26, 35, 09 |
| 28 | [AT-TK-2](28-at-tk-2.md) | 12 | 2 | pendiente de decisiones | 27, 07, 09, 30, 31, 35, 20, 45, 02, 03 |
| 29 | [AT-CTX-1](29-at-ctx-1.md) | 18 | 3 | pendiente de decisiones | 26, 30, 37, 25, 39, 24, 35, 33, 34, 47, 32 |
| 30 | [AT-SYS-1](30-at-sys-1.md) | 15 | 3 | pendiente de decisiones | 34, 26, 32, 44, 36, 35 |
| 31 | [AT-TMR-1](31-at-tmr-1.md) | 9 | 2 | pendiente de decisiones | 24, 29 |
| 32 | [AT-STASH-1](32-at-stash-1.md) | 6 | 1 | pendiente de decisiones | 24, 35, 33 |
| 33 | [AT-SUP-1](33-at-sup-1.md) | 24 | 4 | pendiente de decisiones | 25, 24, 31, 29, 30, 32, 35, 36, 34 |
| 34 | [AT-ADP-1](34-at-adp-1.md) | 13 | 3 | pendiente de decisiones | 30, 33, 37, 29, 24, 35, 38, 44 |
| 35 | [AT-EVT-1](35-at-evt-1.md) | 4 | 1 | pendiente de decisiones | 24 |
| 36 | [AT-LOG-1](36-at-log-1.md) | 5 | 1 | pendiente de decisiones | 24, 29, 34, 37, 27, 28 |
| 37 | [AT-DSP-1](37-at-dsp-1.md) | 5 | 1 | pendiente de decisiones | 29, 36, 30, 28 |
| 38 | [AT-EXT-1](38-at-ext-1.md) | 7 | 2 | pendiente de decisiones | 34 |
| 39 | [AT-ASK-1](39-at-ask-1.md) | 4 | 1 | pendiente de decisiones | 26, 35 |
| 40 | [AT-RCP-1](40-at-rcp-1.md) | 10 | 2 | pendiente de decisiones | 38, 45, 29, 41 |
| 41 | [AT-RT-1](41-at-rt-1.md) | 8 | 2 | pendiente de decisiones | 24, 29, 37, 40, 35 |
| 42 | [AT-PS-1](42-at-ps-1.md) | 3 | 1 | pendiente de decisiones | 29, 40, 35 |
| 43 | [AT-SPV-1](43-at-spv-1.md) | 1 | 1 | pendiente de decisiones | 29, 39 |
| 44 | [AT-CS-1](44-at-cs-1.md) | 1 | 1 | sin decisiones abiertas (preliminar) | - |
| 45 | [AT-SER-1](45-at-ser-1.md) | 3 | 1 | pendiente de decisiones | 26, 40 |
| 46 | [AT-DLV-1](46-at-dlv-1.md) | 25 | 5 | pendiente de decisiones | 29, 24, 40, 38 |
| 47 | [AT-JAPI-1](47-at-japi-1.md) | 16 | 3 | pendiente de decisiones | 24, 33, 25, 36, 29, 39, 31, 32, 41, 34 |

## Ciclos y dependencias hacia adelante

El grafo `depends_on` del inventario es cíclico a nivel de fila (Classic: CELL, SYS, EVT, SCH, TK se necesitan entre sí), por eso el orden es por unidad. 108 dependencias de spec van hacia una spec posterior. Regla de costura para todas: la spec que consume define un trait con el contrato mínimo que necesita, lo prueba con un doble de prueba que cumple las aserciones del bloque de contrato de la fila, y cuando llega la spec que lo implementa el doble se reemplaza y se re-ejecutan los tests; nada de eso reduce el contrato de la fila posterior. Lista:

- `AC-PATH-1` necesita `AC-UTIL-1`.
- `AC-UTIL-1` necesita `AC-CFG-1`.
- `AC-UTIL-1` necesita `AC-SER-1`.
- `AC-UTIL-1` necesita `AC-EVT-1`.
- `AC-UTIL-1` necesita `AC-EXT-1`.
- `AC-UTIL-1` necesita `AC-SCH-1`.
- `AC-CFG-1` necesita `AC-EVT-1`.
- `AC-CFG-1` necesita `AC-EXT-1`.
- `AC-CFG-1` necesita `AC-SYS-1`.
- `AC-CFG-1` necesita `AC-CS-1`.
- `AC-CFG-1` necesita `AC-REF-1`.
- `AC-CFG-1` necesita `AC-SUP-1`.
- `AC-CFG-1` necesita `AC-SER-1`.
- `AC-CFG-1` necesita `AC-RT-1`.
- `AC-REF-1` necesita `AC-MBX-1`.
- `AC-REF-1` necesita `AC-CELL-1`.
- `AC-REF-1` necesita `AC-ASK-1`.
- `AC-REF-1` necesita `AC-EVT-1`.
- `AC-REF-1` necesita `AC-SYS-1`.
- `AC-REF-1` necesita `AC-CELL-2`.
- `AC-REF-1` necesita `AC-SER-1`.
- `AC-MBX-1` necesita `AC-CELL-1`.
- `AC-MBX-1` necesita `AC-DSP-1`.
- `AC-MBX-1` necesita `AC-EVT-1`.
- `AC-MBX-1` necesita `AC-RT-1`.
- `AC-DSP-1` necesita `AC-RT-1`.
- `AC-DSP-1` necesita `AC-EVT-1`.
- `AC-DSP-1` necesita `AC-CELL-1`.
- `AC-SCH-1` necesita `AC-CELL-1`.
- `AC-EVT-1` necesita `AC-SYS-1`.
- `AC-EVT-1` necesita `AC-DW-1`.
- `AC-EVT-1` necesita `AC-TK-1`.
- `AC-EVT-1` necesita `AC-CELL-1`.
- `AC-EVT-1` necesita `AC-FSM-1`.
- `AC-EVT-1` necesita `AC-JAPI-1`.
- `AC-TK-1` necesita `AC-SYS-1`.
- `AC-TK-1` necesita `AC-SUP-1`.
- `AC-TK-1` necesita `AC-EXT-1`.
- `AC-TK-1` necesita `AC-CELL-1`.
- `AC-TK-1` necesita `AC-FSM-1`.
- `AC-TK-1` necesita `AC-JAPI-1`.
- `AC-TK-1` necesita `AC-SER-1`.
- `AC-TK-1` necesita `AC-IO-1`.
- `AC-CELL-1` necesita `AC-SUP-1`.
- `AC-CELL-1` necesita `AC-DW-1`.
- `AC-CELL-2` necesita `AC-SER-1`.
- `AC-SYS-1` necesita `AC-EXT-1`.
- `AC-SYS-1` necesita `AC-SUP-1`.
- `AC-SYS-1` necesita `AC-CS-1`.
- `AC-SYS-1` necesita `AC-DW-1`.
- `AC-SYS-1` necesita `AC-RT-1`.
- `AC-SYS-1` necesita `AC-ASK-1`.
- `AC-SYS-1` necesita `AC-SER-1`.
- `AC-DW-1` necesita `AC-EXT-1`.
- `AC-FSM-1` necesita `AC-RT-1`.
- `AC-RT-1` necesita `AC-SER-1`.
- `AC-SER-1` necesita `AC-IO-2`.
- `AC-IO-1` necesita `AC-IO-2`.
- `AT-BEH-1` necesita `AT-SIG-1`.
- `AT-BEH-1` necesita `AT-EVT-1`.
- `AT-BEH-1` necesita `AT-SUP-1`.
- `AT-BEH-1` necesita `AT-LOG-1`.
- `AT-BEH-1` necesita `AT-TMR-1`.
- `AT-BEH-1` necesita `AT-STASH-1`.
- `AT-BEH-1` necesita `AT-REF-1`.
- `AT-SIG-1` necesita `AT-SUP-1`.
- `AT-SIG-1` necesita `AT-CTX-1`.
- `AT-REF-1` necesita `AT-SER-1`.
- `AT-REF-1` necesita `AT-ASK-1`.
- `AT-REF-1` necesita `AT-EXT-1`.
- `AT-TK-1` necesita `AT-SYS-1`.
- `AT-TK-1` necesita `AT-TK-2`.
- `AT-TK-1` necesita `AT-CTX-1`.
- `AT-TK-1` necesita `AT-ASK-1`.
- `AT-TK-1` necesita `AT-CS-1`.
- `AT-TK-1` necesita `AT-LOG-1`.
- `AT-TK-1` necesita `AT-RCP-1`.
- `AT-TK-1` necesita `AT-TMR-1`.
- `AT-TK-1` necesita `AT-EVT-1`.
- `AT-TK-2` necesita `AT-SYS-1`.
- `AT-TK-2` necesita `AT-TMR-1`.
- `AT-TK-2` necesita `AT-EVT-1`.
- `AT-TK-2` necesita `AT-SER-1`.
- `AT-CTX-1` necesita `AT-SYS-1`.
- `AT-CTX-1` necesita `AT-DSP-1`.
- `AT-CTX-1` necesita `AT-ASK-1`.
- `AT-CTX-1` necesita `AT-EVT-1`.
- `AT-CTX-1` necesita `AT-SUP-1`.
- `AT-CTX-1` necesita `AT-ADP-1`.
- `AT-CTX-1` necesita `AT-JAPI-1`.
- `AT-CTX-1` necesita `AT-STASH-1`.
- `AT-SYS-1` necesita `AT-ADP-1`.
- `AT-SYS-1` necesita `AT-STASH-1`.
- `AT-SYS-1` necesita `AT-CS-1`.
- `AT-SYS-1` necesita `AT-LOG-1`.
- `AT-SYS-1` necesita `AT-EVT-1`.
- `AT-STASH-1` necesita `AT-EVT-1`.
- `AT-STASH-1` necesita `AT-SUP-1`.
- `AT-SUP-1` necesita `AT-EVT-1`.
- `AT-SUP-1` necesita `AT-LOG-1`.
- `AT-SUP-1` necesita `AT-ADP-1`.
- `AT-ADP-1` necesita `AT-DSP-1`.
- `AT-ADP-1` necesita `AT-EVT-1`.
- `AT-ADP-1` necesita `AT-EXT-1`.
- `AT-ADP-1` necesita `AT-CS-1`.
- `AT-LOG-1` necesita `AT-DSP-1`.
- `AT-RCP-1` necesita `AT-SER-1`.
- `AT-RCP-1` necesita `AT-RT-1`.
