//! G4 — medição de download do S-Gram (comparada com o Telethon em `bench/telethon/medir.py`).
//!
//! Modos (sempre com SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_BENCH_CANAL):
//! - `preparar`      sobe 10 MiB e 100 MiB de bytes conhecidos para o canal e imprime os ids;
//! - `medir <id>`    baixa a mensagem para a memória, confere byte a byte e imprime o tempo;
//! - `limpar <ids>`  apaga só as mensagens indicadas.
//!
//! Os bytes seguem `(i * 31) % 251`, o mesmo padrão do `roundtrip.rs`.
use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use sgram_client::Client;
use sgram_client::message::InputMessage;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;

const TAMANHOS: [(usize, &str); 2] = [(10 * 1024 * 1024, "10MiB"), (100 * 1024 * 1024, "100MiB")];

fn padrao(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i.wrapping_mul(31) % 251) as u8).collect()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let live = env::var("SGRAM_LIVE").unwrap_or_default();
    let tg_id = env::var("TG_ID").unwrap_or_default();
    let sessao = env::var("SGRAM_CONTA_A").unwrap_or_default();
    let canal = env::var("SGRAM_BENCH_CANAL").unwrap_or_default();
    if live != "yes"
        || tg_id.trim().is_empty()
        || sessao.trim().is_empty()
        || canal.trim().is_empty()
    {
        return Err("defina SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_BENCH_CANAL".into());
    }
    let caminho = PathBuf::from(sessao.trim());
    if caminho.file_name().and_then(|n| n.to_str()) == Some("sgram.session") {
        return Err("recusado: sgram.session é a sessão padrão do usuário".into());
    }
    let tg_id: i32 = tg_id.trim().parse()?;

    let session = Arc::new(SqliteSession::open(&caminho).await?);
    let SenderPool { runner, handle, .. } = SenderPool::new(session, tg_id);
    let task = tokio::spawn(runner.run());
    let client = Client::new(handle);

    let res: Result<(), Box<dyn std::error::Error>> = async {
        if !client.is_authorized().await? {
            return Err("sessão não autorizada".into());
        }
        let alvo = client
            .resolve_username(canal.trim().trim_start_matches('@'))
            .await?
            .ok_or("canal não encontrado")?;
        let r = alvo
            .to_ref()
            .await
            .ok_or("referência do canal não encontrada")?;

        match args.first().map(String::as_str) {
            Some("preparar") => {
                for (tamanho, nome) in TAMANHOS {
                    let dados = padrao(tamanho);
                    let up = client
                        .upload_stream(
                            &mut dados.as_slice(),
                            dados.len(),
                            format!("sgram-g4-{nome}.bin"),
                        )
                        .await?;
                    let m = client
                        .send_message(
                            r,
                            InputMessage::new()
                                .text(format!("sgram-g4 {nome}"))
                                .document(up)
                                .mime_type("application/octet-stream"),
                        )
                        .await?;
                    println!("preparado {nome}: id {}", m.id());
                }
            }
            Some("medir") => {
                let id: i32 = args.get(1).ok_or("falta o id")?.parse()?;
                let mut msg = client
                    .get_messages_by_id(r, &[id])
                    .await?
                    .pop()
                    .flatten()
                    .ok_or("mensagem não encontrada")?;
                let inicio = Instant::now();
                let mut dados = Vec::new();
                client
                    .download_message_media_to(&mut msg, &mut dados)
                    .await?;
                let segundos = inicio.elapsed().as_secs_f64();
                if dados != padrao(dados.len()) {
                    return Err("conteúdo baixado diferente do esperado".into());
                }
                let mib = dados.len() as f64 / (1024.0 * 1024.0);
                println!(
                    "sgram id={id} bytes={} segundos={segundos:.3} MiB/s={:.2}",
                    dados.len(),
                    mib / segundos
                );
            }
            Some("limpar") => {
                let ids: Vec<i32> = args[1..]
                    .iter()
                    .map(|s| s.parse())
                    .collect::<Result<_, _>>()?;
                let n = client.delete_messages(r, &ids).await?;
                println!("apagadas: {n}");
            }
            _ => return Err("uso: medir_download preparar | medir <id> | limpar <ids...>".into()),
        }
        Ok(())
    }
    .await;
    task.abort();
    res
}
