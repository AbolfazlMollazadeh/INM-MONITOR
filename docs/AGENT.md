# Private enrollment · [فارسی](AGENT.fa.md)

Install separate central and agent roles using [the installer](INSTALL.md). Run each block in its own account. Use a protected operator channel for file transfers. This experimental exchange is offline and operator-mediated. The receiver accepts no enrollment requests. Do not transfer private keys. Avoid printing grants to a terminal.

Central, once per installation

```bash
umask 077
export PATH="$HOME/.local/bin:$PATH"
cd "$HOME/.local/share/inm-monitor"
inm-monitor central-init
```

Agent, once per identity

```bash
umask 077
export PATH="$HOME/.local/bin:$PATH"
cd "$HOME/.local/share/inm-monitor"
inm-agent keygen
```

Transfer agent.pub to the central directory as iran1.pub and authenticate its fingerprint independently. On central, use a unique lowercase node and location label. The grant expires in ten minutes. Use a private shell pipe, never an argument. With pipefail, check both commands before transferring the signed certificate.

```bash
set -o pipefail
inm-monitor invite iran1 iran | inm-monitor enroll iran1 iran1.pub > iran1.pem
inm-monitor nodes
inm-monitor receiver
```

Transfer iran1.pem as agent.pem and ca.pem as ca.pem to the agent directory. Verify the CA fingerprint over a separate trusted channel. Replace the documentation IP below with the actual authorized receiver. Set allow_private=true only for an explicitly authorized private or loopback address. For a remote receiver configure listen on central before launch as described in [distributed monitoring](DISTRIBUTED_MONITORING.md).

```bash
cat >agent.toml <<'CONFIG'
node = "iran1"
ip = "192.0.2.1"
port = 9443
allow_private = false
max_batches = 32
max_bytes = 2097152
retention_secs = 3600
CONFIG
inm-agent run
```

Check `inm-agent status` in another shell in the same directory. Check `inm-monitor nodes iran1` on central. Stop with Ctrl+C. To rotate, stop the agent, move the old key and public key to a protected backup, run keygen and repeat invite/enroll for the same ID. Successful issuance replaces the accepted fingerprint and resets receiver history. Revoke immediately with `inm-monitor revoke iran1`. Re-enroll after sequence-state loss. Never share an agent directory between nodes.

The receiver certificate and agent certificates last 365 days. The local CA lasts 730 days. Plan manual replacement in advance. Keep ca.key offline outside signing windows. A compromised CA requires a new trust domain. Files are access-restricted, not encrypted by the program. Use encrypted storage. The monitoring account should have no unrelated privileges.
