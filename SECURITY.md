# Security policy

encoderCraft processes untrusted media and project files and exposes GUI, CLI, daemon,
IPC, control-port, and MCP automation surfaces. Treat file contents, paths, metadata,
command parameters, dependencies, and release artifacts as security-relevant inputs.

## Reporting a vulnerability

Report vulnerabilities privately through
**[GitHub private vulnerability reporting](https://github.com/el-j/encoderCraft/security/advisories/new)**
(Security tab > Advisories > Report a vulnerability).

Do not open a public issue or pull request with a working exploit, credential, sensitive
crash dump, or malicious attachment. If the private form is unavailable, use the existing
maintainer contact channels to provide only a minimal non-exploitable summary and ask for
a private transfer method. Wait for that private channel before sharing sensitive details.

Please include:

- the encoderCraft version, commit, or release artifact;
- the operating system, architecture, and relevant build profile;
- the affected component or automation surface;
- the security impact and access an attacker needs;
- exact reproduction steps and any required sample file;
- expected and actual behavior;
- crash logs, backtraces, sanitizer output, or resource measurements when relevant; and
- known workarounds or containment measures.

Remove credentials, personal paths, private media, and unrelated project content from
logs. For a potentially malicious or non-redistributable file, initially describe its
format, size, cryptographic hash, provenance category, and observed effect. Coordinate
sample transfer with a maintainer instead of uploading it publicly.

## What to expect

Maintainers will acknowledge the report, investigate it, and provide updates as progress
allows. We may ask for more information or an isolated reproduction. Please allow time to
develop, test, and coordinate a fix before public disclosure. Reporters will be credited in
the advisory unless they request otherwise.

## Supported versions

Security fixes are developed on `main` and included in the latest release or the next
release. Older releases are not guaranteed to receive backported fixes.

## Scope

Reports may cover hostile-input parsing, decompression bombs, oversized allocations,
integer overflows, resource exhaustion, recursion, hangs, path traversal, symlink
handling, unsafe overwrite behavior, command validation, automation authorization and
limits, dependency vulnerabilities, and release-artifact integrity.

Crashes caused by hostile input count as security-relevant because encoderCraft must not
lose queued work or terminate on malformed media (see [AGENTS.md](AGENTS.md)).

Regression samples accepted into the repository must be minimized, legally
redistributable, free of private content, and documented with the expected safe failure.

General defects without a security impact should use the normal issue process.
