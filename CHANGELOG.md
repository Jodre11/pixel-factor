# Changelog

Notable changes, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Nothing has been released yet; versions will follow [Semantic Versioning](https://semver.org/) once something is.

A change to the stored record format is always called out here, with the new `RECORD_VERSION`.

## Unreleased

### Changed

- **Argon2id cost is bounded.** `MAX_KDF` caps a policy or record at 1 GiB, 16 iterations and parallelism 16. `verify` returns `InvalidRecord` for a record above it, before any work, so a tampered record cannot exhaust the server; `enrol` returns `InvalidPolicy`. The service goes further and refuses a stored record costlier than its own settings. The record format is unchanged.
- **Longer sequences, free revisits.** `Policy::max_revisits` is replaced by `max_taps`. The standard policy allows 5 to 8 taps with at least 5 distinct points, and any number of revisits that are not adjacent. The record format is unchanged.
- **Record format version 2.** `enc_offsets` is always 124 bytes, padded with random fill, so a stored record no longer reveals how many taps it has. Verification tries any submitted count from 1 to 32 at the same cost. Version 1 records are rejected. `enrol_with_salt` is now `enrol_deterministic`, which also takes the fill. `Record::tap_count` is removed.

### Added

- **Browser smoke test** for the Keycloak demo: Chromium, through Playwright, enrols by clicking on a desktop viewport, is refused a wrong sequence and accepts the right one on an emulated phone, and accepts a sequence placed by keyboard alone. Part of `make demo-smoke`, so it runs in CI.
- **`make demo-tunnel`** serves the demo at a public HTTPS address through a Cloudflare quick tunnel, to try it on a phone; `make demo-stop` stops either demo.
- **Keycloak plugin** `pixel-factor-keycloak`: a tap step for the browser flow, an enrolment required action (enter, then repeat, through the service's staged enrolment) and a marker credential. Both refuse to run until a passkey or one-time code has succeeded in the same login. The tap page pads every submission to `max_taps`. `make demo` starts Keycloak and the service in Docker; `make demo-smoke` logs in through Keycloak's pages in CI.
- **Staged enrolment** in the service: `POST /v1/enrolments` stores a pending enrolment without touching the live record, and `POST /v1/enrolments/confirm` makes it live only if the user repeats the taps. One confirmation attempt; pending enrolments expire after 10 minutes. `/v1/challenge` now also returns `max_taps`, so a client can pad every submission to the same length.
- `pixel-factor-service` 0.1: an HTTP API (challenge, enrol, verify, delete, health, version) over axum and SQLite, configured from the environment. Unknown user ids are indistinguishable from real ones in answers, timing and lockout. Lockout is exponential and expires. Development pepper only. `make serve` runs it locally and `make smoke` drives it end to end; CI runs the smoke test.
- Container image for the service (distroless, non-root, health check, JSON logs, clean shutdown on SIGTERM), scanned by Trivy and smoke-tested in CI. `docs/OPERATIONS.md` covers deployment, the running version, logs and alerts.
- `pixel-factor-core` 0.1: enrolment and verification of an ordered tap sequence with hexagonal tolerance, chained offset encryption and a single peppered verifier. Record format version 1, locked by a known-answer vector.
- Quality gates: strict lints, property tests, a fuzz target for `verify`, mutation testing, line coverage with a 98% floor, dependency policy with `cargo-deny`, and ShellCheck.
- CI: `make check` and `make coverage` on every pull request, and weekly advisories, mutation testing and fuzzing.
- Documentation: product principles, design spec, byte-level format notes, threat model and FAQ.
- `docs/HOW-IT-WORKS.md`: a plain-language explainer with geometry diagrams (generated SVGs) and Mermaid flowcharts, linked from the README.

### Dependencies

- argon2 0.6, hmac 0.13, sha2 0.11 and getrandom 0.4. The record format is unchanged.
