# Backup, Export and Recovery

## Goals

Protect full local library and durable cloud captures from device loss,
corruption, accidental deletion and migration defects.

## Local backup

Use SQLite-consistent backup, not blind copy during writes. Include DB
and required managed attachments/artwork. User-selected destination;
manual and configurable scheduled backups; show last result. Encryption
and key handling must be designed before release.

## Export

Portable JSON/CSV-style export of library, projects, collections, notes,
provenance, external IDs and timestamps. Preserve IDs for re-import.

## Restore

Validate integrity; snapshot current state; preview backup date/content;
confirm overwrite/merge semantics; restore transactionally where
possible; verify migrations and counts; report partial failures.

## Cloud recovery

Cloud retains captures and approved records until explicit deletion.
Provide export independent of desktop. Do not assume free host backups
exist; verify and implement application-level export if necessary.

## Scenarios

Laptop lost: restore backup and resync cloud. Cloud unavailable: desktop
remains usable. Quota exhausted: jobs wait. Migration fails: restore
pre-migration backup. Accidental delete recovery window remains OPEN.
