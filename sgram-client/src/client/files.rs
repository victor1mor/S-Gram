// Copyright 2020 - developers of the `sgram` project.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// https://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or https://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

use std::future::Future;
use std::mem;
#[cfg(feature = "fs")]
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use futures_util::stream::{self, FuturesUnordered, Stream, StreamExt as _};
use sgram_mtsender::InvocationError;
use sgram_tl_types as tl;
#[cfg(feature = "fs")]
use tokio::fs;
use tokio::io::{self, AsyncRead, AsyncReadExt};
use tokio::sync::Mutex as AsyncMutex;

use super::Client;
use crate::media::{Downloadable, Media, Uploaded};
use crate::utils::generate_random_id;

pub const MIN_CHUNK_SIZE: i32 = 4 * 1024;
pub const MAX_CHUNK_SIZE: i32 = 512 * 1024;
const FILE_MIGRATE_ERROR: i32 = 303;
const BIG_FILE_SIZE: usize = 10 * 1024 * 1024;
const WORKER_COUNT: usize = 4;
/// Local resource ceiling, independent of the account's Telegram upload entitlement.
pub const MAX_FILE_SIZE: u64 = 4 * 1024 * 1024 * 1024;

/// Iterator returned by [`Client::iter_download`].
pub struct DownloadIter {
    client: Client,
    done: bool,
    variant: DownloadIterVariant,
}

enum DownloadIterVariant {
    Request(tl::functions::upload::GetFile),
    PreDownloaded(Vec<u8>),
    PreFailed(io::Error),
    Empty,
}

impl DownloadIter {
    /// Changes the chunk size, in bytes, used to make requests. Useful if you only need to get a
    /// small part of a file. By default, `MAX_CHUNK_SIZE` is used.
    ///
    /// # Panics
    ///
    /// Panics if `size` is not divisible by `MIN_CHUNK_SIZE`, or if `size` is not in contained in
    /// the range `MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE`.
    pub fn chunk_size(mut self, size: i32) -> Self {
        assert!((MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&size) && size % MIN_CHUNK_SIZE == 0);
        if let DownloadIterVariant::Request(request) = &mut self.variant {
            request.limit = size
        }
        self
    }

    /// Skips `n` chunks to start downloading a different offset from the file. If you want to
    /// skip less data, modify the `chunk_size` before calling this method, and then reset it to
    /// any value you want.
    pub fn skip_chunks(mut self, n: i32) -> Self {
        if let DownloadIterVariant::Request(request) = &mut self.variant {
            request.offset += request.limit as i64 * (n as i64)
        }
        self
    }

    /// Fetch and return the next chunk.
    pub async fn next(&mut self) -> Result<Option<Vec<u8>>, InvocationError> {
        if self.done {
            return Ok(None);
        }

        let variant = mem::replace(&mut self.variant, DownloadIterVariant::Empty);

        let mut request = match variant {
            DownloadIterVariant::Request(r) => r,
            DownloadIterVariant::PreDownloaded(data) => {
                self.done = true;
                return Ok(Some(data.clone()));
            }
            DownloadIterVariant::PreFailed(error) => {
                return Err(InvocationError::Io(error));
            }
            DownloadIterVariant::Empty => return Ok(None),
        };

        use tl::enums::upload::File;

        // TODO handle maybe FILEREF_UPGRADE_NEEDED
        let mut dc = self.client.0.session.home_dc_id();
        for _ in 0..5 {
            return match self.client.invoke_in_dc(dc, &request).await {
                Ok(File::File(f)) => {
                    if f.bytes.len() < request.limit as usize {
                        self.done = true;
                        if f.bytes.is_empty() {
                            return Ok(None);
                        }
                    }

                    request.offset += request.limit as i64;
                    self.variant = DownloadIterVariant::Request(request);

                    Ok(Some(f.bytes))
                }
                Ok(File::CdnRedirect(_)) => Err(InvocationError::Io(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "CDN redirects are not supported",
                ))),
                Err(InvocationError::Rpc(err)) if &err.name == "AUTH_KEY_UNREGISTERED" => {
                    match self.client.copy_auth_to_dc(dc).await {
                        Ok(_) => continue,
                        Err(e) => Err(e),
                    }
                }
                Err(InvocationError::Rpc(err)) if err.code == FILE_MIGRATE_ERROR => {
                    dc = err
                        .value
                        .and_then(|value| i32::try_from(value).ok())
                        .filter(|id| *id > 0)
                        .ok_or_else(|| {
                            InvocationError::Io(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "invalid migration DC",
                            ))
                        })?;
                    continue;
                }
                Err(e) => Err(e),
            };
        }
        Err(InvocationError::Io(io::Error::other(
            "download migration retry limit exceeded",
        )))
    }
}

/// Method implementations related to uploading or downloading files.
impl Client {
    /// Returns a new iterator over the contents of a media document that will be downloaded.
    ///
    /// # Examples
    ///
    /// ```
    /// # async fn f(downloadable: sgram_client::media::Media, client: sgram_client::Client) -> Result<(), Box<dyn std::error::Error>> {
    /// let mut file_bytes = Vec::new();
    /// let mut download = client.iter_download(&downloadable);
    ///
    /// while let Some(chunk) = download.next().await? {
    ///     file_bytes.extend(chunk);
    /// }
    ///
    /// // The file is now downloaded in-memory, inside `file_bytes`!
    /// # Ok(())
    /// # }
    /// ```
    pub fn iter_download<D: Downloadable>(&self, downloadable: &D) -> DownloadIter {
        if let Some(data) = downloadable.to_data() {
            DownloadIter {
                client: self.clone(),
                done: false,
                variant: DownloadIterVariant::PreDownloaded(data),
            }
        } else if let Some(location) = downloadable.to_raw_input_location() {
            DownloadIter {
                client: self.clone(),
                done: false,
                variant: DownloadIterVariant::Request(tl::functions::upload::GetFile {
                    precise: false,
                    cdn_supported: false,
                    location,
                    offset: 0,
                    limit: MAX_CHUNK_SIZE,
                }),
            }
        } else {
            DownloadIter {
                client: self.clone(),
                done: false,
                variant: DownloadIterVariant::PreFailed(io::Error::other("media not downloadable")),
            }
        }
    }

    /// Downloads a media file into the specified path.
    ///
    /// If the file already exists, it will be overwritten.
    ///
    /// This is a small wrapper around [`Client::iter_download`] for the common case of
    /// wanting to save the file locally.
    ///
    /// # Examples
    ///
    /// ```
    /// # async fn f(downloadable: sgram_client::media::Media, client: sgram_client::Client) -> Result<(), Box<dyn std::error::Error>> {
    /// client.download_media(&downloadable, "/home/username/photos/holidays.jpg").await?;
    /// # Ok(())
    /// # }
    /// ```
    #[cfg(feature = "fs")]
    pub async fn download_media<D: Downloadable, P: AsRef<Path>>(
        &self,
        downloadable: &D,
        path: P,
    ) -> Result<(), io::Error> {
        let mut file = fs::File::create(path).await?;
        self.download_media_to(downloadable, &mut file).await?;
        file.sync_all().await
    }

    /// Download into an already-open writer. Uses at most one 512 KiB network block.
    /// Known sizes must match exactly; all downloads are capped at 4 GiB.
    pub async fn download_media_to<D: Downloadable, W: tokio::io::AsyncWrite + Unpin>(
        &self,
        downloadable: &D,
        writer: &mut W,
    ) -> Result<(), io::Error> {
        let expected = downloadable.size().map(|size| size as u64);
        if expected.is_some_and(|size| size > MAX_FILE_SIZE) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "file exceeds 4 GiB limit",
            ));
        }
        // ponytail: sequential streaming bounds memory and cancellation; add bounded concurrency only after measurement.
        let mut download = self.iter_download(downloadable);
        let mut received = 0u64;
        while let Some(chunk) = download.next().await.map_err(io::Error::other)? {
            received = checked_download_size(received, chunk.len(), expected, false)?;
            tokio::io::AsyncWriteExt::write_all(writer, &chunk).await?;
        }
        checked_download_size(received, 0, expected, true)?;
        tokio::io::AsyncWriteExt::flush(writer).await
    }

    /// Baixa a mídia da mensagem a partir de `offset` bytes. `offset` tem de ser múltiplo de
    /// `MAX_CHUNK_SIZE` (512 KiB). Devolve quantos bytes foram escritos no `writer`.
    /// Para documentos de tamanho conhecido, pode buscar blocos em paralelo e gravá-los em ordem.
    /// Se a referência vencer em qualquer ponto, busca a mensagem de novo e retoma o download
    /// do mesmo documento de onde parou, com até três renovações por chamada.
    pub async fn download_message_media_from<W: tokio::io::AsyncWrite + Unpin>(
        &self,
        message: &mut crate::message::Message,
        offset: u64,
        writer: &mut W,
    ) -> Result<u64, io::Error> {
        let media = message
            .media()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "message has no media"))?;
        chunks_to_skip(offset)?;
        let total = media.size().map(|size| size as u64);
        if total.is_some_and(|size| offset > size) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "offset beyond file size",
            ));
        }
        let expected = total.map(|size| size - offset);
        if expected.is_some_and(|size| size > MAX_FILE_SIZE) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "file exceeds 4 GiB limit",
            ));
        }

        let mut source = MessageMediaSource {
            client: self,
            message,
            media,
            download: None,
        };
        download_resuming(&mut source, offset, expected, writer).await
    }

    /// Como `download_media_to`, mas para a mídia de uma mensagem: se o Telegram disser que a
    /// referência do arquivo venceu em qualquer ponto, busca a mensagem de novo (`refetch`) e
    /// retoma o download do mesmo documento de onde parou, com até três renovações por chamada.
    pub async fn download_message_media_to<W: tokio::io::AsyncWrite + Unpin>(
        &self,
        message: &mut crate::message::Message,
        writer: &mut W,
    ) -> Result<(), io::Error> {
        self.download_message_media_from(message, 0, writer)
            .await
            .map(|_| ())
    }

    /// Uploads an async stream to Telegram servers.
    ///
    /// The file is not sent to any peer, but can be used as media when sending messages for a
    /// certain period of time (less than a day). You can use this uploaded file multiple times.
    ///
    /// Refer to [`InputMessage`] to learn more uses for `uploaded_file`.
    ///
    /// The stream size must be known beforehand. If this is not possible, you might need to
    /// process the entire async stream to determine its size, and then use the size and the
    /// downloaded buffer.
    ///
    /// The stream size may be less or equal to the actual length of the stream, but not more.
    /// If it's less, you may continue to read from the stream after the method returns.
    /// If it's more, the method will fail because it does not have enough data to read.
    ///
    /// Note that Telegram uses the file name in certain methods, for example, to make sure the
    /// file is an image when trying to use send the file as photo media, so it is important that
    /// the file name at least uses the right extension, even if the name is a dummy value.
    /// If the input file name is empty, the non-empty dummy value "a" will be used instead.
    /// Because it has no extension, you may not be able to use the file in certain methods.
    ///
    /// # Examples
    ///
    /// ```
    /// # async fn f(peer: sgram_session::types::PeerRef, client: sgram_client::Client, some_vec: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    /// use sgram_client::message::InputMessage;
    ///
    /// // In-memory `Vec<u8>` buffers can be used as async streams
    /// let size = some_vec.len();
    /// let mut stream = std::io::Cursor::new(some_vec);
    /// let uploaded_file = client.upload_stream(&mut stream, size, "sleep.jpg".to_string()).await?;
    ///
    /// client.send_message(peer, InputMessage::new().text("Zzz...").photo(uploaded_file)).await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// [`InputMessage`]: crate::message::InputMessage
    pub async fn upload_stream<S: AsyncRead + Unpin>(
        &self,
        stream: &mut S,
        size: usize,
        name: String,
    ) -> Result<Uploaded, io::Error> {
        if size == 0 || size as u64 > MAX_FILE_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "upload size must be 1 byte through 4 GiB",
            ));
        }
        let file_id = generate_random_id();
        let name = if name.is_empty() {
            "a".to_string()
        } else {
            name
        };

        let big_file = size > BIG_FILE_SIZE;
        let parts = PartStream::new(stream, size);
        let total_parts = parts.total_parts();

        if big_file {
            let parts = Arc::new(parts);
            let mut tasks = FuturesUnordered::new();
            for _ in 0..WORKER_COUNT {
                let handle = self.clone();
                let parts = Arc::clone(&parts);
                let task = async move {
                    while let Some((part, bytes)) = parts.next_part().await? {
                        let ok = handle
                            .invoke(&tl::functions::upload::SaveBigFilePart {
                                file_id,
                                file_part: part,
                                file_total_parts: total_parts,
                                bytes,
                            })
                            .await
                            .map_err(io::Error::other)?;

                        if !ok {
                            return Err(io::Error::other("server failed to store uploaded data"));
                        }
                    }
                    Ok(())
                };
                tasks.push(task);
            }

            while let Some(res) = tasks.next().await {
                res?;
            }

            Ok(Uploaded::from_raw(
                tl::types::InputFileBig {
                    id: file_id,
                    parts: total_parts,
                    name,
                }
                .into(),
            ))
        } else {
            let mut md5 = md5::Context::new();
            while let Some((part, bytes)) = parts.next_part().await? {
                md5.consume(&bytes);
                let ok = self
                    .invoke(&tl::functions::upload::SaveFilePart {
                        file_id,
                        file_part: part,
                        bytes,
                    })
                    .await
                    .map_err(io::Error::other)?;

                if !ok {
                    return Err(io::Error::other("server failed to store uploaded data"));
                }
            }
            Ok(Uploaded::from_raw(
                tl::types::InputFile {
                    id: file_id,
                    parts: total_parts,
                    name,
                    md5_checksum: format!("{:x}", md5.finalize()),
                }
                .into(),
            ))
        }
    }

    /// Uploads a local file to Telegram servers.
    ///
    /// The file is not sent to any peer, but can be used as media when sending messages for a
    /// certain period of time (less than a day). You can use this uploaded file multiple times.
    ///
    /// Refer to [`InputMessage`] to learn more uses for `uploaded_file`.
    ///
    /// If you need more control over the uploaded data, such as performing only a partial upload
    /// or with a different name, use [`Client::upload_stream`] instead.
    ///
    /// # Examples
    ///
    /// ```
    /// # async fn f(peer: sgram_session::types::PeerRef, client: sgram_client::Client) -> Result<(), Box<dyn std::error::Error>> {
    /// use sgram_client::message::InputMessage;
    ///
    /// let uploaded_file = client.upload_file("/home/username/photos/holidays.jpg").await?;
    ///
    /// client.send_message(peer, InputMessage::new().text("Check this out!").photo(uploaded_file)).await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// [`InputMessage`]: crate::message::InputMessage
    #[cfg(feature = "fs")]
    pub async fn upload_file<P: AsRef<Path>>(&self, path: P) -> Result<Uploaded, io::Error> {
        let path = path.as_ref();

        let mut file = fs::File::open(path).await?;
        let metadata = file.metadata().await?;
        if !metadata.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "upload source must be a regular file",
            ));
        }
        let size = usize::try_from(metadata.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "file too large"))?;

        // File name will only be `None` for `..` path, and directories cannot be uploaded as
        // files, so it's fine to unwrap.
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing file name"))?
            .to_string_lossy()
            .to_string();

        self.upload_stream(&mut file, size, name).await
    }
}

struct PartStreamInner<'a, S: AsyncRead + Unpin> {
    stream: &'a mut S,
    current_part: i32,
    remaining: usize,
}

struct PartStream<'a, S: AsyncRead + Unpin> {
    inner: AsyncMutex<PartStreamInner<'a, S>>,
    total_parts: i32,
}

impl<'a, S: AsyncRead + Unpin> PartStream<'a, S> {
    fn new(stream: &'a mut S, size: usize) -> Self {
        let total_parts = size.div_ceil(MAX_CHUNK_SIZE as usize) as i32;
        Self {
            inner: AsyncMutex::new(PartStreamInner {
                stream,
                current_part: 0,
                remaining: size,
            }),
            total_parts,
        }
    }

    fn total_parts(&self) -> i32 {
        self.total_parts
    }

    async fn next_part(&self) -> Result<Option<(i32, Vec<u8>)>, io::Error> {
        let mut lock = self.inner.lock().await;
        if lock.current_part >= self.total_parts {
            return Ok(None);
        }
        let mut read = 0;
        let mut buffer = vec![0; lock.remaining.min(MAX_CHUNK_SIZE as usize)];

        while read != buffer.len() {
            let n = lock.stream.read(&mut buffer[read..]).await?;
            if n == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "upload source ended before its declared size",
                ));
            }
            read += n;
        }

        let bytes = if read == buffer.len() {
            buffer
        } else {
            buffer[..read].to_vec()
        };

        let res = Ok(Some((lock.current_part, bytes)));
        lock.current_part += 1;
        lock.remaining -= read;
        res
    }
}

fn checked_download_size(
    received: u64,
    chunk: usize,
    expected: Option<u64>,
    eof: bool,
) -> io::Result<u64> {
    let total = received
        .checked_add(chunk as u64)
        .ok_or_else(|| io::Error::other("download size overflow"))?;
    if chunk > MAX_CHUNK_SIZE as usize
        || total > MAX_FILE_SIZE
        || expected.is_some_and(|size| total > size || (eof && total != size))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "download size does not match declared size or exceeds limit",
        ));
    }
    Ok(total)
}

fn chunks_to_skip(offset: u64) -> Result<i32, io::Error> {
    if !offset.is_multiple_of(MAX_CHUNK_SIZE as u64) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "offset must be a multiple of 512 KiB",
        ));
    }
    let n = offset / (MAX_CHUNK_SIZE as u64);
    if n > i32::MAX as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "offset too large",
        ));
    }
    Ok(n as i32)
}

/// Where the chunks of a resumable download come from. Separated from the network so the
/// refresh logic of [`download_resuming`] can be tested with a fake Telegram.
trait ChunkSource {
    /// (Re)starts reading at `byte_offset`, which is always a multiple of `MAX_CHUNK_SIZE`.
    fn restart(&mut self, byte_offset: u64) -> Result<(), io::Error>;
    /// The next chunk, `Ok(None)` at the end.
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, InvocationError>;
    /// Gets a fresh file reference for the same file.
    async fn refresh(&mut self) -> Result<(), io::Error>;
}

/// Downloads from `source`, starting at `offset`. When the file reference expires (at any
/// point), refreshes it and continues at the first byte not yet written, at most 3 times.
async fn download_resuming<S: ChunkSource, W: tokio::io::AsyncWrite + Unpin>(
    source: &mut S,
    offset: u64,
    expected: Option<u64>,
    writer: &mut W,
) -> Result<u64, io::Error> {
    let mut written = 0u64;
    let mut refreshes = 0u32;
    loop {
        source.restart(offset + written)?;
        let mut refresh = false;
        loop {
            match source.next_chunk().await {
                Ok(Some(chunk)) => {
                    written = checked_download_size(written, chunk.len(), expected, false)?;
                    tokio::io::AsyncWriteExt::write_all(writer, &chunk).await?;
                }
                Ok(None) => break,
                Err(err) if should_refresh_file_reference(&err) => {
                    refresh = true;
                    break;
                }
                Err(InvocationError::Io(err)) if err.kind() == io::ErrorKind::InvalidData => {
                    return Err(err);
                }
                Err(err) => return Err(io::Error::other(err)),
            }
        }
        if !refresh {
            checked_download_size(written, 0, expected, true)?;
            tokio::io::AsyncWriteExt::flush(writer).await?;
            return Ok(written);
        }
        if refreshes == 3 {
            return Err(io::Error::other("file reference refresh limit"));
        }
        refreshes += 1;
        source.refresh().await?;
        log::info!("file reference refreshed at byte {}", offset + written);
    }
}

type DownloadChunk = Result<Option<Vec<u8>>, InvocationError>;

enum MessageDownload {
    Sequential(DownloadIter),
    Buffered(Pin<Box<dyn Stream<Item = DownloadChunk> + Send>>),
}

fn ordered_document_chunks<F, B>(
    offset: u64,
    total: u64,
    mut fetch: F,
) -> impl Stream<Item = DownloadChunk>
where
    F: FnMut(u64) -> B,
    B: Future<Output = DownloadChunk>,
{
    // Include the end-of-file request when the file ends on a full chunk.
    stream::iter((offset..=total).step_by(MAX_CHUNK_SIZE as usize))
        .map(move |position| {
            let response = fetch(position);
            async move {
                let chunk = response.await?;
                let expected = (total - position).min(MAX_CHUNK_SIZE as u64);
                let len = chunk.as_ref().map_or(0, Vec::len);
                checked_download_size(0, len, Some(expected), true).map_err(InvocationError::Io)?;
                Ok(chunk)
            }
        })
        // At most four requests in flight per download; results are yielded in offset order.
        .buffered(4)
}

/// The real source: the media of a message, downloaded with [`Client::iter_download`].
struct MessageMediaSource<'a> {
    client: &'a Client,
    message: &'a mut crate::message::Message,
    media: Media,
    download: Option<MessageDownload>,
}

impl ChunkSource for MessageMediaSource<'_> {
    fn restart(&mut self, byte_offset: u64) -> Result<(), io::Error> {
        let skip = chunks_to_skip(byte_offset)?;
        self.download = Some(
            if let Media::Document(document) = &self.media
                && let Some(total) = document.size().map(|size| size as u64)
                && total.saturating_sub(byte_offset) > MAX_CHUNK_SIZE as u64
            {
                let client = self.client.clone();
                let document = document.clone();
                let stream = ordered_document_chunks(byte_offset, total, move |position| {
                    let mut download = client.iter_download(&document);
                    async move {
                        let skip = chunks_to_skip(position).map_err(InvocationError::Io)?;
                        download = download.skip_chunks(skip);
                        download.next().await
                    }
                });
                MessageDownload::Buffered(Box::pin(stream))
            } else {
                MessageDownload::Sequential(
                    self.client.iter_download(&self.media).skip_chunks(skip),
                )
            },
        );
        Ok(())
    }

    async fn next_chunk(&mut self) -> DownloadChunk {
        match self.download.as_mut() {
            Some(MessageDownload::Sequential(download)) => download.next().await,
            Some(MessageDownload::Buffered(download)) => {
                download.next().await.transpose().map(Option::flatten)
            }
            None => Ok(None),
        }
    }

    async fn refresh(&mut self) -> Result<(), io::Error> {
        self.download = None;
        self.message.refetch().await.map_err(io::Error::other)?;
        let fresh = self
            .message
            .media()
            .ok_or_else(|| io::Error::other("message media changed"))?;
        if !same_document(&self.media, &fresh) {
            return Err(io::Error::other("message media changed"));
        }
        self.media = fresh;
        Ok(())
    }
}

fn should_refresh_file_reference(err: &InvocationError) -> bool {
    err.is("FILE_REFERENCE_*") || err.is("FILEREF_UPGRADE_NEEDED")
}

fn same_document(antes: &Media, depois: &Media) -> bool {
    matches!((antes, depois), (Media::Document(a), Media::Document(b))
        if a.raw.document.is_some() && b.raw.document.is_some() && a.id() == b.id())
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    #[test]
    fn test_chunks_to_skip() {
        assert_eq!(chunks_to_skip(0).unwrap(), 0);
        assert_eq!(chunks_to_skip(524_288).unwrap(), 1);
        assert_eq!(chunks_to_skip(1_048_576).unwrap(), 2);
        assert_eq!(
            chunks_to_skip(1_000).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        let too_large = (i32::MAX as u64 + 1) * 524_288;
        assert_eq!(
            chunks_to_skip(too_large).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn file_reference_refresh_detection() {
        use sgram_mtsender::RpcError;

        let expired = InvocationError::Rpc(RpcError {
            code: 400,
            name: "FILE_REFERENCE_EXPIRED".to_string(),
            value: None,
            caused_by: None,
        });
        assert!(should_refresh_file_reference(&expired));

        let invalid = InvocationError::Rpc(RpcError {
            code: 400,
            name: "FILE_REFERENCE_INVALID".to_string(),
            value: None,
            caused_by: None,
        });
        assert!(should_refresh_file_reference(&invalid));

        let upgrade_needed = InvocationError::Rpc(RpcError {
            code: 406,
            name: "FILEREF_UPGRADE_NEEDED".to_string(),
            value: None,
            caused_by: None,
        });
        assert!(should_refresh_file_reference(&upgrade_needed));

        let flood = InvocationError::Rpc(RpcError {
            code: 420,
            name: "FLOOD_WAIT".to_string(),
            value: Some(30),
            caused_by: None,
        });
        assert!(!should_refresh_file_reference(&flood));

        assert!(!should_refresh_file_reference(&InvocationError::Dropped));
    }

    /// A fake Telegram for `download_resuming`: serves `data` in `MAX_CHUNK_SIZE` pieces and
    /// answers the requests listed in `fail_at` (byte offsets) with an RPC error once each.
    struct FakeSource {
        data: Vec<u8>,
        position: usize,
        fail_at: Vec<(usize, &'static str)>,
        fresh_reference: bool,
        refresh_result: Option<&'static str>,
        restarts: Vec<u64>,
        refreshes: u32,
    }

    impl FakeSource {
        fn new(data: Vec<u8>, fail_at: Vec<(usize, &'static str)>) -> Self {
            Self {
                data,
                position: 0,
                fail_at,
                fresh_reference: true,
                refresh_result: None,
                restarts: Vec::new(),
                refreshes: 0,
            }
        }
    }

    impl ChunkSource for FakeSource {
        fn restart(&mut self, byte_offset: u64) -> Result<(), io::Error> {
            chunks_to_skip(byte_offset)?;
            self.position = byte_offset as usize;
            self.restarts.push(byte_offset);
            Ok(())
        }

        async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, InvocationError> {
            if let Some(i) = self.fail_at.iter().position(|(at, _)| *at == self.position) {
                let (_, name) = self.fail_at.remove(i);
                return Err(InvocationError::Rpc(sgram_mtsender::RpcError {
                    code: 400,
                    name: name.to_string(),
                    value: None,
                    caused_by: None,
                }));
            }
            if !self.fresh_reference {
                return Err(InvocationError::Rpc(sgram_mtsender::RpcError {
                    code: 400,
                    name: "FILE_REFERENCE_EXPIRED".to_string(),
                    value: None,
                    caused_by: None,
                }));
            }
            if self.position >= self.data.len() {
                return Ok(None);
            }
            let end = (self.position + MAX_CHUNK_SIZE as usize).min(self.data.len());
            let chunk = self.data[self.position..end].to_vec();
            self.position = end;
            Ok(Some(chunk))
        }

        async fn refresh(&mut self) -> Result<(), io::Error> {
            self.refreshes += 1;
            match self.refresh_result {
                Some(message) => Err(io::Error::other(message)),
                None => Ok(()),
            }
        }
    }

    fn three_chunks() -> Vec<u8> {
        (0..3 * MAX_CHUNK_SIZE as usize)
            .map(|i| (i.wrapping_mul(31) % 251) as u8)
            .collect()
    }

    fn run<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn buffered_chunks_finish_out_of_order_but_yield_by_offset() {
        let block = MAX_CHUNK_SIZE as u64;
        let finished = std::cell::RefCell::new(Vec::new());
        let results = run(ordered_document_chunks(block, 3 * block, |offset| {
            let finished = &finished;
            async move {
                if offset == block {
                    tokio::task::yield_now().await;
                }
                finished.borrow_mut().push(offset);
                Ok((offset < 3 * block).then(|| vec![(offset / block) as u8; block as usize]))
            }
        })
        .collect::<Vec<_>>());
        assert_ne!(finished.borrow().first().copied(), Some(block));
        let mut results = results.into_iter().map(Result::unwrap);
        assert_eq!(results.next().flatten(), Some(vec![1; block as usize]));
        assert_eq!(results.next().flatten(), Some(vec![2; block as usize]));
        assert_eq!(results.next(), Some(None));
        assert!(results.next().is_none());
    }

    #[test]
    fn buffered_chunks_reject_short_blocks_and_data_after_the_declared_end() {
        let block = MAX_CHUNK_SIZE as u64;
        for start in [0, block] {
            let results =
                run(
                    ordered_document_chunks(start, block, |_| async { Ok(Some(vec![0])) })
                        .collect::<Vec<_>>(),
                );
            assert!(matches!(
                results.first(),
                Some(Err(InvocationError::Io(error))) if error.kind() == io::ErrorKind::InvalidData
            ));
        }
    }

    #[test]
    fn refreshes_in_the_middle_and_resumes_at_the_same_byte() {
        let data = three_chunks();
        let half = MAX_CHUNK_SIZE as usize;
        // Start at the 2nd chunk; the reference expires when asking for the 3rd one.
        let mut source = FakeSource::new(data.clone(), vec![(2 * half, "FILE_REFERENCE_EXPIRED")]);
        let mut out = Vec::new();
        let n = run(download_resuming(
            &mut source,
            half as u64,
            Some((data.len() - half) as u64),
            &mut out,
        ))
        .unwrap();
        assert_eq!(n, (data.len() - half) as u64);
        assert_eq!(out, data[half..]); // nothing repeated, nothing skipped
        assert_eq!(source.refreshes, 1);
        assert_eq!(source.restarts, vec![half as u64, 2 * half as u64]);
    }

    #[test]
    fn refreshes_before_the_first_byte_too() {
        let data = three_chunks();
        let mut source = FakeSource::new(data.clone(), vec![(0, "FILEREF_UPGRADE_NEEDED")]);
        let mut out = Vec::new();
        let n = run(download_resuming(
            &mut source,
            0,
            Some(data.len() as u64),
            &mut out,
        ))
        .unwrap();
        assert_eq!(n, data.len() as u64);
        assert_eq!(out, data);
        assert_eq!(source.refreshes, 1);
        assert_eq!(source.restarts, vec![0, 0]);
    }

    #[test]
    fn gives_up_after_three_refreshes() {
        let mut source = FakeSource::new(three_chunks(), vec![]);
        source.fresh_reference = false; // Telegram keeps refusing
        let mut out = Vec::new();
        let err = run(download_resuming(&mut source, 0, None, &mut out)).unwrap_err();
        assert_eq!(err.to_string(), "file reference refresh limit");
        assert_eq!(source.refreshes, 3);
        assert!(out.is_empty());
    }

    #[test]
    fn other_errors_are_not_refreshed() {
        let mut source = FakeSource::new(three_chunks(), vec![(0, "FLOOD_WAIT")]);
        let mut out = Vec::new();
        let err = run(download_resuming(&mut source, 0, None, &mut out)).unwrap_err();
        assert!(err.to_string().contains("FLOOD_WAIT"));
        assert_eq!(source.refreshes, 0);
    }

    #[test]
    fn a_failed_refresh_stops_the_download() {
        let data = three_chunks();
        let half = MAX_CHUNK_SIZE as usize;
        let mut source = FakeSource::new(data, vec![(half, "FILE_REFERENCE_EXPIRED")]);
        source.refresh_result = Some("message media changed");
        let mut out = Vec::new();
        let err = run(download_resuming(&mut source, 0, None, &mut out)).unwrap_err();
        assert_eq!(err.to_string(), "message media changed");
        assert_eq!(out.len(), half); // the first chunk stays written
    }

    #[test]
    fn test_same_document() {
        let documento = |id: Option<i64>| {
            Media::Document(crate::media::Document::from_raw_media(
                tl::types::MessageMediaDocument {
                    nopremium: false,
                    spoiler: false,
                    video: false,
                    round: false,
                    voice: false,
                    document: id.map(|id| {
                        tl::enums::Document::Document(tl::types::Document {
                            id,
                            access_hash: 0,
                            file_reference: vec![],
                            date: 0,
                            mime_type: String::new(),
                            size: 0,
                            thumbs: None,
                            video_thumbs: None,
                            dc_id: 0,
                            attributes: vec![],
                        })
                    }),
                    alt_documents: None,
                    video_cover: None,
                    video_timestamp: None,
                    ttl_seconds: None,
                },
            ))
        };
        let original = documento(Some(1));
        assert!(same_document(&original, &documento(Some(1))));
        assert!(!same_document(&original, &documento(Some(2))));
        assert!(!same_document(&original, &documento(None)));
    }

    #[test]
    fn rejects_incomplete_and_oversized_downloads() {
        assert!(checked_download_size(2, 0, Some(3), true).is_err());
        assert!(checked_download_size(2, 2, Some(3), false).is_err());
        assert!(checked_download_size(MAX_FILE_SIZE, 1, None, false).is_err());
        assert_eq!(
            checked_download_size(1 << 31, 1, Some(MAX_FILE_SIZE), false).unwrap(),
            (1 << 31) + 1
        );
    }

    #[test]
    fn upload_enforces_last_part_and_leaves_trailing_bytes() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let mut short = &b"ab"[..];
                assert!(PartStream::new(&mut short, 3).next_part().await.is_err());
                let mut longer = &b"abcd"[..];
                {
                    let parts = PartStream::new(&mut longer, 3);
                    assert_eq!(parts.next_part().await.unwrap().unwrap().1, b"abc");
                    assert!(parts.next_part().await.unwrap().is_none());
                }
                assert_eq!(longer, b"d");
            });
    }
}
