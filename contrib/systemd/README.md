# Riku Systemd Units

`sudo riku init` writes the supervisor unit, `/etc/systemd/system/riku.service`,
and the router helper unit itself. Do not write a supervisor unit by hand: the
generated one sets `Delegate=yes`, so each app worker gets its own cgroup and its
own limits. See [docs/docs/systemd.md](../../docs/docs/systemd.md) for what the
generated units contain and how to manage them.

This directory holds two optional units for nginx auto reload:

- `riku-nginx.path` - Watches for nginx configuration changes
- `riku-nginx-reload.service` - Reloads nginx when configs change

## Installation

Run `sudo riku init` first, then copy and enable the watcher:

```bash
# As root, from the riku repository
sudo cp contrib/systemd/riku-nginx-reload.service /etc/systemd/system/
sudo cp contrib/systemd/riku-nginx.path /etc/systemd/system/

sudo systemctl daemon-reload
sudo systemctl enable --now riku-nginx.path

systemctl status riku-nginx.path
```

Edit `PathModified` in `/etc/systemd/system/riku-nginx.path` if the deploy
user's home is not `/home/riku`.

## Troubleshooting

```bash
# Check path watcher status
systemctl status riku-nginx.path

# Check nginx reload service
sudo systemctl status riku-nginx-reload.service

# Test nginx configuration
sudo nginx -t
```

## Uninstall

```bash
sudo systemctl disable --now riku-nginx.path
sudo rm /etc/systemd/system/riku-nginx.path
sudo rm /etc/systemd/system/riku-nginx-reload.service
sudo systemctl daemon-reload
```
