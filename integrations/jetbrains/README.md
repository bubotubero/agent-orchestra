# JetBrains / IntelliJ Platform Integration (`integrations/jetbrains`) — P2

IntelliJ Platform plugin providing:
1. An optional Tool Window Mixer connected to `ws://127.0.0.1:19420/v1/stream`.
2. Execution & Agent listener forwarding build/test completion, agent termination, and approval gates as canonical `OrchestraSignal` payloads over `127.0.0.1:19420`.
