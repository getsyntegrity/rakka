# Specs preliminares (generadas desde el inventario)

**Estado de las specs:** las 49 specs actuales son agrupaciones preliminares de filas del inventario. Aún requieren revisión de atomicidad y de dependencias antes de considerarse ejecutables; no empezar la implementación de una unidad hasta que esa revisión la apruebe.

Orden de ejecución, dependencias resueltas y estado. Regenerar con `python3 -I tools/package/generate.py` (ver `docs/inventory/README.md`).

| # | Spec | Filas | Tareas | Estado | Depende de |
|---|---|---|---|---|---|
| 01 | [AC-PATH-1](01-ac-path-1.md) | 3 | 1 | sin decisiones abiertas (preliminar) | 02 |
| 02 | [AC-UTIL-1](02-ac-util-1.md) | 24 | 4 | pendiente de decisiones | 03, 19, 14, 07 |
| 03 | [AC-CFG-1](03-ac-cfg-1.md) | 26 | 5 | pendiente de decisiones | 08, 14, 11, 18, 04, 12, 19, 17 |
| 04 | [AC-REF-1](04-ac-ref-1.md) | 28 | 5 | pendiente de decisiones | 05, 10, 03, 15, 08, 11, 01, 19 |
| 05 | [AC-MBX-1](05-ac-mbx-1.md) | 21 | 4 | pendiente de decisiones | 10, 06, 08, 03, 02, 04 |
| 06 | [AC-DSP-1](06-ac-dsp-1.md) | 25 | 5 | pendiente de decisiones | 05, 03, 04, 17, 08, 10 |
| 07 | [AC-SCH-1](07-ac-sch-1.md) | 14 | 3 | pendiente de decisiones | 06, 02, 03, 10, 05 |
| 08 | [AC-EVT-1](08-ac-evt-1.md) | 20 | 4 | pendiente de decisiones | 02, 11, 03, 13, 04, 09, 10, 01, 16, 05, 22 |
| 09 | [AC-TK-1](09-ac-tk-1.md) | 27 | 5 | pendiente de decisiones | 06, 11, 12, 03, 14, 08, 04, 10, 05, 16, 07, 22, 19, 20 |
| 10 | [AC-CELL-1](10-ac-cell-1.md) | 24 | 4 | pendiente de decisiones | 12, 05, 01, 04, 11, 07, 06, 03, 08, 19 |
| 11 | [AC-SYS-1](11-ac-sys-1.md) | 24 | 4 | pendiente de decisiones | 03, 14, 08, 07, 12, 18, 06, 09, 13, 04, 05, 17, 01, 15, 19, 02 |
| 12 | [AC-SUP-1](12-ac-sup-1.md) | 13 | 3 | pendiente de decisiones | 08, 05, 03, 11, 10 |
| 13 | [AC-DW-1](13-ac-dw-1.md) | 5 | 1 | pendiente de decisiones | 04, 10, 14, 05 |
| 14 | [AC-EXT-1](14-ac-ext-1.md) | 5 | 1 | pendiente de decisiones | 11, 03 |
| 15 | [AC-ASK-1](15-ac-ask-1.md) | 30 | 5 | pendiente de decisiones | 02, 11, 04, 07, 03, 14 |
| 16 | [AC-FSM-1](16-ac-fsm-1.md) | 11 | 2 | pendiente de decisiones | 17, 07, 10, 03 |
| 17 | [AC-RT-1](17-ac-rt-1.md) | 22 | 4 | pendiente de decisiones | 04, 15, 03, 19, 07, 06 |
| 18 | [AC-CS-1](18-ac-cs-1.md) | 15 | 3 | pendiente de decisiones | 03, 08, 07, 15, 11 |
| 19 | [AC-SER-1](19-ac-ser-1.md) | 21 | 4 | pendiente de decisiones | 03, 08, 04, 11, 10, 21, 14 |
| 20 | [AC-IO-1](20-ac-io-1.md) | 30 | 5 | pendiente de decisiones | 11, 14, 02, 08, 21, 10, 03, 06, 17, 12, 07 |
| 21 | [AC-IO-2](21-ac-io-2.md) | 5 | 1 | pendiente de decisiones | 20, 03, 06, 17 |
| 22 | [AC-JAPI-1](22-ac-japi-1.md) | 17 | 3 | pendiente de decisiones | 05, 08, 07, 16, 04, 11, 20, 02, 19 |
| 23 | [AT-BEH-1](23-at-beh-1.md) | 26 | 5 | pendiente de decisiones | 10, 08, 24, 34, 32, 35, 30, 31, 25 |
| 24 | [AT-SIG-1](24-at-sig-1.md) | 8 | 2 | pendiente de decisiones | 13, 10, 32, 28, 04, 12, 23 |
| 25 | [AT-REF-1](25-at-ref-1.md) | 7 | 2 | pendiente de decisiones | 04, 05, 44, 06, 23, 38, 10, 11, 37 |
| 26 | [AT-TK-1](26-at-tk-1.md) | 30 | 5 | pendiente de decisiones | 03, 29, 27, 28, 38, 43, 24, 35, 39, 30, 25, 34, 09 |
| 27 | [AT-TK-2](27-at-tk-2.md) | 12 | 2 | pendiente de decisiones | 26, 07, 09, 29, 30, 34, 19, 44, 02, 03 |
| 28 | [AT-CTX-1](28-at-ctx-1.md) | 18 | 3 | pendiente de decisiones | 10, 25, 29, 04, 36, 13, 24, 07, 06, 38, 15, 23, 34, 32, 33, 46, 31 |
| 29 | [AT-SYS-1](29-at-sys-1.md) | 15 | 3 | pendiente de decisiones | 03, 11, 14, 33, 25, 31, 43, 06, 18, 35, 01, 07, 04, 08, 34, 02 |
| 30 | [AT-TMR-1](30-at-tmr-1.md) | 9 | 2 | pendiente de decisiones | 23, 29, 10, 28 |
| 31 | [AT-STASH-1](31-at-stash-1.md) | 6 | 1 | pendiente de decisiones | 23, 34, 32 |
| 32 | [AT-SUP-1](32-at-sup-1.md) | 24 | 4 | pendiente de decisiones | 10, 12, 24, 23, 28, 30, 29, 31, 34, 35, 33 |
| 33 | [AT-ADP-1](33-at-adp-1.md) | 13 | 3 | pendiente de decisiones | 04, 29, 10, 32, 03, 36, 06, 13, 28, 23, 34, 12, 02, 37, 43 |
| 34 | [AT-EVT-1](34-at-evt-1.md) | 4 | 1 | pendiente de decisiones | 08, 29, 04, 05, 23 |
| 35 | [AT-LOG-1](35-at-log-1.md) | 5 | 1 | pendiente de decisiones | 28, 23, 33, 36, 02, 03, 05, 08, 26, 27, 04, 11 |
| 36 | [AT-DSP-1](36-at-dsp-1.md) | 5 | 1 | pendiente de decisiones | 03, 06, 05, 28, 35, 29, 27 |
| 37 | [AT-EXT-1](37-at-ext-1.md) | 7 | 2 | pendiente de decisiones | 03, 14, 33 |
| 38 | [AT-ASK-1](38-at-ask-1.md) | 4 | 1 | pendiente de decisiones | 02, 04, 15, 25, 34 |
| 39 | [AT-RCP-1](39-at-rcp-1.md) | 10 | 2 | pendiente de decisiones | 03, 06, 29, 37, 44, 28, 40 |
| 40 | [AT-RT-1](40-at-rt-1.md) | 8 | 2 | pendiente de decisiones | 23, 28, 17, 36, 31, 39, 34 |
| 41 | [AT-PS-1](41-at-ps-1.md) | 3 | 1 | pendiente de decisiones | 28, 39, 34 |
| 42 | [AT-SPV-1](42-at-spv-1.md) | 1 | 1 | pendiente de decisiones | 28, 38 |
| 43 | [AT-CS-1](43-at-cs-1.md) | 1 | 1 | sin decisiones abiertas (preliminar) | 18, 29 |
| 44 | [AT-SER-1](44-at-ser-1.md) | 3 | 1 | pendiente de decisiones | 19, 25, 39 |
| 45 | [AT-DLV-1](45-at-dlv-1.md) | 25 | 5 | pendiente de decisiones | 28, 23, 39, 37 |
| 46 | [AT-JAPI-1](46-at-japi-1.md) | 16 | 3 | pendiente de decisiones | 23, 32, 24, 35, 28, 38, 30, 31, 40, 33 |

## Ciclos y dependencias hacia adelante

El grafo `depends_on` del inventario es cíclico a nivel de fila (Classic: CELL, SYS, EVT, SCH, TK se necesitan entre sí), por eso el orden es por unidad. 105 dependencias de spec van hacia una spec posterior. Regla de costura para todas: la spec que consume define un trait con el contrato mínimo que necesita, lo prueba con un doble de prueba que cumple las aserciones del bloque de contrato de la fila, y cuando llega la spec que lo implementa el doble se reemplaza y se re-ejecutan los tests; nada de eso reduce el contrato de la fila posterior. Lista:

- `AC-PATH-1` necesita `AC-UTIL-1`.
- `AC-UTIL-1` necesita `AC-CFG-1`.
- `AC-UTIL-1` necesita `AC-SER-1`.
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
- `AC-REF-1` necesita `AC-SER-1`.
- `AC-MBX-1` necesita `AC-CELL-1`.
- `AC-MBX-1` necesita `AC-DSP-1`.
- `AC-MBX-1` necesita `AC-EVT-1`.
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
- `AC-CELL-1` necesita `AC-SYS-1`.
- `AC-CELL-1` necesita `AC-SER-1`.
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
