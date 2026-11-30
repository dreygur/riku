# Roadmap and resume point

Read this first in a fresh session. It says what is done, what runs next and
where each decision lives. Update the status lines in the same commit as the
work they describe.

## How work runs here

Pace rules from 2026-11-11 override the older bullets below where they
differ: bug fixes go failing test, fix, commit with no plan; features get a
half page design in chat that the owner approves, EGM only on request; the
full suite and one review run once per batch; one PR per batch.

Project status (2026-11-30): released v0.1.10. No work is planned;
start anything new only on the owner's request. The Next.js dashboard,
the framework design and phase 4 were never started.

Review batch 1 (2026-11-30): merged as PR #121. Supervisor resilience,
contrib unit removed, staging agent keys limited to riku.toml
`[agent] staging_keys`, dashboard and control token fixes.

Review batch 2 (2026-11-30): merged as PR #122. Rollback reads
the release log as a stack (dashboard preselects the same target),
backups 0600, failed submodule update fails the deploy, SCALING and
release log written atomically, ENV edited line by line and read with
dotenv basics, LIVE_ENV holds only the merged env, route keys cleared
after a container deploy succeeds, no client plugins on the server,
domain claims across apps refused, `*.com` refused.

Open from both reviews, not fixed: canary probe can hit the old
process, slow probes and stops block the main loop, scale and stop
skip the deploy lock, restore does not check link targets, plugin
signatures cover only the entry file, static sites serve dotfiles, no
Host check on health reads, a name under another app's wildcard is not
refused, a value with a line break fails the deploy only when LIVE_ENV
is written, a partly failed container rollout keeps the route key in
ENV, a deliberate push of an old SHA leaves no rollback target, bind
source race in containers (plausible).

Goal for 0.1.4 ("somewhat complete"): reached and released as v0.1.4 on
2026-11-13 (small boards, nginx certificate fixes, `riku certs`, node
`RIKU_NODE_VERSION` check, no `your-server` placeholders, release workflow
proven by the tag).

- Each project has a design in `docs/superpowers/specs/` (owner approved) and
  a plan in `docs/superpowers/plans/`, written just before it runs. Specs
  and plans of finished work are deleted (2026-11-11); the paths named
  below are in git history (`git log --all -- docs/superpowers/plans`).
- Plans run with superpowers:subagent-driven-development, cut for tokens
  (owner, 2026-11-07):
  - No review after each task. One whole branch review at the end, then
    one fix round. The owner reviews everything last.
  - Group small or related tasks into one implementer dispatch. Do work
    that takes a handful of tool calls inline, without a subagent.
  - Implementers run on Sonnet; mechanical work (deletions, renames,
    moving code) on Haiku. Opus only for the final review.
  - Briefs point at spec and plan sections and `file:line`; they do not
    paste code or retype the spec.
  - Per task, run only the touched crate's tests (`cargo test -p <crate>`).
    The full suite, clippy, the Linux run and Docker e2e run once, before
    the final review.
  - Plans stay short: task goal, files, acceptance check. No full code in
    the plan unless the change is subtle.
- The run ledger lives in `.superpowers/sdd/<plan>/progress.md` (git ignored,
  this machine only). The committed record is git history plus the status
  lines below: a task is done when its commit is listed here.
- Owner rules for agents: no python, perl or other script interpreters for
  reading or editing files; no AI attribution in commits; follow
  `.claude/CLAUDE.md`.
- Agents run on Claude, not through agy, which was too slow here.
- Order agreed 2026-11-09: developer experience (two small fixes, then the
  config model, then the first run), then small boards and binary size,
  then the nginx bugs (cache path, duplicate `location /`), then the
  framework design, then phase 4.
- The owner's real servers, organisation and projects are confidential. The
  repository is public. Never write their names in code, tests, docs, commit
  messages or PR text; use neutral names (`edge`, `prod`, `edge.example`,
  `myapp`). Tell every subagent this rule, and search the diff before every
  commit and push. Ask the owner for the names to search for; they are not
  written down anywhere.

## Status

### Done

- Releases 0.1.4 to 0.1.9 (2026-11-13), each tested on the owner's test
  server through a `v<next>-rc.N` prerelease (a local amd64 build uploaded
  to it, deleted after the release):
  - 0.1.4 (#95, fe5a5d3): server test fixes, container fixes, dashboard
    service rows, a failed push rolls the branch back, supervisor started
    before the health check.
  - 0.1.5 (#96, b70d734): POSIX sh plugins and hook, deploy user shell
    kept current by init, one supervisor restart, full capped deploy log,
    podman image ids, stats written on container deploy, Alpine nginx
    `http.d`, Go detected by `go.mod` only.
  - 0.1.6 (#97, 31e795f): the push, dashboard and `/api/state` name an
    app's URL with https when the router serves HTTPS. Public 80/443 test
    passed with Let's Encrypt.
  - 0.1.7 (#98, d053eeb): wildcard domains get no URL; an own certificate
    lists https only for the names it covers; the shared path port answers
    404 for a path of no app.
  - 0.1.8 (#99, b20c0b0): the node plugin runs apps on the node nub
    provides on a server without node.
  - 0.1.9 (#100, 9c1f1b6): under nginx, path mode deploys again, the first
    fallback certificate is kept (acme.sh's `router-renew` deleted it mid
    issue), a missing acme.sh is named and not recorded as a failure, and
    `riku doctor` checks for acme.sh. Both routers, path mode on 8080 and
    public HTTPS were checked on the server.
- Release 0.1.10 (#123, 23bc9e5, 2026-11-30): review batches 1 and 2,
  advisory bumps for `url` and `curve25519-dalek`. Tested on the test
  server from a local amd64 build (rc tags do not work: release.yml
  requires the tag to match the workspace version exactly): three
  deploys and three rollbacks (C, B, A, then "no previous release"),
  `config set` quoting and expansion, an exported riku setting refused,
  restart, destroy, doctor 23 ok. Not checked there: domain claims (the
  test app had no route).
- cgroup v2 delegation fix on `fix/cgroup-delegation` (2026-11-12): riku
  units say `Delegate=yes`, the supervisor takes over its own cgroup from
  `/proc/self/cgroup` instead of `/sys/fs/cgroup/riku/apps`. Not merged,
  not yet checked on a real systemd host.
- Unused plugin mechanisms removed on `chore/remove-unused-plugin-parts`
  (2026-11-11): filters, UI panels, event gate mode and the supervisor's
  `GET /plugins` client plugin listing. Not merged yet.
- Remote CLI and redesigned embedded dashboard. Spec
  `specs/2026-10-29-remote-cli-design.md`, plan
  `plans/2026-10-29-remote-cli.md`. Merged into `feat/caddy-router` at
  e8addf6, pushed, PR #71 ("Caddy router, remote CLI and dashboard
  redesign"). Host checked in a Docker test host; not yet deployed on
  the owner's test server (owner will do it later).

### Phase 1: rk client (done)

- Spec `specs/2026-10-30-rk-client-design.md`, plan
  `plans/2026-10-30-rk-client.md`. Merged into `feat/caddy-router` at
  4b120b0, not pushed.
- Task 1 riku-args: done (79cf37b)
- Task 2 riku-remote: done (52bd626)
- Task 3 rk binary: done (f662519)
- Task 4 packaging and docs: done (73096cf)
- Final review fixes: 14c2cce..1094a23. rk runs plugins scaffold, keygen
  and sign locally through the riku-bundle crate: 3b3e068..4b120b0.
- Host check on the owner's test server, 2026-10-30, server riku built
  from 4b120b0: `rk -s <server> apps`, `run myapp echo "a b"` prints
  `a b` (after `riku doctor --fix` migrated the old forced command keys),
  `dashboard` through the admin login, refusals, plugin authoring. mkdocs
  strict build passes. The supervisor there still runs the old binary
  until `riku.service` restarts.

### Phase 2: container services foundations (done)

- Spec `specs/2026-10-30-container-services-design.md`, plan
  `plans/2026-10-30-container-foundations.md` (owner answered its three
  open questions on 2026-10-30; recorded in its Global Constraints).
- How the owner wants it run (agreed 2026-10-30):
  1. First, as its own small fix on `feat/caddy-router`: confirm with a
     failing test, then fix, the suspected nginx bug:
     `templates/nginx_https_only.conf.tera:1-3` writes the upstream socket
     path without the `unix:` prefix, and
     `crates/riku-nginx/src/template.rs:107-117` picks the HTTPS only
     template before the port map, so an HTTPS only Procfile web app may
     proxy to the wrong upstream. Not yet checked against real nginx.
  2. Task 0 on a new branch `feat/container-foundations` off
     `feat/caddy-router`, reviewed before anything else starts.
  3. Tracks A, B, C, D at the same time, each in its own worktree from Task
     0; tasks inside a track in order, a review after each. Reviews: Opus
     for tracks A (engine argv) and D (sync receiver is a trust boundary),
     Sonnet for B, C and Task 0. At most 4 agents at a time.
  4. Merge the tracks into `feat/container-foundations` (only `Cargo.lock`
     should conflict), final whole branch review on Opus, gate.
  5. Ask the owner before merging into `feat/caddy-router`, pushing, or
     touching the test server (engine detection and a sync round trip into
     a temporary directory there).
- Step 1 nginx fix: done (cf89ff3). nginx 1.27 confirmed the HTTPS
  only template never rendered (`RIKU_NGINX_ROOT` unset), and its parts
  failed `nginx -t`: a bare socket upstream and a duplicate ACME location.
  It also ignored the port map and uWSGI. The wsgi template passed a bare
  socket to `uwsgi_pass`. All fixed; rendered configs pass `nginx -t`.
- Plan `plans/2026-10-30-container-foundations.md`. Task status:
- Task 0 Shared types: done (8a0abbd)

- A1 Engine detection and the engine setting: done (8efebee)
- A2 Engine identity and command probe: done (f0cf570..2d9fc18)
- A3 Run and control containers: done (6172f4c..cd76b46)
- A4 Container state and stats: done (438a55f..f5f8caa)

- B1 Move compose file lookup into the library: done (bfedb76)
- B2 Read compose YAML with interpolation and key checks: done (897836a)
- B3 Parse service fields: done (f2e6807..0a454d9)
- B4 Project rules: order, routing, scale, replacement, volume names: done
  (ad82fe5..456b37e)

- C1 RoutePlan and Caddy rendering: done (3a717f7)
- C2 nginx upstream from backends: done (ba61258..16d86b6)
- C3 Router plugin protocol 2: done (bd7753b)

- D1 Crate, wire types and manifest scan: done (f28b200..c47b5db)
- D2 Transfer plan, bundle and verified apply: done (a779210..6fe2177)
- D3 The sync conversation over a byte stream: done (0948ac6..a685219)

- Tracks merged at b22d010, 50cafa6, 44f0173, c747d31. Final review fixes
  c747d31..ad2b81c, residual fixes ad2b81c..34ccc44. Gate on 34ccc44: 1110
  passed, 0 failed, 2 ignored. Merged into `feat/caddy-router` at 10e956b
  (gate green there too), not pushed.

### Phase 3: container integration (3a done, merged as #73)

- Same spec, split in two plans (owner, 2026-10-31). 3a server side: plan
  `plans/2026-10-30-container-integration.md` (owner approved), 16 tasks,
  run like phase 2 on a branch `feat/container-integration` off
  `feat/caddy-router`. 3b `rk deploy --build` and riku-sync wiring: no plan
  yet, written after 3a. Owner decisions for 3a are in its Global
  Constraints. Ask the owner before pushing, merging elsewhere or touching
  the test server; ask for the confidential names before the first commit.
- 3a status: all tasks done (2026-11-04), pushed, PR #73 against main,
  open. Later fixes on the same branch through ffd7909: real host checks 2
  to 5, @ naming, container and volume names, supervisor stops and pid
  files, `riku-sockets` group, `/etc/riku/caddy`, `/var/lib/riku` static
  and ACME roots, dashboard split, opt-level "z", push exit code. Ledger:
  `.superpowers/sdd/2026-10-30-container-integration/progress.md`.
- 3a task status (branch `feat/container-integration`):
  - Task 1 confirmed router reload: done (7673cc9..598bc97)
  - Task 2 every web copy a backend: done (42c59b4..01583ef)
  - Task 3 engine driver additions: done (a02dac2..b9f38ad)
  - Task 4 start one container copy: done (be6cf54..6e4fcf9)
  - Task 5 wait for health: done (2bf098e..068157e)
  - Task 6 rolling replacement: done (b32713d..06ff205)
  - Task 10 supervisor fixes: done (334b7aa)
  - Task 7 deploy container apps: done (db86594, cce8688, aad0492)
  - Task 8 rolling replacement for Procfile web copies: done (12aff7d)
  - Task 9 supervisor watches containers: done (4928fc2)
  - Task 11 migrate compose apps: done (4aef6ba)
  - Task 12 image watch: done (8144b8a)
  - Task 13 state API fields: done (e6e3734)
  - Task 14 dashboard rows and service actions: done (3c2a31b)
  - Task 15 CLI rows and logs: done (f67db2a)
  - Task 17 settings.toml and engine time limits: done (d32c08c..340ac0b)
  - Real Docker check fixes: done (b20c8a8, nginx include and host guard
    4294a66, merged 1fb66a4; filtered snippet check 1982cac)
  - Task 16 docs, changelog, roadmap: done
  - CI license gate: `webpki-root-certs` gets a one crate exception in
    `deny.toml` (owner, 2026-11-05). Every earlier CI run on the branch
    failed at this check, which also hid stale worker names in the Docker
    e2e cases, now fixed.
- Rootless engine (owner, 2026-11-04): spec
  `specs/2026-11-04-rootless-engine-design.md`, plan
  `plans/2026-11-04-rootless-engine.md`, refreshed 2026-11-05 against
  ffd7909: 19 tasks, Task 1 is a footprint gate with a 9,198,584 B
  baseline and a 10,247,160 B binary limit. Old Task 15 dropped (plugin
  deleted bb4aa56; `riku container` left to 3b, owner to confirm). Three
  open questions for the owner in the plan. Branch `feat/rootless-engine`
  off `feat/container-integration`. Tasks 1, 5 to 10 and R done. Tasks 2, 3
  and 4 (engine env, rootless probe, init detection) and the total cache cap,
  socket activation and duplicate key visitor were removed 2026-11-06.
- Owner decisions 2026-11-01: engine time limits in a new
  `~/.riku/settings.toml` (short calls 30 s, stop grace plus 30 s, pull and
  build 30 min); supervisor follows engine events and polls stats every
  30 s; restart counts reset on each deploy; nginx reload confirmation
  checked in a systemd container on the development machine.
- Docs tunnel fix (first small item): done.
- Phase 2 run ledger with every ruling, owner decision and about 60 deferred
  minor findings (several name phase 3 work):
  `.superpowers/sdd/2026-10-30-container-foundations/progress.md` (git
  ignored, this machine only). Read its "minor (deferred)", "Owner decided"
  and "Phase 3 note" lines while writing the plan.
- Duties from phase 2, each owned by a 3a task (the 3b ones moved to the
  phase 3b entry below):
- Compose migration duty from B4: a `Declared` project name (compose `name`,
  `COMPOSE_PROJECT_NAME`, the directory of a `COMPOSE_FILE` below the app
  root, or an app name that normalisation changes, such as `Shop` or `sh.op`)
  must be refused when it equals another riku app's name after both are
  normalised (`Shop`, `sh.op` and `shop` all compare as `shop`) or its
  existing volumes lack the matching compose project label, and only then may
  `ComposeProject::confirm_declared_name` be called.
- Before `run`, a container that already has the name but a different
  `riku.app` label is refused with a clear message (names can collide across
  apps: app `a-b` service `c` and app `a` service `b-c`).
- Compose migration removes compose's old containers by their compose project
  label before riku starts its own.
- The bind source symlink walk is repeated at container start.
- Each copy's host port is stored (as a label) so backends can be rebuilt
  after a supervisor restart.

### Phase 3b: build off the server through a registry (done, merged as #74)

- Owner cut 2026-11-06 after an EGM review: spec
  `specs/2026-11-06-phase-3b-design.md`. Images built off the server go
  through a registry and `image:` in compose; no upload path into riku. Delete
  riku-sync and `riku container`, add one docs page. Branch `feat/phase-3b`
  off main.
- The old 3b scope (`rk deploy --build`, platform query, image streaming,
  Procfile builds in a container, riku-sync wiring and its carried duties) is
  dropped.

### Developer experience: config files and the first run (done)

- Spec `specs/2026-11-09-developer-experience-design.md` (owner approved
  2026-11-09). Branch `feat/dev-experience`.
- Plan `plans/2026-11-09-config-model.md` (EGM reviewed, stages 5 to 9 plus
  one re-audit). Execution: native, one final review.
- Step 1 small fixes: done (Task 1 runtime bundles, Task 2 plugin docs).
- Project 1 config model: done, merged as #88 on 2026-11-10 (with #86, the
  agent confirmation fix, and #87, uv and nub by default). Tasks 3 (server settings), 4 (riku.toml schema),
  5 (app config loader), 6 (readers on the loader), 7 (riku settings),
  8 (doctor migration) and 9 (docs).
- Project 2 first run, split in two plans (Claude's call):
  - 2a setup: plan `plans/2026-11-10-first-run-setup.md`, EGM reviewed
    (stages 5 to 9 and one re-audit), branch `feat/first-run`, native
    execution. Tasks 1 (one workspace version), 2 (embedded runtime
    plugins, verified downloads), 3 (plugins install by runtime name),
    4 (router choice at init), 5 (name the missing runtime plugin), 6
    (deploy key and remote from rk server add) and 7 (first run guidance
    and docs) done. Merged in PR #89.
  - 2b URLs on first push: plan `plans/2026-11-10-url-on-first-push.md`,
    EGM reviewed (design and implementation readiness, both applied),
    branch `feat/url-first-push`, native execution. Owner confirmed
    refusing ports 80 and 443 in port mode. Task 1 (server routing
    settings, IP detection) and 2 (riku.toml mode and port, routing
    state, port rules) and 3 (fallback domain, certificate order,
    push URLs) and 4 (port mode, bind check, external port key
    removed), 5 (path mode) and 6 (docs: docs/docs/routing.md) done.
    Merged in PR #90. Fixed on the way: the first deploy of an https_only
    domain issued before any site served the ACME challenge (always self
    signed); the push printed the raw comma list of domains; quick start
    claimed apps answer on the bare IP.

### After developer experience: small boards and binary size (done, released in 0.1.4)

- One task: build targets for Pi Zero / Zero W (armv6), Pi Zero 2 W and Pi
  3/4/5 (arm64, armv7), shipped as both glibc and static musl builds; a size
  profile trial (`opt-level = "z"`, `panic = "abort"`); sizes of riku and rk
  measured per target before and after. The owner sets a size budget from
  the measurements. (Moving ROUTER and CONTAINER_ENGINE into settings.toml
  is now part of the developer experience config model.)
- Plan `plans/2026-11-10-small-boards.md`, EGM reviewed, branch
  `feat/small-boards`. Found on the way: every Linux release binary up to
  0.1.3 needs glibc 2.39 (built on ubuntu 24.04), so it does not start on
  Debian 12 or Raspberry Pi OS bookworm; ci.yml had a second release job
  with the same problem; plugin downloads mapped every 32 bit ARM to armv7.
  - Task 1 (release.yml on cargo-zigbuild, eight Linux targets, glibc 2.31
    floor, rc tags as prereleases, ci.yml release job removed): done
    (d039cfa). All eight targets built locally with zig 0.17.1 and
    cargo-zigbuild 0.24.1 (gnu builds need at most GLIBC_2.30) and smoke run
    under Docker: Debian bullseye, Alpine 3.20, and Raspbian bullseye with
    `QEMU_CPU=arm1176` (an armv7 binary dies there with an illegal
    instruction, so the armv6 run is real). The workflow itself is proven
    only by the next tag.
  - Task 2 (plugins fetched for riku's own triple): done (aaf1912).
  - Task 3 (installer: armv6, 32 bit userland, musl, old glibc): done
    (d039cfa).
  - Task 4 (sizes): done. Measured 2026-11-10 from local builds of 0.1.3
    plus this branch, stripped bytes (gzip -9 in brackets):

    | target | riku | rk |
    | --- | --- | --- |
    | x86_64 gnu | 9,643,896 (4,290,274) | 1,375,312 (648,297) |
    | x86_64 musl | 9,267,984 (4,295,451) | 1,411,112 (687,201) |
    | aarch64 gnu | 8,177,056 (4,145,956) | 1,204,304 (643,663) |
    | aarch64 musl | 7,807,776 (4,155,596) | 1,240,464 (684,250) |
    | armv7 gnu | 7,806,140 (3,838,585) | 1,240,432 (639,791) |
    | armv7 musl | 7,720,336 (3,853,669) | 1,292,248 (673,779) |
    | armv6 gnu | 7,868,832 (3,872,858) | 1,251,276 (646,202) |
    | armv6 musl | 7,792,224 (3,894,011) | 1,306,224 (681,906) |

    The 0.1.3 release builds were within 1 percent of these. `panic =
    "abort"` on rk saves 120 to 130 KB, 9 to 10 percent on every target,
    under the 10 percent bar the plan set, so rk stays on unwind and the
    trial profile was removed. riku stays on unwind for the supervisor
    (Cargo.toml). The owner sets the size budget from this table.

### Phase 4: one rk managing many servers (not started)

- No design yet. The owner wants to be asked questions interactively first.
- Owner direction 2026-11-01: a fleet such as one controller board and ten
  host boards, driven from a PC. The controller is a hub (always on,
  aggregate dashboard, scheduling) that rk can bypass to reach a host
  directly when the controller is down.

## Known open problems, outside the plans

- Left open on purpose at the end (owner, 2026-11-14): the supervisor's
  full stats.json write every 5 s can briefly bring back a stale view
  after a container deploy; on Alpine an nginx reload returns before its
  workers serve, so a route answers 404 for about 2 s.
- Server test of 0.1.4-rc.3 (2026-11-11), fixed on `fix/server-test-bugs`
  and released in 0.1.4: restart after a failed push took the app down (checkout reset
  to the last release, restart never builds), plain init beside a system
  install, the doubled push failure, init and plugin output, the port URL
  placeholder. Fixed after: the dashboard's per worker restart now bumps
  the config mtime and sends SIGHUP (`app_restart::restart_configs`).
  The `RIKU_AUTO_RESTART=false` item was a misreading: every deploy
  rewrites the worker configs and `spawn_app` sends SIGHUP, so the new
  build runs either way; the flag only skips stopping non web workers
  first (and leaves a non web kind dropped from the Procfile running).
  Owner decision 2026-11-11: the flag is removed; deploys always stop
  non web kinds first and stop kinds no longer declared. Also fixed: the first push no longer prints
  `Linked <repo> to <repo>` above the deploy intro (debug log only).
  Also fixed: the `limits.isolation_*` settings were only applied with
  `RIKU_ISOLATION_ROOT`, whose network namespace cuts a web worker off;
  owner decision "limits alone": a limit now gives the worker its own
  cgroup without chroot or namespaces (`config/limits.rs`). And
  `sudo riku doctor` read root's `authorized_keys` and package tool dirs
  instead of the deploy user's (`doctor/ssh_check.rs`).

- Checked 2026-11-11: the two nginx bugs once listed here
  (`RIKU_NGINX_CACHE_PREFIXES`, `RIKU_NGINX_CATCH_ALL`) are gone; #73
  removed both features and a deploy that sets either key is refused
  (`route_build.rs` `REMOVED_KEYS`). nginx already serves the full chain
  (`route_env.rs` `tls`) and `nginx_acme_firstrun` no longer exists.
- Certificates: fixed on `fix/nginx-cache-catch-all`. acme.sh now issues
  one certificate for all of an app's domains (`riku-nginx/src/acme.rs`).
  Left: when that fails and riku falls back to one domain, nothing retries
  the others later; a pair that exists is kept until it is removed.
- Fixed 2026-11-11: `riku doctor --fix` redeployed path mode apps (both
  routers) and Caddy apps with no domain or port on every run, since they
  have no site file of their own.
- The dashboard Playwright suite targets the UI from before #71: none of
  its selectors exist. It needs a rewrite; the owner deferred the Next.js
  dashboard.
- Deferred from the 0.1.4 batch review (2026-11-11): after the single
  domain fallback, nothing re-issues for all domains once DNS is fixed, and
  each failing deploy makes one Let's Encrypt attempt per domain (rate
  limit risk); a failed first Caddy apply leaves an empty `certs/<app>` dir.
- Superseded below: own certificates shipped as `riku certs` (0.1.4).
- No supported way to serve your own certificate. With nginx, placing
  `<app>.key` and `<app>.fullchain.crt` in `nginx_root` works because an
  existing pair is kept, but it is undocumented, riku may replace a pair
  without the chain file, and Caddy has no equivalent. A `riku certs`
  command is a candidate.

- `riku install-plugins` failed to download inside a Docker test container.
  Cause: reqwest was built without a TLS backend, so every https request
  failed. Fixed with its `rustls-no-provider` feature plus rustls on ring
  (no aws-lc); `riku-http` installs ring before building any client.
- `generate_acme_nginx_config` (run by init) always fails to render:
  the template needs `RIKU_DOMAINS`, which it is never given. Its output
  file is now `acme-challenge.conf.disabled`, outside the `*.conf` include,
  so it stays off even once rendering works; turning it on needs a design.
- Done on fix/agent-cli-errors (2026-11-11): the agent forced command now
  reads the client's request from `SSH_ORIGINAL_COMMAND`, refusing any
  scope, identity or target option from the client. Agent `run`,
  `config:set` and `config:unset` work.
