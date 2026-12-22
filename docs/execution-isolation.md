# Execution isolation and failure policy

The ability to inspect a repository does not authorize running it. Treat project builds, Gradle wrappers, plugins, processors, tests, static initializers, constructors, fixtures, callbacks and method bodies as untrusted execution. A method that appears pure can still cause external effects.

## Preconditions

| Boundary | Required outcome |
|---|---|
| Authority | Execution fits the task and applicable project and environment permissions |
| Inputs | Only necessary project contents and synthetic examples are available. No production credentials, private vaults, customer data or inherited ambient credentials. |
| Storage | Separate disposable writable state, read-only source inputs where appropriate, no host workspace mutation, no shared writable outputs across versions |
| Network | No unrestricted network, production endpoints or external side effects. Separate permitted dependency provisioning from generated execution. |
| Processes | Bound time, memory, process creation and output. Terminate descendants and clean up disposable state. |
| Observations | Restrict captured channels, redact before persistence, distinguish helper and infrastructure errors from application results |
| Reuse | Validate artifact origin and compatibility. Prevent one run from poisoning another through shared mutable caches. |

A provider must establish the required controls for the operation. Docker or an equivalent runtime is a candidate, not an accepted guarantee. Do not expose host management sockets, personal directories or privileged services to executed code. A separate process, class loader or timeout alone is insufficient.

## Run sequence

Check prerequisites and permissions before project-controlled commands. If dependencies are missing, use only permitted controlled provisioning. Do not silently enable general network access to make a build succeed. Build each revision in its own approved environment. Reconstruct equivalent clean inputs for each side. Bound initialization, execution and reporting. Treat output as data.

When an operation is blocked, stop that execution path. Continue independent source inspection, changed assertion detection and already supported findings when permitted. Explain which checks remain unavailable and withhold green. Do not fall back to unsandboxed invocation.

## Applications with services

Roadmap steps 4–6 need more than one container. Start the application, Postgres and RabbitMQ on a private network with no route to the host, the internet or other runs. Create them for each run and destroy them afterwards. Give each compared version its own set. Let the project's Liquibase changelog build the schema. Use generated logins and synthetic data only.

If the application needs an outside service, replace it with a controlled stand-in and report the assumption. Otherwise report the behavior as not checked. None of this is implemented.

## Future acceptance checks

Demonstrate containment using harmless disposable fixtures and synthetic markers. Verify that disallowed reads, writes and network interactions are blocked, limits terminate work, output remains bounded, and one side cannot see the other's state. Include a constructor failure, a hanging method and a failed Gradle setup. Check that the report describes the actual failing stage and no sensitive marker appears in saved results. The [pilot](../benchmarks/0a/README.md) exercises a limited Docker canary. Full provider qualification remains open.
