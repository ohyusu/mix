# Changelog

## [0.1.14] - 2026-12-10

### Fixed

- Release manifest verification now validates Minisign signatures against the exact updater archives.
- Account switching restores a synchronized source overlay when a later transaction stage fails.
- Schema 3 Mix state migrates atomically to the current schema under an exclusive lock.
- Codex Provider URLs with embedded credentials are rejected, and native history reads reject symlinked databases.
- Variable-width history rewrites recheck the same file descriptor before writing.
- Project launches after account switching follow the adapter capability, and CLI launches no longer block the async runtime.

All notable user-facing changes to Mix are documented here. Mix follows
[Semantic Versioning](https://semver.org/) during the 0.x development series.

## [0.1.13] - 2026-12-08

### Fixed

- A new switch preserves an interrupted transaction for explicit recovery.
  Switching back from Activity checks that the original saved account still exists.
- Codex session indexes can reference the same home through different filesystem paths.
- Codex updates thread routing in place with SQLite transactions. Recovery preserves
  concurrent sessions and unrelated edits. macOS checks for open transcripts before rewriting them.
- Session pagination advances when a changing catalog returns overlapping pages.
- Oversized local writes preserve the last readable configuration. Activity remains
  readable when an entry fills the current log.
- Switching Codex accounts restores the target's configured reasoning effort
  together with its model, including explicit choices such as `ultra`.
  An unset target uses Codex defaults. On official Astra routes the switch also
  replaces a saved thread's `none` effort with the target's configured
  effort or clears it to use the native default, without changing transcript contents.
- Switching Providers also updates active and archived Codex rollouts that the
  native client has not indexed yet, so they can still resume by thread ID.
- Opening a bound project rechecks the native account after external switches.
- A failed switch immediately refreshes recovery actions. Local Web reconnects
  on any loopback port and keeps a fresh token if an older request fails.

### Security

- Invalid native TOML reports its line number without echoing credential-bearing text.
- Updated the locked JSON parser, URL parser, and cookie dependency to versions
  containing their upstream security fixes.

## [0.1.12] - 2026-12-08

### Fixed

- Codex account overlays no longer carry `model_reasoning_effort` between
  accounts. Materializing a GPT-6.2 switch keeps a valid shared effort setting
  and maps stale values such as `none` and `ultra` to `medium`, which the
  current service accepts for both official and custom Provider routes.

## [0.1.11] - 2026-11-16

### Fixed

- Codex history follows the selected Provider even when its metadata contains
  trailing fields, escaped strings, or unrelated nested Provider fields.
  Rebinding preserves all other transcript bytes and remains reversible.
- Account capture retains a custom definition of the default `openai` Provider
  when `model_provider` is omitted. Official account sign-in starts without
  inheriting that custom route.
- Blocking Core operations run outside the HTTP executor, so a state request
  waiting for an account switch cannot freeze the local service.
- An oversized session metadata record no longer hides subsequent valid sessions.
- Switch transactions stage all target configuration files before application,
  reject conflicting path mutations, and validate journals before persisting them.
- Switching back from activity now reports post-switch warnings instead of
  displaying unconditional success.

## [0.1.10] - 2026-11-16

### Fixed

- Codex switches reuse the newest matching OAuth login when its access token
  has more than five minutes remaining. Switching no longer unnecessarily
  consumes refresh tokens or rejects an otherwise usable login because its
  refresh token was already rotated. Expired, nearly expired, or unknown
  access-token lifetimes still require refresh before stopping the client.
- Account and Provider round-trip regression tests now exercise actual OAuth
  preparation, including a valid access token paired with a consumed refresh
  token, while checking that native projects and conversations remain intact.
- Isolated account sign-in and login repair update only the matching account's
  credentials. They no longer read or copy another active account's settings.
- Concurrent sign-ins only reuse the same add/repair operation. A different
  request receives a clear message, and completed or closed sign-ins no longer
  block a subsequent operation.

## [0.1.9] - 2026-11-14

### Fixed

- Codex account switching no longer depends on private desktop project schemas.
  Desktop state, native backups, and project checkpoints are left untouched,
  including after native upgrades, project edits, or deletions.
- CLI runtime failures with `--json` return a structured error on stderr with
  a nonzero exit status, so scripts can handle switching failures reliably.

### Changed

- Updated rustix to its memory-safety fix and replaced two withdrawn transitive
  dependency versions.

### Removed

- Desktop project projection, checkpoint validation, and the project-repair UI.
  The current Codex release manages shared project grouping natively.
- Implicit credential recovery from other account managers' private storage.
  Mix uses only its own saved accounts and the native client login.
- Rewriting of obsolete executable paths, PID-only runtime lease parsing,
  and unused projection/capability fields.

## [0.1.8] - 2026-11-09

### Added

- A project-owned shell entry point, `scripts/switch-codex.sh`, uses the same
  built-in account switch as the CLI and App; no external script is required.

### Changed

- The project-owned shell entry point and CLI use the same built-in switch
  transaction.

### Fixed

- Native history access now includes a patched SQLite engine, removing its
  dependency on the OS SQLite version and addressing RUSTSEC-2026-0459.
- Codex native token rotations are captured even when `last_refresh` is
  unchanged. Older refresh timestamps are ignored; token issue time resolves
  equal refresh timestamps when available.
- A rejected OAuth refresh can recover using another identity-checked local
  credential before requiring sign-in. Duplicate/rejected tokens are not
  retried, and network/rate-limit errors never trigger credential fallback.
  Recovered credentials stay paired with the saved Provider route.
- Codex switches select the newest matching login before sending a refresh
  request, verify a different OAuth account even when its access token has not
  expired, and propagate successful rotations to same-account Mix profiles.
- Copied diagnostics include safe OAuth status/error codes. Blocking switch
  operations run outside the CLI and HTTP async executors.
- Direct Tauri builds rebuild the shared UI before bundling, preventing stale
  frontend assets and mismatched displayed versions.
- Updated vulnerable TLS/certificate dependencies and frontend development
  dependencies to patched versions.
- Codex installations that moved the CLI to `ChatGPT.app/Contents/Resources/codex-cli/bin/codex` are discovered automatically, including existing Mix configurations that still point to the old path.
- While the Mac App or Local Web is running, newer native Codex OAuth
  credentials are saved to matching accounts without changing their routes.
  Switching also captures the current login before refreshing the target.
- A switch interrupted by expired login now continues once after successful,
  identity-checked sign-in; failed sign-in never loops or switches accounts.
- Desktop launch no longer requires a background CLI worker. A launch failure
  keeps the verified target account and asks the user to open the client,
  rather than restoring old credentials and restarting the client again.
- Login refresh failures retain allowlisted OAuth status/code diagnostics,
  without storing upstream responses or credentials.
- Codex history databases and sidecars larger than 16 MiB no longer fail during
  transaction backup, application, or rollback. These files are copied with
  bounded memory and atomic replacement.
- Refreshing an account's login no longer copies another account's provider
  route into its saved configuration. OAuth refresh uses form-encoded requests.

## [0.1.3] - 2026-09-07

### Fixed

- Codex account switching no longer fails when a WAL-mode history database
  has no `-wal` or `-shm` file after the client exits. Existing WAL content is
  preserved while staging and verifying both supported history locations.
- Failed account switches now record their stage, error code, and app version
  locally and include those fields in diagnostics without credentials or paths.

## [0.1.2] - 2026-09-06

Initial public release.

### Added

- macOS App, menu-bar controls, CLI, and authenticated Local Web interface.
- Transactional Codex account switching for OAuth, API-key, and custom Provider
  profiles, with identity verification, restart handling, recovery, and
  rollback.
- Native Codex and Claude session discovery and native CLI resume without
  export/import.
- Isolated Codex and Claude project environments.
- Chinese and English interface, diagnostics, update checks, signed macOS
  packaging, checksums, SBOMs, and release provenance.

### Security

- Private per-user credential files, atomic configuration writes, durable
  switch journals, authenticated loopback APIs, restrictive CSP, and redacted
  diagnostics.
