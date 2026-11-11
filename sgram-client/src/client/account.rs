// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! High-level methods for the `account.*` and `photos.*` API namespaces:
//! editing your own profile, username, online status, privacy settings,
//! profile photos and data-export (takeout) sessions.

use sgram_mtsender::InvocationError;
use sgram_tl_types as tl;

use super::Client;
use crate::media::Uploaded;
use crate::peer::User;

impl Client {
    /// Update the logged-in account's profile. Any field left as `None` is left
    /// unchanged. Returns the updated [`User`].
    ///
    /// Equivalent to Telethon's `update_profile`.
    ///
    /// # Examples
    ///
    /// ```
    /// # async fn f(client: sgram_client::Client) -> Result<(), Box<dyn std::error::Error>> {
    /// client.update_profile(Some("New name"), None, Some("New bio")).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn update_profile(
        &self,
        first_name: Option<&str>,
        last_name: Option<&str>,
        about: Option<&str>,
    ) -> Result<User, InvocationError> {
        let user = self
            .invoke(&tl::functions::account::UpdateProfile {
                first_name: first_name.map(str::to_string),
                last_name: last_name.map(str::to_string),
                about: about.map(str::to_string),
            })
            .await?;
        Ok(User::from_raw(self, user))
    }

    /// Change the account's public username. Pass an empty string to remove it.
    pub async fn set_username(&self, username: &str) -> Result<User, InvocationError> {
        let user = self
            .invoke(&tl::functions::account::UpdateUsername {
                username: username.to_string(),
            })
            .await?;
        Ok(User::from_raw(self, user))
    }

    /// Mark the account as online (`true`) or offline (`false`).
    ///
    /// User accounts are considered online for a short while after this call;
    /// bots do not have an online status.
    pub async fn set_online(&self, online: bool) -> Result<(), InvocationError> {
        self.invoke(&tl::functions::account::UpdateStatus { offline: !online })
            .await
            .map(drop)
    }

    /// Fetch the privacy rules for a given [privacy key](tl::enums::InputPrivacyKey).
    ///
    /// The returned rules are raw; use them together with [`Self::set_privacy`].
    pub async fn get_privacy(
        &self,
        key: tl::enums::InputPrivacyKey,
    ) -> Result<tl::enums::account::PrivacyRules, InvocationError> {
        self.invoke(&tl::functions::account::GetPrivacy { key })
            .await
    }

    /// Replace the privacy rules for a given [privacy key](tl::enums::InputPrivacyKey).
    pub async fn set_privacy(
        &self,
        key: tl::enums::InputPrivacyKey,
        rules: Vec<tl::enums::InputPrivacyRule>,
    ) -> Result<tl::enums::account::PrivacyRules, InvocationError> {
        self.invoke(&tl::functions::account::SetPrivacy { key, rules })
            .await
    }

    /// Set the account's profile photo from a previously [uploaded](Self::upload_file) file.
    ///
    /// Returns the raw [`photos.Photo`](tl::enums::photos::Photo) produced by Telegram.
    ///
    /// Equivalent to Telethon's `upload_profile_photo` (photo variant).
    pub async fn set_profile_photo(
        &self,
        file: Uploaded,
    ) -> Result<tl::enums::photos::Photo, InvocationError> {
        self.invoke(&tl::functions::photos::UploadProfilePhoto {
            fallback: false,
            bot: None,
            file: Some(file.raw),
            video: None,
            video_start_ts: None,
            video_emoji_markup: None,
        })
        .await
    }

    /// Delete profile photos by their [input photo](tl::enums::InputPhoto) references.
    ///
    /// Returns the IDs of the photos that were actually deleted. Equivalent to
    /// Telethon's `delete_profile_photos`.
    pub async fn delete_profile_photos(
        &self,
        photos: Vec<tl::enums::InputPhoto>,
    ) -> Result<Vec<i64>, InvocationError> {
        self.invoke(&tl::functions::photos::DeletePhotos { id: photos })
            .await
    }

    /// Begin a data-export (takeout) session. Requests invoked within a takeout
    /// session are subject to lower flood limits but yield exportable data.
    ///
    /// Returns the raw [`account.Takeout`](tl::enums::account::Takeout) which holds
    /// the takeout id to finish the session with [`Self::finish_takeout_session`].
    pub async fn init_takeout_session(
        &self,
        contacts: bool,
        messages: bool,
        files: bool,
        file_max_size: Option<i64>,
    ) -> Result<tl::enums::account::Takeout, InvocationError> {
        self.invoke(&tl::functions::account::InitTakeoutSession {
            contacts,
            message_users: messages,
            message_chats: messages,
            message_megagroups: messages,
            message_channels: messages,
            files,
            file_max_size: if files { file_max_size } else { None },
        })
        .await
    }

    /// Finish a takeout session previously started with [`Self::init_takeout_session`].
    pub async fn finish_takeout_session(&self, success: bool) -> Result<bool, InvocationError> {
        self.invoke(&tl::functions::account::FinishTakeoutSession { success })
            .await
    }
}
