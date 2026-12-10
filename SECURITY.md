# Security and privacy

Symphos is pre-release software. Security fixes target the current maintained
source branch; no older binary-release support schedule is promised yet.

For a suspected vulnerability, use the repository's **Security → Report a
vulnerability** private channel if available. If it is unavailable, open an issue
requesting a private reporting route without exploit details, credentials,
personal files, or private project content. Do not post a working exploit publicly
before maintainers have had an opportunity to assess it.

Useful reports include the affected commit/version, platform, minimal reproduction,
impact, and a small non-sensitive fixture. Project/preset/media parsing, native
bridges, shader inputs, and unbounded resource allocation deserve particular care.
Imported files are untrusted; bounds/finite-value validation must remain enforced.

Audio is processed locally. Recording writes a file only when explicitly started.
The app does not automatically upload diagnostics, audio, or projects. Diagnostic
logs may contain local paths, typed parameter changes, and error messages; review
and redact them before sharing. Never commit signing/notary credentials or user
workspaces. Release credentials belong in a keychain or protected CI environment.
