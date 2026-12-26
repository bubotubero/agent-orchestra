# Python Client SDK (`agent-orchestra`)

Standard-library-only client for `antigravity-sdk-python` and custom agentic workflows.

```python
from agent_orchestra import OrchestraClient

orchestra = OrchestraClient(harness="python-swarm", scope_id="python-swarm:eval")
orchestra.emit("agent_killed", count=9, pan=-0.3)
orchestra.emit_custom("antigravity.memory_saved")
orchestra.mist("view_file")
```
