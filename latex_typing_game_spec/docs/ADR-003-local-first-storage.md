# ADR-003: Local-first SQLite progress storage

**Status:** Accepted  
**Date:** 2026-08-06

## Context

The tutor must work offline, save progress reliably, support migrations, and allow export or reset. The data volume is small but relational: attempts update skill progress, lesson progress, challenge records, and achievements.

## Decision

Use a local SQLite database through a synchronous Rust repository layer.

No account, server, or network connection is required. Raw learner answers are not stored by default.

## Reasons

- Transactional updates reduce progress corruption.
- Schema migrations are explicit and testable.
- Queries for progress and review scheduling remain straightforward.
- A synchronous API avoids introducing an async runtime for tiny local operations.

## Consequences

- The application must handle migration and corruption failures cleanly.
- The database schema becomes a supported compatibility surface.
- Export/import requires a separate documented JSON format rather than exposing raw SQLite as the interchange format.

## Rejected alternatives

### One JSON file

Rejected because partial writes, migrations, and concurrent logical updates are harder to make robust.

### Cloud storage

Rejected because it violates the offline-first goal and adds identity, privacy, and operational requirements.
