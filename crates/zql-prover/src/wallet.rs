use bip39::{Language, Mnemonic};
use thiserror::Error;
use zeroize::Zeroizing;

#[derive(Debug, Error)]
pub enum WalletError {
    #[error("not a valid 24-word BIP 39 phrase or 128-character hex seed")]
    Unrecognised,
}

/// A 64-byte wallet seed. Wiped from memory when dropped; never printed.
pub struct WalletSeed(Zeroizing<[u8; 64]>);

impl WalletSeed {
    /// Read a BIP 39 mnemonic (without passphrase) or a hex-encoded seed.
    ///
    /// # Errors
    /// Fails if the text is neither. The error never contains the input.
    pub fn parse(secret: &str) -> Result<Self, WalletError> {
        let secret = secret.trim();
        if secret.contains(char::is_whitespace) {
            let mnemonic = Mnemonic::parse_in(Language::English, secret)
                .map_err(|_| WalletError::Unrecognised)?;
            return Ok(Self(Zeroizing::new(mnemonic.to_seed(""))));
        }
        let mut seed = Zeroizing::new([0; 64]);
        hex::decode_to_slice(secret, seed.as_mut()).map_err(|_| WalletError::Unrecognised)?;
        Ok(Self(seed))
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_mnemonics_and_hex() {
        // BIP 39 test vector.
        let phrase = "abandon ".repeat(23) + "art\n";
        let expected = "408b285c123836004f4b8842c89324c1f01382450c0d439af345ba7fc49acf70\
                        5489c6fc77dbd4e3dc1dd8cc6bc9f043db8ada1e243c4a0eafb290d399480840";
        let from_phrase = WalletSeed::parse(&phrase).unwrap();
        assert_eq!(hex::encode(from_phrase.bytes()), expected);
        assert_eq!(
            WalletSeed::parse(expected).unwrap().bytes(),
            from_phrase.bytes()
        );
    }

    #[test]
    fn errors_do_not_echo_the_secret() {
        for secret in ["abandon abandon hunter2", "deadbeef", ""] {
            let error = WalletSeed::parse(secret).err().unwrap();
            assert!(secret.is_empty() || !format!("{error} {error:?}").contains(secret));
        }
    }
}
