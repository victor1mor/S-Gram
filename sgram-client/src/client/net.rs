// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::num::NonZeroU32;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use log::info;
use sgram_mtsender::{InvocationError, SenderPoolFatHandle};
use sgram_tl_types::{self as tl, Deserializable};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep, timeout_at},
};

use super::{Client, ClientConfiguration, ClientInner, RetryContext};

/// Method implementations directly related with network connectivity.
impl Client {
    /// Creates and returns a new client instance upon successful connection to Telegram.
    ///
    /// If the session in the configuration did not have an authorization key, a new one
    /// will be created and the session will be saved with it.
    ///
    /// The connection will be initialized with the data from the input configuration.
    ///
    /// The [`sgram_mtsender::SenderPoolHandle`] does not keep a reference to the [`sgram_session::Session`]
    /// or `api_id`, but the [`SenderPool`](sgram_mtsender::SenderPool) itself does, so the latter is used as input to guarantee
    /// that the values are correctly shared between the pool and the client handles.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    /// use sgram_client::Client;
    /// use sgram_session::storages::MemorySession; // avoid this storage outside tests!
    /// use sgram_mtsender::SenderPool;
    ///
    /// // Note: these are example values and are not actually valid.
    /// //       Obtain your own with the developer's phone at https://my.telegram.org.
    /// const API_ID: i32 = 932939;
    ///
    /// # async fn f() -> Result<(), Box<dyn std::error::Error>> {
    /// let session = Arc::new(MemorySession::default());
    /// let pool = SenderPool::new(Arc::clone(&session), API_ID);
    /// let client = Client::new(pool.handle);
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(sender_pool: SenderPoolFatHandle) -> Self {
        Self::with_configuration(sender_pool, Default::default())
    }

    /// Like [`Self::new`] but with a custom [`ClientConfiguration`].
    pub fn with_configuration(
        sender_pool: SenderPoolFatHandle,
        configuration: ClientConfiguration,
    ) -> Self {
        // TODO Sender doesn't have a way to handle backpressure yet
        Self(Arc::new(ClientInner {
            session: sender_pool.session,
            api_id: sender_pool.api_id,
            handle: sender_pool.thin,
            configuration,
            auth_copied_to_dcs: Mutex::new(Vec::new()),
        }))
    }

    /// Invoke a raw API call. This directly sends the request to Telegram's servers.
    ///
    /// Using function definitions corresponding to a different layer is likely to cause the
    /// responses to the request to not be understood.
    ///
    /// <div class="warning">
    ///
    /// This method is **not** part of the stability guarantees of semantic
    /// versioning. It **may** break during *minor* version changes (but not on patch version
    /// changes). Use with care.
    ///
    /// </div>
    ///
    /// # Examples
    ///
    /// ```
    /// # async fn f(client: sgram_client::Client) -> Result<(), Box<dyn std::error::Error>> {
    /// use sgram_tl_types as tl;
    ///
    /// dbg!(client.invoke(&tl::functions::Ping { ping_id: 0 }).await?);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn invoke<R: tl::RemoteCall>(
        &self,
        request: &R,
    ) -> Result<R::Return, InvocationError> {
        let dc_id = self.0.session.home_dc_id();
        let response = match self.invoke_in_dc(dc_id, request).await {
            Err(InvocationError::Rpc(error)) if error.code == 303 && error.is("USER_MIGRATE") => {
                let target = self.migration_target(dc_id, error.value)?;
                let response = match self.invoke_in_dc(target, request).await {
                    Err(error) if error.is("AUTH_KEY_UNREGISTERED") => {
                        self.copy_auth_to_dc(target).await?;
                        self.invoke_in_dc(target, request).await?
                    }
                    result => result?,
                };

                if self.0.session.home_dc_id() == dc_id {
                    self.0.session.set_home_dc_id(target).await?;
                    self.0.handle.disconnect_from_dc(dc_id);
                }
                response
            }
            result => result?,
        };
        Ok(response)
    }

    /// Like [`Self::invoke`], but in the specified DC.
    ///
    /// <div class="warning">
    ///
    /// This method is **not** part of the stability guarantees of semantic
    /// versioning. It **may** break during *minor* version changes (but not on patch version
    /// changes). Use with care.
    ///
    /// </div>
    pub async fn invoke_in_dc<R: tl::RemoteCall>(
        &self,
        dc_id: i32,
        request: &R,
    ) -> Result<R::Return, InvocationError> {
        self.do_invoke_in_dc(dc_id, request.to_bytes())
            .await
            .and_then(|body| R::Return::from_bytes(&body).map_err(|e| e.into()))
    }

    async fn do_invoke_in_dc(
        &self,
        dc_id: i32,
        request_body: Vec<u8>,
    ) -> Result<Vec<u8>, InvocationError> {
        let deadline = Instant::now() + Duration::from_secs(120);
        timeout_at(
            deadline,
            self.invoke_with_retries(dc_id, request_body, deadline),
        )
        .await
        .map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "RPC retry deadline exceeded; delivery may be unknown",
            )
        })?
    }

    async fn invoke_with_retries(
        &self,
        dc_id: i32,
        request_body: Vec<u8>,
        deadline: Instant,
    ) -> Result<Vec<u8>, InvocationError> {
        let mut retry_context = RetryContext {
            fail_count: NonZeroU32::new(1).unwrap(),
            slept_so_far: Duration::default(),
            error: InvocationError::Dropped,
        };

        loop {
            match self
                .0
                .handle
                .invoke_in_dc(dc_id, request_body.clone())
                .await
            {
                Ok(response) => break Ok(response),
                Err(InvocationError::Io(error)) if error.kind() == std::io::ErrorKind::TimedOut => {
                    break Err(InvocationError::Io(error));
                }
                Err(InvocationError::DeliveryUnknown(error)) if !safe_to_repeat(&request_body) => {
                    break Err(InvocationError::DeliveryUnknown(error));
                }
                Err(e) => {
                    retry_context.error = e;
                    match self
                        .0
                        .configuration
                        .retry_policy
                        .should_retry(&retry_context)
                    {
                        ControlFlow::Continue(delay) => {
                            let Some(delay) = retry_delay(
                                &retry_context.error,
                                delay,
                                deadline.saturating_duration_since(Instant::now()),
                            ) else {
                                break Err(retry_context.error);
                            };
                            info!(
                                "sleeping on {} for {:?} before retrying",
                                retry_context.error, delay,
                            );
                            sleep(delay).await;
                            retry_context.fail_count = retry_context.fail_count.saturating_add(1);
                            retry_context.slept_so_far += delay;
                            continue;
                        }
                        ControlFlow::Break(()) => break Err(retry_context.error),
                    }
                }
            }
        }
    }

    pub(crate) fn migration_target(
        &self,
        from: i32,
        value: Option<u32>,
    ) -> Result<i32, InvocationError> {
        value
            .and_then(|value| i32::try_from(value).ok())
            .filter(|&id| id > 0 && id != from && self.0.session.dc_option(id).is_some())
            .ok_or(InvocationError::InvalidDc)
    }

    pub(crate) async fn copy_auth_to_dc(&self, target_dc_id: i32) -> Result<(), InvocationError> {
        let mut auth_copied_to_dcs = self.0.auth_copied_to_dcs.lock().await;
        if auth_copied_to_dcs.contains(&target_dc_id) {
            return Ok(());
        }

        let home_dc_id = self.0.session.home_dc_id();
        if target_dc_id == home_dc_id {
            return Ok(());
        }

        let tl::enums::auth::ExportedAuthorization::Authorization(exported_auth) = self
            .invoke_in_dc(
                home_dc_id,
                &tl::functions::auth::ExportAuthorization {
                    dc_id: target_dc_id,
                },
            )
            .await?;

        self.invoke_in_dc(
            target_dc_id,
            &tl::functions::auth::ImportAuthorization {
                id: exported_auth.id,
                bytes: exported_auth.bytes,
            },
        )
        .await?;

        auth_copied_to_dcs.push(target_dc_id);

        Ok(())
    }
}

fn safe_to_repeat(body: &[u8]) -> bool {
    use tl::Identifiable;
    use tl::functions::{Ping, help, messages, upload, users};

    let Some(id) = body.first_chunk().map(|id| u32::from_le_bytes(*id)) else {
        return false;
    };
    // ponytail: Only retry reviewed reads and mutations deduplicated by the serialized random IDs.
    // To cover more raw or wrapped RPCs, review each method's Telegram contract first.
    matches!(
        id,
        Ping::CONSTRUCTOR_ID
            | help::GetConfig::CONSTRUCTOR_ID
            | users::GetUsers::CONSTRUCTOR_ID
            | messages::GetHistory::CONSTRUCTOR_ID
            | upload::GetFile::CONSTRUCTOR_ID
            | messages::SendMessage::CONSTRUCTOR_ID
            | messages::SendMedia::CONSTRUCTOR_ID
            | messages::SendMultiMedia::CONSTRUCTOR_ID
            | messages::ForwardMessages::CONSTRUCTOR_ID
    )
}

fn retry_delay(
    error: &InvocationError,
    requested: Duration,
    remaining: Duration,
) -> Option<Duration> {
    let delay = match error {
        InvocationError::Rpc(error) if error.code == 420 => {
            requested.max(Duration::from_secs(u64::from(error.value?)))
        }
        _ => requested,
    };
    (delay < remaining).then_some(delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgram_mtsender::{RpcError, SenderPool};
    use sgram_session::storages::MemorySession;

    #[test]
    fn respects_server_wait_even_with_a_custom_policy_and_preserves_excessive_waits() {
        let wait = InvocationError::Rpc(RpcError {
            code: 420,
            name: "FLOOD_WAIT".into(),
            value: Some(10),
            caused_by: None,
        });
        assert_eq!(
            retry_delay(&wait, Duration::ZERO, Duration::from_secs(11)),
            Some(Duration::from_secs(10)),
        );
        assert_eq!(
            retry_delay(&wait, Duration::ZERO, Duration::from_secs(10)),
            None,
        );
        assert_eq!(
            retry_delay(&wait, Duration::from_secs(12), Duration::from_secs(15)),
            Some(Duration::from_secs(12)),
        );
    }

    #[test]
    fn migration_requires_a_distinct_known_datacenter() {
        let pool = SenderPool::new(Arc::new(MemorySession::default()), 1);
        let client = Client::new(pool.handle);
        assert_eq!(client.migration_target(1, Some(2)).unwrap(), 2);
        for value in [None, Some(0), Some(1), Some(100), Some(u32::MAX)] {
            assert!(matches!(
                client.migration_target(1, value),
                Err(InvocationError::InvalidDc)
            ));
        }
    }

    #[test]
    fn uncertain_delivery_does_not_allow_repeating_unreviewed_mutations() {
        use tl::functions::{Ping, auth, messages};
        use tl::{Identifiable, Serializable};

        assert!(safe_to_repeat(&Ping { ping_id: 0 }.to_bytes()));
        assert!(safe_to_repeat(
            &messages::SendMessage::CONSTRUCTOR_ID.to_le_bytes()
        ));
        assert!(!safe_to_repeat(&auth::LogOut {}.to_bytes()));
        assert!(!safe_to_repeat(&[]));
    }
}
