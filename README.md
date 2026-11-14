# Personal Desktop Hub --- Documentation Pack 0.2 — Rebuilt

This pack is the planning and engineering source of truth for a
single-user, local-first desktop hub with Telegram capture and hybrid
AI.

## Documents

- `AGENTS.md` — repository-wide instructions and guardrails for every coding agent

-   `main implementation.md` --- master implementation brief
-   `result.md` --- product outcome and acceptance criteria
-   `product/vision.md` --- vision, principles and non-goals
-   `product/requirements.md` --- functional and non-functional
    requirements
-   `product/user-flows.md` --- principal user journeys
-   `design/design.md` --- visual direction and UX principles
-   `design/design-system.md` --- tokens, components and accessibility
-   `architecture/architecture.md` --- system architecture and
    boundaries
-   `architecture/decisions.md` --- confirmed, proposed and open
    decisions
-   `architecture/data-architecture.md` --- data ownership and lifecycle
-   `architecture/sync-architecture.md` --- two-way sync and conflict
    handling
-   `architecture/ai-architecture.md` --- hybrid AI, routing and privacy
-   `architecture/security.md` --- threat model and controls
-   `backend/api-contracts.md` --- initial API contract
-   `backend/database.md` --- local/cloud data model requirements
-   `integrations/telegram.md` --- bot capture and approval workflows
-   `integrations/providers.md` --- metadata and external providers
-   `projects/project-intelligence.md` --- repository analysis and idea
    comparison
-   `agents/agent-workflow.md` --- agent roles and handoffs
-   `process/process.md` --- SDLC and phase gates
-   `process/quality-strategy.md` --- test and verification strategy
-   `operations/deployment.md` --- deployment and zero-cost constraints
-   `operations/backup-recovery.md` --- backup, export and restore

## Status labels

**CONFIRMED** = explicitly chosen by owner. **PROPOSED** = recommended
but requires validation. **OPEN** = research or decision still required.
Agents must not silently promote OPEN/PROPOSED items to CONFIRMED.

## Important

Cloud hosting, database, queue and AI provider terms must be verified
before implementation. Strict ₹0/month means no trial-credit dependency,
paid overage or paid fallback. If free quotas are exhausted, work
pauses/queues safely.
