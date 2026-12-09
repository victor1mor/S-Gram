// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use log::info;
use tokio::net::TcpStream;
pub use tokio::net::tcp::{ReadHalf, WriteHalf};

use super::ServerAddr;

pub enum NetStream {
    Tcp(TcpStream),
    #[cfg(feature = "proxy")]
    ProxySocks5(tokio_socks::tcp::Socks5Stream<TcpStream>),
}

impl NetStream {
    pub(crate) fn split(&mut self) -> (ReadHalf<'_>, WriteHalf<'_>) {
        match self {
            Self::Tcp(stream) => stream.split(),
            #[cfg(feature = "proxy")]
            Self::ProxySocks5(stream) => stream.split(),
        }
    }

    pub(crate) async fn connect(addr: &ServerAddr) -> Result<Self, std::io::Error> {
        info!("connecting...");
        match addr {
            ServerAddr::Tcp { address } => Ok(NetStream::Tcp(TcpStream::connect(address).await?)),
            #[cfg(feature = "proxy")]
            ServerAddr::Proxied { address, proxy } => {
                Self::connect_proxy_stream(address, proxy).await
            }
        }
    }

    #[cfg(feature = "proxy")]
    async fn connect_proxy_stream(
        addr: &std::net::SocketAddr,
        proxy_url: &str,
    ) -> Result<NetStream, std::io::Error> {
        use std::io::{self, ErrorKind};

        let proxy = parse_proxy(proxy_url)?;
        let scheme = proxy.scheme();
        let username = proxy.username();
        let password = proxy.password().unwrap_or("");
        let proxy_addr = proxy_address(&proxy).await?;

        match scheme {
            "socks5" => {
                if username.is_empty() {
                    Ok(NetStream::ProxySocks5(
                        tokio_socks::tcp::Socks5Stream::connect(proxy_addr, addr)
                            .await
                            .map_err(|err| io::Error::new(ErrorKind::ConnectionAborted, err))?,
                    ))
                } else {
                    Ok(NetStream::ProxySocks5(
                        tokio_socks::tcp::Socks5Stream::connect_with_password(
                            proxy_addr, addr, username, password,
                        )
                        .await
                        .map_err(|err| io::Error::new(ErrorKind::ConnectionAborted, err))?,
                    ))
                }
            }
            "socks4" => {
                if username.is_empty() {
                    Ok(NetStream::Tcp(
                        tokio_socks::tcp::Socks4Stream::connect(proxy_addr, addr)
                            .await
                            .map_err(|err| io::Error::new(ErrorKind::ConnectionAborted, err))?
                            .into_inner(),
                    ))
                } else {
                    Ok(NetStream::Tcp(
                        tokio_socks::tcp::Socks4Stream::connect_with_userid(
                            proxy_addr, addr, username,
                        )
                        .await
                        .map_err(|err| io::Error::new(ErrorKind::ConnectionAborted, err))?
                        .into_inner(),
                    ))
                }
            }
            "http" => {
                let mut stream = TcpStream::connect(proxy_addr).await?;
                let target_host = match addr.ip() {
                    std::net::IpAddr::V4(ip) => ip.to_string(),
                    std::net::IpAddr::V6(ip) => format!("[{ip}]"),
                };
                let target_port = addr.port();

                if username.is_empty() {
                    async_http_proxy::http_connect_tokio(&mut stream, &target_host, target_port)
                        .await
                        .map_err(|err| io::Error::new(ErrorKind::ConnectionAborted, err))?;
                } else {
                    async_http_proxy::http_connect_tokio_with_basic_auth(
                        &mut stream,
                        &target_host,
                        target_port,
                        username,
                        password,
                    )
                    .await
                    .map_err(|err| io::Error::new(ErrorKind::ConnectionAborted, err))?;
                }

                Ok(NetStream::Tcp(stream))
            }
            scheme => Err(io::Error::new(
                ErrorKind::ConnectionAborted,
                format!("proxy scheme not supported: {}", scheme),
            )),
        }
    }
}

#[cfg(feature = "proxy")]
pub(crate) fn parse_proxy(value: &str) -> Result<url::Url, std::io::Error> {
    url::Url::parse(value)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid proxy URL"))
}

#[cfg(feature = "proxy")]
pub(crate) async fn proxy_address(
    proxy: &url::Url,
) -> Result<std::net::SocketAddr, std::io::Error> {
    use std::io::{self, ErrorKind};

    let host = proxy
        .host()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "proxy URL has no host"))?;
    let port = proxy
        .port_or_known_default()
        .filter(|port| *port != 0)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "proxy URL has no valid port"))?;
    resolver_proxy(host, port).await
}

#[cfg(feature = "proxy")]
async fn resolver_proxy(
    host: url::Host<&str>,
    port: u16,
) -> Result<std::net::SocketAddr, std::io::Error> {
    use std::{
        io::{self, ErrorKind},
        net::{IpAddr, SocketAddr},
    };
    use url::Host;

    match host {
        Host::Domain(domain) => {
            let proxy_addr = tokio::net::lookup_host((domain, port))
                .await?
                .next()
                .ok_or_else(|| {
                    io::Error::new(
                        ErrorKind::NotFound,
                        format!("proxy host did not return any ip address: {domain}"),
                    )
                })?;
            Ok(proxy_addr)
        }
        Host::Ipv4(v4) => Ok(SocketAddr::new(IpAddr::from(v4), port)),
        Host::Ipv6(v6) => Ok(SocketAddr::new(IpAddr::from(v6), port)),
    }
}

#[cfg(all(test, feature = "proxy"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn proxy_resolver_resolves_localhost_to_loopback() {
        let url = url::Url::parse("socks5://localhost:1080").unwrap();
        let host = url.host().unwrap();
        let port = url.port().unwrap();
        let addr = resolver_proxy(host, port).await.unwrap();
        assert!(
            addr.ip().is_loopback(),
            "expected loopback ip, got {}",
            addr.ip()
        );
        assert_eq!(addr.port(), 1080);
    }
    #[tokio::test]
    async fn http_connect_uses_an_ipv6_authority_and_authenticates() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = format!("http://example:fixture@{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(stream.read_u8().await.unwrap());
                assert!(request.len() < 512);
            }
            let request = String::from_utf8(request).unwrap();
            assert!(request.starts_with("CONNECT [::1]:443 HTTP/1.1\r\n"));
            assert!(
                request
                    .to_ascii_lowercase()
                    .contains("proxy-authorization: basic ")
            );
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        });
        let addr = ServerAddr::Proxied {
            address: "[::1]:443".parse().unwrap(),
            proxy,
        };
        assert!(!format!("{addr:?}").contains("fixture"));
        tokio::time::timeout(std::time::Duration::from_secs(2), NetStream::connect(&addr))
            .await
            .unwrap()
            .unwrap();
        server.await.unwrap();
    }
    #[tokio::test]
    async fn socks5_negotiates_a_real_ipv4_tunnel() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = format!("socks5://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut handshake = [0; 3];
            stream.read_exact(&mut handshake).await.unwrap();
            assert_eq!(handshake, [5, 1, 0]);
            stream.write_all(&[5, 0]).await.unwrap();
            let mut request = [0; 10];
            stream.read_exact(&mut request).await.unwrap();
            assert_eq!(request, [5, 1, 0, 1, 127, 0, 0, 1, 1, 187]);
            stream
                .write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0])
                .await
                .unwrap();
            stream.read_u8().await.unwrap()
        });
        let mut stream = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            NetStream::connect(&ServerAddr::Proxied {
                address: "127.0.0.1:443".parse().unwrap(),
                proxy,
            }),
        )
        .await
        .unwrap()
        .unwrap();
        stream.split().1.write_u8(237).await.unwrap();
        assert_eq!(server.await.unwrap(), 237);
    }
}
