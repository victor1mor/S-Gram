// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! High-level methods for the `contacts.*` API namespace: reading, importing,
//! adding and deleting the account's contacts.

use sgram_mtsender::InvocationError;
use sgram_session::types::PeerRef;
use sgram_tl_types as tl;

use super::Client;

impl Client {
    /// Fetch the account's saved contacts.
    ///
    /// Returns the raw [`contacts.Contacts`](tl::enums::contacts::Contacts).
    /// Equivalent to Telethon's `get_contacts`.
    pub async fn get_contacts(&self) -> Result<tl::enums::contacts::Contacts, InvocationError> {
        // hash of 0 always returns the full, non-cached list.
        self.invoke(&tl::functions::contacts::GetContacts { hash: 0 })
            .await
    }

    /// Import contacts by phone number. Each tuple is `(phone, first_name, last_name)`.
    ///
    /// Only phone numbers already registered on Telegram are resolved to users.
    /// Returns the raw [`contacts.ImportedContacts`](tl::enums::contacts::ImportedContacts).
    pub async fn import_contacts(
        &self,
        contacts: impl IntoIterator<Item = (String, String, String)>,
    ) -> Result<tl::enums::contacts::ImportedContacts, InvocationError> {
        let contacts = contacts
            .into_iter()
            .enumerate()
            .map(|(i, (phone, first_name, last_name))| {
                tl::enums::InputContact::InputPhoneContact(tl::types::InputPhoneContact {
                    client_id: i as i64,
                    phone,
                    first_name,
                    last_name,
                    note: None,
                })
            })
            .collect();

        self.invoke(&tl::functions::contacts::ImportContacts { contacts })
            .await
    }

    /// Add an existing user to the account's contacts.
    ///
    /// Returns the raw [`Updates`](tl::enums::Updates) produced by Telegram.
    pub async fn add_contact<U: Into<PeerRef>>(
        &self,
        user: U,
        first_name: &str,
        last_name: &str,
        phone: &str,
    ) -> Result<tl::enums::Updates, InvocationError> {
        self.invoke(&tl::functions::contacts::AddContact {
            add_phone_privacy_exception: false,
            id: user.into().into(),
            first_name: first_name.to_string(),
            last_name: last_name.to_string(),
            phone: phone.to_string(),
            note: None,
        })
        .await
    }

    /// Delete users from the account's contacts.
    pub async fn delete_contacts<U: Into<PeerRef>>(
        &self,
        users: impl IntoIterator<Item = U>,
    ) -> Result<tl::enums::Updates, InvocationError> {
        let id = users.into_iter().map(|u| u.into().into()).collect();
        self.invoke(&tl::functions::contacts::DeleteContacts { id })
            .await
    }
}
