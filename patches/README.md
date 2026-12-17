# Patched TeamSpeak protocol crates

This folder holds modified copies of two crates from
[ReSpeak/tsclientlib](https://github.com/ReSpeak/tsclientlib), used through `[patch.crates-io]` in
the root [`Cargo.toml`](../Cargo.toml):

| Crate | Base version | Folder |
|---|---|---|
| `tsproto` | 0.2.0 (crates.io) | [`tsproto/`](tsproto) |
| `tsproto-types` | 0.1.0 (crates.io) | [`tsproto-types/`](tsproto-types) |

Both crates are copyright the tsclientlib contributors and licensed under either of the
[Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.
That license, not the root MIT license of this repository, applies to this folder, including the
modifications listed below.

The copies are the crates.io releases, without their `examples/` folder and `Cargo.lock`, with the
changes listed below. Run `diff -r` against the crates.io sources to see them in full.

## `tsproto` 0.2.0

`tsproto` refuses to connect to TeamSpeak 6 servers because of their license chain:

1. The "intermediate" license block (type 0) of TeamSpeak 6 servers contains a value above
   `0x7F`, rejected by an overly strict check (`IntermediateInvalidData(260)`).
   The check is removed and the value is stored as a `u32`.
2. TeamSpeak 5/6 servers use a new block type (type 8) unknown to `tsproto`
   (`UnknownBlockType(8)`).
   A new `InnerLicense::Ts5Server` variant reads it: one byte for the license type, one byte
   for the number of properties, then each property prefixed by its length (one byte).

The rest of the chain (derivation of the server's public key) is unchanged. Connecting to a
TeamSpeak 6 server was checked end to end (encrypted handshake, chat, audio). TeamSpeak 3 servers
keep working: the older block types are handled as before.

Modified files:

- `tsproto/src/license.rs`: the two changes above;
- `tsproto/src/client.rs` records the server's `STREAM_P2P` capability and queues the six
  TS6 screen sharing notifications used by the bot before the older message parser drops them.
  The queue is bounded and belongs to one connection.
- `tsproto/src/lib.rs`: `#![allow(warnings)]` added on the first line, to silence warnings from
  the older upstream code with current compilers.

## `tsproto-types` 0.1.0

Keys (P-256) are stored as ASN.1 integers, which lose their leading zero bytes. When a coordinate
of the server's public key starts with the byte `0x00` (about 1 server in 128), it is only 31
bytes long and the connection fails with:

    InvalidOmegaKey(WrongPublicKeyLength { expected: 32, got: 31 })

The same defect prevented reloading an identity whose private key starts with `0x00` (1 case in
256). The values are now padded to 32 bytes (`pad_be`) before use. Regression tests:
`cargo test -p tsproto-types leading_zero`.

Modified files:

- `tsproto-types/src/crypto.rs`: the padding above and its regression tests;
- `tsproto-types/src/lib.rs`: `#![allow(warnings)]` added on the first line, as for `tsproto`;
- `tsproto-types/README.md`: license links pointed at the files in this folder.

## Formatting

These crates keep their upstream formatting. Run `cargo fmt` from the repository root, never
`cargo fmt --all`, which would also reformat them.
