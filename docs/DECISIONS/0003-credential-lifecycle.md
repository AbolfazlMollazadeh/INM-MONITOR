# 0003 · Operator-controlled credential recovery

Accepted design. Database restoration alone must confer no access to panel secrets. The installation administrator owns recovery. The daemon receives only necessary key versions through protected systemd credentials. Generate independent installation keys with an OS cryptographic random source and fail closed on entropy failure. Never derive them from machine identifiers or embed universal keys. Keep persistent key material outside the database and application tree in a root-owned 0700 directory with 0600 files. Limit runtime copies to the service identity. Never include plaintext keys in logs, database backups or exports.

## Records and rotation

Store algorithm, schema, opaque key version, nonce, ciphertext and authentication tag. Use reviewed authenticated encryption with unique nonces per key, including after crashes. Require the selected algorithm's nonce generation and usage bounds to be documented before implementation. Authenticate installation identity, record ID, credential purpose, schema and key version as associated data. Reject wrong binding or tag without exposing partial plaintext.

1. An authorized administrator stages a fresh version, durably saves and verifies it and prepares a separate protected recovery copy. Retain the old version for reads.
2. Serialize rotations. Persist a rotation journal and switch the current writer version atomically in the database only after key durability. New writes use the new key. Readers select by version.
3. Re-encrypt in bounded transactions with fresh nonces and conditional version checks against concurrent edits. Commit progress with each batch. After interruption inspect journal and record versions, resume idempotently and never silently downgrade writes. An unreferenced staged key cannot become active automatically.
4. Verify all active records before retiring the old runtime key. Keep protected offline versions needed by retained backups until expiry or explicitly audited abandonment. Missing versions disable affected credentials and pause migration.

## Recovery and compromise

Require local privileged reauthentication and explicit confirmation for export and restore. Export only a separately encrypted key bundle for a verified operator-controlled recovery recipient. Keep its unlocking material separately offline. Inventory installation, versions and snapshot dependencies without secrets. Restrict access, test isolated restores and audit custody changes. Historical copies can expose old credentials after compromise even after live rotation.

Restore an authenticated snapshot in isolation, check installation binding, key inventory and tags, rotate to a fresh writer before accepting writes and reconcile revocations before enabling delivery. Do not reuse restored nonce state. Revoke compromised upstream credentials, isolate dependent integrations, rotate affected keys, inspect historical exposure and invalidate suspect backups. Re-encryption cannot revoke leaked credentials.

Permanent key loss makes affected ciphertext unrecoverable. Disable affected integrations, invalidate stale references and revoke upstream credentials where possible. After authorization create fresh keys and accept replacement credentials through a protected local workflow. Preserve unrelated monitoring. Never claim recovery of lost keys.

Audit actor, timestamp, opaque version, action, result and affected count for generation, activation, export, recovery, failed verification, rotation progress, retirement, compromise, loss and re-entry. Never record secret values or recovery material.
