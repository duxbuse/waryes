# AGENTS.md

This file provides guidance to Codex, ChatGPT, and other coding agents working in this repository.

## Core Development Principles

- Follow the TDD cycle: Red -> Green -> Refactor.
- Write the simplest failing test first.
- Implement the minimum code needed to make tests pass.
- Refactor only after tests are passing.
- Follow Beck's "Tidy First" approach by separating structural changes from behavioral changes.
- Maintain high code quality throughout development.
- Express intent clearly through naming and structure.
- Make dependencies explicit.

## TDD Methodology

- Start by writing a failing test that defines a small increment of functionality.
- Use meaningful test names that describe behavior, such as `shouldSumTwoPositiveNumbers`.
- Make test failures clear and informative.
- Write just enough code to make the test pass.
- Once tests pass, consider whether refactoring is needed.
- Repeat the cycle for each new increment of functionality.

## Tidy First

Separate changes into two distinct types:

- Structural changes: rearranging code without changing behavior, such as renaming, extracting methods, or moving code.
- Behavioral changes: adding or modifying actual functionality.

Do not mix structural and behavioral changes in the same commit. Make structural changes first when both are needed, and validate them by running tests before and after.

## Review

When completing a meaningful change, create a simple throwaway HTML page that highlights what was built and proves success. The goal is to reduce review burden by giving reviewers a visual summary instead of forcing them to inspect many files.

## Agent skills

### Issue tracker

Issues and PRDs are tracked as local markdown files under `.scratch/`; external PRs are not a triage surface. See `docs/agents/issue-tracker.md`.

### Triage labels

The default triage vocabulary is used: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

This repo uses a single-context domain docs layout. See `docs/agents/domain.md`.

### JSON Mode

Use `docs/agents/json-mode.md` when testing real gameplay behavior without the browser UI. JSON Mode runs the server-authoritative simulation through newline-delimited JSON, so agents should prefer `cd server && bun run test:json-mode` for headless playthrough, regression, and command-protocol checks before falling back to manual browser testing.
