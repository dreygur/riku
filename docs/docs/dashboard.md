# Dashboard

Riku has two dashboards, both talking to the same backend API
(`crates/riku-dashboard`):

1. **Embedded dashboard**: a single vanilla HTML/JS page baked into the
   `riku` binary itself. No separate install, no Node runtime on the server.
   Started with `riku dashboard`, documented below.
2. **Browser dashboard** (`dashboard/`): a fuller Next.js UI (app cards,
   metrics, marketplace, addons, log streaming) deployed as its own process.
   See [`dashboard/README.md`](https://github.com/dreygur/riku/blob/main/dashboard/README.md)
   for how to build and run it.

Neither is read-only: both can call the backend's mutating routes (addon
provision/bind/unbind/deprovision, plugin install, release rollback, and
more): **always** put a token or password in front of either one before
exposing it beyond loopback.

## Embedded dashboard

```bash
# Binds to 127.0.0.1:8088 by default (local only)
riku dashboard
```

By default it listens on loopback, so it is only reachable from the server
itself. From a laptop with `rk` installed, `rk dashboard` opens it for the
chosen server (see [`rk`](cli.md)).

Without `rk`, forward the port through an admin login, not the deploy key.
The deploy key is installed with `no-port-forwarding`, so a tunnel through
`riku@edge.example` is refused:

```bash
ssh -t -L 8088:127.0.0.1:8088 admin@edge.example sudo -u riku -H riku dashboard
# then open http://localhost:8088 in your browser
```

`admin` is any account on the server that may forward ports and run `sudo -u
riku`. The dashboard stops when the ssh session ends. With `-t` the session's
hangup stops it; without a tty, a dashboard whose stdin is a pipe or a socket
stops once stdin closes or its parent process goes away. A dashboard with
any other stdin, such as `/dev/null` under systemd, keeps running.

Each app card links where the app is live now: the URLs of the route its
last deploy applied, in the form a deploy prints them, from `/api/state`
`urls` (each `{url, label}`, label `domain`, `lan` for an address only the
server's network reaches, or `public`). A worker only app, or one never
deployed, shows "no domain".

A settings change (a domain, the fallback domain, the routing mode) reaches
the router only on the next deploy. Until then `/api/state` `pending_urls`
lists the URLs the current settings give, in the same form, and the card
says "settings changed, redeploy to use <url>". It is empty when the
settings match the route. When the deploy user cannot read the router's
site directory (`/etc/riku/caddy` or `/etc/riku/nginx`), the card shows the
router name alone and says why the site state is unknown in its tooltip.

A worker's memory bar measures against its limit (`memory_limit_bytes`).
A worker or container with no limit shows its memory with "no limit" and
no bar, the value under the column header. A container app's table has a
header row per compose service (from `/api/state` `services`), a stopped
service included: its name, its image (the reference of a pulled image,
`built` for one riku built, the full value in the tooltip), and its
stepper, Apply, Restart, Stop and Logs. The service's copies are listed
indented under it. Below the table sit the release picker, Roll back and
Stop app. The release picker preselects the release `riku rollback`
with no `--to` would deploy, and nothing when there is none; the current
release is listed first and cannot be picked.

### Options

| Option | Description |
|--------|-------------|
| `--bind <BIND>` | Address to bind (`host:port`). Default: `127.0.0.1:8088` |
| `--token <TOKEN>` | Require this token on the API (also via `RIKU_DASHBOARD_TOKEN`) |

### Exposing it on a network

If you bind to a non-loopback address, **always set a token**:

```bash
riku dashboard --bind 0.0.0.0:8088 --token "$(openssl rand -hex 32)"
```

The same token can be supplied through the `RIKU_DASHBOARD_TOKEN` environment
variable instead of the flag:

```bash
export RIKU_DASHBOARD_TOKEN="$(openssl rand -hex 32)"
riku dashboard --bind 0.0.0.0:8088
```

!!! warning "Not read-only: protect it"
    The dashboard can deploy, roll back, restart, and manage addons, it is
    not a passive viewer. Never bind it to a public address without a token,
    and prefer SSH tunneling or a reverse proxy with TLS for remote access.

### Examples

```bash
riku dashboard
riku dashboard --bind 127.0.0.1:9000
riku dashboard --bind 0.0.0.0:8088 --token <tok>
```

### Running it as a service

To keep the dashboard running, supervise it with systemd alongside the rest of
Riku. See [Systemd integration](systemd.md) for unit examples.

## Browser dashboard (`dashboard/`)

The Next.js app in `dashboard/` proxies the same backend API server-side
(`app/api/riku/[...path]/route.ts` attaches `RIKU_DASHBOARD_TOKEN` so it never
reaches the browser), and adds its own login layer on top, a single shared
password, independent of the backend token above.

```bash
# generates a scrypt hash to put in the environment, never the plaintext
nub run hash-password -- 'your-chosen-password'
# → RIKU_DASHBOARD_PASSWORD_HASH=<salt>:<hash>

export RIKU_DASHBOARD_PASSWORD_HASH=<salt>:<hash>
export RIKU_DASHBOARD_TOKEN=<the backend token from above>
nub run build && nub run start
```

If `RIKU_DASHBOARD_PASSWORD_HASH` is unset, the login layer is fully bypassed
(matches every other Riku feature's "don't break default/local usage" default).
Set it before exposing this beyond localhost. Visiting any page without a
valid session redirects to `/login`; the `/api/riku/*` proxy itself returns
`401` rather than redirecting. See `dashboard/README.md` for the full
environment variable reference.
