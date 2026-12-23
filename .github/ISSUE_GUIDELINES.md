# Guide to writing issues

[Versión en español](ISSUE_GUIDELINES.es.md)

Rakka's issues are for people. Whoever opens one should understand in a minute what we want to achieve, why, and how we will know it is done.

## Before creating an issue

1. Check whether a similar one already exists.
2. Choose a template. Using one is mandatory.

| Template | Use it for |
|---|---|
| [Epic](ISSUE_TEMPLATE/1-epic.md) | A large capability, split into several features |
| [Feature](ISSUE_TEMPLATE/2-feature.md) | A capability delivered in one or more tasks |
| [Implementation task](ISSUE_TEMPLATE/3-task.md) | A single verifiable result; also technical debt, with the `type:technical-debt` label |
| [Decision](ISSUE_TEMPLATE/4-decision.md) | A question the Owner must answer |

## Two languages, one issue

- One issue represents one work item. A translation never creates another issue.
- The title, labels, milestones and project fields are in English.
- The description comes first in English, with the complete Spanish version below it in a collapsible block. The templates already include it.
- Both versions say the same thing. A change of scope is made in both.
- Only the English acceptance criteria have checkboxes. In Spanish they are plain bullets.
- Identifiers, links, dependencies and diagrams are shared and not repeated. Diagram labels are in English.
- Rust names, contract identifiers and public API names are never translated.

Discuss in whichever language you prefer; comments need no translation. If you only write one of the two languages, open the issue anyway: the other can be added later. When a discussion ends in an important decision, that decision is reflected in both versions of the issue and of the [specification](../docs/en/architecture/documentation.md).

## How to write

- Use natural, friendly and professional language. Translate the meaning, not word by word.
- Explain the intention before the technical details.
- Write short paragraphs and remove whatever does not help to understand or verify the work.
- As a guide for each language, an epic takes 100 to 150 words, a feature 100 to 200 and a task 150 to 250. These are upper targets: shorter is better.

## Titles

Use `[ID] Result or capability`, for example `[A4-S-10] Reference that ignores every message`. Decisions start with `[Decision]` and technical debt with `[Debt]`. The title must be understandable without knowing the identifier. Existing identifiers do not change.

## Epics

They describe capabilities, not lists of internal work. They say what is being built, why it matters and which features it includes. The detail is linked.

## Tasks

A task represents **one atomic, verifiable result**: it can be delivered, checked and closed without finishing other work. Several test cases for the same behavior are still a single task.

If it mixes independent results, propose splitting it. When the split changes the scope of an approved slice, the Owner decides.

## Acceptance criteria

They describe something that can be observed or checked.

- Yes: "Sending it a message does not produce a dead letter".
- No: "Implement the reference correctly".

## Diagrams

Add a Mermaid diagram when it clarifies a lifecycle, a transition, communication between nodes or a dependency that is not obvious. Use few nodes and do not repeat the text. A simple task does not need one.

## References and traceability

- Link contracts, decisions and specifications; do not copy their content.
- Extensive planning data goes in a separate comment titled "Trazabilidad", never in the description.
- Do not delete the hidden marker `<!-- rakka-pm:ID -->` or the traceability comment.
- Before trimming an issue, check that what you remove is in a linked document or in that comment.

## What must not appear

- Prompts or instructions for agents or AI tools.
- Profiles, assistant commands or execution logs.
- Complete lists of contracts or gate rules.
- Paths to files that only exist on one person's machine.

## What an issue does not do

Creating an issue does not authorize implementing it, and closing it does not complete a contract. The technical status is in the [inventories](../docs/inventory/README.md) and the [decision register](../docs/decisions.md). To learn how a change is validated, see [AGENTS.md](../AGENTS.md).
