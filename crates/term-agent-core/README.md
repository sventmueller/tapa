# term-agent-core

What the four agent sessions (`term-claude`, `term-codex`, `term-opencode`, `term-acp`) share, so that each holds only its own protocol (E21). Not copied from Dango: Dango's sessions are four parallel copies, which this crate joins.

- `AgentSession`: the calls the driver in `term-agents` makes on any path, with plain words for what a path cannot do.
- `Core`: the agent's process under the supervisor, the thread behind the state lock, the events, the end of its error output and one end, also after a panic.
- `Event`, `Failure`, `FailureKind`: what a session tells, and what a failure means for the one who started it.
- `Choice`, `PermissionAnswer`, `PlanAnswer`: the user's answers.
- `Writer`, `lines`, `version`, `diff`, `attach`: the bounded writer to an agent's input, its output by lines, `--version`, unified diffs and attachments as text.

```mermaid
flowchart LR
    claude["term-claude"] --> core["term-agent-core: AgentSession, Core, Event"]
    codex["term-codex"] --> core
    opencode["term-opencode"] --> core
    acp["term-acp"] --> core
    agents["term-agents: Driver over Box<dyn AgentSession>"] --> core
```
