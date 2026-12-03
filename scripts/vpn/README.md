# VPN

Manage **ZeroTier** connectivity on the Pi (installed by root `install.sh`).

- [connect.sh](./connect.sh) — join / connect ZeroTier network
- [disconnect.sh](./disconnect.sh) — leave / disconnect
- [status.sh](./status.sh) — ZeroTier status

See also: [docs/wiki/05-integrations/external-systems.md](../../docs/wiki/05-integrations/external-systems.md) and [docs/README.md](../../docs/README.md).

Inner workings

- Scripts wrap `zerotier-cli` (not OpenVPN/WireGuard)
- Check `zerotier-cli status` / journalctl if connections fail; uplink readiness affects later S3 dispatch
