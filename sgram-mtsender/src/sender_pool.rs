// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};
use std::ops::{ControlFlow, Deref};
use std::sync::Arc;
use std::{fmt, panic};

use sgram_mtproto::{mtp, transport};
use sgram_session::Session;
use sgram_session::types::DcOption;
use sgram_session::updates::UpdatesLike;
use sgram_tl_types::{self as tl, enums};
use tokio::task::AbortHandle;
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinSet,
};

use crate::configuration::ConnectionParams;
use crate::errors::ReadError;
use crate::{InvocationError, Sender, ServerAddr, connect, connect_with_auth};

type PoolSender = Sender<PoolTransport, mtp::Encrypted>;

enum PoolTransport {
    Full(transport::Full),
    #[cfg(feature = "proxy")]
    Mtproxy(Box<transport::Obfuscated<transport::Abridged>>),
    #[cfg(feature = "proxy")]
    MtproxyPadded(Box<transport::Obfuscated<transport::Intermediate>>),
}

impl transport::Transport for PoolTransport {
    fn pack(&mut self, buffer: &mut sgram_crypto::DequeBuffer<u8>) {
        match self {
            Self::Full(transport) => transport.pack(buffer),
            #[cfg(feature = "proxy")]
            Self::Mtproxy(transport) => transport.pack(buffer),
            #[cfg(feature = "proxy")]
            Self::MtproxyPadded(transport) => transport.pack(buffer),
        }
    }

    fn unpack(&mut self, buffer: &mut [u8]) -> Result<transport::UnpackedOffset, transport::Error> {
        match self {
            Self::Full(transport) => transport.unpack(buffer),
            #[cfg(feature = "proxy")]
            Self::Mtproxy(transport) => transport.unpack(buffer),
            #[cfg(feature = "proxy")]
            Self::MtproxyPadded(transport) => transport.unpack(buffer),
        }
    }
}

#[cfg(feature = "proxy")]
fn mtproxy_secret(url: &url::Url) -> std::io::Result<([u8; 16], bool)> {
    use std::io::{self, ErrorKind};

    let mut secrets = url.query_pairs().filter(|(key, _)| key == "secret");
    let invalid = || io::Error::new(ErrorKind::InvalidInput, "invalid MTProxy secret");
    let (_, secret) = secrets.next().ok_or_else(invalid)?;
    if secrets.next().is_some() || !secret.is_ascii() {
        return Err(invalid());
    }
    let (hex, padded) = match secret.len() {
        32 => (secret.as_ref(), false),
        34 if secret[..2].eq_ignore_ascii_case("dd") => (&secret[2..], true),
        n if n >= 42 && secret[..2].eq_ignore_ascii_case("ee") => {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "MTProxy fake TLS is unsupported",
            ));
        }
        _ => return Err(invalid()),
    };
    let key = sgram_crypto::hex::opt_from_hex(hex)
        .and_then(|key| key.try_into().ok())
        .ok_or_else(invalid)?;
    Ok((key, padded))
}

type InvokeResponse = Vec<u8>;

enum Request {
    Invoke {
        dc_id: i32,
        body: Vec<u8>,
        tx: oneshot::Sender<Result<InvokeResponse, InvocationError>>,
    },
    Disconnect {
        dc_id: i32,
    },
    Quit,
}

struct Rpc {
    body: Vec<u8>,
    tx: oneshot::Sender<Result<InvokeResponse, InvocationError>>,
}

struct ConnectionInfo {
    dc_id: i32,
    rpc_tx: mpsc::UnboundedSender<Rpc>,
    abort_handle: AbortHandle,
}

/// A fat [`SenderPoolHandle`] with additional metadata from its attached [`SenderPoolRunner`].
#[derive(Clone)]
pub struct SenderPoolFatHandle {
    /// The inner thin handle that self can be derefed into.
    ///
    /// The rest of fields can be dropped if they are no longer needed.
    pub thin: SenderPoolHandle,
    /// The session in use by the attached [`SenderPoolRunner`].
    ///
    /// The runner will read and persist datacenter options in it.
    pub session: Arc<dyn Session>,
    /// Developer's [Application Identifier](https://core.telegram.org/myapp).
    ///
    /// The [`SenderPoolRunner`] will make use of this value when it needs
    /// to invoke [`tl::functions::InitConnection`] after creating a new connection.
    pub api_id: i32,
}

/// Cheaply cloneable handle to interact with its [`SenderPoolRunner`].
#[derive(Clone)]
pub struct SenderPoolHandle(mpsc::UnboundedSender<Request>, std::time::Duration);

/// Builder to configure the runner to drive I/O and linked handles.
pub struct SenderPool {
    /// The single mutable instance responsible for driving I/O.
    ///
    /// Connections are created on-demand, so any errors while the pool
    /// is running can only be retrieved with one of the [`SenderPool::handle`]s.
    pub runner: SenderPoolRunner,
    /// Starting fat handle attached to the [`SenderPool::runner`].
    ///
    /// Handles are the only way to interact with the runner once it's running.
    pub handle: SenderPoolFatHandle,
    /// The single mutable channel through which updates received
    /// from the network by the [`SenderPool::runner`] are delivered.
    ///
    /// Update handling must be processed in a sequential manner,
    /// so this is a separate instance with no way to clone it.
    pub updates: mpsc::UnboundedReceiver<UpdatesLike>,
}

/// Manages and runs a pool of zero or more [`Sender`]s.
///
/// Use [`SenderPool::new`] to create an instance of this type and associated channels.
pub struct SenderPoolRunner {
    session: Arc<dyn Session>,
    api_id: i32,
    connection_params: ConnectionParams,
    request_rx: mpsc::UnboundedReceiver<Request>,
    updates_tx: mpsc::UnboundedSender<UpdatesLike>,
    connections: Vec<ConnectionInfo>,
    connection_pool: JoinSet<Result<(), ReadError>>,
}

impl Deref for SenderPoolFatHandle {
    type Target = SenderPoolHandle;

    fn deref(&self) -> &Self::Target {
        &self.thin
    }
}

impl SenderPoolHandle {
    /// Communicate with the running [`SenderPoolRunner`] instance
    /// to invoke the serialized request body in the specified datacenter.
    pub async fn invoke_in_dc(
        &self,
        dc_id: i32,
        body: Vec<u8>,
    ) -> Result<InvokeResponse, InvocationError> {
        let (tx, rx) = oneshot::channel();
        self.0
            .send(Request::Invoke { dc_id, body, tx })
            .map_err(|_| InvocationError::Dropped)?;
        tokio::time::timeout(self.1, rx)
            .await
            .map_err(|_| {
                InvocationError::Io(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "RPC timed out; delivery may be unknown",
                ))
            })?
            .map_err(|_| InvocationError::Dropped)?
    }

    /// Communicate with the running [`SenderPoolRunner`] instance
    /// to drop any active connections to the given datacenter.
    ///
    /// Has no effect if there was no connection to the datacenter.
    ///
    /// This is useful after datacenter migrations during sign in,
    /// when the old connection is known to not be needed anymore.
    pub fn disconnect_from_dc(&self, dc_id: i32) -> bool {
        self.0.send(Request::Disconnect { dc_id }).is_ok()
    }

    /// Communicate with the running [`SenderPoolRunner`] instance
    /// to drop all active connections and gracefully stop running.
    pub fn quit(&self) -> bool {
        self.0.send(Request::Quit).is_ok()
    }
}

impl SenderPool {
    /// Creates a new sender pool instance with default configuration,
    /// attached to the given session and using the provided
    /// [Application Identifier](https://core.telegram.org/myapp)
    /// belonging to the developer.
    ///
    /// Session instance **should not** be reused by multiple pools at the same time.
    /// The session instance will only be used to query datacenter options and persist
    /// any permanent Authorization Keys generated for previously-unconncected datacenters.
    pub fn new<S: Session + 'static>(session: Arc<S>, api_id: i32) -> Self {
        Self::with_configuration(session, api_id, Default::default())
    }

    /// Creates a new sender pool with non-[`ConnectionParams::default`] configuration.
    pub fn with_configuration<S: Session + 'static>(
        session: Arc<S>,
        api_id: i32,
        connection_params: ConnectionParams,
    ) -> Self {
        let (request_tx, request_rx) = mpsc::unbounded_channel();
        let (updates_tx, updates_rx) = mpsc::unbounded_channel();
        let session = session as Arc<dyn Session>;
        let thin = SenderPoolHandle(request_tx, connection_params.request_timeout);

        Self {
            runner: SenderPoolRunner {
                session: Arc::clone(&session),
                api_id,
                connection_params,
                request_rx,
                updates_tx,
                connections: Vec::new(),
                connection_pool: JoinSet::new(),
            },
            handle: SenderPoolFatHandle {
                thin,
                session,
                api_id,
            },
            updates: updates_rx,
        }
    }
}

impl SenderPoolRunner {
    /// Run the sender pool until [`SenderPoolHandle::quit`] is called or the returned future is dropped.
    ///
    /// Connections will be initiated on-demand whenever the first request to a datacenter is made.
    pub async fn run(mut self) {
        loop {
            tokio::select! {
                biased;
                completion = self.connection_pool.join_next(), if !self.connection_pool.is_empty() => {
                    if let Err(err) = completion.unwrap()
                        && let Ok(reason) = err.try_into_panic()
                    {
                        panic::resume_unwind(reason);
                    }
                    self.connections
                        .retain(|connection| !connection.abort_handle.is_finished());
                }
                request = self.request_rx.recv() => {
                    let flow = if let Some(request) = request {
                        self.process_request(request).await
                    } else {
                        ControlFlow::Break(())
                    };
                    match flow {
                        ControlFlow::Continue(_) => continue,
                        ControlFlow::Break(_) => break,
                    }
                }
            }
        }

        self.connections.clear(); // drop all channels to cause the `run_sender` loops to stop
        self.connection_pool.join_all().await;
    }

    async fn process_request(&mut self, request: Request) -> ControlFlow<()> {
        match request {
            Request::Invoke { dc_id, body, tx } => {
                if tx.is_closed() {
                    return ControlFlow::Continue(());
                }
                let Some(mut dc_option) = self.session.dc_option(dc_id) else {
                    let _ = tx.send(Err(InvocationError::InvalidDc));
                    return ControlFlow::Continue(());
                };

                let existing = self
                    .connections
                    .iter()
                    .find(|connection| connection.dc_id == dc_id && !connection.rpc_tx.is_closed());
                let connection = match existing {
                    Some(connection) => connection,
                    None => {
                        let sender = match tokio::time::timeout(
                            self.connection_params.connect_timeout,
                            self.connect_sender(&dc_option),
                        )
                        .await
                        .unwrap_or_else(|_| {
                            Err(std::io::Error::new(
                                std::io::ErrorKind::TimedOut,
                                "connection initialization timed out",
                            )
                            .into())
                        }) {
                            Ok(t) => t,
                            Err(e) => {
                                let error = match e {
                                    InvocationError::DeliveryUnknown(error) => error.into(),
                                    error => error,
                                };
                                let _ = tx.send(Err(error));
                                return ControlFlow::Continue(());
                            }
                        };

                        dc_option = self.session.dc_option(dc_id).unwrap_or(dc_option);
                        dc_option.auth_key = Some(sender.auth_key());
                        if let Err(error) = self.session.set_dc_option(&dc_option).await {
                            let _ = tx.send(Err(InvocationError::Io(error)));
                            return ControlFlow::Continue(());
                        }

                        let (rpc_tx, rpc_rx) = mpsc::unbounded_channel();
                        let abort_handle = self.connection_pool.spawn(run_sender(
                            sender,
                            rpc_rx,
                            self.updates_tx.clone(),
                            Arc::clone(&self.session),
                            dc_id,
                        ));
                        self.connections.push(ConnectionInfo {
                            dc_id,
                            rpc_tx,
                            abort_handle,
                        });
                        self.connections.last().unwrap()
                    }
                };
                if !tx.is_closed()
                    && let Err(error) = connection.rpc_tx.send(Rpc { body, tx })
                {
                    let _ = error.0.tx.send(Err(std::io::Error::new(
                        std::io::ErrorKind::NotConnected,
                        "connection closed before queuing request",
                    )
                    .into()));
                }
                ControlFlow::Continue(())
            }
            Request::Disconnect { dc_id } => {
                self.connections.retain(|connection| {
                    if connection.dc_id == dc_id {
                        connection.abort_handle.abort();
                        false
                    } else {
                        true
                    }
                });
                ControlFlow::Continue(())
            }
            Request::Quit => ControlFlow::Break(()),
        }
    }

    async fn connect_sender(
        &mut self,
        dc_option: &DcOption,
    ) -> Result<PoolSender, InvocationError> {
        let address = if self.connection_params.use_ipv6 {
            dc_option.ipv6.into()
        } else {
            dc_option.ipv4.into()
        };

        let direct = ServerAddr::Tcp { address };
        #[cfg(feature = "proxy")]
        let (addr, mtproxy, client_proxy) = if let Some(proxy) = &self.connection_params.proxy_url {
            let url = crate::net::parse_proxy(proxy)?;
            if url.scheme() == "mtproto" {
                let (secret, padded) = mtproxy_secret(&url)?;
                let dc_id = i16::try_from(dc_option.id).map_err(|_| InvocationError::InvalidDc)?;
                let address = crate::net::proxy_address(&url).await?;
                let proxy = tl::types::InputClientProxy {
                    address: url.host_str().unwrap_or_default().into(),
                    port: i32::from(address.port()),
                };
                (
                    ServerAddr::Tcp { address },
                    Some((secret, padded, dc_id)),
                    Some(proxy.into()),
                )
            } else {
                (
                    ServerAddr::Proxied {
                        address,
                        proxy: proxy.clone(),
                    },
                    None,
                    None,
                )
            }
        } else {
            (direct, None, None)
        };
        #[cfg(not(feature = "proxy"))]
        let (addr, client_proxy) = (direct, None);

        let transport = || {
            #[cfg(feature = "proxy")]
            if let Some((secret, padded, dc_id)) = mtproxy {
                return if padded {
                    PoolTransport::MtproxyPadded(Box::new(transport::Obfuscated::for_proxy(
                        transport::Intermediate::padded(),
                        &secret,
                        dc_id,
                    )))
                } else {
                    PoolTransport::Mtproxy(Box::new(transport::Obfuscated::for_proxy(
                        transport::Abridged::new(),
                        &secret,
                        dc_id,
                    )))
                };
            }
            PoolTransport::Full(transport::Full::new())
        };

        let init_connection = tl::functions::InvokeWithLayer {
            layer: tl::LAYER,
            query: tl::functions::InitConnection {
                api_id: self.api_id,
                device_model: self.connection_params.device_model.clone(),
                system_version: self.connection_params.system_version.clone(),
                app_version: self.connection_params.app_version.clone(),
                system_lang_code: self.connection_params.system_lang_code.clone(),
                lang_pack: "".into(),
                lang_code: self.connection_params.lang_code.clone(),
                proxy: client_proxy,
                params: None,
                query: tl::functions::help::GetConfig {},
            },
        };

        let mut sender = if let Some(auth_key) = dc_option.auth_key {
            connect_with_auth(transport(), addr.clone(), auth_key).await?
        } else {
            connect(transport(), addr.clone()).await?
        };

        let enums::Config::Config(remote_config) = match sender.invoke(&init_connection).await {
            Ok(config) => config,
            Err(InvocationError::Transport(transport::Error::BadStatus { status: 404 })) => {
                sender = connect(transport(), addr).await?;
                sender.invoke(&init_connection).await?
            }
            Err(e) => return Err(e),
        };

        self.update_config(remote_config).await?;

        Ok(sender)
    }

    async fn update_config(&mut self, config: tl::types::Config) -> Result<(), InvocationError> {
        for option in config
            .dc_options
            .iter()
            .map(|tl::enums::DcOption::Option(option)| option)
            .filter(|option| !option.media_only && !option.tcpo_only && option.r#static)
        {
            let port = u16::try_from(option.port)
                .ok()
                .filter(|p| *p != 0)
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid DC port")
                })?;
            let mut dc_option = self
                .session
                .dc_option(option.id)
                .unwrap_or_else(|| DcOption {
                    id: option.id,
                    ipv4: SocketAddrV4::new(Ipv4Addr::from_bits(0), 0),
                    ipv6: SocketAddrV6::new(Ipv6Addr::from_bits(0), 0, 0, 0),
                    auth_key: None,
                });
            if option.ipv6 {
                dc_option.ipv6 = SocketAddrV6::new(
                    option.ip_address.parse().map_err(|_| {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid DC IPv6")
                    })?,
                    port,
                    0,
                    0,
                );
            } else {
                dc_option.ipv4 = SocketAddrV4::new(
                    option.ip_address.parse().map_err(|_| {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid DC IPv4")
                    })?,
                    port,
                );
                if dc_option.ipv6.ip().is_unspecified()
                    || dc_option.ipv6.ip().to_ipv4_mapped().is_some()
                {
                    dc_option.ipv6 = SocketAddrV6::new(
                        dc_option.ipv4.ip().to_ipv6_mapped(),
                        dc_option.ipv4.port(),
                        0,
                        0,
                    )
                }
            }
            self.session.set_dc_option(&dc_option).await?;
        }
        Ok(())
    }
}

async fn run_sender(
    mut sender: PoolSender,
    mut rpc_rx: mpsc::UnboundedReceiver<Rpc>,
    updates: mpsc::UnboundedSender<UpdatesLike>,
    session: Arc<dyn Session>,
    dc_id: i32,
) -> Result<(), ReadError> {
    loop {
        tokio::select! {
            step = sender.step() => match step {
                Ok(all_new_updates) => all_new_updates.into_iter().for_each(|new_updates| {
                    let _ = updates.send(new_updates);
                }),
                Err(err) => {
                    rpc_rx.close();
                    while let Ok(rpc) = rpc_rx.try_recv() {
                        let _ = rpc.tx.send(Err(std::io::Error::new(
                            std::io::ErrorKind::NotConnected,
                            "connection closed before sending request",
                        )
                        .into()));
                    }
                    if dc_id == session.home_dc_id() {
                        let _ = updates.send(UpdatesLike::ConnectionClosed);
                    }
                    break Err(err)
                },
            },
            rpc = rpc_rx.recv() => match rpc {
                Some(rpc) if !rpc.tx.is_closed() => sender.enqueue_body(rpc.body, rpc.tx),
                Some(_) => (),
                None => break Ok(()),
            },
        }
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invoke { dc_id, body, tx } => f
                .debug_struct("Invoke")
                .field("dc_id", dc_id)
                .field(
                    "request",
                    &body[..4]
                        .try_into()
                        .map(|constructor_id| tl::name_for_id(u32::from_le_bytes(constructor_id)))
                        .unwrap_or("?"),
                )
                .field("tx", tx)
                .finish(),
            Self::Disconnect { dc_id } => {
                f.debug_struct("Disconnect").field("dc_id", dc_id).finish()
            }
            Self::Quit => write!(f, "Quit"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgram_session::storages::MemorySession;
    use std::time::Duration;
    use tl::Serializable;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn direct_ipv4_and_ipv6_report_the_configured_deadlines() {
        for use_ipv6 in [false, true] {
            let listener = TcpListener::bind(if use_ipv6 { "[::1]:0" } else { "127.0.0.1:0" })
                .await
                .unwrap();
            let addr = listener.local_addr().unwrap();
            let session = Arc::new(MemorySession::default());
            let dc = session.home_dc_id();
            let mut option = session.dc_option(dc).unwrap();
            match addr {
                std::net::SocketAddr::V4(addr) => option.ipv4 = addr,
                std::net::SocketAddr::V6(addr) => option.ipv6 = addr,
            }
            session.set_dc_option(&option).await.unwrap();
            let short = Duration::from_millis(100);
            let long = Duration::from_secs(2);
            let expected = if use_ipv6 {
                "RPC timed out; delivery may be unknown"
            } else {
                "connection initialization timed out"
            };
            let pool = SenderPool::with_configuration(
                session,
                1,
                ConnectionParams {
                    use_ipv6,
                    connect_timeout: if use_ipv6 { long } else { short },
                    request_timeout: if use_ipv6 { short } else { long },
                    ..Default::default()
                },
            );
            let runner = tokio::spawn(pool.runner.run());
            let request = pool
                .handle
                .invoke_in_dc(dc, tl::functions::Ping { ping_id: 1 }.to_bytes());
            let accepted = tokio::time::timeout(Duration::from_secs(2), listener.accept());
            let (result, peer) = tokio::join!(request, accepted);
            drop(peer.unwrap().unwrap());
            assert!(matches!(result, Err(InvocationError::Io(error))
                if error.kind() == std::io::ErrorKind::TimedOut
                    && error.to_string() == expected));
            assert!(pool.handle.quit());
            runner.await.unwrap();
        }
    }

    #[cfg(feature = "proxy")]
    #[test]
    fn parses_regular_and_padded_mtproxy_secrets_without_exposing_them() {
        let hex = "000102030405060708090a0b0c0d0e0f";
        let parse = |secret: &str| {
            let url = url::Url::parse(&format!("mtproto://127.0.0.1:443?secret={secret}")).unwrap();
            mtproxy_secret(&url)
        };
        let key = std::array::from_fn(|i| i as u8);
        assert_eq!(parse(hex).unwrap(), (key, false));
        assert_eq!(parse(&format!("dd{hex}")).unwrap(), (key, true));
        assert!(
            !parse("private-fixture")
                .unwrap_err()
                .to_string()
                .contains("fixture")
        );
    }
}
