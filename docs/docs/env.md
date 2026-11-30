# Environment Variables

An app's environment variables are stored in `~/.riku/envs/<app>/ENV` and handed to its processes.

riku's own per app settings (domains, HTTPS, static files, worker timeouts, limits and the rest of the [riku.toml](riku-toml.md) table) are not read from ENV. Set them in the repo's `riku.toml` or with `riku settings set`. A table key such as `RIKU_DOMAINS` written into ENV by hand is ignored. The settings below show the `riku settings` form where one applies.

## Setting Environment Variables

### Using CLI

```bash
riku config set myapp KEY=value ANOTHER_KEY=value2
```

Each value is written to the ENV file as you give it, after your shell has removed its own quoting, and read back with the file rules below. So `riku config set myapp GREETING="'hi'"` stores `GREETING='hi'`, which reads as `hi`, and a `$` in a value that reaches riku unquoted is interpolated. `config set` and `config unset` change only the lines of the keys they name; the rest of the file stays as it was.

### Using ENV File

Edit `~/.riku/envs/<app>/ENV` directly:

```bash
DATABASE_URL=postgres://localhost/mydb
SECRET_KEY=supersecret
DEBUG=false
```

The file follows the basics of dotenv:

- A line whose first non blank character is `#` is a comment. Blank lines are skipped.
- An `export ` before the key is ignored, so `export PORT=5000` sets `PORT`.
- The value is trimmed, then one pair of matching outer quotes is removed: `GREETING="hello world"` gives `hello world`. Quotes that do not match, such as `"abc'`, are kept as written.
- A single quoted value is taken literally: `PASSWORD='pa$$word'` keeps its `$`. Bare and double quoted values are interpolated (see below).
- There are no escape sequences, and a value cannot span lines.
- Any other line without `=` is an error that stops the deploy.

riku adds and removes its own routing keys in this file on deploy. It edits only those lines and leaves the rest of the file, comments and order included, as you wrote it.

### Variable Interpolation

Environment variables support shell-style interpolation:

```bash
BASE_URL=https://$RIKU_DOMAINS
API_URL=$BASE_URL/api
```

---

Lifecycle hooks get the detected runtime as `RIKU_DETECTED_RUNTIME`, so it
never collides with the `RIKU_RUNTIME` override.

## Runtime Settings

### Worker replacement on deploy

Every successful deploy runs the new build: web facing kinds are replaced
one copy at a time, other kinds are stopped and started from the new
configs, and a kind that left the Procfile stops.

---

## Network Settings

### Port

```bash
riku config set myapp PORT=3000
```

- **Default:** unset. Each deploy picks a free port, passes it to the `web` process as `PORT` and routes to it.
- **Description:** pins the port instead, for a Procfile app that has to listen on a fixed one. Container apps are routed to the host port riku picks for each copy, not to `PORT` (see [Runtimes → Container](runtimes.md#container)).
- **Values:** 1 to 65535. A pinned port runs one `web` process: a deploy with `web` scaled above 1 is refused. So is a port another riku app uses, or one some other process on the host listens on, since the domain would otherwise be routed to that process. Both checks run before the running app is touched. Two copies cannot share the port, so a deploy stops the old `web` process before the new one starts, and the site is down in between.

### Bind Address

```bash
riku settings set myapp routing.bind_address=127.0.0.1
```

- **Default:** `127.0.0.1`
- **Description:** IP address for workers to bind to
- **Values:** Any valid IP address

### Server Name

```bash
riku settings set myapp routing.domains=example.com
```

- **Default:** (none)
- **Description:** Domain name for your application
- **Values:** Any valid domain name

**Example:**
```bash
riku settings set myapp routing.domains=myapp.example.com
```

### Force HTTPS

```bash
riku settings set myapp routing.https_only=true
```

- **Default:** `false`
- **Description:** Redirect all HTTP traffic to HTTPS
- **Values:** `true` | `false`

---

## Worker Management

### Worker Timeout

```bash
riku settings set myapp workers.timeout=3600
```

- **Default:** `3600` (1 hour)
- **Description:** Kill unresponsive workers after N seconds
- **Values:** Positive integer (seconds)

### Grace Period

```bash
riku settings set myapp workers.grace_period=60
```

- **Default:** `60` seconds
- **Description:** Graceful shutdown period before force kill
- **Values:** Positive integer (seconds)

### Max Restarts

```bash
riku settings set myapp workers.max_restarts=10
```

- **Default:** `10`
- **Description:** Maximum restart attempts before marking as failed
- **Values:** Positive integer

---

## Nginx Configuration

### Static Paths

```bash
riku settings set myapp routing.static_paths=/static:public,/assets:static
```

- **Default:** (none)
- **Description:** Serve static files directly via nginx (bypass backend)
- **Format:** `url_path:directory[,url_path:directory...]`

**Example:**
```bash
# Serve /static/* from ./public directory
riku settings set myapp routing.static_paths=/static:public

# Multiple paths
riku settings set myapp routing.static_paths=/static:public,/assets:static,/images:img
```

### Refused Keys

A deploy or `riku restart` of an app with a web facing process fails, naming the key, before any worker changes, when the app's ENV sets `RIKU_NGINX_SOCKET`: the router helper picks socket paths itself, and no copy listens on a path the app chose. The route refuses it too, in every routing mode (path mode included), so a static site that sets it fails at the Route step.

### Allow Git Folders

```bash
riku settings set myapp routing.allow_git_folders=false
```

- **Default:** `false`
- **Description:** Allow access to `.git` folders (security risk)
- **Values:** `true` | `false`

Setting this to `true` exposes your git history publicly.

---

## Node.js Settings

### Node Version

```toml
# riku.toml
[runtime]
name = "node"
version = "18.17.0"
```

- **Default:** (none, uses whatever `node` is on `$PATH`)
- **Accepts:** `18`, `18.17`, `18.17.0`, `18.x`, `18.17.x`
- **Description:** the node riku builds with must match. `18` and `18.x`
  match any 18 release, `18.17` any 18.17 patch, `18.17.0` only that one.
  Riku uses the server's `node` and does not install another version, so on
  a mismatch the build fails and names both versions. The plugin gets it as
  `RIKU_NODE_VERSION`, set only from `[runtime] version`: a
  `RIKU_NODE_VERSION` line in ENV is an app env var and does not pick the
  version.
- **Values:** Any valid Node.js version

### Node Package Manager

Riku builds Node apps with [nub](https://nubjs.com), which auto-detects the
lockfile in your repo (`npm`, `pnpm`, or `bun`), there is no package-manager
setting to configure. Commit a lockfile to pin your dependency versions. See
[Runtimes → Node.js](runtimes.md) for details.

---

## Python Settings

### Python Version

```toml
# riku.toml
[runtime]
name = "python"
version = "3.11"
```

- **Default:** (none: uv's default Python, or `python3` with pip)
- **Description:** the Python the venv is made with. uv fetches it when it
  is missing; pip needs `python<version>` on the server. A venv made for
  another version is made again. The plugin gets it as
  `RIKU_PYTHON_VERSION`, set only from `[runtime] version`; an ENV line of
  that name is an app env var.
- **Values:** A Python 3 version such as `3.11` or `3.11.4`

### Package Manager

There is no setting: Python apps build with uv when it is installed on the
server, else with pip. See [Runtimes](runtimes.md#package-manager).

---

## Container / Compose Settings

See [Runtimes → Container](runtimes.md#container) for how detection, builds,
and auto-updates work end to end.

### Compose File

```bash
COMPOSE_FILE=compose.prod.yml
```

- **Default:** (none; the first of `compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml` present)
- **Description:** The compose file a compose app deploys with. Riku reads it itself; no `compose` tool runs
- **Values:** One path relative to the app root, such as `compose.prod.yml` or `deploy/compose.yml`

Setting it selects the container runtime even when the repo also has a `package.json` or other runtime marker. The path must stay inside the app: absolute paths, `..`, and symlinks pointing outside are rejected, as is a docker-style list (`a.yml:b.yml`). An invalid value fails the deploy instead of falling back to another runtime.

### GHCR Username

```bash
riku settings set myapp secrets.ghcr_username=your-username
```

- **Default:** (none)
- **Description:** Username for `docker login ghcr.io`, run before pulling a compose app's images
- **Values:** Any GitHub username

Required together with `secrets.ghcr_token` only for private GHCR images; omit both for public images. Setting only one of the two fails the deploy.

### GHCR Token

```bash
riku settings set myapp secrets.ghcr_token=ghp_xxxxxxxxxxxx
```

- **Default:** (none)
- **Description:** Token (classic PAT with `read:packages`, or `GITHUB_TOKEN` in Actions) for `docker login ghcr.io`
- **Values:** Any valid GHCR-scoped token

**Example:**
```bash
riku settings set myapp secrets.ghcr_username=octocat secrets.ghcr_token=ghp_xxx
```

### Watched Services

```bash
riku settings set myapp containers.watch_services=web,worker
```

- **Default:** (none, auto-update disabled)
- **Description:** Compose services to re-pull periodically and replace, one copy at a time, when their registry tag names a new image, without a `git push`. Services built from source are skipped
- **Values:** Comma-separated compose service names

Checked every 60 seconds. Only meaningful for compose apps (see
[Runtimes → Container](runtimes.md#container)); ignored otherwise.

---

## SSL/ACME Settings

With nginx, riku issues certificates through acme.sh from Let's Encrypt,
without an account email; there is no setting for either. Caddy issues its
own certificates.

---

## Complete Example

Example `~/.riku/envs/myapp/ENV`:

```bash
DATABASE_URL=postgres://localhost/myapp_prod
SECRET_KEY=supersecret123
DEBUG=false
```

and the riku settings beside it, in the repo's `riku.toml`:

```toml
[routing]
domains = ["myapp.example.com"]
https_only = true
static_paths = ["/static:public", "/assets:static"]

[workers]
timeout = 3600
grace_period = 60
```

---

## Viewing Configuration

### Show All Variables

```bash
riku config show myapp
```

### Get Single Variable

```bash
riku config get myapp DATABASE_URL
```

### Live Configuration

```bash
riku config live myapp
```

Shows the actual configuration being used by the supervisor.

---

## Best Practices

1. **Never commit secrets** - Use `riku config set` for sensitive values
2. **Use meaningful names** - Prefix custom vars with your app name
3. **Document variables** - Keep a list of required env vars in your README
4. **Test locally** - Use `.env` files for local development
5. **Rotate secrets** - Change passwords and keys regularly

---

## Troubleshooting

### Variable Not Applied

1. Check spelling: `riku config get myapp KEY_NAME`
2. Deploy the app so its workers get the new env: `riku deploy myapp`
3. Check live config: `riku config live myapp`

### Interpolation Not Working

Both `$VAR` and `${VAR}` work in bare and double quoted values. A single quoted value is never interpolated, and a variable is only seen once a line above it sets it. Here `API_URL` becomes `https://example.com/api` and `RAW` stays `$BASE_URL/api`:

```bash
BASE_URL=https://example.com
API_URL=${BASE_URL}/api
RAW='$BASE_URL/api'
```

A `#` after a value is part of the value, not a comment.

### Nginx Config Not Updated

The router config is rebuilt on deploy. After changing routing settings in `riku.toml`, push again; `riku settings set` redeploys by itself. If the deploy fails, the message comes from the router helper.
