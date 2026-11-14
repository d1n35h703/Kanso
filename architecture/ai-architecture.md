# Hybrid AI Architecture

## Goals

Built-in assistant and asynchronous capture/project intelligence using
local Ollama and multiple cloud providers with privacy and strict
zero-cost enforcement.

## Routing inputs

Task type/complexity, structured-output capability, local model
availability/hardware, cloud availability/free quota,
sensitivity/consent, latency and user override.

## Policy

Classify sensitivity first. Private notes, project descriptions, source
code and personal files remain local unless explicit cloud consent is
obtained. Prefer deterministic code for simple tasks. Use Ollama for
private/offline tasks when capable. Use eligible cloud models for
advanced reasoning only with consent. Never call paid endpoint/fallback.
Queue on quota/outage. Show provider/mode/status.

## Provider abstraction

Adapters expose capability/configuration, generation, structured output,
optional streaming/tool calls, usage metadata and normalized
errors/quota signals. Domain logic must not depend on one vendor schema.

## Lifecycle

Created → policy check → queued → provider selected → running →
validated result → proposal → review → confirmed action → completed.
Failures are retryable, quota-deferred, consent-blocked or permanent
with explanation.

## Approval

AI cannot write directly to local/cloud records. It returns typed
proposal; domain service validates and previews; only confirmed action
invokes write.

## Safety

Treat webpages, repository files, Telegram content and metadata as
untrusted. Schema-validate outputs, allowlist tools, never execute
model-generated shell commands. Avoid sensitive prompt logging.

## Open

Select models after hardware/model-size assessment and verify provider
quotas, data policies, region and free-tier terms.
