# Changelog

All notable changes to Riku will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.10] - 2026-11-30

### Security

- A staging agent may set or unset only the keys the app lists in
  riku.toml `[agent] staging_keys`. Before, it could set `NODE_OPTIONS`
  or `LD_PRELOAD` and run code, which only production may do.
- An empty or blank dashboard token counts as no token, so it no longer
  allows a non loopback bind. A blank `--token` falls back to
  `RIKU_DASHBOARD_TOKEN`.
- `control.token` and backup archives are created 0600 instead of
  written and then chmodded, or left readable by every local user.
- The server `riku` never runs laptop client plugins, so an app worker
  cannot plant one in `~/.riku/client-plugins` to capture `config set`
  values. `rk` refuses a plugin owned by someone other than you or root,
  or writable by group or others.

### Fixed

- One worker config that failed to load or spawn stopped the supervisor,
  and with it every app, and kept it from starting again. It is now
  logged and skipped.
- A worker whose respawn failed was dropped for good. It is retried
  under the usual backoff.
- The restart count never went down, so a worker crashing once a week
  was given up on after its sixth crash. It resets after ten minutes up.
- A worker without a PORT got a health check that always failed and
  restarted it every minute or so.
- A second stop of a stopped worker could signal an unrelated process
  that had reused its pid.
- `riku rollback` after a rollback went back to the bad release
  (A B C, rollback, rollback landed on C). The release log is read as a
  stack, and the dashboard preselects the same release.
- Every deploy rewrote the ENV file from the parsed map: `$VAR`
  references were frozen, comments dropped and lines shuffled. Deploys,
  `config set` and `config unset` now change only their own lines.
- A failed git submodule update no longer deploys with old submodules.
- SCALING and the release log are written atomically. A torn SCALING
  line no longer drops every kind to one copy; it is an error.
- A failed switch from a Procfile app to containers no longer clears
  the route keys the running workers need.
- LIVE_ENV holds only the merged env, so `riku run` sees resolved values.

### Changed

- ENV files are read with dotenv basics: a leading `export ` is dropped,
  one pair of matching quotes around a value is stripped (single quoted
  values are not expanded), and an indented `#` line is a comment.
- A domain another app already serves is refused on deploy, naming that
  app. A fallback domain another app claims is skipped instead. `*` and
  `*.com` are refused as domains.
- `riku backup --out` refuses an existing file instead of overwriting it.
- `contrib/systemd/riku.service` is removed. It capped every app
  together at 512M and half a CPU; `sudo riku init` writes the real unit.
- `url` 2.5.9 and `curve25519-dalek` 5.1.0 for RUSTSEC-2026-0592 and
  RUSTSEC-2026-0620.
- riku no longer depends on `chrono` or `croner`. Times use `jiff`, and
  cron schedules are evaluated by riku itself. `chrono` is unmaintained
  (RUSTSEC-2026-0543), which failed `cargo deny` and `cargo audit`.
- Cron schedules accept the plain 5 field syntax only: `*`, numbers,
  ranges, steps, lists and month or weekday names. The croner extensions
  `L`, `W`, `#`, `?` and the `+` weekday prefix are now rejected, and so
  is a `+` sign on any number.
- Plugin event `ts` ends in `Z` instead of `+00:00`. It, the stats JSON
  times and the agent audit log times print only the fractional digits
  needed, not a fixed 3, 6 or 9. All stay RFC 3339.

## [0.1.9] - 2026-11-13

### Fixed

- A path mode app failed to deploy under nginx with "has no domain to
  route": the check before a copy starts built a domain site for it.
- Under nginx, a fallback domain's first certificate never reached the
  app, and the push hung for minutes. acme.sh runs `riku router-renew`
  during the issue, which took the new pair for a stale one, deleted it
  and started a second issue that waited on the first. riku now records
  the pair's name before acme.sh runs.
- Under nginx without acme.sh, a push says acme.sh is missing and how to
  install it, and records no failed attempt, so the next push tries again
  instead of waiting an hour. `riku doctor` warns while it is missing.

## [0.1.8] - 2026-11-13

### Fixed

- A Node app on a server with nub and no `node` built and then failed to
  start with `node: not found`. The node plugin now runs it on the node
  nub provides: the `[runtime] version`, else the app's own pin, else the
  latest LTS.

## [0.1.7] - 2026-11-13

### Fixed

- A wildcard domain such as `*.example.com` is no longer listed as a URL
  in the push output, the dashboard and `/api/state`. The push output
  says the app serves it instead.
- An app with its own certificate lists `https://` only for the domains
  that certificate covers. Its other domains are listed with `http://`,
  since HTTPS there gets a browser warning.
- On the shared path mode port, a path that belongs to no app answers 404.
  Caddy answered an empty 200 and nginx served its own html root.

## [0.1.6] - 2026-11-13

### Fixed

- The push output, the dashboard and `/api/state` name an app's URL with
  `https://` whenever the router serves it over HTTPS, instead of
  `http://`. With Caddy that is every own domain (Caddy's automatic HTTPS;
  a bare IP or a wildcard name stays `http://`) and the fallback domain on
  a public address, which keeps one line saying plain HTTP works while
  Caddy issues the certificate. With nginx an own domain is `https://`
  when the app is `https_only` or brings its own certificate. A fallback
  domain on a private address, nginx without a certificate, router
  plugins without `https_only`, and port and path URLs stay `http://`.

## [0.1.5] - 2026-11-13

### Changed

- `riku logs <app> --deploy` shows every line of build, release and
  runtime plugin output, for deploys that worked and ones that failed, not
  only the last 15 lines of a failure. The deploy log keeps the last 10
  deploys, each starting with a `---- deploy ----` line, within 5 MiB of
  history; one deploy writes at most 5 MiB of output to it, then a line
  saying the rest was cut. The file is now mode 0600, since build output
  can hold what an app prints of its secrets.
- The bundled runtime plugins (node, python, ruby, go, rust-lang) and
  riku-notify's `on-event` are POSIX `sh` scripts (`#!/bin/sh`), so they
  run on hosts without bash, such as Alpine. Re-run `riku init` or
  `riku plugins install <name>` to get the new copies.
- The post-receive hook is `#!/bin/sh`, and `sudo riku init` creates the
  deploy user with login shell `/bin/sh` (it was `/bin/bash`), so a push
  over ssh works on a host without bash.
- `riku init` keeps what riku owns current: it moves a deploy user an
  older init gave `/bin/bash` to `/bin/sh` with `usermod` (`Deploy user
  shell /bin/sh`; any other shell is left alone, and on NixOS or without
  usermod it only says what to do), and it rewrites every app repo's
  post-receive hook whose text or mode differs from the current one
  (`Git hooks updated N`, a warning naming each repo it cannot write).
- Go apps need a `go.mod`: the go plugin detects only that, and a failed
  detection names the go plugin only for an app with one. A stray `.go`
  file no longer makes a node, python or rust app look like Go (its
  `*.go` check never matched before, since `find -quit` printed nothing,
  while the missing plugin hint already picked go for it).

### Fixed

- `riku apps` and `riku ps` count a container app's copies right after
  its deploy instead of showing it `stopped 0` until the supervisor's next
  listing: the deploy writes the app's container rows into `stats.json`
  itself. The supervisor and the deploy now both write that file under a
  lock on `stats.json.lock`, so neither loses the other's rows.
- `sudo riku init` with the nginx router works with Alpine's nginx: when
  `/etc/nginx/conf.d` is missing and `/etc/nginx/http.d` exists, the
  include that loads riku's sites goes to `/etc/nginx/http.d/riku.conf`,
  and `riku doctor` checks that file. Hosts with `conf.d` are unchanged.
- `sudo riku init` restarts the supervisor at most once. Before, an
  upgrade that also added the deploy user to docker's group restarted it
  twice, stopping every app twice. The docker group question now comes
  before the service step, and that step also restarts a running
  supervisor that lacks a group the deploy user is in (`riku-sockets`, or
  the docker socket's group), shown as `restarted (new groups)`. Before, a
  supervisor started before the deploy user joined `riku-sockets` kept
  running without it, since a process keeps the groups it started with.
- The image watch no longer replaces a podman service every time it
  checks. Podman lists a pulled image as `sha256:<id>` but gives a
  container's image as the bare id, so the two never matched; the ids are
  now compared without the prefix, as deploys already did.
- A dashboard restart, stop, redeploy, scale or env edit naming an app
  that does not exist answers 404 instead of stopping the dashboard, and
  the same request on the supervisor's control plane (deploy, restart,
  stop, destroy) is an error instead of stopping the supervisor. The CLI
  functions they call exited the process for an unknown app.
- Those CLI functions no longer exit the process for a bad or unknown app
  name: they print the same hints and return the error, which the CLI
  prints last as its `■` line (after the hints, where it used to come
  first). A bad name is now shown as typed, not as the empty sanitized
  name.
- The post-receive hook a first push creates is mode 0755. It kept the
  write bits the umask allowed, so under umask 002 (common for ssh
  sessions with pam_umask) it was group writable.
- A lifecycle hook (`riku-pre-deploy` and the others) without an execute
  bit is skipped with a warning naming the file, as runtime plugins are.
  riku used to make it executable and run it.
- `sudo riku init` with the nginx router reloads a running nginx when it
  has just added nginx's worker user to `riku-sockets`, so the workers
  reach uWSGI sockets at once rather than after the next deploy. A
  re-run that changes no group does not reload nginx.

## [0.1.4] - 2026-11-13

### Added

- `riku init` (and so `sudo riku init` after an upgrade) refreshes the
  bundled plugins installed in the deploy user's `~/.riku/plugins/` (go,
  node, python, ruby, rust-lang, riku-notify) to this riku's version, but
  only copies riku wrote and nobody changed since. Installing a bundled
  plugin now records each file's sha256 in `~/.riku/plugins/.bundled`. A
  copy that differs from its record, or has no record, is left alone with
  a warning naming `riku plugins install <name>`. A symlink, or a file the
  deploy user does not own, is never read or replaced. Before this an
  upgrade kept the old plugin text, so a server went on running an
  outdated python plugin.
- The router directories stay root's on every run, not only at creation.
  `sudo riku init` sets `/etc/riku/nginx` to root and `0755`,
  `/etc/riku/certs` and each app directory in it to root and `0700`, and
  `/etc/riku/caddy` and its `certs` directories to root, group `caddy`,
  `2750`; a symlink in place of one is refused. The router helper refuses
  to write a site or reload while its site root or certificate root is not
  root owned or is writable by anyone else, naming the directory and the
  mode it expects, and `riku doctor` prints each directory's owner and mode
  and fails on one root does not own alone.
- `riku init` names the installed downloaded plugins (java, clojure) in
  one `▲` line with `riku install-plugins --plugins <names>`, since init
  does not download them and an upgrade otherwise kept the old release's
  binary without saying so.
- `sudo riku init` asks whether to add the deploy user to docker's socket
  group when the engine is docker and the deploy user cannot open
  `/var/run/docker.sock`: "Add riku to the docker group so it can run
  container apps? This gives the riku user root-equivalent access on this
  host. [y/N]". The group named is the one that owns the socket. Only an
  explicit yes runs `usermod -aG <group> <user>` and restarts a running
  supervisor so it gets the group; a failed `usermod` prints the command
  and init goes on. No, no terminal, a socket owned by root's group or an
  unresolved group change nothing and print the two choices `riku doctor`
  prints. Other engines and a reachable socket get no question. Doctor and
  the container deploy error are unchanged.
- `sudo riku init` creates users and groups beyond shadow-utils. It uses
  `useradd`, `groupadd` and `usermod` when all three are on `PATH`, as
  before; else BusyBox (Alpine): `addgroup -S`, `adduser -S -D -h -s -G`
  and `chpasswd -e` to set the same unmatchable `*` password, since
  BusyBox leaves a locked `!` that OpenSSH refuses even for a key, and
  `addgroup <user> <group>` for membership. On NixOS (`/etc/NIXOS`, or
  `ID=nixos` in `/etc/os-release`) it changes no users or groups: it
  prints the `configuration.nix` lines and stops until the operator
  rebuilds and runs init again. With neither tool set it stops naming
  what to install. A failed group add names the command to run by hand.

### Changed

- An app with no web facing process (a Procfile with only `worker:`) and
  no static site (`RIKU_NGINX_STATIC`) gets no route: the deploy takes it
  off the router (removing a route an earlier deploy left), records no
  port, and the push summary shows no URL. It used to be routed to a
  default backend nothing listened on, and the summary showed that URL.
  A static site without processes keeps its route.
- Breaking: `riku restart` (and `riku agent restart`, the dashboard and the
  control API restart) on a Procfile app restarts the running workers from
  the current build and never rebuilds. It used to stop the app and deploy
  the checkout again, so after a failed push it rebuilt the broken commit
  and left the app down. Restart rewrites the running workers' configs from
  the current ENV and riku settings (plus the runtime plugin's `env`
  output, as a deploy computes them), so an edited ENV takes effect without
  a build, release, preflight or checkout change; each kind keeps its
  command and copy count, web facing kinds are rolled one copy at a time
  through the router as on a deploy, and restart holds the app's deploy
  lock. A web kind whose copies cannot overlap (a pinned `PORT`, or a
  shared wsgi socket) stops its old copy first, so its route is down until
  the new one is healthy; restart prints a `▲` warning for it first. A rebuild, a Procfile or routing change, or starting a stopped app
  is `riku deploy <app>`; restart of an app with no running workers is
  refused with that pointer. `--hot` is now the same as a plain restart.
  Container apps keep their restart behavior.

### Fixed

- A Procfile deploy on a server whose supervisor was not running (its first
  deploy without the systemd unit, or after the supervisor stopped) waited
  60 seconds and failed with `copy 1 did not become healthy ... Connection
  refused`: the supervisor was only started after the web copies had to
  pass their health check, and nothing spawned them. It is now started
  before any process changes, and when it cannot be started the deploy
  fails at once, says so, and leaves the previous release running.
- A container app's failed `release` command printed only `release command
  exited with code 1`: the release container's stderr (a Python traceback,
  say) was left to the engine client's own stderr and never reached the
  push. Both streams now print on the rail like a Procfile `release`. A
  failed deploy also writes the last 15 lines of build or command output to
  the deploy log before the error, so `riku logs <app> --deploy` shows the
  reason; the deploy log held no command output before.
- A container app's first deploy ran the `release` command before any
  service existed, so a release that talks to a sibling service (a
  migration against the compose postgres or redis) always failed. The
  services the release's service depends on, followed through
  `depends_on`, now start first when none of their copies is up; one that
  already runs is left alone, and one started for the release is not
  replaced again by that deploy.
- A container app deploy replaced every container, so a change to one
  service (or a routing setting) restarted the database too and took
  minutes. A deploy now replaces only services whose running copies differ
  from what it would start: image id, env, command, ports, mounts, labels,
  health check and the rest, recorded in a new `riku.spec` label. Kept
  services print `Keeping <service> (unchanged)`, and a kept routed
  service's backends are published again so routing changes still apply.
  Containers from an older riku carry no label and are replaced once.
- The app env reached every container, pulled images such as `redis` and
  `postgres` included, so app secrets went into third party images and a
  `riku config set` restarted the database. Only the services riku builds
  (compose `build` services and a Dockerfile app's `app`) and the routed
  service, even a pulled one, get the app env now; any other pulled
  service gets only its compose `environment` (use `${VAR}` there to pass
  an app value), and a config change leaves it running. The `release`
  command still gets the app env, even in a pulled image.
- `riku destroy` of a container app left the images riku built for it
  (`localhost/riku-<hash>`) on disk. Destroy now removes them, found from
  the compose `build` services and from the images the app's containers
  ran; pulled images stay, since other apps may share them. A refused
  removal is a warning.
- A container deploy printed the engine's build and pull output as raw
  lines (`Step 2/4 : WORKDIR /app`) between the rail lines. Build and pull
  output now goes on the rail (`│  ...`) like runtime plugin build output,
  stderr included, and its last lines reach the deploy log on a failure.
- Docker without the buildx plugin printed its "DEPRECATED: The legacy
  builder is deprecated" notice into every container deploy. The notice
  (its first line, the indented lines after it and the blank line that
  ends it) is now left off the rail and the output tail, and `riku doctor`
  warns when the engine is docker and `docker buildx version` fails,
  naming the `docker-buildx-plugin` package. Podman is not checked.
- A container whose app ran as PID 1 (`python app.py`) ignored `SIGTERM`,
  so each replaced copy waited the full 30 second grace before it was
  killed and a `riku config set` took a minute. Containers now run under
  the engine's init (`--init`), which passes the stop signal on, and the
  default `stop_grace_period` is 10 seconds. A service sets `init: false`
  (now an accepted compose key) to run without it; `stop_grace_period`
  still overrides the grace. The init flag is part of the `riku.spec`
  fingerprint, so every container is replaced once on the next deploy.
- A failed deploy left the server's branch at the failed commit: git
  updates the branch before the post-receive hook deploys, so the retry
  the outro suggests, `git push riku <branch>`, answered "Everything
  up-to-date" and deployed nothing, for Procfile and container apps
  alike. The hook now moves the branch back to where it was with a
  compare and swap from the pushed commit, or deletes it after a failed
  first push, so the same push retries. A branch another push moved in
  the meantime is left alone.
- `riku destroy` left the app's release history
  (`~/.riku/releases/<app>.log`), so a new app of the same name offered the
  old app's commits in `riku rollback` and the dashboard's release picker.
  Destroy now removes it.
- `riku apps` listed a running container app as `stopped 0`: it counted
  only Procfile worker configs. It now adds the app's containers the
  supervisor last saw running, so a compose app with four copies reads
  `running 4`.
- `riku ps <app> --scale worker=2` on a container app printed only
  `Scaling 'worker' to 2`, so it was unclear whether anything started. It
  did start or stop the copies; it now also says so, for example
  `Started 1 copy of worker, 2 running`.
- The embedded dashboard's container card groups each service with its
  copies: a header row with the service name, its image and its stepper,
  Apply, Restart, Stop and Logs, then the copies indented under it. A
  stopped service keeps its header, from the new `/api/state` `services`
  list.
- A memory value without a limit, in a container or Procfile card, sat at
  the far right of the MEMORY column, away from its header. It now starts
  under the header.
- The embedded dashboard's container card: the image no longer wraps
  under the worker name (it is a one line label under it, cut with an
  ellipsis, full value in the tooltip), and an image riku built shows as
  `built` instead of `localhost/riku-<hash>`. The service rows line up in
  a grid with a fixed label column and no trailing divider, and the
  release picker, Roll back and Stop app sit on their own row. A worker or
  container without a memory limit shows its memory with "no limit" and no
  bar, instead of a bar relative to the app's largest worker that read as
  full. A router site the deploy user cannot read shows the router name
  alone, the reason in a tooltip, instead of "caddy unknown".
- `riku ps <app> --scale web=2` for a kind `SCALING` did not list yet (an
  app whose first deploy failed) started 3 copies: the count was added to
  the default of one. A kind missing from `SCALING` now starts from 0.
  The failed deploy rollback above made this reachable, since a failed
  first deploy no longer leaves a `SCALING` file behind.
- Four more security tests and three smoke tests checked nothing. The ENV
  tests wrote a file and read it back; they now read it through riku's
  app env loader and check that shell syntax stays literal text and that
  NUL and other control characters are dropped. The symlink test made a
  link and checked it pointed out; it now destroys an app whose ACME
  certificate link points outside riku's tree and checks the target
  survives. The nginx template injection test only checked its own
  strings and is removed: `nginx_site_refuses_values_that_could_inject_a_directive`
  renders those characters. The smoke script's Python, static and Go
  tests only wrote sample apps and are removed with their app templates;
  the static one used a `static:` Procfile kind riku no longer has.
- A fallback name on a private address (`{ip}` in `fallback_domain` and
  a private `server_ip`, such as `10.0.0.5`) was promised HTTPS: the push
  said Caddy was getting a certificate, Caddy kept asking for one, and
  nginx asked Let's Encrypt every hour. No certificate authority can
  reach such a name, so riku now asks for none. Caddy gets a site with
  only the `http://` address (the router helper's route takes a new
  `https = "plain_http_only"`), nginx skips the ACME request, and the push
  says `HTTP only: 10.0.0.5 is a private address, so no certificate can
  be issued`. Public addresses and patterns without `{ip}` are unchanged.
- The dashboard showed the URL an app's current settings give, not the
  one it answers on. After a settings change an app that had not
  redeployed showed a new fallback name that only reached Caddy's default
  page, while the app still answered on its old port. `/api/state` `urls`
  now come from the route the last deploy applied, recorded in the
  routing state (`domains` and `fallback` are new in each entry), and the
  new `pending_urls` lists what the current settings give when that
  differs; the card says "settings changed, redeploy to use <url>". A
  domain mode app last routed before this release has no domains
  recorded, so its card shows that note until its next deploy. The push
  outro is unchanged.
- Three more security tests checked only their own logic. The app
  directory traversal test now runs `riku apps create` with each
  traversing name and checks it is refused before anything is created.
  The plugin directory test now checks that `plugin_exists` refuses
  `../evil` while an executable sits there. The plugin name test is
  removed: `validate_plugin_name`'s own tests in `riku-plugins` cover the
  same names.
- `riku apps create` ignored the exit status of `git init`, and a push
  to an app without a repo printed "git init failed." and went on to
  install the hook and run `git-receive-pack` on a directory that was not
  a repository. Both now stop with an error naming the repo path.
- `tests/deploy-smoke/test-all.sh` took a `[remote]` argument it never
  read. The script only drives a local riku against a throwaway
  `RIKU_ROOT`, so the argument and its usage text are removed.
- The examples shipped `ENV` and `SCALING` files (`examples/`, `golang`,
  `nodejs-wisp`, `python-postgres`, `rust`), and the docs told users to
  commit a `SCALING` file and push. riku reads neither from the repo,
  only `~/.riku/envs/<app>/`. The files are removed; the READMEs, the
  FAQ, the quick start, the supervisor and CLI docs now give `riku
  config set` and `riku ps --scale` lines instead.
- A worker only app failed its deploy on a server without the router
  helper: taking it off the router always asked the helper. An app the
  routing state has no entry for was never routed, so the deploy now
  skips the removal and needs no helper. An app with a recorded route
  still goes through the helper and fails clearly when it is missing.
- `riku destroy --force` of an app whose `riku.toml` is invalid deleted
  nothing: the container step read the config first and stopped destroy.
  `--force` now skips that step with a warning naming the config error
  and removes the route and files. Without `--force` destroy still
  refuses, now naming `--force`, since it cannot tell whether the app
  runs containers.
- `riku ps <app> --scale` with a negative or malformed count printed an
  error and exited 0; it now fails before anything changes. A scale
  deploy that failed still recorded the new count in `SCALING`, so the
  next push started that many copies, and a lowered count stopped the
  copies above it before the build, without draining them from the
  router. `SCALING` is now put back when a deploy fails before any worker
  config changed (the rule the checkout already follows), and copies
  above a lowered count are drained and stopped by the worker rollout.
- Breaking: an app has one repo, `~/.riku/repos/<app>.git`. A push to
  `riku@host:<app>` wrote `repos/<app>`, and the hook linked
  `repos/<app>.git` to it, so `riku apps create <app>` (which makes
  `repos/<app>.git`) followed by a push to `<app>` failed: the hook
  refused to replace the real directory with a link. A push to either
  spelling now writes `repos/<app>.git`, the hook clones from it and
  makes no link, and `riku git-hook` refuses any other repo path. A
  `repos/<app>` left by an earlier push is no longer read; destroy still
  removes it.
- A path mode app (`routing.mode = "path"`) that set `RIKU_NGINX_SOCKET`
  was not refused by name: path mode never built the per app route that
  refuses the key, and the default backend still read it, so the deploy
  failed only at the path site's socket check, after its own site had
  been removed. Every route now refuses the key before a backend is
  chosen or the helper is asked anything, in every routing mode, and the
  default backend is always `/run/riku-sockets/<app>.sock`.
- The embedded dashboard showed "no domain" for an app reachable on a
  port, such as a port mode app at `http://10.0.0.5:8102`, and
  `/api/state` did not say where any app is live. `/api/state` now carries
  `urls`, the URLs a deploy prints, from the same code, each labelled
  `domain`, `lan` or `public`; the card links them and says "no domain"
  only for an app without one (worker only, never deployed). The Next.js
  `dashboard/` does not read `urls` yet.
- `riku destroy` left the bare repo `~/.riku/repos/<app>.git` behind when
  it was a real directory, the one `riku apps create` and a push to
  `<app>.git` make. It removed only a symlink there. It now removes that
  directory too; a symlink is still removed without following it.
- `riku deploy <app> --from <dir>` with a plain directory, which `--from`
  accepts, warned `git fetch failed`: the copy has no git repo to fetch
  into. The fetch is now skipped for a checkout without `.git`.
- `riku apps info` listed `RIKU_NODE_VERSION` from the merged env, so it
  showed an ENV value the node plugin never gets. It now shows a
  `Runtime Version:` line only for riku.toml `[runtime] version`, read
  the way the deploy reads it, naming the key the plugin gets.
- Three more tests passed without checking anything. The security test
  for server name injection only checked that a directory existed; it now
  parses domain lists with the route's parser and renders the accepted
  ones. The smoke script's node version and scaling tests only wrote
  files; they now deploy with the built riku and check that the node
  plugin refuses a mismatched `[runtime] version` and that `riku ps
  --scale worker=2` writes two worker configs.
- The examples set riku settings in `ENV` files and with `riku config
  set`, which riku no longer reads or accepts. Their settings now sit in
  a `riku.toml` (`examples/riku.toml` lists the tables;
  `examples/python-postgres/riku.toml` keeps its `routing.static_paths`)
  or in `riku settings set` commands. `RIKU_BIND_ADDRESS=127.0.0.1` (the
  default, and server only) and the version and nginx keys nothing reads
  are dropped; the golang and nodejs-wisp `ENV` files held nothing else
  and are removed.
- The e2e cases set `RIKU_SKIP_BUILD`, which nothing reads; it is gone,
  and the comments that claimed the build was skipped now say it runs.
- The `validate_node_version` comment said no runtime reads the node
  version. The node plugin's build compares `[runtime] version` with the
  server's node and fails on a mismatch.
- `tests/deploy-smoke/quick-test.sh` is removed. It wrote a sample app and
  printed push instructions, deploying nothing, and CI ran it as a test.
- The first deploy hint (`riku apps`, `riku apps create`) and the
  `riku deploy --from` git hint printed their follow up lines as
  `▲    ...`; they are now `│` lines under the warning, on the same stream.
- Security: a web facing worker listened on the socket an app named with
  `RIKU_NGINX_SOCKET`, while the route build refused that key. Under nginx
  the route check stopped the deploy or restart before a copy started,
  but under Caddy or a router plugin nothing did, so a wsgi copy bound
  uWSGI wherever the app said. The worker env now applies the route's own
  refusal for every router: a deploy or restart of an app with a web
  facing kind fails before any worker config changes, and every copy
  listens on its own socket in `/run/riku-sockets`. A worker only app is
  not affected.
- Three tests passed without checking anything. The deploy smoke script's
  env and nginx tests only wrote a file; they now run the built riku and
  check that `riku config set` refuses each worker and routing setting,
  names its `riku settings` key and leaves ENV untouched. The nginx value
  sanitization test only checked its own input; it now renders a site
  through the router helper's renderer and checks that every directive
  breaking character is refused in a domain and a static path.
- The docs no longer list `RIKU_WORKER_PROCESSES`, `LOG_LEVEL` or
  `LOG_ROTATION_SIZE`: nothing reads them. Scale with `riku ps --scale`
  or the SCALING file; log rotation sizes are fixed.
- The post-receive hook reports a missing riku binary as one `■` line
  instead of the old ` !     ` prefix, and the example server hooks print
  plain lines instead of `-----> ` and indented text, which showed up
  inside the deploy rail as stray prefixes. The pre-deploy example names
  `riku config set`, not `config:set`.
- Worker memory and CPU counted only the `sh -c` wrapper, so every app
  showed about 2 MB and no CPU time. A worker with a cgroup now reports
  the cgroup's `memory.current` and `cpu.stat` usage; one without sums its
  whole process tree from `/proc`.
- `/api/state` never sent a worker's memory limit, so the dashboard's
  memory bar was relative to the app's biggest worker (always full for a
  single worker). Each worker now carries `memory_limit_bytes`: its cgroup
  `memory.max`, else the configured limit, `null` without one.
- Under nginx, the dashboard and `riku apps info` looked for an app's
  config in `~/.riku/nginx`, but the router helper writes it to
  `/etc/riku/nginx`, so every nginx app showed "off". Both now check
  `/etc/riku/nginx/<app>.conf`, and say unknown when the user cannot
  read that directory (`config_known` in `/api/state`).
- The ruby plugin's build printed "skipping gem install" and succeeded
  when bundler was missing, then the app crashed on `bundle exec`. The
  build now fails with one line saying bundler is not installed.
- Under Caddy, `routing.static_paths` was dropped without a word. The
  deploy now stops before any copy starts, saying the setting is nginx
  only.
- `ssh riku@host dashboard ...` without a tty kept the dashboard running,
  holding its port, after the client disconnected: sshd sends no SIGHUP
  without a pty. A dashboard whose stdin is a pipe or socket now stops when
  stdin closes or its parent goes away.
- When the deploy user may not open the engine socket
  (`permission denied ... docker.sock`), `riku doctor` and a container
  deploy now say so and name the two choices: add the deploy user to the
  docker group (root-equivalent) or use rootless podman. A container
  deploy checks the engine before it runs any hook or changes the env.
- The embedded dashboard showed an app whose first deploy failed as
  "Stopped", with Restart, Stop app and scaling active. `/api/state` now
  carries `released`, and such an app shows "Never deployed" with only
  Logs and Redeploy open. On a stopped app, Stop app and scaling are
  disabled until a worker is up again.
- The dashboard showed a "Web processes" stepper on every Procfile app,
  a worker only app included, and sent `web` to the scale API. `/api/state`
  now carries `process_kinds`, and the embedded dashboard shows one stepper
  per kind and sends only those kinds. The Next.js card shows its web
  control only when the app has a `web` kind.
- Worker log lines carried no time (`web.1 | listening on :37139`). The
  supervisor now writes each captured line behind its capture time in UTC
  (`2026-11-12T08:14:03Z listening on :37139`), and container lines behind
  the engine's time. `riku logs` shows it as local `HH:MM:SS` before the
  worker name.
- The dashboard logs panel showed every line at the time the browser
  received it. The log stream now sends each line's own time (the stamp
  above, or the deploy log's), and the panel shows it as local `HH:MM:SS`,
  or no time for a line without one.
- Under Caddy, the dashboard and `riku apps info` showed every app as
  having no site, because the deploy user cannot read the root owned
  `/etc/riku/caddy`. They now say the site is unknown. For the same reason
  `riku doctor --fix` as the deploy user redeployed every Caddy app with a
  domain or port on each run; it now redeploys nothing there and warns.
- The runtimes docs said riku deploys a static site when no runtime
  matches. It does not: static files are served only next to a runtime,
  `routing.static = true` is the switch, and only nginx serves them. The
  docs now say so, and a deploy of an app with `routing.static` set and no
  matching runtime says static files need a runtime.
- The node plugin on a server without Node.js printed the nub install hint
  and then died with `npm: command not found`. It now stops with one line
  saying Node.js is not installed. The python plugin (no uv, no python3)
  and the go plugin (no go) say the same for their toolchain.
- A failed build printed its output twice, streamed and then again under
  `■ Build failed`, and under `riku deploy` over ssh the `■` line came
  after the outro, because it went to stderr and the rest to stdout. The
  output now prints once, and the build output, the failed step and the
  outro all go to stdout in that order.
- `sudo riku init` without `--ssh-key` warned "No deploy key added" on a
  server that already had deploy keys. It now reports how many are
  authorized and warns only when there are none.
- `riku run` ran its command with no resource limits at all. It now runs
  under the server wide `RIKU_MAX_*` limits with the app's own
  `limits.max_*` values put over them, the same as the app's workers. A
  long `riku run` job is therefore bound by the CPU time (3600 s by
  default) and file size (1 GB by default) limits; raise them for the app
  with `riku settings set <app> limits.max_cpu_seconds=...`.
- `riku agent run` also ran its command with no resource limits. It now
  runs under the same limits as `riku run`. Its 300 s timeout, output caps
  and exit handling are unchanged.
- A `RIKU_MAX_MEMORY_MB` or `RIKU_MAX_FILE_SIZE_MB` value (or the matching
  `limits.max_*_mb` setting) too large to count in bytes panicked a debug
  build and wrapped to a wrong limit, as low as 0 bytes, in a release
  build. Such a value is
  now ignored like one that is not a number, so the limit stays at the
  server wide value or the default.
- The same overflow hit `limits.isolation_max_memory_mb`
  (`RIKU_ISOLATION_MAX_MEMORY_MB`): a value too large to count in bytes
  panicked a debug build and could set the worker cgroup's `memory.max` to
  a tiny value in a release build. Such a value now sets no memory limit,
  the same as a value that is not a number.
- A cron job took its env from whichever of the app's worker configs
  sorted first, so a web copy's config sorting before the cron one gave
  the job that copy's `PORT` and socket variables. Cron jobs now use the
  app's cron worker config, and fall back to the first config only when
  there is none. riku's own config names put `cron` before every web
  facing kind, so this needed a hand placed config to happen.
- The Procfile `release` and `preflight` commands ran with riku's own env
  only, so a migration could not see the app's settings such as
  `DATABASE_URL`. They now get the app env, the same one the workers get.
- The per app `limits.max_*` settings (`riku settings set <app>
  limits.max_open_files=...` and the other four) were stored but never
  applied: every worker, cron job, build and `preflight`/`release` command
  ran under the server wide `RIKU_MAX_*` limits. A value an app sets now
  replaces the server wide one for that app; an app that sets none runs
  under the same limits as before.
- The push output printed a `Route  caddy` (or nginx) step for a worker
  only app, which the router leaves out. Such an app now prints no Route
  step, the same way a Procfile without `release` prints no Release step.
  Web apps and static sites print the step as before.
- A supervisor exiting cleanly unlinked `supervisor.pid` after releasing
  its lock. A supervisor starting at that moment could win the lock on the
  unlinked file while the next start locked a new one, leaving two
  supervisors. The file now stays on exit; only the lock says a supervisor
  runs, so `riku doctor` and the state dump ignore an unlocked file.
- `riku restart` could leave an app half restarted: it wrote `LIVE_ENV`
  and rewrote kinds sorting before `web` (such as `beat`) before asking the
  router, so a router helper that was down failed the restart after those
  had restarted. It now checks the router first, rolls web kinds before the
  others and writes `LIVE_ENV` last. When the router does not confirm a
  new copy (on a restart, a deploy or a scale), the previous routes are
  published again and the new copy stopped, instead of leaving one copy
  too many that a later restart kept for good; if the router cannot
  confirm that either, the copy is still left running for the next deploy.
- A `riku restart` that failed writing a non web kind's config after the
  web kinds had rolled left web on the new env while `LIVE_ENV` still
  described the old one and the supervisor was not told to reload. Every
  non web config is now built before anything changes; if a write still
  fails, `LIVE_ENV` follows the kinds now on the new env, the supervisor
  reloads, and the error names which kinds run the new env and which may
  still run the old one.
- `riku restart` ran the runtime plugin's `env` without a build, so a
  plugin whose env depends on its build output could hand the workers
  wrong values. A deploy now keeps the plugin's env in
  `~/.riku/envs/<app>/PLUGIN_ENV` (`0600`), with a sha256 of the app's ENV
  and server settings files beside it in `PLUGIN_ENV.source`, and restart
  uses it without running the plugin while those files are unchanged. When
  ENV or the settings changed since (`riku config set`, `riku settings
  set`), or nothing was stored, restart
  runs the plugin's `env` with the current env as before, says so, and
  stores the result for the next restart.
- `sudo riku doctor` said nothing about the supervisor binary, since root
  no longer reads the deploy user's pid file. It now prints a `▲` line
  that the check was skipped, with the command to run it as the deploy
  user (`Run as riku: riku doctor`).
- `riku init` stopped a supervisor running outside systemd only when it
  ran an older binary. One started from the current binary, for example
  by a deploy while the unit was stopped, kept the pid file lock, so the
  unit's supervisor failed its lock in a restart loop while init said the
  service started. Init now stops any supervisor holding the lock that is
  not the unit's own, and fails, naming the pid, when it does not stop
  within 30 s.
- A container app push that failed after its containers started being
  replaced reset the checkout to the last release under the new
  containers. The checkout now stays at the pushed commit once the first
  copy starts being replaced, as it already did for Procfile workers. A
  failure before that (copy counts, image builds and pulls, build hooks,
  the release command) replaced nothing, so the checkout goes back to the
  last release and the push says the previous release still runs.
- A push whose `LIVE_ENV` could not be written left the checkout at the
  pushed commit while the old workers kept running from it, and said the
  previous release no longer ran. Nothing has changed at that point, so
  the checkout now goes back to the last release and the push says the
  previous release was left as it was. The same holds for a refusal of
  the worker checks.
- The laptop server list (`~/.config/riku/servers.toml`) was renamed into
  place without an fsync, so a crash right after `rk server add` could
  leave it empty. It is now written through the same private atomic write
  as the server's ENV files, which syncs before the rename.
- Swapping a symlink (enabling a worker config) built its temp link as
  `.<link>.tmp-<pid>` and first removed whatever had that name, so two
  threads swapping the same link removed or renamed each other's temp link
  and one swap failed. The temp link now takes the per call name atomic
  writes use, and a taken name is skipped, never removed.
- The push summary showed a port or path mode URL on a private address
  (the detected LAN address when `routing.server_ip` is not set) like any
  other URL. It is still shown, now as `http://10.0.0.5:8100 (LAN)`,
  so it is clear the link only works on the server's network. A public
  address has no label.
- `scripts/install.sh` installed the download unverified, as root, when
  fetching its `.sha256` failed for any reason (a network error included)
  or no sha256 tool was found, with only a warning. It now stops before
  installing; `RIKU_SKIP_CHECKSUM=1` restores the old warn-and-install
  behavior for a host that needs it. A mismatching checksum still stops.
  An empty `.sha256` (an empty 200 reply) or an empty computed hash (the
  hash tool failing) also stops it now: two empty values compared equal
  and passed as a match.
- `riku restart` opened every enabled worker entry for writing and followed
  links, so an entry linked to a file outside `workers-available` had that
  file's mtime changed, and one leading to a FIFO hung the restart. It now
  only touches a regular file in `workers-available` that the deploy user
  owns, opened without following a final link and without blocking.
- `riku restart` (and a single worker restart from the dashboard) said
  `Restarted N worker(s)` when the supervisor was not running and could not
  be started, and it trusted any live process whose pid sat in a stale
  `supervisor.pid`, so it could send that unrelated process a SIGHUP. The
  supervisor's lock on its pid file is now what says it runs; signals go
  only to a pid in a locked file, and a restart with no supervisor running
  after the start attempt fails with an error instead.
- A second supervisor start (for example `riku supervisor` by hand next to
  the systemd one) emptied the running supervisor's `supervisor.pid` before
  it failed the lock, so later deploys and restarts could not signal the
  running one. The file is now emptied only after the lock is won.
- A `supervisor.pid` holding `0` or a negative number was trusted, so the
  reload signal after a deploy or restart could go to riku's own process
  group (`0`) or to every process the deploy user may signal (`-1`). Only
  a positive pid is read now.
- A deploy that failed after it had written the new worker configs (for
  example when the router step failed) reset the checkout to the last
  release, so the new configs ran the old code. The checkout now stays at
  the pushed commit once worker configs changed, and the failure outro no
  longer says the previous release was left as it was.
- A deploy refused while reading copy counts or checking ports and sockets
  had already removed the enabled configs of the app's non-web workers, so
  they stayed stopped. Every check and count now runs before any config is
  removed. A `SCALING` line whose count is not a whole number (`worker=two`)
  is now an error naming the line instead of quietly running one copy.
- Atomic file writes (ENV files, worker configs, plugin records and the
  rest) opened their temp file `.<name>.tmp-<pid>` with create and
  truncate, so a symlink planted at that name was followed and the write
  landed on its target, and two threads writing the same file shared one
  temp file (one rename then failed). The temp file is now created
  exclusively with `O_NOFOLLOW` under a name unique to each call, a taken
  name is skipped, and the temp file is removed when the rename fails.
- Two plugin installs at once (the CLI and the supervisor's install route)
  could each rewrite `~/.riku/plugins/.bundled` from the copy they read,
  dropping one plugin's entry, so `riku init` found no record for that
  plugin and never refreshed it. The update now holds
  an exclusive lock on `~/.riku/plugins/.bundled.lock` from read to write.
- `scripts/install.sh` printed the old `-----> ` and ` !     ` lines and
  `error: ...`. It now uses the rail: `┌  riku install  <version>`, the
  `Download`, `Checksum` and `Install` steps, `▲` warnings, `■` errors,
  `└` and the next command as a summary block. Colors only on a terminal
  and not with `NO_COLOR`. Arguments, env vars and install steps are
  unchanged.
- The first push to a repo named without `.git` printed
  `│  Linked <repos>/<app>.git to <repos>/<app>` above the deploy intro.
  That link is internal and is now only logged at debug level.
- `riku restart <app> <name>` and `riku agent restart <app> <name>` read
  `<name>` only as a container service, so on a Procfile app they always
  failed. For a Procfile app it is now a process kind (`web`, `worker`,
  ...) and only that kind's workers restart; a kind the app does not run
  is refused with the list of kinds it runs. `riku stop` still refuses a
  name for a Procfile app.
- The dashboard's restart button for one worker did nothing: it replaced
  the enabled symlink, but the supervisor compares the mtime of the file
  the link points at, which did not change. It now restarts the worker the
  way `riku restart` does (the config's mtime advances, the supervisor gets
  a SIGHUP). Restarting a worker that is not enabled is refused.
- Every `riku init` restarted Caddy, which dropped every site for a moment
  even with nothing to change. Caddy is now restarted only to move its admin
  endpoint onto the socket (first run, or a changed drop-in), reloaded when
  only the Caddyfile changed, and left running otherwise. Every such restart
  runs `systemctl daemon-reload` first, so an init rerun after a failed
  reload does not restart Caddy against the old unit.
- `sudo riku init` on an upgrade left the old supervisor running: it ran
  `systemctl start`, which does nothing for a running service. A running
  supervisor is now restarted when it runs another binary than the
  installed `/usr/local/bin/riku` (compared through `/proc/<pid>/exe`, by
  inode and then by content), so the new binary takes over and its workers
  restart with it; the `Service` step says `restarted (new binary)`.
  Re-running `riku init` without an upgrade leaves it running (`running`)
  and restarts no app. A supervisor a deploy started outside systemd on
  an older binary held the pid file lock, so the service's own supervisor
  failed to start in a loop while init said `started`. Init now stops it
  first, as the deploy user, and prints a `Supervisor` step saying so.
- `supervisor.pid` was read with a plain open, also by root (`riku
  doctor`), so a link in the deploy user's tree made root read another
  file and a FIFO hung it. Every reader now opens it without following
  links or blocking, and ignores anything but a regular file the reader
  owns.
- A plain (not root) `riku init` on a host where root already installed
  riku built a second install for the caller: its own `~/.riku`, a user
  unit running a second supervisor, an ssh key and a forced command in
  the caller's `authorized_keys`. It now refuses before changing anything
  when `/etc/systemd/system/riku.service` exists or the deploy account
  (`RIKU_USER`, default `riku`) is another account. The refusal names the
  blocker it found and both ways out: `sudo riku init` to update the system
  install, or, for a user only install, removing a leftover
  `/etc/systemd/system/riku.service` (unit) or setting `RIKU_USER` to
  another deploy user name (account). Single-user mode on a host without a
  system install is unchanged.
- A failed push printed the failure twice: once from the hook as
  `remote: ■ ...`, then again without the `remote:` prefix and out of
  order (`■  The push was received, but the deploy failed: ...`). The
  second line is gone; `git push` still exits non-zero.
- `riku init` output: ssh-keygen runs quietly, so its randomart no longer
  breaks the rail, and the new key is one `SSH key` step; the key prompts
  sit on the rail; `Prerequisites` lists git and each router found (or
  `no router`); the root steps read `Label  detail` (`Sockets`,
  `Shared files`, `Router files`, `Caddyfile`, `Caddy`, `Router helper`,
  `Nginx include`, `Nginx sockets`, `Old binary`) instead of sentences.
- The bundled python and node plugins printed their notices with a
  `-----> ` prefix, which showed as `│  -----> ...` inside the deploy rail.
  The prefix is gone.
- On a server with no public address (no `routing.server_ip`), the push
  summary of a port or path mode app showed
  `http://<this server's address>:8100`. It now shows the address the
  server was detected to use, which may be private
  (`http://10.0.0.5:8100`), and keeps the placeholder only when none
  is found.
- `riku restart --hot` on a Procfile app only rewrote the worker configs
  through their `workers-enabled` symlinks and sent no SIGHUP. A write
  through a symlink lands in `workers-available`, outside the watched
  directory, so the supervisor could miss it. Restart now also sends the
  supervisor a SIGHUP.

- A failed deploy left the app checkout at the commit that failed, while
  the old processes kept running the previous build. The checkout now goes
  back to the last recorded release. A failed first deploy leaves it alone.

### Removed

- Breaking: bare repos kept outside `~/.riku/repos/`. A push no longer
  links `~/<app>.git` into `repos/`, `riku deploy` run inside a bare repo
  no longer extracts it or installs a hook there, and `riku git-hook`
  refuses a repo path outside `repos/`. Pushes to `riku@host:<app>` are
  unchanged. The linking was broken anyway: it named `<app>.git.git` for
  a push to `<app>.git`, and linked `repos/<app>.git` while git wrote to
  `repos/<app>`.
- `riku_util::echo` (`display::echo`, which picked a rail line by color
  name and stripped a `-----> ` prefix) and the display aliases `info`,
  `success`, `note`, `section`, `kv` and `blank`. Every caller now names
  the rail function it always printed through, so no user visible line
  changed and nothing moved between stdout and stderr.
- Breaking: `workers.auto_restart` / `RIKU_AUTO_RESTART`. Every deploy
  already ran the new build with the flag off; it only kept non-web
  workers from being stopped first, and kept a process kind removed from
  the Procfile running until `riku stop`. Deploys now always stop such a
  kind. `workers.auto_restart` in riku.toml is an unknown key, and
  `RIKU_AUTO_RESTART` in an app ENV is only an env var for the app.
- Breaking: riku keeps no backward compatibility. Old env key names
  (`NGINX_SERVER_NAME`, `NODE_VERSION`, `BIND_ADDRESS` and the rest of the
  pre `RIKU_` names) get no hint at deploy or in `riku doctor`. The
  nginx keys the route never supported (`RIKU_NGINX_CACHE_*`,
  `RIKU_NGINX_CSP`, `RIKU_NGINX_CATCH_ALL`, `RIKU_NGINX_INCLUDE_FILE`,
  `RIKU_NGINX_CLOUDFLARE_ACL`, the listen address keys, `RIKU_DISABLE_IPV6`)
  no longer fail a deploy; they are plain env vars. A deploy no longer
  deletes `RIKU_UPSTREAM_PORT`, `UWSGI_SOCKET` or `RIKU_NGINX_EXTERNAL_PORT`
  from an app ENV, the `UWSGI_*` "deprecated" warnings are gone, and a
  plugin manifest with `events.mode = "gate"` gets the same refusal as any
  other mode that is not `observe`. `RIKU_NGINX_SOCKET` still fails a
  deploy.
- Breaking: `riku doctor --fix`. Doctor only reports now. The fix mode
  redeployed apps missing a site file, moved the `ROUTER` and
  `CONTAINER_ENGINE` files and the riku keys in app ENV files into
  settings, rewrote stale forced commands and hooks, and added `[routing]`;
  there is nothing left for it to migrate. The doctor checks for the old
  files and for renamed or riku keys in app ENV files are gone with it.
- Breaking: riku settings in an app's ENV file. riku reads its per app
  settings only from `riku.toml` and the server override (`riku
  settings`). A settings key such as `RIKU_DOMAINS`, `RIKU_HTTPS_ONLY` or
  `RIKU_MAX_MEMORY_MB` written into ENV by hand is ignored without a
  warning, and stays out of `LIVE_ENV`. Before, it sat between the two
  `riku.toml` files and a deploy warned about it. A runtime version key
  (`RIKU_NODE_VERSION` and the like) in ENV no longer picks the version:
  the runtime plugin gets its `RIKU_<NAME>_VERSION` only from `[runtime]
  version`, which also wins over the ENV line in the app's env. The ENV
  line stays an env var for the app. Every other ENV line is unchanged.
- Breaking: the `~/.riku/ROUTER` and `~/.riku/CONTAINER_ENGINE` files.
  The router and the engine come only from `[router] name` and
  `[engine] program` in settings.toml; a leftover file is not read. Engine
  errors now name `engine.program` instead of `CONTAINER_ENGINE`. The
  unused `RIKU_NGINX_SITES_ENABLED` override is gone too.
- Breaking: the legacy routing mode. A settings.toml without `[routing]`
  now means the defaults (no fallback domain, shared port 8080, ports
  8100-8199), so an app without a domain is in port mode there, and
  `routing.mode` and `routing.port` work. It used to route every app as
  before routing modes existed, under nginx with a made up
  `<app>.example.com` name. An nginx uWSGI or static site with no domain
  and no fallback domain now fails its deploy, naming `routing.domains`,
  instead of getting that name. `riku init` adds `[routing]` on every run
  where it is missing, and `riku doctor` prints an ok `routing` line
  saying which applies instead of warning about the missing section.
- `riku init` no longer cleans up after older installs: it does not move
  deploy writable files out of `/etc/nginx/sites-enabled` and
  `/etc/nginx/conf.d`, does not delete foreign entries in
  `/etc/riku/caddy`, does not remove `~/.local/bin/riku`, and does not
  disable the old `riku-nginx.path` watcher units. The router directories
  are kept root owned on every init and checked by the router helper
  instead (see Added).
- The `tests/stress/container` image and its scripts. It no longer built
  against the current layout. The demo image in `tests/demo` now runs the
  root `riku init --no-systemd`, starts the router helper, nginx and the
  supervisor itself, authorizes bootstrap keys through `--ssh-key`, and no
  longer includes `~/.riku/nginx` from its nginx site.
- Breaking: worker configs written before limits and the sandbox were
  split. cgroup limits kept beside `root_dir` in `[options.isolation]`
  are ignored; only `[options.limits]` sets them. Removing an app's
  workers deletes only its `.toml` worker configs; a leftover `.ini` file
  (never run by the supervisor) stays where it is.
- Breaking: `riku agent --json`. Agent output is always JSON, and the flag
  is now an unknown option: a forced command that carries it fails to
  parse, and a client request with it is refused with
  `INVALID_PARAMETERS`. Drop `--json` from agent keys in
  `authorized_keys`.
- Breaking: a bundled plugin with no sha256 record in
  `~/.riku/plugins/.bundled` counts as changed by you. `riku init` leaves
  it alone with the same warning as an edited copy, naming `riku plugins
  install <name>`, instead of its own list.
- Breaking: the route riku sends the router helper always carries
  `open_port` (`null` when unset), so a router helper from before port
  mode refuses every route. Run `sudo riku init` after installing a new
  binary so the helper matches.
- The docs no longer claim compatibility with Piku: the Piku migration
  steps, the shared layout and plugin claims and the Piku comparisons are
  gone. The example apps no longer carry Piku names (the Django example's
  package is `djangoapp`).
- The `riku_supervisor::health::auth::constant_time_eq` re-export; callers
  use `riku_util::secure::constant_time_eq`. The docs drop their old
  version notes: the resource limits "Migration from Older Versions"
  section, the `ROUTER` file fallback PLUGIN_PROTOCOL.md still described,
  and the "legacy" label on name-based hooks, single-file plugins and
  manifestless runtime plugins, which all stay supported.

## [0.1.4-rc.3] - 2026-11-11

Release candidate, published as a GitHub prerelease. Install it with
`curl -fsSL https://raw.githubusercontent.com/dreygur/riku/main/scripts/install.sh | sudo RIKU_VERSION=v0.1.4-rc.3 sh`.

### Changed

- All riku and rk output uses one format, a rail like `npx skills add`:
  an intro, one line per finished step, warnings and errors on the rail,
  an outro and a summary of what to run next. Color only on a terminal and
  never with `NO_COLOR`; `git push` output and pipes get the same
  characters without escapes. Tables (`apps`, `ps`, `stats`), `logs` and
  agent JSON are unchanged.
- `git push` shows the app and commit, one step per deploy phase with its
  duration, build output under the rail, and a summary with the URL and
  workers. A failed deploy names the failed phase, repeats the last 15
  lines of build output and says how to retry.
- `riku init` checks prerequisites first, reports the tree, git hook and
  branch as one step, drops the step numbers and ends with a summary. The
  `sudo riku init` output reads as one sequence.
- `riku config get|show|live` and `riku settings get|show` print raw
  values, so `$(riku config get app KEY)` works in scripts.
- Structured logs go to stderr at WARN level, except for the supervisor,
  router helper and dashboard (INFO). `RUST_LOG` still overrides.

### Fixed

- A failed deploy could make `git push` report success: when the pusher's
  connection dropped, or when a build wrote non-ASCII stderr over 4 KiB,
  the git hook panicked before it recorded the failure.
- One line of build output that was not UTF-8 stopped the output reader,
  which killed the build with SIGPIPE and lost the rest of its output.
- A `release` or `preflight` command that left a background child holding
  its output blocked the deploy and its lock until that child exited.
- `riku config get` on an app with no config printed a notice on stdout,
  which `$(riku config get app KEY)` captured as the value. It goes to
  stderr.
- `riku agent deploy ..` passed the app check and ended the process with no
  JSON answer. It now answers `APP_NOT_FOUND`.
- The no-domain hint named `config set <app> RIKU_DOMAINS=...`, which riku
  refuses; it now names `rk settings set <app> routing.domains=<domain>`.
- `riku config set` printed every value it set (`Setting API_KEY=...`),
  including secrets, and printed it even when an agent request stopped at
  the confirmation step. It now prints only the key names, after the
  write. `riku settings set` does the same.
- A failing Procfile `preflight` or `release` command exited the whole
  process: the push then exited 0 because the hook died before recording
  the failure, and a redeploy from the dashboard stopped the dashboard.
- A push recorded no release (the post-receive hook's `GIT_DIR` broke the
  commit lookup), so `riku rollback` without `--to` had nothing to go
  back to.
- `git push` output carried raw color escape codes from log lines.

## [0.1.4-rc.2] - 2026-11-11

Release candidate, published as a GitHub prerelease. Install it with
`curl -fsSL https://raw.githubusercontent.com/dreygur/riku/main/scripts/install.sh | sudo RIKU_VERSION=v0.1.4-rc.2 sh`.

### Breaking

- `riku config set` takes each argument as one `KEY=VALUE` pair. A value
  may now hold spaces (`riku config set shop "MSG=hello world"`), but one
  quoted argument holding two pairs (`"A=1 B=2"`) now sets `A` to `1 B=2`.
- `riku agent run` needs the production scope and a confirm token for every
  call. It runs as the riku user, so a staging key with `run` could do
  anything riku can.
- A readonly agent sees secret-looking config values, and values that
  reference another variable, as `***`.
- An agent call whose response carries an error exits 1 instead of 0.

### Added

- Agent keys work over ssh: with a forced command such as
  `riku agent --scope staging --agent-id cursor`, the agent sends only the
  command (`ssh riku@host ps myapp`). A request that sets `--scope`,
  `--agent-id` or any other option is refused.
- `riku agent run`, `config:set` and `config:unset`. Changing a key whose
  name looks secret needs a confirm token bound to the exact request.
- `skills/riku/SKILL.md`: a skill that teaches AI agents the riku commands.

### Fixed

- `riku agent deploy myapp` failed to parse; agent arguments needed `--`.
- `riku agent logs` returned the oldest 100 lines of each log, and read the
  whole file into memory. It now streams the newest 100.
- `riku agent deploy` and `restart` printed progress on stdout ahead of the
  JSON, so the response could not be parsed.
- The agent help, schema and docs described flags and commands that do not
  exist (`riku --json`, `--lines`, `job-status`).

### Removed

- The root `ROADMAP.md` and `API.md`, which were out of date; see
  `docs/superpowers/ROADMAP.md` and `docs/CODEMAP.md`.

## [0.1.4-rc.1] - 2026-11-11

Release candidate, published as a GitHub prerelease, so the installer's
default (`latest`) does not pick it. It proves the new release workflow
(eight Linux targets, glibc 2.31 floor). Install it with
`curl -fsSL https://raw.githubusercontent.com/dreygur/riku/main/scripts/install.sh | sudo RIKU_VERSION=v0.1.4-rc.1 sh`.

### Breaking

- The node plugin now honours `RIKU_NODE_VERSION` (riku.toml `[runtime]
  version`): the build fails when the server's node does not match. Before,
  the setting did nothing, so an app that sets a version the server does not
  have (`20` on a server with node 22) stops deploying. Fix the setting or
  install that node. `18.17.0-nightly` style values are no longer accepted.
- Event subscribers can no longer use `mode = "gate"`. It never vetoed
  anything (it ran as `observe`), and now a manifest that sets it is
  refused on install with a message. Remove the line, and to block a deploy
  use a `riku-pre-deploy` hook that exits non-zero.

### Removed

- Plugin filters (`[filters]` manifest block, `on_filter` verb, `FilterBus`).
  No filter point shipped in core.
- Plugin UI panels (`[ui]` manifest block, `ui_panel` verb, the
  `/api/plugins/:name/ui` route and the Next.js `/plugins/[name]` page).
  The plugin list page stays.
- Event gate mode (`SubscribeMode::Gate`), see Breaking above.
- The supervisor's `GET /plugins` route that listed the server's client
  plugins directory. Client plugins are a laptop feature and still work.

### Added

- Release builds for armv6 (Pi 1, Zero, Zero W) and static musl builds for
  every Linux CPU (`riku-linux-arm64-musl.tar.gz` and so on).
- The installer handles `armv6l`, a 64 bit kernel with a 32 bit userland
  (installs armv7), and hosts without glibc 2.31 (installs musl).
  `RIKU_LIBC=gnu|musl` overrides the choice (`| sudo RIKU_LIBC=musl sh`).
- `riku certs set|show|unset <app>`: serve your own certificate
  (`cat fullchain.pem key.pem | rk certs set myapp`) on nginx and Caddy.
  riku never issues, renews or deletes it; `riku doctor` warns 14 days
  before it ends. See docs/docs/certificates.md.

### Fixed

- Linux release binaries needed glibc 2.39, because they were built on
  Ubuntu 24.04, and did not start on Debian 12, Raspberry Pi OS bookworm or
  Ubuntu 22.04. They now need glibc 2.31 or newer.
- `riku install-plugins java|clojure` fetches the plugin built for riku's
  own target. Before, every 32 bit ARM riku fetched the armv7 build.
- A multi domain app got a Let's Encrypt certificate for its first domain
  only; the others got a name error. One certificate now names every domain.
- An app whose acme.sh certificate is not due yet got a self-signed one on
  a re-issue (acme.sh skips with exit 2); the held certificate is installed.
- `riku doctor --fix` rebuilt path mode apps, and Caddy apps with no domain
  or port, on every run.

## [0.1.3] - 2026-11-10

### Upgrade steps

Install the new binary, run `sudo riku init` again (it adds the new
`[routing]` section and restarts the router helper), then run
`riku doctor --fix` as the deploy user. Doctor moves the `ROUTER` and
`CONTAINER_ENGINE` files into `settings.toml`, moves each app's riku keys
from its ENV into a server override, and adds `[routing]` when init did not.
A server that skips this keeps routing exactly as 0.1.2 did. Downgrading
after `riku doctor --fix` is not supported.

### Security

- `riku agent stop --confirm` ignored the token, and `riku agent destroy`
  wrote a guessable token to `/tmp`. Both now use a random token kept in the
  private agent state dir, bound to one action and app, expiring after five
  minutes and used once.
- The dashboard needs the token to read an app's env.
- A push deploys only from the app's default branch.
- riku never starts the supervisor through a `PATH` lookup.

### Config files

- `riku.toml`, optional and committed in the app repo, holds the app's riku
  settings (`routing.domains`, `runtime.name`, `workers.timeout`, ...) and
  may replace the Procfile with `[processes]` and `[cron]`. Server only keys
  are refused in the repo file; errors name the file, line and key.
- `riku settings show|get|set|unset` edits a per app server override.
  `riku config set` keeps writing only the app's own env.
- `settings.toml` holds the server settings: `[router]`, `[engine]` and the
  new `[routing]`.
- An ENV line without `=` now stops deploys for that app instead of being
  skipped; `riku doctor` flags such files.

### First run

- The node, python, ruby, go and rust runtime plugins ship inside the riku
  binary; java and clojure are downloaded from this release and checked
  against their `.sha256`. `riku plugins install <runtime>` installs one by
  name, and a push for an app without its plugin names the command to run.
- `riku init` picks the router that is installed and asks when both nginx
  and Caddy are.
- `rk server add <name> user@host --admin you@host` installs your ssh key on
  the server and adds the `riku` git remote in the current repo.
- Python apps build with uv and Node apps with nub when installed, with pip
  and npm as fallbacks; a failed install stops the build.

### App URLs

Every app gets a URL on its first push; see the App URLs page.

- An app with no domain gets a fallback name such as
  `myapp.203.0.113.10.sslip.io`, from `[routing] fallback_domain` and the
  public IPv4 address init detects. On nginx it gets a certificate when one
  can be issued and stays on plain HTTP otherwise; never self-signed.
- `routing.mode = "port"` serves the app on a port of its own, picked from
  `port_range` or set with `routing.port`. Ports below 1024, the Caddy admin
  port, the shared port, another app's port and any port in use are refused.
- `routing.mode = "path"` serves the app at `/<app>/` on the shared port.
- The push lists every URL, the port to open in the firewall, or why there
  is no URL.
- `RIKU_NGINX_EXTERNAL_PORT` is no longer written; it is dropped from ENV
  files.

### Fixes

- The first deploy of an `https_only` domain on nginx always got a
  self-signed certificate: the certificate was requested before any site
  served the ACME challenge.
- The python plugin now honours `RIKU_PYTHON_VERSION` (riku.toml `[runtime]
  version`). The node plugin still ignores `RIKU_NODE_VERSION`.
- Old ENV keys whose feature is gone (the nginx cache keys, catch all, CSP,
  include file, listen addresses, `DISABLE_IPV6`) and keys riku never read
  (`ACME_EMAIL`, `ACME_ROOT_CA`, `PYTHON_PACKAGE_MANAGER` and their `RIKU_`
  names) are reported as ones to remove, not to rename.
- The agent JSON commands answer `APP_NOT_FOUND` for a missing app instead
  of printing CLI help and exiting; `agent run` and `config:set` answer
  `NOT_IMPLEMENTED` instead of reporting success.
- `riku config set` and `riku run` exit non-zero when they fail.
- Plugin downloads are capped in size, and two writes of one plugin no
  longer race.

## [0.1.2] - 2026-11-07

Version numbers restart here; the older 2.x and 3.0.0 entries below are kept as history.

- Removed `riku container` (build, export, deploy-remote, deploy-archive, check-remote), its supervisor route `POST /control/apps/:app/container/export` and the unused `riku-sync` crate. Build images off the server by pushing them to a registry and naming them with `image:` in compose; see [Build images off the server](docs/docs/container-images.md).

- Router helper and a smaller core route. `riku` now lives at the root owned `/usr/local/bin/riku`, and `scripts/install.sh` needs root for it (`| sudo sh`; `rk` is unchanged). `sudo riku init` starts `riku-router-helper.service`, which listens on `/run/riku-router.sock` and writes the nginx and Caddy sites (`/etc/riku/nginx`, `/etc/riku/caddy`) and certificates (`/etc/riku/certs`) as root, so the deploy user writes no router config. acme.sh renewals call the new `riku router-renew <app>`. Sites listen on IPv6 when the host has it, and WebSocket upgrades are proxied by default. A deploy that finds a removed key in the app's ENV fails and names it: `RIKU_NGINX_CLOUDFLARE_ACL`, `RIKU_NGINX_CACHE_PATH`, `RIKU_NGINX_CACHE_PREFIXES`, `RIKU_NGINX_CACHE_SIZE`, `RIKU_NGINX_CACHE_TIME`, `RIKU_NGINX_CACHE_EXPIRY`, `RIKU_NGINX_CACHE_REDIRECTS`, `RIKU_NGINX_CACHE_ANY`, `RIKU_NGINX_CACHE_CONTROL`, `RIKU_NGINX_CATCH_ALL`, `RIKU_NGINX_CSP`, `RIKU_NGINX_INCLUDE_FILE`, `RIKU_NGINX_IPV4_ADDRESS`, `RIKU_NGINX_IPV6_ADDRESS`, `RIKU_DISABLE_IPV6` and `RIKU_NGINX_SOCKET`. The `nginx.include_content` filter point is gone with the include file. To upgrade a host, install the new binary, run `sudo riku init` again, run `riku doctor --fix` as the deploy user to redeploy apps and rewrite stale keys and hooks, then `sudo systemctl restart riku`.

- Removed `riku-plugin-container`: riku runs container apps itself, so `riku install-plugins container` and the plugin `pull-service` path for `RIKU_WATCH_SERVICES` are gone.
- Container names changed to `<app>.<service>.<n>` and volume names to `<app>.<key>`, and compose service and volume names may not contain `.`; redeploy container apps. Data in volumes under the old `<project>_<key>` names is not reused, and the compose `name` key and `COMPOSE_PROJECT_NAME` no longer affect any name.
- The browser dashboard's login backs off per client: the fifth failed password locks that client out for 30 s, doubling with each further failure up to 15 min, and a success clears it. The client is the last `X-Forwarded-For` entry, so keep the dashboard bound to loopback behind riku's router.
- Dashboard logout now signs out every session, and sessions last 12 hours instead of 7 days. Restarting the dashboard also signs everyone out.
- `RIKU_NGINX_INCLUDE_FILE` snippets are refused when a value is above its cap: `client_max_body_size` 1g (and not 0), every `*_timeout` 3600s, `proxy_buffer_size` 1m, `proxy_buffers` 64 of 1m, `proxy_busy_buffers_size` 2m, `gzip_comp_level` 1 to 9, at most 32 `add_header` lines of 4 KiB each. Sizes and times must be a number with an optional nginx unit; compound times such as `1m30s` are refused.
- Scaling a worker kind down now removes its surplus copies even with `RIKU_AUTO_RESTART=false`; the flag only decides whether the kept copies restart.
- Removed `riku update` (and `rk update`). It never updated anything; rerun the installer to upgrade.
- `RIKU_NGINX_STATIC_PATHS` now works for every nginx site: the alias locations and the ACME challenge location come from one shared template, so plain HTTP web apps, wsgi apps and `RIKU_NGINX_STATIC` sites get them too. The HTTPS only redirect now sits in `location /`, so the challenge is answered on plain HTTP.
- A deploy with no web facing Procfile kind, and every container app deploy, removes `RIKU_NGINX_PORTMAP`, `RIKU_NGINX_EXTERNAL_PORT` and `RIKU_NGINX_WSGI` from the app's ENV, so an app that dropped its `web:` line is served by the static or default template instead of a stale port map.
- Every deploy sets the app's ENV file to `0600` and its env directory to `0700`, container apps included.
- `riku logs <app> <service>` knows the app's Procfile kinds and compose services, and a known service with no output yet prints a note instead of "unknown service".
- `riku stop` on a Procfile app also removes its `workers-available` configs and the uWSGI sockets riku made for its copies.
- `sudo riku init` adds a `listen 80 default_server; return 444;` server to the riku nginx include when `nginx -T` shows no other port 80 default server, so an unknown Host is no longer answered by another app's site.
- `riku ps` RESTARTS counts a container restart as soon as the replacement runs, matching the supervisor's `restart=` log line.
- The supervisor runs its `docker events` child only while riku containers exist.

### Upgrade Notes: Worker and Socket File Names

- Worker configs, process ids and uWSGI copy sockets are now named
  `<app>@<kind>.<n>.toml`, `<app>@<kind>.<n>` and `<app>@<n>.sock`, so two
  apps can no longer share a file name; redeploy every app after upgrading.
  App names ending in `.git` are refused.
- uWSGI sockets moved from `~/.riku/nginx` to `/run/riku-sockets` (mode
  `2750`, group `riku-sockets`), and are `0660`. `sudo riku init` creates
  the group with the deploy user and the nginx worker user in it, the
  directory, and `/etc/tmpfiles.d/riku.conf` to recreate it at boot. nginx
  gets no access to the deploy user's home. Run `sudo riku init`, then
  redeploy wsgi, jwsgi, rwsgi and php apps; old sockets in `~/.riku/nginx`
  can be deleted.
- Caddy site files moved from `~/.riku/caddy` to `/etc/riku/caddy` (owned
  by the deploy user, group `caddy`, mode `2750`), and the Caddyfile imports
  `/etc/riku/caddy/*.caddy`. `sudo riku init` no longer adds `caddy` to the
  deploy user's group or opens the deploy home and `~/.riku` to that group.
  On a host set up before this, run `sudo riku init`, delete the old
  `import .../.riku/caddy/*.caddy` line from `/etc/caddy/Caddyfile`, take
  `caddy` out of the deploy group (`sudo gpasswd -d caddy riku`), run
  `chmod g-x ~ ~/.riku` as the deploy user, restart Caddy and redeploy each
  app.
- nginx no longer serves files from the deploy home. The ACME http-01
  webroot moved from `~/.riku/acme` to `/var/lib/riku/acme`, and acme.sh
  now runs with umask `027` so its challenge files are group readable. A
  deploy copies the `RIKU_NGINX_STATIC` document root and each
  `RIKU_NGINX_STATIC_PATHS` source into `/var/lib/riku/static/<app>`
  (swapped in through one rename, removed on destroy), and nginx's `root`
  and `alias` point there. Both directories are owned by the deploy user,
  group `riku-sockets`, mode `2750`, under a root-owned `0755`
  `/var/lib/riku`, and are in the unit's `ReadWritePaths`. Sources must
  resolve inside the app checkout, symlinks included, or the deploy fails;
  an absolute `RIKU_NGINX_DOCUMENT_ROOT` outside it is refused. Run
  `sudo riku init` and redeploy static apps. `~/.riku/acme` now only holds
  the per app links to acme.sh certificate directories. In `RikuPaths`,
  `acme_root` is now the webroot, the acme.sh install is `acme_sh_root`, and
  `acme_www` became `acme_cert_links`.
- Worker configs, `ENV` and `LIVE_ENV` files are written `0600`, app env
  directories `0700`, and an app's TLS key `0600`. A deploy rewrites the
  worker configs and `LIVE_ENV` and tightens the env directory; an existing
  `ENV` file stays as it is until riku next writes it.

### Router Plugin Protocol 2

The `configure` request sent to a router plugin now carries a `backends` list
(each a TCP host and port, or a unix socket path) and a `protocol` field, in
place of the single `upstream_port`. A router plugin must declare
`[router] protocol = 2` in its manifest. A plugin without that table, or with
another protocol number, is refused before any verb runs. `unconfigure` still
runs for any protocol. A plugin may set `graceful_reload = true` under
`[router]` to say its `reload` keeps connections alive. See
`PLUGIN_PROTOCOL.md` section 6.2.

`RIKU_DOMAINS` now goes through domain validation for plugin routers, as it
already did for Caddy. An invalid value fails a plugin router deploy.

A tcp backend's `host` is the app's `RIKU_BIND_ADDRESS` (default
`127.0.0.1`); a value that is not an IP literal fails the deploy. Caddy keeps
proxying to `127.0.0.1`.

### Upgrade Notes: Routing and nginx

- `RIKU_BIND_ADDRESS` must be an IP literal (`127.0.0.1`, `::1`, `10.0.0.5`)
  for port mapped apps (`RIKU_NGINX_PORTMAP`). `localhost` used to work and
  now fails the deploy.
- A `RIKU_UPSTREAM_PORT` or `PORT` that is set but not a port number now
  fails the deploy, naming the key. This holds for nginx port mapped apps,
  Caddy and router plugins; Caddy and router plugins used to fall back to
  port 8080.
- `RIKU_NGINX_SOCKET` holding whitespace or nginx syntax characters (`;`,
  `{`, `}` and the like) now fails the deploy, for every app type including
  static and wsgi apps.
- nginx sites now proxy through a named `upstream` block. The name is
  `riku_` followed by the lowercase hex of the app name's bytes (`myapp`
  becomes `riku_6d79617070`), so apps whose names differ only in case no
  longer collide. A hand written include that used `proxy_pass
  http://<app>_UPSTREAM` must switch to the new name.
- HTTPS only sites (`RIKU_HTTPS_ONLY`) on nginx never rendered before: the
  template failed and its parts did not pass `nginx -t`. They now render and
  pass, including for port mapped and wsgi apps, and wsgi apps pass a
  `unix:` socket to `uwsgi_pass`.
- After upgrading, run `sudo riku init` and redeploy apps.
- nginx now loads riku's sites through one root-owned file,
  `/etc/nginx/conf.d/riku.conf`, which includes `~/.riku/nginx/*.conf`.
  Riku no longer writes under `/etc/nginx` at deploy time.
- A `.conf` file in `~/.riku/nginx` that is no app's config refuses deploys,
  because the include would load it.
- An `nginx.conf`, `nginx.custom.conf`, `nginx.custom` or `.nginx.conf`
  shipped in the app directory is ignored with a warning, and the generated
  config is used.
- `RIKU_NGINX_INCLUDE_FILE` must name a file that resolves inside the app
  directory. Its text must fit a strict grammar: printable ASCII, space, tab
  and newline only (no CR), no backslash, no `{` or `}`, quotes and `#`
  only at the start of a word, and every statement ended by `;`. Every
  statement must use one of `add_header`, `expires`,
  `client_max_body_size`, `client_body_timeout`, `keepalive_timeout`,
  `proxy_connect_timeout`, `proxy_read_timeout`, `proxy_send_timeout`,
  `proxy_buffering`, `proxy_buffer_size`, `proxy_buffers`,
  `proxy_busy_buffers_size`, `gzip`, `gzip_types`, `gzip_min_length`,
  `gzip_comp_level` or `gzip_vary`. The fallback that passed the value to
  nginx as an `include` path is gone. An existing snippet that breaks these
  rules now fails the deploy, naming the file and the reason.
- Output of `nginx.include_content` filter plugins gets the same check. A
  filter chain that returns invalid text or a value that is not a string
  fails the deploy instead of being passed through.
- The ACME challenge config is written as `acme-challenge.conf.disabled`,
  so the include does not load it.
- Server side HTTPS requests go through the new `riku-http` crate: reqwest
  on rustls with the ring provider. aws-lc is no longer built.

### Container Apps

- An app with a compose file (or a `COMPOSE_FILE`), or a Dockerfile or
  Containerfile at the app root, now deploys as containers on its next push.
  To keep the runtime it used before, set `RIKU_RUNTIME` to that runtime
  (for example `riku config:set myapp RIKU_RUNTIME=node`) before pushing. An
  app that switches from Procfile workers keeps them until its containers
  are healthy and routed.
- Riku runs every compose service as its own containers, `<app>-<service>-<n>`
  on the network `riku-<app>`, without a compose tool. The supervisor adopts
  them on start, restarts exited copies per the compose `restart` policy,
  and writes their output to `~/.riku/logs/<app>/<service>.<n>.log`.
- Deploys, `riku restart` and image watch updates replace copies one at a
  time. The routed service without writable storage overlaps: a new copy
  must be healthy and routed before the old one leaves the router and gets
  its stop signal and grace period. Other services, storage services among
  them, stop first and are down until the new copy is healthy. Router
  reloads are confirmed before an old copy stops.
- Compose services scale through `SCALING` or `riku ps <app> --scale
  <service>=<copies>`, without a rebuild. A service with writable storage,
  or one publishing a port other than the routed HTTP one, stays at one
  copy.
- `riku restart <app> [service]` and `riku stop <app> [service]` act on one
  compose service. Naming a service of a Procfile app is refused.
- A compose port that names a host IP, such as `"127.0.0.1:8080:8080"` or a
  long form entry with `host_ip`, is refused. Ports bind 127.0.0.1 by
  default; the service label `riku.public: "true"` publishes them on all
  interfaces.
- Setting only one of `RIKU_GHCR_USERNAME` and `RIKU_GHCR_TOKEN` now fails
  the deploy. The old container plugin skipped the login in that case.
- A container app's Procfile `release` command now runs in a one-off
  container from the newly built image, with the app's env and on the app's
  network, instead of on the host. It runs after the images are built and
  pulled and before any copy is replaced. A nonzero exit stops the deploy.
- `riku destroy` of a container app stops and removes its containers and
  network and keeps its volumes. It refuses, removing nothing, when the
  container engine does not answer. `riku destroy <app> --force` removes
  riku's files and route anyway and warns that containers may still run.
- `riku logs <app>` follows every `*.log` of the app except `deploy.log`.
  `riku logs <app> <service>` follows that service's `<service>.<n>.log`
  files, and a name with no log files is an error listing the names that
  have them. A service name that is not a plain name, such as `../other` or
  `a*`, is refused.
- The service riku makes for a Dockerfile app now restarts with
  `unless-stopped`: the supervisor starts a crashed copy again, and a copy
  stopped with `riku stop` stays stopped. Before, it was never restarted.
  The supervisor also no longer starts a copy that `riku stop` removed while
  its restart waited for the app's lock.
- A compose file, or a folder on its path, may now be a symlink whose real
  target stays inside the app directory (for example
  `docker-compose.yml -> deploy/prod.yml`). A link that leaves the app is
  refused, naming the path. Bind mount sources, the build context, the
  dockerfile and `env_file` still refuse every symlink.
- Container apps need Docker 23 or newer, or an engine with a compatible
  CLI.

### Dashboard Authentication

The Next.js browser dashboard (`dashboard/`) gets its own login, independent
of the backend's `RIKU_DASHBOARD_TOKEN`: a single shared password, never
stored in plaintext (`RIKU_DASHBOARD_PASSWORD_HASH`, scrypt salt+hash,
generated via `nub run hash-password`), gating every route through a
signed session cookie (`proxy.ts`). Fully bypassed when the hash env
var is unset, so existing local/dev usage is unaffected. After login the
page only follows a same-origin `from` path, so a crafted login link cannot
send the user to another site. The stale `audit:dashboard` script is gone.

### Incident Alerting

The supervisor's crash/restart path now emits plugin lifecycle events:
`app.restarted` on every crash it recovers from, `app.failed` when a crash
exceeds `max_restarts` and the instance is permanently removed instead (the
more urgent of the two: nothing brings it back without manual
intervention). The bundled `plugins/riku-notify` event-subscriber plugin
posts an incident report to a generic webhook, Discord, Slack, and/or
Telegram, each independently configured.

### Plugin System: Versatility Expansion

Closed a set of gaps identified in an audit of the plugin system's
extensibility, all additive and opt-in (no effect on any existing plugin):

- **Subscriber priority**: `[events] priority = N` orders delivery when
  multiple plugins subscribe to the same event (lower runs first).
- **Install/uninstall lifecycle hooks**: `[lifecycle] install`/`uninstall`
  lets any plugin (not just addons) run setup/cleanup on
  `riku plugins install`/`remove`, always best-effort.
- **Per-plugin scratch directory**: every plugin invocation, across every
  seam, now gets `RIKU_PLUGIN_DATA_PATH`
  (`data_root/plugin-data/<plugin-name>/`).
- **Filters**: a new value-transform seam (`[filters]`, verb `on_filter`):
  a plugin receives a value and hands back a (possibly transformed) one,
  chained across multiple filters in priority order. Always degrades to
  passthrough on any failure (timeout, non-zero exit, malformed output),
  a broken filter can only become a no-op. Shipped first use:
  `nginx.include_content`, letting installed plugins augment the generated
  nginx config (wired into all 5 nginx templates) without a full router
  plugin replacing routing entirely.
- **Plugin-to-plugin custom events**: a plugin declaring `[events] emit =
  true` can fire its own event via `riku plugin-emit <name> --data
  '<json>'`. Hard-namespaced to `plugin.custom.*` (anything else, including
  an attempt to spoof a kernel event name, is rejected), with a
  kernel-stamped `source_plugin` field a subscriber can trust.
- **UI panels**: a plugin declaring `[ui] nav_label = "..."` gets a nav
  entry and its own page in the Next.js dashboard (`ui_panel` verb).
  Structured JSON only: never HTML/JS, so a plugin can extend the
  dashboard's UI without being able to inject markup into it.

Every item above shipped with real end-to-end tests against actual
installed plugin bundles and real dispatch code (no mocks). See
`PLUGIN_PROTOCOL.md` for the full updated contract.

### One-Line Installer, `riku quickstart`, and First-Deploy Output

Phase 0 of the adoption funnel (`41bb349`, 2026-06-24): `scripts/install.sh`
(`curl | sh`) detects OS/arch, downloads and checksum-verifies the
matching release binary, and installs it, printing the
`riku init`/`quickstart` next steps. `riku quickstart` scaffolds a
runnable, dependency-free sample app (python or node), git-inits it, and
prints the exact `git remote add`/`git push` lines needed to deploy.
`git push` now ends with a prominent `<app> deployed!` plus the live URL
(from `NGINX_SERVER_NAME`), or a hint to add a domain if none is set.

### Fixed

- Corrected several stale documentation claims found in the course of this
  work: the dashboard was documented as "read-only" (it can deploy,
  restart, and manage addons, never was read-only); the router plugin
  seam was documented as "planned" (it has been shipped for some time,
  as a host-level singleton); `dashboard/README.md` described a
  CSRF/Origin-check mechanism that didn't exist in the actual code.
- Bumped `crossbeam-epoch` to clear RUSTSEC-2026-0204.
- Worker config files are attributed to an app by the `[worker] app` field
  they record, not by an `{app}-*` file name prefix. `riku destroy shop`
  and `riku stop shop` no longer delete the worker configs of an app named
  `shop-api`, and `ps`, `apps`, `info`, `stats`, hot reload and cron jobs
  no longer count or read them as `shop`'s.

### Changed

- `crates/riku-supervisor/src/config/mod.rs`: collapsed 12 repeated
  `env.get(key).and_then(|v| v.parse().ok()).unwrap_or_else(default)`
  blocks into `parse_env_or!`/`parse_env_opt!` macros.
  `crates/riku-util/src/resource_limits/mod.rs`: similarly deduplicated
  via a small `env_u64()` helper.
- A `RikuPaths::from_dirs(tmp.path().join(".riku"), tmp.path())` test
  constructor, hand-copied into 12+ test modules across the workspace, is
  now a single shared `RikuPaths::for_tests()`.

## [3.0.0] - 2026-04-09

### Plugin-Based Runtime System

This release removes all hardcoded runtime logic from the core binary. Runtime
detection and building is now fully delegated to external plugins, making the binary
significantly lighter and allowing any language to be supported without a recompile.

**Binary size impact:** ~3,500 lines of runtime-specific code deleted from the core.
All 263 unit tests and 191 integration tests continue to pass.

### Breaking Changes

- **Runtime plugins must be installed separately.** Run `riku install-plugins` after
  upgrading to download the bundled plugins (node, python, ruby, go, rust-lang, java,
  clojure, container) to `~/.riku/plugins/`. Without plugins, deploys will fail with a
  clear error message.
- **`RUNTIME=<name>` ENV var** now pins which plugin handles an app, replacing the old
  implicit priority system. Example: `riku config set myapp RUNTIME=node`.

### Added

- `src/plugins/runtime.rs`: plugin discovery, detection, build dispatch, env and start command extraction
- `plugins/node`: bundled Node.js shell script plugin (detects `package.json`)
- `plugins/python`: bundled Python shell script plugin (detects `requirements.txt`, `pyproject.toml`)
- `plugins/ruby`: bundled Ruby shell script plugin (detects `Gemfile`)
- `plugins/go`: bundled Go shell script plugin (detects `go.mod`, `Godeps`, `.go` files)
- `plugins/rust-lang`: bundled Rust shell script plugin (detects `Cargo.toml` + `rust-toolchain.toml`)
- `crates/riku-plugin-java`: Rust binary plugin for Java (Maven/Gradle)
- `crates/riku-plugin-clojure`: Rust binary plugin for Clojure (Lein/deps.edn)
- `crates/riku-plugin-container`: Rust binary plugin for containers (Docker/Podman, auto-detected)
- `riku install-plugins` CLI command: downloads bundled plugins from GitHub
- `riku install-plugins --plugins <list>`: install specific plugins only
- Cargo workspace: root package + `crates/riku-plugin-*` sub-crates

### Changed

- `src/deploy/mod.rs`: replaced runtime dispatch with plugin-based orchestration
- `src/deploy/workers.rs`: `create_workers_generic` now accepts `start_cmd: Option<&str>` for plugin-provided fallback command
- `src/plugins/executor.rs`: `plugin_timeout` and `wait_with_timeout` made `pub(crate)` for use by runtime.rs
- Integration tests: all full-deploy tests now use lightweight mock plugins; no npm/pip/bundler required on the test host

### Removed

All 16 hardcoded runtime files from `src/deploy/`:
`python.rs`, `python_workers.rs`, `node.rs`, `node_workers.rs`, `ruby.rs`, `go.rs`,
`rust.rs`, `java.rs`, `clojure.rs`, `container.rs`, `container_workers.rs`,
`container_export.rs`, `identity.rs`, `runtime.rs`, `runtime_tests.rs`, `macros.rs`

---

## [2.2.0] - 2026-02-26

### Production Hardening Refactor

This release closes the remaining gaps between the self-audit findings and a
production-ready state. All 214 tests continue to pass; `cargo clippy -D warnings`
is clean with zero warnings in production code.

### Breaking Changes

- **`PIKU_AUTO_RESTART` renamed to `RIKU_AUTO_RESTART`**: update your `ENV` files.
  The old variable name was a residual from the Python Piku port and has now been
  fully removed. All runtimes (Python, Node, Ruby, Go, Java, Clojure, Rust,
  Container, Identity) and all documentation now use the correct `RIKU_AUTO_RESTART`.

### Security Fixes

- **`cargo audit --deny warnings` now blocks releases**, CI will fail on any known
  CVE in the dependency tree instead of silently reporting it (`ci.yml`).
- **Nginx security headers hardened**: `nginx_static.conf.tera` and
  `nginx_portmap.conf.tera` now include `Referrer-Policy` and `Permissions-Policy`
  headers (the HTTPS-only template already had `HSTS`; `nginx_common.conf.tera`
  already had the full set).
- **Systemd `ReadWritePaths` tilde expansion fixed**: `setup.rs` now writes the
  absolute path to `~/.riku` (resolved at runtime) instead of the literal `~/.riku`
  string, which is not expanded by systemd on all distributions.
- **Predictable `/tmp` test path removed**: `tests/deploy-smoke/test-all.sh` now uses
  `mktemp -d` instead of the PID-based `/tmp/riku-test-$$` path that was vulnerable
  to symlink attacks.

### Dependency Upgrades

- **`reqwest` upgraded from v0.11 to v0.12**: v0.11 is in maintenance-only mode;
  v0.12 brings `hyper` 1.x, `http` 1.x, and updated TLS dependencies.

### Code Quality

- **All `unwrap()` calls in production paths eliminated**, replaced with
  `unwrap_or_default()` (for infallible `SystemTime` operations) and
  `ok_or_else(|| anyhow!(...))` (for path operations in `setup.rs` and `apps.rs`).
- **Duplicate `create_identity_workers` removed**: the ~170-line copy in
  `deploy/mod.rs` was dead code shadowing the canonical implementation in
  `deploy/identity.rs`. Only the `identity.rs` version remains.
- **Dead code suppressions removed or resolved**:
  - `#[allow(dead_code)]` removed from `deploy_identity` and `create_identity_workers`
    in `identity.rs` (they were already being called).
  - `#[allow(dead_code)]` removed from `remove_nginx_config` and
    `generate_acme_nginx_config` in `nginx.rs`; both are now wired into callers
    (`cmd_destroy` uses `remove_nginx_config`; `cmd_init` calls
    `generate_acme_nginx_config` for the ACME bootstrap config).
  - `install_systemd_service` (system-wide, root) is now called from `cmd_init`
    when running as root, removing its dead-code status.
  - `install_nginx_default_config` and `num_cpus` (genuinely unused) removed entirely.
- **Clippy clean**: `cargo clippy -- -D warnings` passes with zero errors or
  warnings in production code. Fixed 8 `useless_format!` instances across deploy
  modules and 1 `io_other_error` in `supervisor/stats.rs`.
- **`CONTRIBUTING.md` clone URL corrected**: was pointing to `piku.git`, now
  correctly points to `riku.git`.
- **`Runtime::Identity` variant now constructed**, the `None` branch in `do_deploy`
  now calls `found_app(&Runtime::Identity.to_string())` before dispatching, making
  the variant active and removing the dead-code warning.

### Documentation

- All references to `PIKU_AUTO_RESTART` updated to `RIKU_AUTO_RESTART` in README,
  docs site (env.md, faq.md), examples/README.md, API.md, and test scripts.
- `API.md` reference to `PIKU_RAW_SOURCE_URL` updated to `RIKU_RAW_SOURCE_URL`.

---

## [1.0.0] - 2026-02-23

### First Stable Release

Riku 1.0.0 is the first stable release of the Rust port of Piku, providing Heroku-like git push deployments.

### ✨ New Features

#### AI Agent Interface
- SSH-based automation for AI agents (Claude, Cursor, Copilot, etc.)
- Permission scopes: `readonly`, `staging`, `production`
- JSON output mode for reliable AI parsing
- Confirmation flow for destructive operations
- Rate limiting per agent
- Audit logging of all AI actions
- Commands: `agent --intro`, `agent --schema`, `agent <command>`

#### Documentation
- Comprehensive mkdocs documentation site
- CLI reference with all commands
- Environment variables guide
- Runtime-specific deployment guides
- Nginx configuration documentation
- Process supervisor documentation
- Plugin system documentation
- AI Agents integration guide
- Systemd integration guide

#### Developer Experience
- Updated `.gitignore` with comprehensive Rust project ignores
- Fixed GitHub Actions workflow formatting
- Code formatting with `cargo fmt`
- Linting with `cargo clippy`

### Improvements

- Fixed repository URLs (piku → riku)
- Improved SSH key scope parsing for AI agents
- Wired real deploy/destroy/restart/stop functions to agent commands
- Enhanced error handling with structured JSON responses
- Added confirmation tokens for destructive operations

### Technical Changes

- All 77 integration tests passing
- Release build optimized with LTO
- Documentation builds with mkdocs-material theme
- GitHub Actions CI/CD pipeline configured

### Documentation Updates

- Moved SYSTEMD.md to mkdocs
- Fixed incorrect repository references
- Added AI Agent Interface section to README
- Updated installation instructions

---

## [0.1.0] - 2026-02-17

### Initial Pre-release

Initial Rust port of Piku with core functionality:

- Git push deployments
- Multi-language support (Python, Node.js, Ruby, Go, Java, Clojure, Rust)
- Custom Rust process supervisor
- Nginx configuration generation
- Plugin system
- Cron job support
- Environment variable management
- Scaling support

### Test Coverage

- 109 unit tests
- 77 integration tests
- 11 deployment tests
- Total: 197 tests

---

## Version History

| Version | Date | Description |
|---------|------|-------------|
| 1.0.0 | 2026-02-23 | First stable release with AI Agent Interface |
| 0.1.0 | 2026-02-17 | Initial pre-release |
