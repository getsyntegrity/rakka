# Avance del port

Generado por `tools/package/generate.py` desde `docs/inventory/actor-*.tsv` (columna `impl`), `docs/unit-rows.tsv` y `docs/unit-plan.md`. **No editar a mano.**
`done` = todas las aserciones del contrato cubiertas por casos grabados de Pekko 2.0.0 que pasan y sin decisión abierta; `partial` = algunas cubiertas o una `Q:` abierta; `pending` = ninguna (o sin comparar); `excluded` = fila excluida por autorización del Owner: **no cuenta como done** y sale del denominador. Los porcentajes se calculan sobre las filas **en alcance** (total menos excluidas). Excepción: las filas cerradas **sin implementación propia** por decisión del Owner cuentan como `done` y en el denominador, pero no son funcionalidad implementada y por decisión del Owner no tienen casos grabados propios; se listan aparte (ver abajo). `removed_upstream` = comportamiento verificado como retirado en Pekko 2.0.0 (instrucción del Owner 2026-11-29): sigue en el denominador, no es `done` ni trabajo pendiente.

## Resumen

| Módulo | En alcance | done | partial | pending | removed_upstream | excluded | % done | % done + partial |
|---|---|---|---|---|---|---|---|---|
| Classic (`rakka-actor`) | 520 | 104 | 141 | 269 | 6 | 5 | 20.0 % | 47.1 % |
| Typed (`rakka-actor-typed`) | 260 | 0 | 0 | 259 | 1 | 0 | 0.0 % | 0.0 % |
| **Total** | 780 | 104 | 141 | 528 | 7 | 5 | 13.3 % | 31.4 % |

## Por ola

| Ola | En alcance | done | partial | pending | removed_upstream | excluded | % done | % done + partial |
|---|---|---|---|---|---|---|---|---|
| 0 - valores sin runtime | 57 | 40 | 16 | 1 | 0 | 4 | 70.2 % | 98.2 % |
| 1 - configuracion, eventos y scheduler | 69 | 21 | 38 | 10 | 0 | 1 | 30.4 % | 85.5 % |
| 2 - nucleo del runtime Classic | 134 | 37 | 54 | 43 | 0 | 0 | 27.6 % | 67.9 % |
| 3 - sistema, proveedor, referencias y extensiones | 45 | 4 | 18 | 23 | 0 | 0 | 8.9 % | 48.9 % |
| 4 - patrones, routers y logging | 81 | 0 | 0 | 80 | 1 | 0 | 0.0 % | 0.0 % |
| 5 - apagado, serializacion e IO | 84 | 2 | 14 | 67 | 1 | 0 | 2.4 % | 19.0 % |
| 6 - testkit Classic y superficie Java | 50 | 0 | 1 | 45 | 4 | 0 | 0.0 % | 2.0 % |
| 7 - Typed: nucleo, adaptador y sistema | 105 | 0 | 0 | 104 | 1 | 0 | 0.0 % | 0.0 % |
| 8 - Typed: contexto, supervision, receptionist y entrega fiable | 96 | 0 | 0 | 96 | 0 | 0 | 0.0 % | 0.0 % |
| 9 - Typed: javadsl y testkits | 59 | 0 | 0 | 59 | 0 | 0 | 0.0 % | 0.0 % |

## Por unidad del plan

| Unidad | Ola | En alcance | done | partial | pending | removed_upstream | excluded | % done | % done + partial | Áreas comparadas |
|---|---|---|---|---|---|---|---|---|---|---|
| P01 PATH | 1 | 16 | 13 | 3 | 0 | 0 | 0 | 81.2 % | 100.0 % | sí |
| P02 UTIL-NUCLEO | 0 | 8 | 5 | 3 | 0 | 0 | 1 | 62.5 % | 100.0 % | sí |
| P03 UTIL-ESTRUCTURAS | 0 | 16 | 14 | 2 | 0 | 0 | 0 | 87.5 % | 100.0 % | sí |
| P04 UTIL-BYTES | 0 | 9 | 2 | 7 | 0 | 0 | 0 | 22.2 % | 100.0 % | sí |
| P05 UTIL-GLOB | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P06 UTIL-PLATAFORMA | 0 | 8 | 4 | 3 | 1 | 0 | 0 | 50.0 % | 87.5 % | sí |
| P07 CFG-HOCON | 1 | 12 | 1 | 11 | 0 | 0 | 0 | 8.3 % | 100.0 % | parcial |
| P08 CFG-AJUSTES | 1 | 10 | 1 | 9 | 0 | 0 | 0 | 10.0 % | 100.0 % | no |
| P09 CFG-ENTORNO | 1 | 3 | 0 | 3 | 0 | 0 | 0 | 0.0 % | 100.0 % | no |
| P10 CFG-DEPLOY | 1 | 3 | 1 | 2 | 0 | 0 | 0 | 33.3 % | 100.0 % | no |
| P11 EVT-BUS | 1 | 11 | 3 | 3 | 5 | 0 | 0 | 27.3 % | 54.5 % | no |
| P12 SCH-RUEDA | 1 | 12 | 2 | 7 | 3 | 0 | 1 | 16.7 % | 75.0 % | no |
| P13 MBX-COLAS | 2 | 12 | 2 | 4 | 6 | 0 | 0 | 16.7 % | 50.0 % | sí |
| P14 REF-BASE | 2 | 15 | 0 | 8 | 7 | 0 | 0 | 0.0 % | 53.3 % | sí |
| P15 MBX-NUCLEO | 2 | 7 | 0 | 7 | 0 | 0 | 0 | 0.0 % | 100.0 % | sí |
| P16 DSP-EJECUTORES | 2 | 19 | 0 | 3 | 16 | 0 | 0 | 0.0 % | 15.8 % | sí |
| P17 REF-MUERTOS | 2 | 4 | 0 | 4 | 0 | 0 | 0 | 0.0 % | 100.0 % | sí |
| P18 CELL-HIJOS | 2 | 6 | 4 | 1 | 1 | 0 | 0 | 66.7 % | 83.3 % | sí |
| P19 CELL-EJECUCION | 2 | 11 | 4 | 3 | 4 | 0 | 0 | 36.4 % | 63.6 % | sí |
| P20 SUP-ESTRATEGIAS | 2 | 10 | 3 | 5 | 2 | 0 | 0 | 30.0 % | 80.0 % | sí |
| P21 SUP-FALLO | 2 | 11 | 7 | 3 | 1 | 0 | 0 | 63.6 % | 90.9 % | sí |
| P22 CELL-REINICIO-PARADA | 2 | 21 | 10 | 11 | 0 | 0 | 0 | 47.6 % | 100.0 % | sí |
| P23 DW-VIGILANCIA | 2 | 13 | 7 | 5 | 1 | 0 | 0 | 53.8 % | 92.3 % | parcial |
| P24 MBX-STASH | 2 | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | sí |
| P25 SYS-GUARDIANES | 3 | 12 | 2 | 4 | 6 | 0 | 0 | 16.7 % | 50.0 % | sí |
| P26 SYS-PROVEEDOR | 3 | 8 | 1 | 4 | 3 | 0 | 0 | 12.5 % | 62.5 % | sí |
| P27 SCH-ACTORES | 3 | 4 | 0 | 1 | 3 | 0 | 0 | 0.0 % | 25.0 % | no |
| P28 SELECCION-CREACION | 3 | 9 | 0 | 6 | 3 | 0 | 0 | 0.0 % | 66.7 % | sí |
| P29 REF-SELECCION | 3 | 6 | 1 | 3 | 2 | 0 | 0 | 16.7 % | 66.7 % | sí |
| P30 EXT | 3 | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | no |
| P31 ASK | 4 | 17 | 0 | 0 | 17 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P32 CIRCUIT-BREAKER-BACKOFF | 4 | 15 | 0 | 0 | 15 | 0 | 0 | 0.0 % | 0.0 % | no |
| P33 FSM | 4 | 11 | 0 | 0 | 11 | 0 | 0 | 0.0 % | 0.0 % | no |
| P34 EVT-LOGGING | 4 | 11 | 0 | 0 | 10 | 1 | 0 | 0.0 % | 0.0 % | no |
| P35 RT-NUCLEO | 4 | 9 | 0 | 0 | 9 | 0 | 0 | 0.0 % | 0.0 % | no |
| P36 RT-ESTRATEGIAS | 4 | 9 | 0 | 0 | 9 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P37 RT-CONFIG | 4 | 9 | 0 | 0 | 9 | 0 | 0 | 0.0 % | 0.0 % | no |
| P38 CS-NUCLEO | 5 | 13 | 0 | 0 | 13 | 0 | 0 | 0.0 % | 0.0 % | no |
| P39 TERMINACION | 5 | 10 | 0 | 3 | 6 | 1 | 0 | 0.0 % | 30.0 % | parcial |
| P40 SER-NUCLEO | 5 | 18 | 2 | 9 | 7 | 0 | 0 | 11.1 % | 61.1 % | no |
| P41 SER-SISTEMA | 5 | 8 | 0 | 0 | 8 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P42 IO-TCP | 5 | 16 | 0 | 1 | 15 | 0 | 0 | 0.0 % | 6.2 % | no |
| P43 IO-UDP-DNS | 5 | 19 | 0 | 1 | 18 | 0 | 0 | 0.0 % | 5.3 % | no |
| P44 TK-DISPATCHER-REF | 6 | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | no |
| P45 TK-API | 6 | 22 | 0 | 0 | 22 | 0 | 0 | 0.0 % | 0.0 % | no |
| P46 JAPI-ACTORES | 6 | 16 | 0 | 1 | 14 | 1 | 0 | 0.0 % | 6.2 % | no |
| P47 JAPI-EXTRA | 6 | 7 | 0 | 0 | 4 | 3 | 0 | 0.0 % | 0.0 % | no |
| P48 T-COMPORTAMIENTO-NUCLEO | 7 | 21 | 0 | 0 | 21 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P49 T-ADAPTADOR-CLASICO | 7 | 19 | 0 | 0 | 19 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P50 T-SISTEMA-TIPADO | 7 | 25 | 0 | 0 | 25 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P51 T-ASK-TIPADO | 7 | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P52 T-OBSERVABILIDAD | 7 | 14 | 0 | 0 | 14 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P53 T-INTERCEPTORES-TIMERS-STASH | 7 | 21 | 0 | 0 | 20 | 1 | 0 | 0.0 % | 0.0 % | no |
| P54 T-CONTEXTO-SENALES | 8 | 14 | 0 | 0 | 14 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P55 T-SUPERVISION | 8 | 31 | 0 | 0 | 31 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P56 T-RECEPCIONISTA-SERIALIZACION | 8 | 14 | 0 | 0 | 14 | 0 | 0 | 0.0 % | 0.0 % | parcial |
| P57 T-ROUTERS-PUBSUB-SPAWN | 8 | 12 | 0 | 0 | 12 | 0 | 0 | 0.0 % | 0.0 % | no |
| P58 T-ENTREGA-FIABLE-BASE | 8 | 13 | 0 | 0 | 13 | 0 | 0 | 0.0 % | 0.0 % | no |
| P59 T-ENTREGA-FIABLE-DURABLE | 8 | 6 | 0 | 0 | 6 | 0 | 0 | 0.0 % | 0.0 % | no |
| P60 T-ENTREGA-FIABLE-WORKPULLING | 8 | 6 | 0 | 0 | 6 | 0 | 0 | 0.0 % | 0.0 % | no |
| P61 T-JAVADSL | 9 | 17 | 0 | 0 | 17 | 0 | 0 | 0.0 % | 0.0 % | no |
| P62 T-TK-SONDA | 9 | 17 | 0 | 0 | 17 | 0 | 0 | 0.0 % | 0.0 % | no |
| P63 T-TK-COMPORTAMIENTO | 9 | 19 | 0 | 0 | 19 | 0 | 0 | 0.0 % | 0.0 % | no |
| P64 T-TK-LOGGING | 9 | 6 | 0 | 0 | 6 | 0 | 0 | 0.0 % | 0.0 % | no |
| P65 UTIL-HASHCODE | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P66 UTIL-PEKKOVERSION | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P67 UTIL-VERSION | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P68 UTIL-PRETTYDURATION | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P69 UTIL-UUID-ORDEN | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P70 UTIL-RELOJ | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P71 UTIL-REGISTRO-FABRICAS | 0 | 0 | 0 | 0 | 0 | 0 | 2 | - | - | sí |
| P72 UTIL-MANIFEST | 3 | 1 | 0 | 0 | 1 | 0 | 0 | 0.0 % | 0.0 % | sí |
| P73 UTIL-JFR | 1 | 2 | 0 | 0 | 2 | 0 | 0 | 0.0 % | 0.0 % | sí |
| P74 UTIL-TIPOS-DESERIALIZACION | 0 | 0 | 0 | 0 | 0 | 0 | 1 | - | - | sí |
| P75 UTIL-ORIGEN-CLOSURES | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |
| P76 UTIL-EQUIVALENCIAS | 0 | 5 | 4 | 1 | 0 | 0 | 0 | 80.0 % | 100.0 % | sí |
| P77 UTIL-FRONTERAS | 0 | 3 | 3 | 0 | 0 | 0 | 0 | 100.0 % | 100.0 % | sí |

## Más avanzadas y más atrasadas

Orden por (done + ½·partial) / filas. Entre las atrasadas hay empates en 0 %: se desempata por el tamaño de la unidad.

**5 más avanzadas:** P77 UTIL-FRONTERAS (3 done, 0 partial de 3), P05 UTIL-GLOB (1 done, 0 partial de 1), P65 UTIL-HASHCODE (1 done, 0 partial de 1), P66 UTIL-PEKKOVERSION (1 done, 0 partial de 1), P67 UTIL-VERSION (1 done, 0 partial de 1)

**5 más atrasadas:** P55 T-SUPERVISION (31 filas), P50 T-SISTEMA-TIPADO (25 filas), P45 TK-API (22 filas), P48 T-COMPORTAMIENTO-NUCLEO (21 filas), P53 T-INTERCEPTORES-TIMERS-STASH (21 filas). Unidades en 0 %: 33 de 75.

## Por área del inventario y comparación aserción por aserción

Un área figura como comparada cuando se contrastaron las aserciones de cada una de sus filas con los casos grabados (`docs/inventory/compared-areas.txt`). En las áreas **sin comparar** todas las filas siguen `pending` aunque algún caso grabado las roce: falta hacer la comparación al tomar su unidad.

| Área | En alcance | done | partial | pending | removed_upstream | excluded | % done | % done + partial | Comparada |
|---|---|---|---|---|---|---|---|---|---|
| AC-ASK | 30 | 0 | 0 | 30 | 0 | 0 | 0.0 % | 0.0 % | no |
| AC-CELL | 39 | 15 | 16 | 8 | 0 | 0 | 38.5 % | 79.5 % | sí |
| AC-CFG | 29 | 3 | 23 | 3 | 0 | 0 | 10.3 % | 89.7 % | no |
| AC-CS | 15 | 0 | 0 | 15 | 0 | 0 | 0.0 % | 0.0 % | no |
| AC-DSP | 25 | 0 | 9 | 16 | 0 | 0 | 0.0 % | 36.0 % | sí |
| AC-DW | 13 | 8 | 4 | 1 | 0 | 0 | 61.5 % | 92.3 % | sí |
| AC-EVT | 24 | 3 | 4 | 16 | 1 | 0 | 12.5 % | 29.2 % | no |
| AC-EXT | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | no |
| AC-FSM | 11 | 0 | 0 | 11 | 0 | 0 | 0.0 % | 0.0 % | no |
| AC-IO | 35 | 0 | 2 | 33 | 0 | 0 | 0.0 % | 5.7 % | no |
| AC-JAPI | 21 | 0 | 1 | 16 | 4 | 0 | 0.0 % | 4.8 % | no |
| AC-MBX | 23 | 2 | 10 | 11 | 0 | 0 | 8.7 % | 52.2 % | sí |
| AC-PATH | 16 | 13 | 3 | 0 | 0 | 0 | 81.2 % | 100.0 % | sí |
| AC-REF | 32 | 4 | 14 | 14 | 0 | 0 | 12.5 % | 56.2 % | sí |
| AC-RT | 22 | 0 | 0 | 22 | 0 | 0 | 0.0 % | 0.0 % | no |
| AC-SCH | 16 | 2 | 8 | 6 | 0 | 1 | 12.5 % | 62.5 % | no |
| AC-SER | 23 | 2 | 9 | 12 | 0 | 0 | 8.7 % | 47.8 % | no |
| AC-SUP | 22 | 9 | 10 | 3 | 0 | 0 | 40.9 % | 86.4 % | sí |
| AC-SYS | 27 | 2 | 10 | 14 | 1 | 0 | 7.4 % | 44.4 % | sí |
| AC-TK | 27 | 0 | 0 | 27 | 0 | 0 | 0.0 % | 0.0 % | no |
| AC-UTIL | 65 | 41 | 18 | 6 | 0 | 4 | 63.1 % | 90.8 % | sí |
| AT-ADP | 13 | 0 | 0 | 13 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-ASK | 4 | 0 | 0 | 4 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-BEH | 26 | 0 | 0 | 26 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-CS | 1 | 0 | 0 | 1 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-CTX | 18 | 0 | 0 | 18 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-DLV | 25 | 0 | 0 | 25 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-DSP | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-EVT | 4 | 0 | 0 | 4 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-EXT | 7 | 0 | 0 | 7 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-JAPI | 16 | 0 | 0 | 16 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-LOG | 5 | 0 | 0 | 5 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-PS | 3 | 0 | 0 | 3 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-RCP | 10 | 0 | 0 | 10 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-REF | 7 | 0 | 0 | 7 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-RT | 8 | 0 | 0 | 8 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-SER | 3 | 0 | 0 | 3 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-SIG | 8 | 0 | 0 | 8 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-SPV | 1 | 0 | 0 | 1 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-STASH | 6 | 0 | 0 | 6 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-SUP | 24 | 0 | 0 | 24 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-SYS | 15 | 0 | 0 | 15 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-TK | 42 | 0 | 0 | 42 | 0 | 0 | 0.0 % | 0.0 % | no |
| AT-TMR | 9 | 0 | 0 | 8 | 1 | 0 | 0.0 % | 0.0 % | no |

## Filas excluidas por el Owner

5 fila(s) con exclusión autorizada (no cuentan como done ni en el alcance; la nota de la fila cita la decisión): AC-UTIL-004.3, AC-UTIL-016.7, AC-UTIL-016.12, AC-UTIL-016.13, AC-SCH-004

## Filas retiradas en upstream (no cuentan como done)

7 fila(s) `removed_upstream`: el código que describen no está en Pekko 2.0.0 (la nota de la fila cita `path:line`). Siguen en el denominador, no son `done`, no hay funcionalidad Rust y no se asignan a specs: AC-SYS-021, AC-EVT-021, AC-JAPI-005.4, AC-JAPI-009.1, AC-JAPI-009.2, AC-JAPI-009.3, AT-TMR-005

## Migradas, retiradas y no aplicables

Cada fila del inventario figura en exactamente una categoría; las excluidas están fuera del denominador y las demás dentro.

| Categoría | Classic | Typed | Total |
|---|---|---|---|
| Done con implementación propia (migradas) | 97 | 0 | 97 |
| Done sin implementación propia: eliminado en 2.0.0 | 4 | 0 | 4 |
| Done sin implementación propia: equivalencia documentada | 3 | 0 | 3 |
| Retiradas en upstream (no cuentan como done) | 6 | 1 | 7 |
| Parciales | 141 | 0 | 141 |
| Pendientes | 269 | 259 | 528 |
| Excluidas por el Owner (no aplicables) | 5 | 0 | 5 |

## Filas done sin implementación propia

Cerradas por decisión del Owner (la nota de la fila la cita). **Están incluidas en la columna `done`** y en el denominador; no son funcionalidad implementada en Rust. Los casos grabados que alguna cite pertenecen a comportamiento de otra fila.

| Motivo del cierre | Filas | Ids |
|---|---|---|
| Eliminado en 2.0.0 | 4 | AC-UTIL-016.18, AC-UTIL-018.1, AC-UTIL-018.2, AC-UTIL-018.3 |
| Equivalencia documentada | 3 | AC-UTIL-016.1, AC-UTIL-016.2, AC-UTIL-019 |

## Filas con nota «revisar contra 2.0.0»

539 filas (52 done, 96 partial, 384 pending, 7 removed_upstream): su texto citado cambió entre 1.7.1 y 2.0.0 (ver `docs/inventory/pekko-2.0.0-reanchor.md`). Se revisan cuando un slice toma su unidad; su estado no se tocó al reanclar.

## Casos grabados y filas que cubren

`cases/coverage.tsv` declara las filas que cubre cada uno de los 3839 casos (`tools/parity/apply_comparison.py`). Base `cited`: el caso lo cita una fila comparada; `same-group`: hereda las filas de su grupo de nombres; `none`: **252 casos sin fila asignada**, a mapear cuando un slice tome su unidad.
