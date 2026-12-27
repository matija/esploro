use std::fmt;
use std::slice;

use security_framework::base::Error as SecurityError;
use security_framework::os::macos::keychain::{SecKeychain, SecPreferencesDomain};
use security_framework::os::macos::passwords::find_generic_password;

pub enum Error {
    NoEntry,
    NoStorageAccess(Box<dyn std::error::Error + Send + Sync>),
    PlatformFailure(Box<dyn std::error::Error + Send + Sync>),
    BadEncoding(Vec<u8>),
    Invalid(String, String),
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoEntry => f.write_str("NoEntry"),
            Error::NoStorageAccess(error) => f.debug_tuple("NoStorageAccess").field(error).finish(),
            Error::PlatformFailure(error) => f.debug_tuple("PlatformFailure").field(error).finish(),
            Error::BadEncoding(bytes) => f.debug_tuple("BadEncoding").field(&bytes.len()).finish(),
            Error::Invalid(attribute, reason) => f
                .debug_tuple("Invalid")
                .field(attribute)
                .field(reason)
                .finish(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoEntry => f.write_str("No matching entry found in secure storage"),
            Error::NoStorageAccess(error) => {
                write!(f, "Couldn't access platform secure storage: {error}")
            }
            Error::PlatformFailure(error) => {
                write!(f, "Platform secure storage failure: {error}")
            }
            Error::BadEncoding(_) => f.write_str("Password cannot be UTF-8 encoded"),
            Error::Invalid(attribute, reason) => {
                write!(f, "Attribute {attribute} is invalid: {reason}")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::NoStorageAccess(error) | Error::PlatformFailure(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}

pub struct Entry {
    service: String,
    account: String,
}

impl Entry {
    pub fn new(service: &str, account: &str) -> Result<Self, Error> {
        if service.is_empty() {
            return Err(Error::Invalid("service".into(), "cannot be empty".into()));
        }
        if account.is_empty() {
            return Err(Error::Invalid("user".into(), "cannot be empty".into()));
        }
        Ok(Self {
            service: service.into(),
            account: account.into(),
        })
    }

    pub fn get_password(&self) -> Result<String, Error> {
        let keychain = user_keychain()?;
        let (password, _) = find_generic_password(
            Some(slice::from_ref(&keychain)),
            &self.service,
            &self.account,
        )
        .map_err(decode_error)?;
        String::from_utf8(password.to_vec()).map_err(|error| Error::BadEncoding(error.into_bytes()))
    }

    pub fn set_password(&self, password: &str) -> Result<(), Error> {
        user_keychain()?
            .set_generic_password(&self.service, &self.account, password.as_bytes())
            .map_err(decode_error)
    }

    pub fn delete_password(&self) -> Result<(), Error> {
        let keychain = user_keychain()?;
        let (_, item) = find_generic_password(
            Some(slice::from_ref(&keychain)),
            &self.service,
            &self.account,
        )
        .map_err(decode_error)?;
        item.delete();
        Ok(())
    }
}

fn user_keychain() -> Result<SecKeychain, Error> {
    SecKeychain::default_for_domain(SecPreferencesDomain::User).map_err(decode_error)
}

fn decode_error(error: SecurityError) -> Error {
    match error.code() {
        -25291 | -25292 | -25294 | -25295 => Error::NoStorageAccess(Box::new(error)),
        -25300 => Error::NoEntry,
        _ => Error::PlatformFailure(Box::new(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_attributes() {
        assert!(matches!(
            Entry::new("", "account"),
            Err(Error::Invalid(attribute, _)) if attribute == "service"
        ));
        assert!(matches!(
            Entry::new("service", ""),
            Err(Error::Invalid(attribute, _)) if attribute == "user"
        ));
    }

    #[test]
    fn maps_keychain_status_codes() {
        assert!(matches!(
            decode_error(SecurityError::from_code(-25291)),
            Error::NoStorageAccess(_)
        ));
        assert!(matches!(
            decode_error(SecurityError::from_code(-25292)),
            Error::NoStorageAccess(_)
        ));
        assert!(matches!(
            decode_error(SecurityError::from_code(-25294)),
            Error::NoStorageAccess(_)
        ));
        assert!(matches!(
            decode_error(SecurityError::from_code(-25295)),
            Error::NoStorageAccess(_)
        ));
        assert!(matches!(
            decode_error(SecurityError::from_code(-25300)),
            Error::NoEntry
        ));
        assert!(matches!(
            decode_error(SecurityError::from_code(-25299)),
            Error::PlatformFailure(_)
        ));
    }
}
