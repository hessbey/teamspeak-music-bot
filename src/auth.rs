//! Dashboard password: stored only as a salted Argon2id hash (deliberately slow), never in clear text.

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use rand::rand_core::UnwrapErr;
use rand::rngs::SysRng;
use rand::Rng;

/// Operating system random generator (panics if the system source fails).
fn os_rng() -> UnwrapErr<SysRng> {
	UnwrapErr(SysRng)
}

/// PHC string ("$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>") with a random 16-byte salt.
pub fn hash_password(password: &str) -> String {
	Argon2::default().hash_password(password.as_bytes()).expect("argon2").to_string()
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
				let b = (os_rng().next_u32() & 0xff) as usize;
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
	os_rng().fill_bytes(&mut raw);
	raw.iter().map(|b| format!("{:02x}", b)).collect()
}

/// 6-digit login code ("000000" to "999999"), drawn without bias: draws above the last multiple of
/// one million are rejected.
pub fn random_code() -> String {
	let n = loop {
		let x = os_rng().next_u32();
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
	fn hashes_from_older_versions_still_verify() {
		// Produced by hash_password() built with argon2 0.5.3: settings written by older
		// versions must keep working.
		const OLD: &str = "$argon2id$v=19$m=19456,t=2,p=1$KjZh7dwYwj0w2E8PkvsmgA$B2mfXhrs2rgi0NvBeF070lUFdmcOFBlM4wyA0YB1z30";
		assert!(verify_password("ancien-mot-de-passe-0.5", OLD));
		assert!(!verify_password("ancien-mot-de-passe-0.6", OLD));
		assert!(!verify_password("", OLD));
		// Tampered hash output.
		assert!(!verify_password("ancien-mot-de-passe-0.5", &OLD.replace("B2mf", "B2mg")));
	}

	#[test]
	fn new_hashes_keep_the_same_format() {
		let h = hash_password("mot-de-passe");
		let parts: Vec<&str> = h.split('$').collect();
		assert_eq!(parts[..4], ["", "argon2id", "v=19", "m=19456,t=2,p=1"]);
		// 16-byte salt and 32-byte output, unpadded base64.
		assert_eq!((parts[4].len(), parts[5].len(), parts.len()), (22, 43, 6));
		assert_ne!(h, hash_password("mot-de-passe"), "random salt");
		assert!(verify_password("mot-de-passe", &h));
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
