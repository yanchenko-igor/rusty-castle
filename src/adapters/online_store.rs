//! Secure storage for the local tailcat identity and known contacts.
//!
//! Tailcat addresses contain a pre-shared key and are bearer credentials, so
//! this data deliberately lives outside `preferences.conf` in private files.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::Error;

/// The one local identity owned by this installation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalIdentity {
    pub nickname: String,
    /// The complete `tc...` address others use to connect.
    pub address: String,
    /// The public half of the outgoing client key, useful for future allowlists.
    pub client_public: String,
}

/// Someone the user can challenge by nickname.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub nickname: String,
    pub address: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct OnlineData {
    identity: Option<LocalIdentity>,
    contacts: Vec<Contact>,
}

/// Identity and contact metadata, persisted next to the tailcat key files.
pub struct OnlineStore {
    dir: PathBuf,
    data: OnlineData,
}

impl OnlineStore {
    pub fn open_default() -> Result<Self, Error> {
        Self::open(default_dir())
    }

    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, Error> {
        let dir = dir.into();
        fs::create_dir_all(&dir)
            .map_err(|error| Error::InvalidInput(format!("online directory: {error}")))?;
        restrict_directory(&dir)?;
        let path = dir.join("online.json");
        let data = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| Error::InvalidInput(format!("online data: {error}")))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => OnlineData::default(),
            Err(error) => {
                return Err(Error::InvalidInput(format!("read online data: {error}")));
            }
        };
        Ok(Self { dir, data })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn identity(&self) -> Option<&LocalIdentity> {
        self.data.identity.as_ref()
    }

    pub fn contacts(&self) -> &[Contact] {
        &self.data.contacts
    }

    pub fn contact(&self, index: usize) -> Option<&Contact> {
        self.data.contacts.get(index)
    }

    pub fn contact_for_address(&self, address: &str) -> Option<&Contact> {
        self.data
            .contacts
            .iter()
            .find(|contact| contact.address == address)
    }

    pub fn server_key_path(&self) -> PathBuf {
        self.dir.join("server.private.json")
    }

    pub fn client_key_path(&self) -> PathBuf {
        self.dir.join("client.private.json")
    }

    pub fn has_keys(&self) -> bool {
        self.server_key_path().is_file() && self.client_key_path().is_file()
    }

    pub fn set_identity(&mut self, identity: Option<LocalIdentity>) -> Result<(), Error> {
        self.data.identity = identity;
        self.save()
    }

    pub fn set_nickname(&mut self, nickname: &str) -> Result<(), Error> {
        if let Some(identity) = &mut self.data.identity {
            identity.nickname = nickname.to_owned();
            self.save()
        } else {
            Ok(())
        }
    }

    pub fn add_contact(&mut self, contact: Contact) -> Result<(), Error> {
        if contact.nickname.trim().is_empty() {
            return Err(Error::InvalidInput("contact nickname is empty".into()));
        }
        if contact.address.trim().is_empty() {
            return Err(Error::InvalidInput("contact address is empty".into()));
        }
        if self
            .data
            .contacts
            .iter()
            .any(|existing| existing.address == contact.address)
        {
            return Err(Error::InvalidInput(
                "that tailcat address is already in contacts".into(),
            ));
        }
        self.data.contacts.push(contact);
        self.save()
    }

    pub fn remove_contact(&mut self, index: usize) -> Result<(), Error> {
        if index < self.data.contacts.len() {
            self.data.contacts.remove(index);
            self.save()
        } else {
            Ok(())
        }
    }

    pub fn rename_contact(&mut self, index: usize, nickname: &str) -> Result<(), Error> {
        let nickname = nickname.trim();
        if nickname.is_empty() {
            return Err(Error::InvalidInput("contact nickname is empty".into()));
        }
        let Some(contact) = self.data.contacts.get_mut(index) else {
            return Err(Error::InvalidInput("contact not found".into()));
        };
        contact.nickname = nickname.to_owned();
        self.save()
    }

    fn save(&self) -> Result<(), Error> {
        let path = self.dir.join("online.json");
        let text = serde_json::to_string_pretty(&self.data)
            .map_err(|error| Error::InvalidInput(format!("online data: {error}")))?;
        fs::write(&path, text)
            .map_err(|error| Error::InvalidInput(format!("write online data: {error}")))?;
        restrict_file(&path)
    }
}

/// Default online data directory, honouring `XDG_DATA_HOME`.
pub fn default_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("rusty-castle").join("online")
}

#[cfg(unix)]
fn restrict_directory(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|error| Error::InvalidInput(format!("online directory permissions: {error}")))
}

#[cfg(not(unix))]
fn restrict_directory(_path: &Path) -> Result<(), Error> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| Error::InvalidInput(format!("online file permissions: {error}")))
}

#[cfg(not(unix))]
fn restrict_file(_path: &Path) -> Result<(), Error> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rusty-castle-online-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn identity_and_contacts_round_trip() {
        let dir = temp_dir("roundtrip");
        let identity = LocalIdentity {
            nickname: "Alice".to_owned(),
            address: "tc-address".to_owned(),
            client_public: "nodekey:client".to_owned(),
        };
        {
            let mut store = OnlineStore::open(&dir).expect("open");
            store
                .set_identity(Some(identity.clone()))
                .expect("identity");
            store
                .add_contact(Contact {
                    nickname: "Bob".to_owned(),
                    address: "tc-bob".to_owned(),
                })
                .expect("contact");
        }

        let store = OnlineStore::open(&dir).expect("reopen");
        assert_eq!(store.identity(), Some(&identity));
        assert_eq!(store.contacts().len(), 1);
        assert_eq!(store.contacts()[0].nickname, "Bob");
        assert_eq!(
            store
                .contact_for_address("tc-bob")
                .map(|c| c.nickname.as_str()),
            Some("Bob")
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn online_data_is_private() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir("permissions");
        let mut store = OnlineStore::open(&dir).expect("open");
        store
            .add_contact(Contact {
                nickname: "Bob".to_owned(),
                address: "tc-bob".to_owned(),
            })
            .expect("contact");
        let dir_mode = fs::metadata(&dir).expect("dir").permissions().mode() & 0o777;
        let file_mode = fs::metadata(dir.join("online.json"))
            .expect("file")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicate_contact_address_is_rejected() {
        let dir = temp_dir("duplicate");
        let mut store = OnlineStore::open(&dir).expect("open");
        let contact = Contact {
            nickname: "Bob".to_owned(),
            address: "tc-bob".to_owned(),
        };
        store.add_contact(contact.clone()).expect("first");
        assert!(store.add_contact(contact).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod rename_tests {
    use super::*;

    #[test]
    fn a_contact_can_be_renamed_in_place() {
        let dir =
            std::env::temp_dir().join(format!("rusty-castle-online-rename-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut store = OnlineStore::open(&dir).expect("open");
        store
            .add_contact(Contact {
                nickname: "Old".to_owned(),
                address: "tc-bob".to_owned(),
            })
            .expect("add");
        store.rename_contact(0, "New").expect("rename");
        assert_eq!(store.contact(0).expect("contact").nickname, "New");
        let reopened = OnlineStore::open(&dir).expect("reopen");
        assert_eq!(reopened.contact(0).expect("contact").nickname, "New");
        let _ = fs::remove_dir_all(dir);
    }
}
