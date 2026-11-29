# Sensor plugins

How a repository reuses a distributed check without spelling out its command
line in every `do-harness.toml`. A sensor plugin is a named, versioned
manifest under `sensor-plugins/`; a `[[sensors]]` entry references the plugin
by name and the CLI resolves it to an ordinary command-line sensor at config
load. This is the pilot for the plugin architecture requested in #575.

## Contract

A plugin manifest is one TOML file per plugin, committed at
`sensor-plugins/<name>.toml` in the workspace root:

<!-- example: id=sensor_plugins_manifest classification=illustrative reason="Shape of a plugin manifest; the argv is repository-specific" -->
```toml
schema-version = 1
name = "ruff"
argv = ["python3", "tools/sensors/ruff_sensor.py", "."]
```

- `schema-version` — optional, currently `1`. A manifest declaring a newer
  schema version fails closed: this binary cannot know what a future key
  means. Absent means `0`.
- `name` — the plugin's unique name. Two manifests declaring the same name is
  a configuration error; resolution never picks an arbitrary winner.
- `argv` — the command line the CLI runs for the sensor, program first. It
  follows exactly the [sensor execution trust
  boundary](sensor-execution.md): the process runs with the workspace as its
  working directory, bounded output capture, and its exit status is the
  sensor verdict.

A sensor opts into a plugin instead of declaring `argv`:

<!-- example: id=sensor_plugins_reference classification=illustrative reason="Config referencing a plugin by name; the manifest supplies argv" -->
```toml
[[sensors]]
name = "lint"
plugin = "ruff"
when-changed = ["**/*.py"]
coverage-inputs = ["sensor-plugins/ruff.toml"]
```

## Resolution semantics

- Resolution happens when the config is loaded, before any sensor runs. The
  sensor's `argv` becomes the manifest's `argv`, and from that point a plugin
  sensor is indistinguishable from an inline one: `list` shows it, `verify`
  runs it, evidence, provenance, retries, redaction and freshness treat it
  identically.
- A sensor that declares both `plugin` and `argv` is a configuration error:
  there must be exactly one source of truth for the command line.
- A sensor referencing an unknown plugin name fails closed with the search
  directory named in the error. A missing `sensor-plugins/` directory simply
  means no plugins exist.
- Discovery is repository-relative and committed on purpose. A plugin resolved
  from untracked local state would make verification evidence irreproducible
  across checkouts, so untracked directories are never searched.

## Freshness

The adoption contract fingerprints the config file bytes, not the plugin
manifests. A plugin whose manifest can change what the sensor checks — a
different program, new arguments — should declare the manifest path in the
sensor's `coverage-inputs` (as in the example above), so editing the manifest
marks the recorded evidence stale exactly like editing any other covered
input. The argv programs are already covered by the sensor [provenance
and tool hashing](evidence-freshness.md) machinery that applies to every
sensor.

## Reference plugin (non-Rust)

A minimal Python plugin wraps any language-standard checker; the manifest
points at the wrapper and the wrapper exits nonzero when the check fails.
This Ruff example is illustrative — publish your own wrapper wherever your
repository keeps tooling:

<!-- example: id=sensor_plugins_ruff classification=illustrative reason="Reference wrapper; repositories vendor their own copy" -->
```python
#!/usr/bin/env python3
"""Ruff sensor plugin: exit 0 when the tree is clean, nonzero otherwise."""
import subprocess
import sys

completed = subprocess.run(["ruff", "check", "."], capture_output=True, text=True)
sys.stdout.write(completed.stdout)
sys.stderr.write(completed.stderr)
sys.exit(completed.returncode)
```

The plugin needs no protocol of its own: the sensor process contract (exit
status, bounded stdout/stderr) *is* the protocol, which is why a plugin
sensor costs the CLI nothing beyond manifest resolution.
