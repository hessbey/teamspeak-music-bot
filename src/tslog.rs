//! Forwards tsclientlib logs (slog) to `tracing`, hiding the noise: library warnings
//! (unknown fields sent by TeamSpeak 6, packet resends…) are only shown with
//! RUST_LOG=debug.

use std::fmt::Write;

use slog::{Drain, Key, Level, OwnedKVList, Record, Serializer, KV};

struct TracingDrain;

struct KvFmt(String);

impl Serializer for KvFmt {
	fn emit_arguments(&mut self, key: Key, val: &std::fmt::Arguments) -> slog::Result {
		let _ = write!(self.0, ", {}: {}", key, val);
		Ok(())
	}
}

impl Drain for TracingDrain {
	type Ok = ();
	type Err = slog::Never;

	fn log(&self, record: &Record, _values: &OwnedKVList) -> Result<(), slog::Never> {
		let mut kv = KvFmt(String::new());
		let _ = record.kv().serialize(record, &mut kv);
		// Actual IP:port in use: handy to check that the right server is being reached.
		if record.msg().to_string() == "Connecting" {
			let addr = kv.0.trim_start_matches(", address: ");
			tracing::info!("UDP connection to {}", addr);
			return Ok(());
		}
		match record.level() {
			Level::Critical | Level::Error => tracing::error!(target: "tsclientlib", "{}{}", record.msg(), kv.0),
			Level::Warning | Level::Info => tracing::debug!(target: "tsclientlib", "{}{}", record.msg(), kv.0),
			Level::Debug | Level::Trace => tracing::trace!(target: "tsclientlib", "{}{}", record.msg(), kv.0),
		}
		Ok(())
	}
}

pub fn logger() -> slog::Logger {
	slog::Logger::root(TracingDrain.fuse(), slog::o!())
}
