//! Dashboard password: stored only as a salted Argon2id hash (deliberately slow), never in clear text.

use argon2::password_hash::rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

pub fn hash_password(password: &str) -> String {
	let salt = SaltString::generate(&mut OsRng);
	Argon2::default().hash_password(password.as_bytes(), &salt).expect("argon2").to_string()
}

pub fn verify_password(password: &str, hash: &str) -> bool {
	match PasswordHash::new(hash) {
		Ok(parsed) => Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok(),
		Err(_) => false,
	}
}

/// Readable random password, e.g. "k7mq2-x9tdp-wr4hc-n3fva" (about 100 bits).
pub fn generate_password() -> String {
	const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
	let mut out = String::new();
	for group in 0..4 {
		if group > 0 {
			out.push('-');
		}
		for _ in 0..5 {
			// Rejection sampling, so every character is equally likely.
			let c = loop {
				let b = (OsRng.next_u32() & 0xff) as usize;
				if b < 248 {
					break ALPHABET[b % ALPHABET.len()];
				}
			};
			out.push(c as char);
		}
	}
	out
}

/// Random session token (256 bits, hex-encoded).
pub fn random_token() -> String {
	let mut raw = [0u8; 32];
	OsRng.fill_bytes(&mut raw);
	raw.iter().map(|b| format!("{:02x}", b)).collect()
}

/// 6-digit login code ("000000" to "999999"), drawn without bias: draws above the last multiple of
/// one million are rejected.
pub fn random_code() -> String {
	let n = loop {
		let x = OsRng.next_u32();
		if x < 4_294_000_000 {
			break x % 1_000_000;
		}
	};
	format!("{:06}", n)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hash_and_verify() {
		let h = hash_password("un-long-mot-de-passe");
		assert!(h.starts_with("$argon2id$"));
		assert!(verify_password("un-long-mot-de-passe", &h));
		assert!(!verify_password("un-long-mot-de-passf", &h));
		assert!(!verify_password("x", "pas-une-empreinte"));
	}

	#[test]
	fn generated_passwords() {
		let a = generate_password();
		assert_eq!(a.len(), 23);
		assert_ne!(a, generate_password());
		assert_eq!(random_token().len(), 64);
	}

	#[test]
	fn login_codes() {
		let mut first_digit = [0u32; 10];
		let mut leading_zero = false;
		for _ in 0..10_000 {
			let c = random_code();
			assert_eq!(c.len(), 6);
			assert!(c.bytes().all(|b| b.is_ascii_digit()));
			leading_zero |= c.starts_with('0');
			first_digit[usize::from(c.as_bytes()[0] - b'0')] += 1;
		}
		assert!(leading_zero, "leading zeros kept");
		// Rough distribution check: about 1,000 per digit.
		assert!(first_digit.iter().all(|n| (700..1300).contains(n)), "{:?}", first_digit);
	}
}
