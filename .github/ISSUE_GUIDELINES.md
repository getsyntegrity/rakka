# Guía para escribir issues

Las issues de Rakka son para personas. Quien abra una debe entender en un minuto qué se quiere conseguir, por qué y cómo se sabrá que está terminado.

## Antes de crear una issue

1. Busca si ya existe una parecida.
2. Elige un template. Su uso es obligatorio.

| Template | Úsalo para |
|---|---|
| [Épica](ISSUE_TEMPLATE/1-epic.md) | Una capacidad grande, repartida en varias features |
| [Feature](ISSUE_TEMPLATE/2-feature.md) | Una capacidad que se entrega en una o varias tareas |
| [Tarea de implementación](ISSUE_TEMPLATE/3-task.md) | Un único resultado verificable; también la deuda técnica, con la etiqueta `type:technical-debt` |
| [Decisión](ISSUE_TEMPLATE/4-decision.md) | Una pregunta que debe responder el Owner |

## Cómo escribir

- Usa un español natural, cercano y profesional. Conserva en inglés los términos habituales de Rust y de Pekko.
- Explica la intención antes que los detalles técnicos.
- Escribe párrafos cortos y elimina lo que no ayude a entender o a verificar el trabajo.
- Como orientación, una épica ocupa entre 100 y 150 palabras, y una tarea, entre 150 y 250. La claridad importa más que la cifra.

## Títulos

Usa `[ID] Resultado o capacidad`, por ejemplo `[A4-S-10] Referencia que ignora todos los mensajes`. Las decisiones empiezan por `[Decisión]` y la deuda técnica por `[Deuda]`. El título debe entenderse sin conocer el identificador. Los identificadores existentes no se cambian.

## Épicas

Describen capacidades, no listas de trabajo interno. Cuentan qué se construye, por qué importa y qué features incluye. El detalle va enlazado.

## Tareas

Una tarea representa **un resultado atómico y verificable**: se puede entregar, comprobar y cerrar sin terminar otro trabajo. Varios casos de prueba sobre el mismo comportamiento siguen siendo una sola tarea.

Si mezcla resultados independientes, propón dividirla. Cuando la división cambie el alcance de un slice aprobado, la decide el Owner.

## Criterios de aceptación

Describen algo que se puede observar o comprobar.

- Sí: «Enviarle un mensaje no produce un dead letter».
- No: «Implementar correctamente la referencia».

## Diagramas

Añade un diagrama Mermaid cuando aclare un ciclo de vida, una transición, una comunicación entre nodos o una dependencia poco evidente. Usa pocos nodos y no repitas el texto. Una tarea sencilla no lo necesita.

## Referencias y trazabilidad

- Enlaza los contratos, las decisiones y las especificaciones; no copies su contenido.
- Los datos extensos de planificación van en un comentario separado titulado «Trazabilidad», nunca en la descripción.
- No borres el marcador oculto `<!-- rakka-pm:ID -->` ni el comentario de trazabilidad.
- Antes de recortar una issue, comprueba que lo que quitas está en un documento enlazado o en ese comentario.

## Qué no debe aparecer

- Prompts ni instrucciones para agentes o herramientas de IA.
- Perfiles, comandos de asistentes o registros de ejecución.
- Listas completas de contratos o de reglas de los gates.
- Rutas de archivos que sólo existen en el equipo de una persona.

## Lo que una issue no hace

Crear una issue no autoriza a implementarla, y cerrarla no completa un contrato. El estado técnico está en los [inventarios](../docs/inventory/README.md) y en el [registro de decisiones](../docs/decisions.md). Para saber cómo se valida un cambio, consulta [AGENTS.md](../AGENTS.md).
