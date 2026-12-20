# 0009 Agent channels: corrections to decision 0007

Supersedes decision 0007 items 2 and 3.

## Context

The audit of 2026-12-14 (findings A.13 and A.14, #805) found that decision 0007 and the rules
written from it had drifted apart. Item 3 gives an MCP tool to each public function and each CLI
command, but ARC-6.7 gives one tool per CLI command only. Item 2 lets the platform's semantic
service show end users the explanation without SQL, parameters or policy conditions, but ARC-6.2
keeps the whole compiled plan, its explanation included, with the service and the executor. The
rules are what was implemented and released from 0.9.0.

## Decision

1. Audience boundary. The rule is ARC-6.2: end users and their agents see only the model
   description and the result rows; the compiled plan, its explanation and warnings included,
   stays with the service and the executor (SCY-4a.1). This replaces 0007 item 2.
2. Tools. The rule is ARC-6.7: one MCP tool per CLI command. `load`, `with_state` and the
   `diff` of two dependency documents have no tool, because every tool loads its models as the
   CLI does. This replaces 0007 item 3. Parity with the CLI stays (ARC-6.1, ARC-6.9).

## Consequences

No behavior changes: the rules already said this. The architecture table of section 3.6 now
matches ARC-6.7. WF-6.8 requires a superseding record whenever a rule changes a decision, so
the drift does not recur.

## Rules changed

Architecture section 3.6 table (MCP server row), decision 0007 (superseded in part), WF-6.8 (new).
