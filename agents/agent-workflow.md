# AI Agent Roles and Workflow

## Roles

1.  Product Architect/Coordinator: architecture coherence, ADRs,
    dependencies and integration.
2.  UX/Design Agent: design tokens, components, Figma translation and
    accessibility.
3.  Desktop Frontend Agent: React pages, navigation, forms and client
    state.
4.  Rust/Tauri Agent: commands, SQLite, migrations, filesystem and
    native integration.
5.  Cloud Backend Agent: webhook, API, durable store, jobs and
    deployment.
6.  Telegram Agent: commands, URL detection, conversation state and
    previews.
7.  AI Platform Agent: Ollama/cloud adapters, routing, privacy,
    structured outputs.
8.  Project Intelligence Agent: profiles, repository scanning, idea
    comparison.
9.  Integrations Agent: metadata providers and artwork cache.
10. QA/Security Agent: tests, threat model and release verification.
11. Documentation/Release Agent: docs, setup, migrations and packaging.

## Handoff contract

Every task states objective/non-goals, input docs, dependencies, allowed
files, API/schema contracts, acceptance criteria, tests and output
report.

## Parallelism

Parallelize only with stable interfaces. One owner per shared
schema/API/design-token file. Architect coordinates integration and
reviewed handoffs.

## Required report

Task/scope; files changed; implementation summary; tests actually run;
limitations; decisions needed; security/privacy/cost impact; next
handoff.

## Prohibited

Invented test results, silent decision changes, paid services, secret
exposure, private cloud transfer without consent, destructive commands
without approval, repository writes during analysis, incomplete work
marked done.
